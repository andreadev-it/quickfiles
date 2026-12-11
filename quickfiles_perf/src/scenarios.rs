//! The scenarios: where the app starts and the actions it runs by itself.
//! The actions are named as in the keymap, so the compiler can't check them:
//! a wrong name fails the run with the name in the message.

use std::path::PathBuf;
use serde::Serialize;
use serde_json::{Value, json};
use crate::fixtures::{DEPTH, Fixtures};

pub struct Scenario {
    pub name: &'static str,
    /// The folder the app opens at startup
    pub start: PathBuf,
    pub steps: Vec<Step>,
}

#[derive(Serialize)]
pub struct Step {
    /// How the step is named in the report; the steps with the same label
    /// add up to the same times
    #[serde(skip)]
    pub label: String,
    pub action: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Value>,
    pub wait: Wait,
}

/// What the app waits for after the action, before it measures.
#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Wait {
    /// The folder of the tab: its content from the daemon, then its frame
    Folder,
    /// The next frame
    Frame,
}

impl Step {
    fn new(label: impl Into<String>, action: &'static str, wait: Wait) -> Self {
        Self { label: label.into(), action, args: None, wait }
    }

    fn args(mut self, args: Value) -> Self {
        self.args = Some(args);
        self
    }
}

pub fn all(fixtures: &Fixtures) -> Vec<Scenario> {
    let open_steps = fixtures.sizes.iter().map(|(count, path)| {
        Step::new(format!("open {count} files"), "quickfiles::NavigateTo", Wait::Folder)
            .args(json!({ "path": path }))
    });
    let enter = (0..DEPTH).map(|_| Step::new("enter a folder", "current_folder::Enter", Wait::Folder));
    let parent = (0..DEPTH).map(|_| Step::new("go to the parent", "current_folder::GoToParent", Wait::Folder));
    let scroll = (0..10).map(|_| Step::new("scroll half a page", "current_folder::ScrollHalfPageDown", Wait::Frame));

    vec![
        // Only the startup: its times are measured from when the process starts
        Scenario { name: "startup", start: fixtures.of_size(1000).to_path_buf(), steps: Vec::new() },
        Scenario { name: "open", start: fixtures.root.clone(), steps: open_steps.collect() },
        Scenario { name: "navigate", start: fixtures.deep.clone(), steps: enter.chain(parent).collect() },
        Scenario { name: "scroll", start: fixtures.largest().to_path_buf(), steps: scroll.collect() },
    ]
}
