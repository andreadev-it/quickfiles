use std::io::Write;
use std::str::FromStr;
use log::{LevelFilter, Log, Metadata, Record};

/// Names the level of the log, for example `QUICKFILES_LOG=debug`.
const LEVEL_VARIABLE: &str = "QUICKFILES_LOG";
const DEFAULT_LEVEL: LevelFilter = LevelFilter::Info;
/// The other crates (GPUI and its dependencies) log a lot at the lower levels.
const OTHER_CRATES_MAX_LEVEL: LevelFilter = LevelFilter::Warn;

/// Writes to stderr: the terminal for the UI, the log file for the daemon,
/// whose stderr the UI points there.
struct StderrLogger {
    level: LevelFilter,
}

impl Log for StderrLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let max_level = if metadata.target().starts_with("quickfiles") {
            self.level
        } else {
            self.level.min(OTHER_CRATES_MAX_LEVEL)
        };
        metadata.level() <= max_level
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let time = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        // A line that can't be written has nowhere else to go
        let _ = writeln!(std::io::stderr().lock(), "{time} {:<5} {}: {}", record.level(), record.target(), record.args());
    }

    fn flush(&self) {
        let _ = std::io::stderr().flush();
    }
}

/// Starts the log, at the level named by `QUICKFILES_LOG` or at info.
/// Only the first call has effect.
pub fn init() {
    let variable = std::env::var(LEVEL_VARIABLE).ok();
    let level = variable.as_deref().and_then(|value| LevelFilter::from_str(value).ok());
    let logger = StderrLogger { level: level.unwrap_or(DEFAULT_LEVEL) };
    if log::set_boxed_logger(Box::new(logger)).is_err() {
        return;
    }
    log::set_max_level(level.unwrap_or(DEFAULT_LEVEL));
    if let (Some(value), None) = (variable, level) {
        log::warn!("Ignoring {LEVEL_VARIABLE}={value}: the levels are off, error, warn, info, debug and trace");
    }
}
