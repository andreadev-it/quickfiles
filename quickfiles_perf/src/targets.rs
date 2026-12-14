//! The times quickfiles must stay under on any machine, in `targets.json`.
//! Unlike the baseline they are the same everywhere, so they live in the
//! repository: each one is the most a measure's median may take, in ms.

use std::collections::BTreeMap;
use anyhow::{Context, Result};

pub type Targets = BTreeMap<String, f64>;

pub fn load() -> Result<Targets> {
    serde_json::from_str(include_str!("../targets.json")).context("targets.json is not valid")
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_targets_are_valid() {
        let targets = super::load().unwrap();
        assert!(targets.values().all(|ms| *ms > 0.0));
    }
}
