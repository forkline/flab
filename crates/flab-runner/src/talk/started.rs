//! Work that an agent started at a service with a tool of an MCP server, as far as the record has
//! it. See experiment 0059 and "What hangs below an agent here" in decision 0084.
//!
//! A harness names such a tool `server_start_task` (OpenCode) or `mcp__server__start_task` (Claude
//! Code), and gives the answer as `content` or as `rawOutput`.
//!
//! An id counts only from the server's own answer to a direct call. A script's return value, the
//! arguments of a call and what a shell printed are the model's words, and no id is taken from
//! them: of such a call, only that it was made is known.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The name of the tool that starts work.
const START: &str = "start_task";
/// How OpenCode names its own tool that runs a model's script.
const SCRIPT: &str = "execute";
const LONGEST_ID: usize = 200;
/// So many calls are kept. A conversation that starts more shows the newest.
const MOST: usize = 500;

/// A call that started work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Started {
    /// Which agent made it.
    pub agent: String,
    /// What the harness calls the server.
    pub server: String,
    /// From the server's own answer. Nothing while it runs, or if that can't be known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

#[derive(Debug, Clone)]
struct Call {
    agent: String,
    id: String,
    /// The server of a direct call. A script names those of its calls itself.
    server: Option<String>,
    started: Vec<Started>,
    open: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Starts(Vec<Call>);

impl Starts {
    /// Takes in an update of a session that `agent` made.
    pub(crate) fn hear(&mut self, agent: &str, update: &Value) {
        let kind = update["sessionUpdate"].as_str();
        let (Some("tool_call" | "tool_call_update"), Some(id)) =
            (kind, update["toolCallId"].as_str())
        else {
            return;
        };
        // The latest one, because an engine can use an id again.
        let known = self
            .0
            .iter()
            .rposition(|call| call.agent == agent && call.id == id)
            .filter(|_| kind != Some("tool_call"));
        let index = match known {
            Some(index) => index,
            None => {
                let name = update["name"].as_str().unwrap_or_default();
                let server = match name.strip_prefix("mcp__") {
                    Some(name) => direct(name, "__"),
                    None => direct(name, "_"),
                };
                if server.is_none() && name != SCRIPT {
                    return;
                }
                if self.0.len() >= MOST {
                    self.0.remove(0);
                }
                let call = Call {
                    agent: agent.to_owned(),
                    id: id.to_owned(),
                    server: server.map(str::to_owned),
                    started: Vec::new(),
                    open: true,
                };
                self.0.push(call);
                self.0.len() - 1
            }
        };
        let call = &mut self.0[index];
        let status = update["status"].as_str();
        // One that failed for certain started nothing, so it must not put the server's work on a map.
        if call.server.is_some() && status == Some("failed") {
            self.0.remove(index);
            return;
        }
        if let Some(server) = &call.server {
            let task = (status == Some("completed")).then(|| answered(update));
            let task = task.flatten();
            let task = task.or_else(|| call.started.first().and_then(|one| one.task.clone()));
            call.started = vec![Started {
                agent: call.agent.clone(),
                server: server.clone(),
                task,
            }];
        } else if let Some(calls) = update["rawOutput"]["metadata"]["toolCalls"].as_array() {
            let started = calls.iter().filter_map(|one| {
                if matches!(one["status"].as_str(), Some("error" | "failed")) {
                    return None;
                }
                let name = one["tool"].as_str().or_else(|| one["name"].as_str())?;
                Some(Started {
                    agent: call.agent.clone(),
                    server: direct(name, ".")?.to_owned(),
                    task: None,
                })
            });
            call.started = started.collect();
        }
        if matches!(status, Some("completed" | "failed")) {
            call.open = false;
            // A script that started nothing isn't of interest any more.
            if call.started.is_empty() {
                self.0.remove(index);
            }
        }
    }

    /// All calls that started work, the oldest first.
    pub(crate) fn list(&self) -> Vec<Started> {
        let all = self.0.iter().flat_map(|call| call.started.iter().cloned());
        all.collect()
    }
}

/// The server, if this names the start tool of one, as `server_start_task` or `server.start_task`.
fn direct<'a>(name: &'a str, between: &str) -> Option<&'a str> {
    let server = name.strip_suffix(START)?.strip_suffix(between)?;
    (!server.is_empty()).then_some(server)
}

