//! Collects the times of all the runs and prints them against the baseline.

use serde::{Deserialize, Serialize};
use crate::launch::RunTimes;
use crate::scenarios::Scenario;
use crate::storage::Baseline;

/// A time that changed by less than this is noise, whatever the percentage:
/// a step of 2 ms that takes 2.5 ms
const MIN_CHANGE_MS: f64 = 1.0;

/// The times of each measure, in the order they first came.
#[derive(Default)]
pub struct Samples {
    measures: Vec<(String, bool, Vec<f64>)>,
}

impl Samples {
    fn add(&mut self, name: String, is_part: bool, value: f64) {
        match self.measures.iter_mut().find(|(existing, ..)| *existing == name) {
            Some((_, _, values)) => values.push(value),
            None => self.measures.push((name, is_part, vec![value])),
        }
    }

    pub fn add_run(&mut self, scenario: &Scenario, times: &RunTimes) {
        let name = scenario.name;
        // All from when the process started
        if scenario.steps.is_empty() {
            self.add(format!("{name} › app initialized"), false, times.app_init);
            self.add(format!("{name} › first frame"), false, times.first_frame);
            self.add(format!("{name} › folder loaded"), false, times.folder_loaded);
            self.add(format!("{name} › folder visible"), false, times.folder_visible);
        }
        for (step, step_times) in scenario.steps.iter().zip(&times.steps) {
            let measure = format!("{name} › {}", step.label);
            self.add(measure.clone(), false, step_times.visible);
            if let Some(loaded) = step_times.loaded {
                self.add(format!("{measure} › daemon"), true, loaded);
                self.add(format!("{measure} › UI"), true, step_times.visible - loaded);
            }
        }
    }

    pub fn results(&self) -> Vec<Measure> {
        self.measures.iter().map(|(name, is_part, values)| {
            let mut sorted = values.clone();
            sorted.sort_by(f64::total_cmp);
            Measure {
                name: name.clone(),
                is_part: *is_part,
                median: percentile(&sorted, 50.0),
                p95: percentile(&sorted, 95.0),
                samples: sorted.len(),
            }
        }).collect()
    }
}

/// Nearest rank, on sorted values.
fn percentile(sorted: &[f64], percent: f64) -> f64 {
    let rank = (percent / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Measure {
    pub name: String,
    /// A part of the measure before it, like the daemon's share
    pub is_part: bool,
    pub median: f64,
    pub p95: f64,
    pub samples: usize,
}

/// Prints the table; returns how many measures regressed.
pub fn print(results: &[Measure], baseline: Option<&Baseline>, tolerance: f64) -> usize {
    let width = results.iter().map(|measure| display_name(measure).chars().count()).max().unwrap_or(0);
    println!("{:<width$}  {:>9}  {:>9}  {:>9}  {:>7}", "Time (ms)", "median", "p95", "baseline", "Δ");
    let mut regressions = 0;
    for measure in results {
        let name = display_name(measure);
        let previous = baseline.and_then(|baseline| baseline.median(&measure.name));
        let (previous_text, change_text, verdict) = match previous {
            Some(previous) => {
                let change = measure.median - previous;
                let percent = if previous > 0.0 { change / previous * 100.0 } else { 0.0 };
                let verdict = if change.abs() < MIN_CHANGE_MS || percent.abs() <= tolerance {
                    ""
                } else if change > 0.0 {
                    regressions += 1;
                    "REGRESSION"
                } else {
                    "better"
                };
                (format!("{previous:.1}"), format!("{percent:+.0}%"), verdict)
            }
            None => (String::from("-"), String::new(), ""),
        };
        println!("{name:<width$}  {:>9.1}  {:>9.1}  {previous_text:>9}  {change_text:>7}  {verdict}", measure.median, measure.p95);
    }
    regressions
}

/// The parts are indented under their measure, with only their last name.
fn display_name(measure: &Measure) -> String {
    match measure.name.rsplit_once(" › ") {
        Some((_, part)) if measure.is_part => format!("    {part}"),
        _ => measure.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::percentile;

    #[test]
    fn percentiles_take_the_nearest_rank() {
        let sorted = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        assert_eq!(percentile(&sorted, 50.0), 5.0);
        assert_eq!(percentile(&sorted, 95.0), 10.0);
        assert_eq!(percentile(&[7.0], 50.0), 7.0);
    }
}
