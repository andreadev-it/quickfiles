//! The file operations running, shown by every client while they last.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;
use quickfiles_core::protocol::{FileOp, JobStatus};

#[derive(Default)]
pub struct Jobs {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    next_id: u64,
    jobs: Vec<JobStatus>,
    /// Grows with each change, so that a reader knows whether it has seen it
    version: u64,
    /// The version at which a job last started or ended
    started_or_ended: u64,
    closed: bool,
}

impl Jobs {
    /// Adds a job doing `ops`, starting from the first one, until the
    /// returned progress is dropped; `None` when there is nothing to do.
    /// Each change counts as one until `JobProgress::set_total`.
    pub fn start(&self, ops: &[FileOp]) -> Option<JobProgress<'_>> {
        let first = ops.first()?.clone();
        let mut state = self.lock();
        let id = state.next_id;
        state.next_id += 1;
        state.jobs.push(JobStatus { id, done: 0, total: ops.len() as u64, current: first });
        self.started_or_ended(state);
        Some(JobProgress { jobs: self, id })
    }

    /// The jobs, and the version they are at.
    pub fn snapshot(&self) -> (u64, Vec<JobStatus>) {
        let state = self.lock();
        (state.version, state.jobs.clone())
    }

    /// Waits until the jobs differ from `seen`, a version of them; `None`
    /// once closed.
    pub fn wait_for_change(&self, seen: u64) -> Option<(u64, Vec<JobStatus>)> {
        let state = self.lock();
        let state = self.changed
            .wait_while(state, |state| state.version == seen && !state.closed)
            .unwrap_or_else(|e| e.into_inner());
        (!state.closed).then(|| (state.version, state.jobs.clone()))
    }

    /// Waits at most `timeout` for a job to start or end after `seen`, a version of the jobs.
    pub fn wait_for_start_or_end(&self, seen: u64, timeout: Duration) {
        let state = self.lock();
        let _ = self.changed
            .wait_timeout_while(state, timeout, |state| state.started_or_ended <= seen && !state.closed)
            .unwrap_or_else(|e| e.into_inner());
    }

    /// Ends the waits, for good.
    pub fn close(&self) {
        let mut state = self.lock();
        state.closed = true;
        self.changed(state);
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn started_or_ended(&self, mut state: MutexGuard<'_, State>) {
        state.started_or_ended = state.version + 1;
        self.changed(state);
    }

    fn changed(&self, mut state: MutexGuard<'_, State>) {
        state.version += 1;
        drop(state);
        self.changed.notify_all();
    }
}

/// A job running: dropping it removes it from the jobs.
pub struct JobProgress<'a> {
    jobs: &'a Jobs,
    id: u64,
}

impl JobProgress<'_> {
    /// The job is `total` long, in the units of `JobStatus::done`.
    pub fn set_total(&self, total: u64) {
        self.update(|job| job.total = total);
    }

    /// `done` is done, and `current` is the change that goes on.
    pub fn advance(&self, done: u64, current: &FileOp) {
        self.update(|job| {
            job.done = done;
            job.current = current.clone();
        });
    }

    pub fn set_done(&self, done: u64) {
        self.update(|job| job.done = done);
    }

    fn update(&self, change: impl FnOnce(&mut JobStatus)) {
        let mut state = self.jobs.lock();
        if let Some(job) = state.jobs.iter_mut().find(|job| job.id == self.id) {
            change(job);
        }
        self.jobs.changed(state);
    }
}

impl Drop for JobProgress<'_> {
    fn drop(&mut self) {
        let mut state = self.jobs.lock();
        state.jobs.retain(|job| job.id != self.id);
        self.jobs.started_or_ended(state);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use super::*;

    #[test]
    fn a_job_lasts_as_long_as_its_progress() {
        let jobs = Jobs::default();
        let ops = [FileOp::Trash { path: PathBuf::from("/a") }, FileOp::Trash { path: PathBuf::from("/b") }];
        let (seen, _) = jobs.snapshot();
        let progress = jobs.start(&ops).unwrap();
        let (seen, list) = jobs.wait_for_change(seen).unwrap();
        assert_eq!(list, [JobStatus { id: 0, done: 0, total: 2, current: ops[0].clone() }]);

        progress.advance(1, &ops[1]);
        let (seen, list) = jobs.wait_for_change(seen).unwrap();
        assert_eq!((list[0].done, &list[0].current), (1, &ops[1]));

        // Progress alone doesn't end the wait: only a job starting or ending does
        let started = std::time::Instant::now();
        jobs.wait_for_start_or_end(seen, Duration::from_millis(50));
        assert!(started.elapsed() >= Duration::from_millis(50));
        drop(progress);
        let started = std::time::Instant::now();
        jobs.wait_for_start_or_end(seen, Duration::from_secs(10));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(jobs.wait_for_change(seen).unwrap().1.is_empty());
        assert!(jobs.start(&[]).is_none());
        jobs.close();
        assert!(jobs.wait_for_change(0).is_none());
    }
}
