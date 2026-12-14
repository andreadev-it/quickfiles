//! What `cargo perf` keeps on this machine, never in the repository: the
//! baseline, the results of each run and the test folders. They are in
//! `--baseline-dir`, else in QUICKFILES_PERF_DIR, else in the local data
//! folder (`%LOCALAPPDATA%\quickfiles-perf`, `~/.local/share/quickfiles-perf`):
//! one for the machine, shared by every clone and worktree.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use crate::report::Measure;

const DIR_VARIABLE: &str = "QUICKFILES_PERF_DIR";
const BASELINE_FILE: &str = "baseline.json";

pub fn dir(given: Option<PathBuf>) -> Result<PathBuf> {
    let dir = match given.or_else(|| std::env::var_os(DIR_VARIABLE).map(PathBuf::from)) {
        Some(dir) => dir,
        None => directories::BaseDirs::new()
            .context("the system has no local data folder: give one with --baseline-dir")?
            .data_local_dir()
            .join("quickfiles-perf"),
    };
    fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;
    Ok(dir)
}

/// The times saved with `--save-baseline`, and where they were taken.
#[derive(Serialize, Deserialize)]
pub struct Baseline {
    saved_at: u64,
    system: System,
    measures: Vec<Measure>,
}

impl Baseline {
    pub fn median(&self, name: &str) -> Option<f64> {
        self.measures.iter().find(|measure| measure.name == name).map(|measure| measure.median)
    }
}

/// Times taken on another system, or with another display server, don't compare.
#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct System {
    os: String,
    /// On Linux, wayland or x11
    session: Option<String>,
}

impl System {
    fn current() -> Self {
        Self { os: std::env::consts::OS.to_owned(), session: std::env::var("XDG_SESSION_TYPE").ok() }
    }
}

pub fn load_baseline(dir: &Path) -> Result<Option<Baseline>> {
    let path = dir.join(BASELINE_FILE);
    let json = match fs::read_to_string(&path) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
    };
    let baseline: Baseline = serde_json::from_str(&json).with_context(|| format!("{} is not valid", path.display()))?;
    let current = System::current();
    if baseline.system != current {
        println!("warning: the baseline was taken on {:?}, this is {:?}: the times may not compare", baseline.system, current);
    }
    Ok(Some(baseline))
}

pub fn save_baseline(dir: &Path, measures: &[Measure]) -> Result<()> {
    let baseline = Baseline { saved_at: unix_seconds(), system: System::current(), measures: measures.to_vec() };
    fs::write(dir.join(BASELINE_FILE), serde_json::to_string_pretty(&baseline)?)?;
    Ok(())
}

/// Keeps every run, to look back at how the times changed.
pub fn save_results(dir: &Path, measures: &[Measure]) -> Result<PathBuf> {
    let results = dir.join("results");
    fs::create_dir_all(&results)?;
    let path = results.join(format!("{}.json", unix_seconds()));
    let run = Baseline { saved_at: unix_seconds(), system: System::current(), measures: measures.to_vec() };
    fs::write(&path, serde_json::to_string_pretty(&run)?)?;
    Ok(path)
}

fn unix_seconds() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

/// On a laptop on battery the system slows down to save power.
#[cfg(target_os = "linux")]
pub fn power_warning() -> Option<String> {
    let supplies = fs::read_dir("/sys/class/power_supply").ok()?;
    let mut has_battery = false;
    for supply in supplies.flatten() {
        let read = |name: &str| fs::read_to_string(supply.path().join(name)).unwrap_or_default();
        match read("type").trim() {
            "Mains" if read("online").trim() == "1" => return None,
            "Battery" => has_battery = true,
            _ => {}
        }
    }
    has_battery.then(|| "running on battery: the times may be slower and not compare with the baseline".to_owned())
}

#[cfg(not(target_os = "linux"))]
pub fn power_warning() -> Option<String> {
    None
}
