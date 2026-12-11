//! The test folders, always the same so that the times compare between runs.
//! They are made once, in the perf folder on this machine's disk (not in the
//! system's temporary folder, which on Linux is often in memory), and made
//! again only when their layout changes.

use std::fs::{self, File};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};

/// Change it whenever the layout below changes: the folders are made again.
const LAYOUT_VERSION: u32 = 1;
/// How deep `deep` goes: the navigation scenario enters this many levels.
pub const DEPTH: usize = 4;
/// The folder each level of `deep` holds, first in the list among the others.
const DEEPER: &str = "deeper";

pub struct Fixtures {
    pub root: PathBuf,
    /// Folders of 10, 1000 and 50000 files, each with its count
    pub sizes: Vec<(usize, PathBuf)>,
    /// `DEPTH` levels of folders, each with `DEEPER` and 99 other empty folders
    pub deep: PathBuf,
}

impl Fixtures {
    pub fn largest(&self) -> &Path {
        &self.sizes.last().expect("there are folders of each size").1
    }

    pub fn of_size(&self, count: usize) -> &Path {
        &self.sizes.iter().find(|(size, _)| *size == count).expect("a folder of that size").1
    }
}

pub fn prepare(perf_dir: &Path) -> Result<Fixtures> {
    let root = perf_dir.join("fixtures");
    let fixtures = Fixtures {
        sizes: [10, 1000, 50000].into_iter().map(|count| (count, root.join(format!("{count} files")))).collect(),
        deep: root.join("deep"),
        root,
    };
    let ready = fixtures.root.join(format!("ready-v{LAYOUT_VERSION}"));
    if ready.exists() {
        return Ok(fixtures);
    }

    println!("Preparing the test folders in {} (only the first time)...", fixtures.root.display());
    match fs::remove_dir_all(&fixtures.root) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            return Err(e).with_context(|| format!("could not remove {}", fixtures.root.display()));
        }
        _ => {}
    }
    for (count, dir) in &fixtures.sizes {
        fs::create_dir_all(dir)?;
        for index in 1..=*count {
            File::create(dir.join(format!("file-{index:05}.txt")))?;
        }
    }
    let mut level = fixtures.deep.clone();
    for _ in 0..=DEPTH {
        for index in 1..=99 {
            fs::create_dir_all(level.join(format!("folder-{index:03}")))?;
        }
        level = level.join(DEEPER);
        fs::create_dir_all(&level)?;
    }
    File::create(&ready)?;
    Ok(fixtures)
}
