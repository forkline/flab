use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{
    fields::{Fields, read_file, text},
    problem::Reporter,
    yaml,
};

/// An agent's settings and prompt, from `workers/<name>.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worker {
    pub engine: String,
    /// `None` leaves the choice to the engine. In a file, there has to be one.
    pub model: Option<String>,
    /// One of the engine's own modes. Without it, the engine picks.
    pub mode: Option<String>,
    pub prompt: String,
}

pub(crate) fn read_worker(file: &Path, report: &mut Reporter) -> Option<Worker> {
    let content = read_file(file, report)?;
    let Some((settings, prompt, prompt_line)) = split_front_matter(&content) else {
        report.add(
            1,
            "The settings at the top are missing or not closed.",
            "Start the file with a line `---`, then the settings, then another line `---`.",
        );
        return None;
    };
    if prompt.trim().is_empty() {
        report.add(
            prompt_line,
            "The prompt is empty.",
            "Write what the worker should do below the settings.",
        );
    }
    let node = yaml::parse(settings, 2, report)?;
    let known = ["engine", "model", "mode"];
    let mut fields = Fields::read(node, 2, "a worker", &known, report)?;
    let engine = fields
        .require("engine", "engine: opencode", report)
        .and_then(|node| text(node, "`engine`", report));
    let model = fields
        .require("model", "model: provider/model", report)
        .and_then(|node| text(node, "`model`", report));
    let mode = fields
        .take("mode")
        .and_then(|node| text(node, "`mode`", report));
    Some(Worker {
        engine: engine?,
        model: Some(model?),
        mode,
        prompt: prompt.trim().to_owned(),
    })
}

/// Splits a file into its settings, its prompt and the line where the prompt starts.
fn split_front_matter(content: &str) -> Option<(&str, &str, usize)> {
    let mut lines = content.split_inclusive('\n');
    let first = lines.next().filter(|line| line.trim_end() == "---")?;
    let mut end = first.len();
    for (index, line) in lines.enumerate() {
        if line.trim_end() == "---" {
            let settings = &content[first.len()..end];
            return Some((settings, &content[end + line.len()..], index + 2));
        }
        end += line.len();
    }
    None
}
