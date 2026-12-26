//! The subagents of `claude`, told in ACP's form: each is announced under the session of whoever
//! started it, and then speaks with a session of its own, whose id is Claude Code's `agent_id`.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::tools;

/// How many are followed. Those after that aren't shown.
const AGENTS: usize = 500;

/// How one of them is doing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Asking,
    /// With ACP's reason for the end.
    Ended(&'static str),
    Unknown,
}

struct Agent {
    /// The session of whoever started it.
    parent: String,
    state: State,
}

#[derive(Default)]
pub struct Agents {
    all: HashMap<String, Agent>,
    /// The agent that each call of the `Agent` tool started.
    calls: HashMap<String, String>,
}

/// An update for a session.
pub struct Update {
    pub session: String,
    pub update: Value,
}

impl Agents {
    /// From `task_started`. A task that isn't an agent, such as a command, is none.
    pub fn started(&mut self, message: &Value, main: &str) -> Option<Update> {
        if message["task_type"] != "local_agent" {
            return None;
        }
        let id = id(&message["task_id"])?;
        if !self.all.contains_key(id) && self.all.len() >= AGENTS {
            return None;
        }
        let parent = message["parent_task_id"].as_str();
        let parent = parent.filter(|parent| self.all.contains_key(*parent));
        let parent = parent.unwrap_or(main).to_owned();
        if let Some(call) = self::id(&message["tool_use_id"]) {
            self.calls.insert(call.to_owned(), id.to_owned());
        }
        // One that gets more work starts again, and stays where it was.
        let agent = self.all.entry(id.to_owned()).or_insert(Agent {
            parent,
            state: State::Unknown,
        });
        agent.state = State::Running;
        let mut update = announcement(id, State::Running);
        if let Some(title) = message["description"].as_str() {
            update["title"] = tools::cut(title, 200).into();
        }
        Some(Update {
            session: agent.parent.clone(),
            update,
        })
    }

    /// From `task_notification` or `task_updated`, with their words for the state.
    pub fn ended(&mut self, id: &Value, status: &Value) -> Option<Update> {
        let reason = match status.as_str()? {
            "completed" => "end_turn",
            "stopped" | "killed" => "cancelled",
            "failed" => "error",
            _ => return None,
        };
        let id = id.as_str()?;
        match self.all.get(id)?.state {
            State::Ended(_) => None,
            _ => self.set(id, State::Ended(reason)),
        }
    }

    pub fn set(&mut self, id: &str, state: State) -> Option<Update> {
        let agent = self.all.get_mut(id)?;
        if agent.state == state {
            return None;
        }
        agent.state = state;
        Some(Update {
            session: agent.parent.clone(),
            update: announcement(id, state),
        })
    }

    /// Whether it has a question open or works on.
    pub fn works(&self, id: &str) -> bool {
        let state = self.all.get(id).map(|agent| agent.state);
        matches!(state, Some(State::Running | State::Asking))
    }

    /// Claude Code says that nothing works. Of those whose end wasn't heard, nothing is known.
    pub fn lose(&mut self) -> Vec<Update> {
        let open: Vec<_> = self
            .all
            .keys()
            .filter(|id| self.works(id))
            .cloned()
            .collect();
        open.iter()
            .filter_map(|id| self.set(id, State::Unknown))
            .collect()
    }

    /// Who says this, if it isn't the main agent: its session, or nothing if nobody announced it.
    pub fn speaker(&self, message: &Value) -> Option<&str> {
        let call = message["parent_tool_use_id"].as_str();
        let id = message["agent_id"].as_str();
        let id = id.or_else(|| self.calls.get(call?).map(String::as_str))?;
        self.all.get_key_value(id).map(|(id, _)| id.as_str())
    }
}

fn id(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 200)
}

fn announcement(id: &str, state: State) -> Value {
    let state = match state {
        State::Running => json!({"state": "running"}),
        State::Asking => json!({"state": "requires_action"}),
        State::Ended(reason) => json!({"state": "idle", "stopReason": reason}),
        State::Unknown => Value::Null,
    };
    json!({"sessionUpdate": "subagent_update", "sessionId": id, "state": state})
}
