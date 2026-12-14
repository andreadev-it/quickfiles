//! `cargo perf`: measures how long quickfiles takes to start, to open folders
//! and to scroll, and compares it with the last baseline saved on this
//! machine and with the targets every machine must meet.
//!
//! It builds quickfiles with the `profiling` feature, prepares the test
//! folders, then starts the real app many times with `--clean`: each time the
//! app runs a scenario (a list of actions) by itself, writes its times and
//! quits. The baseline and the results stay on this machine, outside the
//! repository: see `storage`. The targets are in the repository: see `targets`.

mod compile;
mod fixtures;
mod launch;
mod report;
mod scenarios;
mod storage;
mod targets;

use std::path::PathBuf;
use std::process::ExitCode;
use anyhow::Result;
use clap::Parser;
use crate::report::Samples;

/// Measures the startup, opening and scrolling times of quickfiles.
#[derive(Parser)]
#[command(about)]
struct Args {
    /// How many times each scenario runs, after one more run to warm up
    #[arg(long, default_value_t = 10)]
    runs: usize,
    /// Runs only the scenarios whose name contains this
    #[arg(long)]
    scenario: Option<String>,
    /// Where the baseline, the results and the test folders are kept,
    /// instead of QUICKFILES_PERF_DIR or the local data folder
    #[arg(long)]
    baseline_dir: Option<PathBuf>,
    /// Saves these results as the baseline of this machine
    #[arg(long)]
    save_baseline: bool,
    /// A time regresses when its median grows more than this percentage over the baseline
    #[arg(long, default_value_t = 15.0)]
    tolerance: f64,
    /// Measures the last build instead of building again
    #[arg(long)]
    no_build: bool,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

/// Whether every time stayed under its target and, unless it is saved as
/// the new baseline, within the tolerance of the baseline.
fn run(args: Args) -> Result<bool> {
    let targets = targets::load()?;
    let dir = storage::dir(args.baseline_dir)?;
    println!("Baseline and results: {}", dir.display());
    if let Some(warning) = storage::power_warning() {
        println!("warning: {warning}");
    }

    let exe = if args.no_build { compile::exe() } else { compile::build()? };
    let fixtures = fixtures::prepare(&dir)?;
    let scenarios: Vec<_> = scenarios::all(&fixtures).into_iter()
        .filter(|scenario| args.scenario.as_ref().is_none_or(|name| scenario.name.contains(name.as_str())))
        .collect();
    anyhow::ensure!(!scenarios.is_empty(), "no scenario matches the name given");

    let mut samples = Samples::default();
    for scenario in &scenarios {
        for run in 0..=args.runs {
            let label = if run == 0 { "warm-up".to_owned() } else { format!("{run}/{}", args.runs) };
            print!("\r{:<14} {label:<8}", scenario.name);
            std::io::Write::flush(&mut std::io::stdout())?;
            let times = launch::run(&exe, scenario, &dir)?;
            // The first run fills the system's caches: the others find them full
            if run > 0 {
                samples.add_run(scenario, &times);
            }
        }
    }
    println!("\r{:<30}", "");

    let baseline = storage::load_baseline(&dir)?;
    let results = samples.results();
    let problems = report::print(&results, baseline.as_ref(), &targets, args.tolerance);
    for name in targets.keys() {
        let ran = scenarios.iter().any(|scenario| name.split(" › ").next() == Some(scenario.name));
        if ran && !results.iter().any(|measure| measure.name == *name) {
            println!("warning: the target \"{name}\" in targets.json is not a measure");
        }
    }
    let saved = storage::save_results(&dir, &results)?;
    println!("Results saved in {}", saved.display());
    if args.save_baseline {
        storage::save_baseline(&dir, &results)?;
        println!("Saved as the new baseline.");
    } else if baseline.is_none() {
        println!("No baseline yet: run again with --save-baseline to keep these times as one.");
    }
    if problems.regressions > 0 {
        println!("{} time(s) regressed more than {}% over the baseline.", problems.regressions, args.tolerance);
    }
    if problems.over_target > 0 {
        println!("{} time(s) over their target.", problems.over_target);
    }
    Ok(problems.over_target == 0 && (problems.regressions == 0 || args.save_baseline))
}