/// The task that the server's answer names, if the answer is whole.
fn answered(update: &Value) -> Option<String> {
    let texts = update["content"].as_array().into_iter().flatten();
    let mut text: String = texts
        .filter(|one| one["type"] == "content")
        .filter_map(|one| one["content"]["text"].as_str())
        .collect();
    if text.is_empty() {
        // The tool's result as the harness got it, never its arguments.
        let output = &update["rawOutput"];
        let output = output.as_str().or_else(|| output["output"].as_str());
        text = output.unwrap_or_default().to_owned();
    }
    let answer: Value = serde_json::from_str(&text).ok()?;
    let id = answer["task_id"].as_str()?;
    let is_id =
        !id.trim().is_empty() && id.len() <= LONGEST_ID && !id.chars().any(char::is_control);
    is_id.then(|| id.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn call(id: &str, name: &str) -> Value {
        json!({"sessionUpdate": "tool_call", "toolCallId": id, "name": name, "status": "pending"})
    }

    fn ended(id: &str, status: &str, text: &str, more: Value) -> Value {
        let mut update = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": id, "status": status,
            "content": [{"type": "content", "content": {"type": "text", "text": text}}],
        });
        for (name, value) in more.as_object().unwrap() {
            update[name] = value.clone();
        }
        update
    }

    fn started(agent: &str, server: &str, task: Option<&str>) -> Started {
        Started {
            agent: agent.to_owned(),
            server: server.to_owned(),
            task: task.map(str::to_owned),
        }
    }

    #[test]
    fn only_the_servers_own_answer_to_a_direct_call_names_the_task() {
        let mut starts = Starts::default();
        starts.hear("main", &call("1", "forkline_start_task"));
        assert_eq!(starts.list(), [started("main", "forkline", None)]);
        // The arguments are the model's, also an id in them.
        let input = json!({"rawInput": {"task_id": "made-up"}});
        starts.hear("main", &ended("1", "in_progress", "", input));
        starts.hear(
            "main",
            &ended("1", "completed", r#"{"task_id":"t1"}"#, json!({})),
        );
        assert_eq!(starts.list(), [started("main", "forkline", Some("t1"))]);
        // Cut in the middle, without an id, and one that failed with an id in its words.
        for (id, status, text) in [
            ("2", "completed", r#"{"status":"queued","task_id":"t2""#),
            ("3", "completed", r#"{"status":"queued"}"#),
            ("4", "failed", r#"{"task_id":"t4"}"#),
        ] {
            starts.hear("sub", &call(id, "forkline_start_task"));
            starts.hear("sub", &ended(id, status, text, json!({})));
        }
        let all = starts.list();
        // The one that failed isn't there.
        assert_eq!(all.len(), 3);
        assert!(
            all[1..]
                .iter()
                .all(|one| *one == started("sub", "forkline", None))
        );
    }

    #[test]
    fn a_name_with_mcp_before_it_and_an_answer_as_output_count_too() {
        let mut starts = Starts::default();
        let mut begin = call("1", "mcp__forkline__start_task");
        begin["rawInput"] = json!({"task_id": "made-up"});
        starts.hear("main", &begin);
        assert_eq!(starts.list(), [started("main", "forkline", None)]);
        let output = json!({"rawOutput": {"output": r#"{"task_id":"t1"}"#}});
        let mut end = ended("1", "completed", "", output);
        end.as_object_mut().unwrap().remove("content");
        starts.hear("main", &end);
        assert_eq!(starts.list(), [started("main", "forkline", Some("t1"))]);
        // Another tool of the server, and a name without a server.
        for (id, name) in [("2", "mcp__forkline__get_task"), ("3", "mcp____start_task")] {
            starts.hear("main", &call(id, name));
        }
        assert_eq!(starts.list().len(), 1);
    }

    #[test]
    fn of_a_script_and_a_shell_no_id_is_taken() {
        let mut starts = Starts::default();
        starts.hear("main", &call("1", SCRIPT));
        let calls = json!({"rawOutput": {"metadata": {"toolCalls": [
            {"tool": "forkline.start_task", "status": "completed"},
            {"tool": "forkline.get_task", "status": "completed"},
            {"name": "other.start_task", "status": "error"},
        ]}}});
        starts.hear(
            "main",
            &ended("1", "completed", r#"{"task_id":"invented"}"#, calls),
        );
        assert_eq!(starts.list(), [started("main", "forkline", None)]);
        // A shell, a script without a start, and reading are nothing.
        for (id, name) in [("2", "shell"), ("3", SCRIPT), ("4", "forkline_get_task")] {
            starts.hear("main", &call(id, name));
            starts.hear(
                "main",
                &ended(id, "completed", r#"{"task_id":"x"}"#, json!({})),
            );
        }
        assert_eq!(starts.list().len(), 1);
    }
}
