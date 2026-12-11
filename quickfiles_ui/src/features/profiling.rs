//! The runner of the performance scenarios of `cargo perf` (quickfiles_perf),
//! only in a build with the `profiling` feature.
//!
//! The scenario comes as JSON in `QUICKFILES_PERF_SCENARIO`: a list of actions,
//! each dispatched to the window once the previous one has settled. The times
//! go as JSON to the file named by `QUICKFILES_PERF_OUTPUT`, then the app quits.
//! Each time is a moment in nanoseconds since the Unix epoch, so that
//! quickfiles_perf can also measure from when it started the process.
//!
//! The frames come from GPUI's foreground journal, which records when each one
//! is presented; the folders tell when their content arrives with their events.
//! A folder is visible at the first frame drawn after its content arrived.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use gpui::{App, AppContext, AsyncApp};
use gpui::profiler::journal::{ForegroundJournalCollector, ForegroundJournalEntry, IntervalBoundary};
use serde::{Deserialize, Serialize};
use crate::features::tabs::TabExtension;
use crate::structs::{Folder, FolderEvent};

const SCENARIO_VARIABLE: &str = "QUICKFILES_PERF_SCENARIO";
const OUTPUT_VARIABLE: &str = "QUICKFILES_PERF_OUTPUT";
/// How often the runner looks for new frames and folders. The times come from
/// the events themselves, so this only delays the runner, not the measures
const POLL_INTERVAL: Duration = Duration::from_millis(5);
/// How long a step may wait for its folder or its frame: past it, the step
/// is stuck and the scenario fails. Far beyond any real wait
const WAIT_TIMEOUT: Duration = Duration::from_secs(20);
/// Before the next step, the runner waits until no frame is drawn for this long:
/// the work left over from a step, like loading the preview, must not end up
/// in the time of the next one
const QUIET_TIME: Duration = Duration::from_millis(250);
/// The longest wait for `QUIET_TIME`: a spinner or an animation draws frames
/// without end, and the next step would never start
const MAX_SETTLE_TIME: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
struct Scenario {
    steps: Vec<Step>,
}

#[derive(Deserialize)]
struct Step {
    /// The action's name, as in the keymap: `current_folder::Enter`
    action: String,
    /// The action's arguments, as in the keymap
    #[serde(default)]
    args: Option<serde_json::Value>,
    wait: Wait,
}

/// What a step waits for after its action.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Wait {
    /// The folder of the tab, read again or for the first time, then its frame
    Folder,
    /// The next frame drawn, like after a scroll
    Frame,
}

#[derive(Serialize, Default)]
struct Report {
    /// When the app started running, before the window opened
    app_init: u64,
    first_present: Option<u64>,
    /// When the content of the start folder arrived from the daemon
    folder_loaded: Option<u64>,
    /// When the start folder was first presented
    folder_present: Option<u64>,
    steps: Vec<StepReport>,
    error: Option<String>,
}

#[derive(Serialize)]
struct StepReport {
    /// When the action was dispatched
    action: u64,
    /// When the folder's content arrived, for the steps that wait for one
    loaded: Option<u64>,
    present: u64,
}

/// Turns an `Instant` into nanoseconds since the Unix epoch, comparable
/// between processes.
#[derive(Clone, Copy)]
struct Clock {
    instant: Instant,
    unix_ns: u64,
}

impl Clock {
    fn now() -> Self {
        let unix_ns = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos() as u64);
        Self { instant: Instant::now(), unix_ns }
    }

    fn unix_ns(&self, at: Instant) -> u64 {
        match at.checked_duration_since(self.instant) {
            Some(after) => self.unix_ns + after.as_nanos() as u64,
            None => self.unix_ns - self.instant.duration_since(at).as_nanos() as u64,
        }
    }
}

/// Starts the scenario in `QUICKFILES_PERF_SCENARIO`, if any. Before the
/// window opens, so as to see its first frame and its first folder.
pub fn init(cx: &mut App) {
    let Ok(scenario) = std::env::var(SCENARIO_VARIABLE) else { return };
    let Some(output) = std::env::var_os(OUTPUT_VARIABLE).map(PathBuf::from) else {
        log::error!("{SCENARIO_VARIABLE} needs {OUTPUT_VARIABLE}, the file to write the times to");
        return;
    };
    let clock = Clock::now();

    let loads = Rc::new(RefCell::new(Vec::new()));
    cx.observe_new::<Folder>({
        let loads = loads.clone();
        move |_, _, cx| {
            let loads = loads.clone();
            cx.subscribe_self(move |folder: &mut Folder, _: &FolderEvent, _| {
                loads.borrow_mut().push((folder.path().to_path_buf(), Instant::now()));
            })
            .detach();
        }
    })
    .detach();

    let mut runner = Runner { clock, loads, journal: cx.foreground_journal().collector(), frames: Vec::new() };
    cx.spawn(async move |cx| {
        let mut report = Report { app_init: clock.unix_ns(clock.instant), ..Report::default() };
        let result = match serde_json::from_str::<Scenario>(&scenario) {
            Ok(scenario) => runner.run(&scenario, &mut report, cx).await,
            Err(e) => Err(format!("The scenario is not valid: {e}")),
        };
        report.error = result.err();
        let written = serde_json::to_string(&report).map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&output, json).map_err(|e| e.to_string()));
        if let Err(e) = written {
            log::error!("Could not write the times to {}: {e}", output.display());
        }
        cx.update(|cx| cx.quit());
    })
    .detach();
}

