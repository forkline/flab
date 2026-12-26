//! The plan of a factory as far as it can be read: stages, who works in them, gates and where each
//! leads. It reads files with mistakes too, so that a drawing can follow somebody who types. What is
//! wrong is for [`check_factory_text`](crate::check_factory_text) to say.
//!
//! The words aren't those of `factory.yaml`, so that another format can give the same plan. See
//! `docs/decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is`.

use std::path::Path;

use serde::Serialize;

use crate::{
    factory::{FAILED, FINISHED, PASSED},
    limits::{ShownLimits, read_limits},
    problem::Reporter,
    yaml::{self, Entry, Node, Value},
};

/// So often it cuts off the end of a text that isn't YAML, to read what is before the mistake.
const TRIES: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Plan {
    /// The name of the first stage, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// In the order they are written.
    pub stages: Vec<PlanStage>,
    /// Those of the whole run.
    pub limits: ShownLimits,
    /// Whether the text could be read to its end. If not, stages can be missing.
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlanStage {
    pub name: String,
    /// The lines of the text that it is written in, counted from 1.
    pub from: usize,
    pub to: usize,
    /// Missing if it doesn't say what it does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub does: Option<Does>,
    /// Who works in it. A foreman is the first one.
    pub roles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// What a person is asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
    /// The checks that decide the outcome.
    pub gates: Vec<String>,
    /// How often it may run. That is the run's limit: a stage can't have one of its own yet.
    pub visits: u64,
    /// Where each outcome leads. `to` is a stage, `done`, `stopped` or a name that nothing has.
    pub next: Vec<PlanRoute>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    Work,
    /// Only its gates, without anybody who works.
    Check,
    Command,
    Ask,
    Foreman,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PlanRoute {
    pub on: String,
    pub to: String,
    pub line: usize,
}

/// Reads as much of the plan in a `factory.yaml` as there is.
pub fn read_plan(text: &str) -> Plan {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let (node, complete) = parse(text);
    let mut plan = Plan {
        complete,
        ..Plan::default()
    };
    let Some(Value::Map(entries)) = node.map(|node| node.value) else {
        return plan;
    };
    let mut boundaries: Vec<usize> = entries.iter().map(|entry| entry.line).collect();
    let mut stages = Vec::new();
    for Entry { key, value, .. } in entries {
        match key.as_str() {
            "start" => plan.start = text_of(value),
            "limits" => plan.limits = read_limits(value, &mut silent()).shown(),
            "stages" => {
                if let Value::Map(entries) = value.value {
                    stages = entries;
                }
            }
            _ => {}
        }
    }
    boundaries.extend(stages.iter().map(|stage| stage.line));
    let lines: Vec<&str> = text.lines().collect();
    for Entry { key, line, value } in stages {
        let next = boundaries.iter().copied().filter(|other| *other > line);
        let mut to = next.min().map_or(lines.len(), |next| next - 1).max(line);
        while to > line && says_nothing(lines.get(to - 1).copied().unwrap_or_default()) {
            to -= 1;
        }
        plan.stages
            .push(read_stage(key, (line, to), value, plan.limits.visits));
    }
    plan
}

fn says_nothing(line: &str) -> bool {
    let line = line.trim_start();
    line.is_empty() || line.starts_with('#')
}

/// Whoever reads a plan doesn't want to know what is wrong.
fn silent() -> Reporter {
    Reporter::new(Path::new(""))
}

/// The tree of the text, or of as much of its start as is YAML, and whether that is all of it.
fn parse(text: &str) -> (Option<Node>, bool) {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut end = lines.len();
    for attempt in 0..TRIES {
        let start = lines[..end].concat();
        let mut report = silent();
        if let Some(node) = yaml::parse(&start, 1, &mut report) {
            return (Some(node), attempt == 0);
        }
        let problems = report.finish();
        let line = problems.first().and_then(|problem| problem.line);
        // Before the line of the mistake, and at least one line less than the last time.
        end = line.map_or(0, |line| line - 1).min(end.saturating_sub(1));
        if end == 0 {
            break;
        }
    }
    (None, false)
}

fn text_of(node: Node) -> Option<String> {
    match node.value {
        Value::Text(text) if !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

fn texts_of(node: Node) -> Vec<String> {
    match node.value {
        Value::List(items) => items.into_iter().filter_map(text_of).collect(),
        _ => Vec::new(),
    }
}

fn read_stage(name: String, (from, to): (usize, usize), node: Node, visits: u64) -> PlanStage {
    let mut stage = PlanStage {
        name,
        from,
        to,
        does: None,
        roles: Vec::new(),
        command: None,
        question: None,
        gates: Vec::new(),
        visits,
        next: Vec::new(),
    };
    let Value::Map(fields) = node.value else {
        return stage;
    };
    let mut workers = Vec::new();
    let mut next = None;
    for Entry { key, line, value } in fields {
        let does = match key.as_str() {
            "worker" => Some(Does::Work),
            "run" => Some(Does::Command),
            "ask" => Some(Does::Ask),
            "foreman" => Some(Does::Foreman),
            _ => None,
        };
        if let Some(does) = does {
            stage.does = stage.does.or(Some(does));
            let value = text_of(value);
            match does {
                Does::Work | Does::Foreman => stage.roles.extend(value),
                Does::Command => stage.command = value,
                Does::Ask => stage.question = value,
                // It has no key of its own: see below.
                Does::Check => {}
            }
            continue;
        }
        match key.as_str() {
            "checks" => stage.gates = texts_of(value),
            "workers" => workers = texts_of(value),
            "next" => next = Some((line, value)),
            _ => {}
        }
    }
    stage.roles.extend(workers);
    if !stage.gates.is_empty() {
        stage.does = stage.does.or(Some(Does::Check));
    }
    let commands_decide = matches!(stage.does, Some(Does::Command | Does::Check))
        || (stage.does == Some(Does::Work) && !stage.gates.is_empty());
    let route = |on: &str, to: String, line| PlanRoute {
        on: on.to_owned(),
        to,
        line,
    };
    match next {
        Some((
            line,
            Node {
                value: Value::Map(routes),
                ..
            },
        )) => {
            let routes = routes.into_iter().map(|entry| {
                let to = text_of(entry.value)?;
                Some(route(&entry.key, to, entry.line.max(line)))
            });
            stage.next = routes.flatten().collect();
        }
        Some((line, node)) => {
            let Some(to) = text_of(node) else {
                return stage;
            };
            stage.next = if commands_decide {
                vec![
                    route(PASSED, to, line),
                    route(FAILED, "stopped".to_owned(), line),
                ]
            } else {
                vec![route(FINISHED, to, line)]
            };
        }
        None => {}
    }
    stage
}
