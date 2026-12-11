//! Starts the app on a scenario and reads the times it writes.

use std::fs::{self, File};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use crate::scenarios::Scenario;

/// Far longer than any scenario: the app is stuck
const RUN_TIMEOUT: Duration = Duration::from_secs(90);

/// What the app writes: moments in nanoseconds since the Unix epoch
/// (quickfiles_ui/src/features/profiling.rs).
#[derive(Deserialize)]
struct Report {
    app_init: u64,
    first_present: Option<u64>,
    folder_loaded: Option<u64>,
    folder_present: Option<u64>,
    steps: Vec<StepReport>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct StepReport {
    action: u64,
    loaded: Option<u64>,
    present: u64,
}

/// The times of one run, in milliseconds.
pub struct RunTimes {
    /// From when the process was started
    pub app_init: f64,
    pub first_frame: f64,
    pub folder_loaded: f64,
    pub folder_visible: f64,
    pub steps: Vec<StepTimes>,
}

pub struct StepTimes {
    /// From the action to the content of the folder, for the steps that wait for one
    pub loaded: Option<f64>,
    /// From the action to the frame that shows its result
    pub visible: f64,
}

pub fn run(exe: &Path, scenario: &Scenario, dir: &Path) -> Result<RunTimes> {
    let output = dir.join("last-run.json");
    let log = dir.join("last-run.log");
    match fs::remove_file(&output) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    let steps = serde_json::to_string(&serde_json::json!({ "steps": scenario.steps }))?;

    let spawned = unix_ns_now();
    let mut child = Command::new(exe)
        .arg("--clean")
        .arg(&scenario.start)
        .env("QUICKFILES_PERF_SCENARIO", steps)
        .env("QUICKFILES_PERF_OUTPUT", &output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(File::create(&log)?)
        .spawn()
        .with_context(|| format!("could not start {}", exe.display()))?;

    let started = Instant::now();
    while child.try_wait()?.is_none() {
        if started.elapsed() >= RUN_TIMEOUT {
            let _ = child.kill();
            bail!("the scenario {} didn't end in {} seconds; the app's log is in {}", scenario.name, RUN_TIMEOUT.as_secs(), log.display());
        }
        thread::sleep(Duration::from_millis(20));
    }

    let json = fs::read_to_string(&output)
        .with_context(|| format!("the app wrote no times; its log is in {}", log.display()))?;
    let report: Report = serde_json::from_str(&json)?;
    if let Some(error) = report.error {
        bail!("the scenario {} failed: {error}; the app's log is in {}", scenario.name, log.display());
    }
    let since_spawn = |moment: u64| ms(moment.saturating_sub(spawned));
    let missing = || anyhow::anyhow!("the app wrote incomplete times");
    Ok(RunTimes {
        app_init: since_spawn(report.app_init),
        first_frame: since_spawn(report.first_present.ok_or_else(missing)?),
        folder_loaded: since_spawn(report.folder_loaded.ok_or_else(missing)?),
        folder_visible: since_spawn(report.folder_present.ok_or_else(missing)?),
        steps: report.steps.iter().map(|step| StepTimes {
            loaded: step.loaded.map(|loaded| ms(loaded.saturating_sub(step.action))),
            visible: ms(step.present.saturating_sub(step.action)),
        }).collect(),
    })
}

fn unix_ns_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos() as u64)
}

fn ms(ns: u64) -> f64 {
    ns as f64 / 1_000_000.0
}
