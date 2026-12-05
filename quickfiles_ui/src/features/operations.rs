//! The file operations the daemon is doing: shown in the status bar while
//! they last, with their details in a popup above it.

use gpui::actions;
use quickfiles_core::protocol::{FileOp, JobStatus};
use crate::features::toasts::item_name;

actions!(quickfiles, [ToggleOperations]);

/// What the job is doing, like "Copying".
pub fn job_verb(job: &JobStatus) -> &'static str {
    match job.current {
        FileOp::Copy { .. } => "Copying",
        FileOp::Move { .. } => "Moving",
        FileOp::Trash { .. } => "Deleting",
        FileOp::Delete { .. } => "Deleting",
        FileOp::Create { is_dir: true, .. } => "Creating folder",
        FileOp::Create { is_dir: false, .. } => "Creating file",
    }
}

/// The item being changed, and the folder it goes to.
pub fn job_subject(job: &JobStatus) -> String {
    match &job.current {
        FileOp::Copy { from, to, .. } | FileOp::Move { from, to, .. } => match to.parent() {
            Some(folder) => format!("{} → {}", item_name(from), item_name(folder)),
            None => item_name(from),
        },
        FileOp::Trash { path } | FileOp::Delete { path } => item_name(path),
        FileOp::Create { fragments, .. } => fragments.join("/"),
    }
}

/// How much of the jobs is done, from 0 to 100, counting their files.
pub fn jobs_percent(jobs: &[JobStatus]) -> f32 {
    let (done, total) = jobs.iter().fold((0, 0), |(done, total), job| (done + job.done, total + job.total));
    if total == 0 { 0.0 } else { done as f32 * 100.0 / total as f32 }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use super::*;

    fn job(done: u64, total: u64, current: FileOp) -> JobStatus {
        JobStatus { id: 0, done, total, current }
    }

    #[test]
    fn describes_the_current_change() {
        let copy = job(0, 1, FileOp::Copy { from: PathBuf::from("/a/photo.jpg"), to: PathBuf::from("/b/Pictures/photo.jpg"), overwrite: false });
        assert_eq!((job_verb(&copy), job_subject(&copy).as_str()), ("Copying", "photo.jpg → Pictures"));
        let trash = job(0, 1, FileOp::Trash { path: PathBuf::from("/a/old") });
        assert_eq!((job_verb(&trash), job_subject(&trash).as_str()), ("Deleting", "old"));
    }

    #[test]
    fn the_percent_counts_the_changes_of_every_job() {
        let op = FileOp::Delete { path: PathBuf::from("/a") };
        assert_eq!(jobs_percent(&[job(1, 4, op.clone()), job(2, 4, op)]), 37.5);
        assert_eq!(jobs_percent(&[]), 0.0);
    }
}