struct Runner {
    clock: Clock,
    /// Each folder whose content arrived, and when
    loads: Rc<RefCell<Vec<(PathBuf, Instant)>>>,
    journal: ForegroundJournalCollector,
    /// Each frame presented: when its draw started and when it was presented
    frames: Vec<(Instant, Instant)>,
}

impl Runner {
    async fn run(&mut self, scenario: &Scenario, report: &mut Report, cx: &mut AsyncApp) -> Result<(), String> {
        let first = self.wait("the first frame", cx, |this| this.frames.first().map(|&(_, presented)| presented)).await?;
        report.first_present = Some(self.clock.unix_ns(first));

        let start_folder = cx.update(|cx| cx.get_cur_tab().read(cx).path());
        let since = self.clock.instant;
        let loaded = self.wait("the start folder", cx, |this| this.loaded_after(&start_folder, since)).await?;
        let present = self.wait("the start folder's frame", cx, |this| this.frame_after(loaded)).await?;
        report.folder_loaded = Some(self.clock.unix_ns(loaded));
        report.folder_present = Some(self.clock.unix_ns(present));
        self.settle(cx).await;

        for (index, step) in scenario.steps.iter().enumerate() {
            let measured = self.run_step(step, cx).await.map_err(|e| format!("step {} ({}): {e}", index + 1, step.action))?;
            report.steps.push(measured);
            self.settle(cx).await;
        }
        Ok(())
    }

    async fn run_step(&mut self, step: &Step, cx: &mut AsyncApp) -> Result<StepReport, String> {
        let action = cx.update(|cx| cx.build_action(&step.action, step.args.clone())).map_err(|e| format!("{e:?}"))?;
        let window = cx.update(|cx| cx.active_window().or_else(|| cx.windows().first().copied()))
            .ok_or("there is no window")?;
        let started = Instant::now();
        cx.update_window(window, |_, window, cx| window.dispatch_action(action, cx)).map_err(|e| e.to_string())?;

        let (loaded, drawn_after) = match step.wait {
            Wait::Folder => {
                let folder = cx.update(|cx| cx.get_cur_tab().read(cx).path());
                let loaded = self.wait("the folder", cx, |this| this.loaded_after(&folder, started)).await?;
                (Some(loaded), loaded)
            }
            Wait::Frame => (None, started),
        };
        let present = self.wait("the frame", cx, |this| this.frame_after(drawn_after)).await?;
        Ok(StepReport {
            action: self.clock.unix_ns(started),
            loaded: loaded.map(|loaded| self.clock.unix_ns(loaded)),
            present: self.clock.unix_ns(present),
        })
    }

    /// Reads the frames presented since the last call.
    fn collect_frames(&mut self) {
        for entry in self.journal.collect_unseen().entries {
            if let ForegroundJournalEntry::Boundary(IntervalBoundary::Presented(presented)) = entry {
                self.frames.push((presented.frame.draw_start, presented.presentation.present_end));
            }
        }
    }

    /// When the first frame drawn after `moment` was presented: the first one
    /// that shows what changed at `moment`.
    fn frame_after(&self, moment: Instant) -> Option<Instant> {
        self.frames.iter().find(|&&(draw_start, _)| draw_start >= moment).map(|&(_, presented)| presented)
    }

    fn loaded_after(&self, folder: &Path, moment: Instant) -> Option<Instant> {
        self.loads.borrow().iter().find(|(path, at)| path == folder && *at >= moment).map(|&(_, at)| at)
    }

    async fn wait<T>(&mut self, what: &str, cx: &mut AsyncApp, mut ready: impl FnMut(&Self) -> Option<T>) -> Result<T, String> {
        let started = Instant::now();
        loop {
            self.collect_frames();
            if let Some(found) = ready(self) {
                return Ok(found);
            }
            if started.elapsed() >= WAIT_TIMEOUT {
                return Err(format!("{what} didn't come in {} seconds", WAIT_TIMEOUT.as_secs()));
            }
            cx.background_executor().timer(POLL_INTERVAL).await;
        }
    }

    /// Waits until no frame comes for `QUIET_TIME`, at most `MAX_SETTLE_TIME`.
    async fn settle(&mut self, cx: &mut AsyncApp) {
        let started = Instant::now();
        loop {
            self.collect_frames();
            let last_frame = self.frames.last().map_or(started, |&(_, presented)| presented.max(started));
            if last_frame.elapsed() >= QUIET_TIME || started.elapsed() >= MAX_SETTLE_TIME {
                return;
            }
            cx.background_executor().timer(POLL_INTERVAL).await;
        }
    }
}
