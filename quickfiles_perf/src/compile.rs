//! Builds the quickfiles that is measured: release, with the `profiling`
//! feature, in a target folder of its own so that it never replaces the
//! normal builds.

use std::path::{Path, PathBuf};
use std::process::Command;
use anyhow::{Context, Result, ensure};

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("quickfiles_perf is inside the workspace")
}

fn target_dir() -> PathBuf {
    workspace_root().join("target").join("perf")
}

/// The executable of the last build.
pub fn exe() -> PathBuf {
    target_dir().join("release").join(format!("quickfiles{}", std::env::consts::EXE_SUFFIX))
}

pub fn build() -> Result<PathBuf> {
    println!("Building quickfiles (release, profiling)...");
    // `cargo perf` runs this through cargo, which names itself in CARGO
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let status = Command::new(cargo)
        .args(["build", "--release", "-p", "quickfiles", "--features", "profiling", "--target-dir"])
        .arg(target_dir())
        .current_dir(workspace_root())
        .status()
        .context("could not run cargo")?;
    ensure!(status.success(), "the build of quickfiles failed");
    Ok(exe())
}
