//! MCP servers that the runner gives for a session, Flab's operations among them. They go to `claude`
//! over its stdin, and never into an argument, a file or the log, because Flab's comes with a key.

use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

/// How long a session waits for Flab's operations to be listed.
const LIMIT: Duration = Duration::from_secs(15);
/// How often `claude` is asked whether it has them.
const POLL: Duration = Duration::from_millis(200);
/// The name under which the runner gives Flab's server.
const FLAB: &str = "flab";

/// Which of Flab's operations change something, and whether they may run now. A person says yes to
/// them in Flab, and not to each call here.
#[derive(Clone, Copy)]
pub struct Writing {
    pub operations: &'static [&'static str],
    /// Those that only put something before the person, who decides about it afterwards. They run
    /// without asking.
    pub free: &'static [&'static str],
    /// Gets the variables of Flab's server. Otherwise it says why not, for the agent.
    pub may: fn(&Map<String, Value>) -> Result<(), String>,
}

impl Default for Writing {
    fn default() -> Self {
        Self {
            operations: &[],
            free: &[],
            may: |_| Err("Flab allows no operation that changes something".to_owned()),
        }
    }
}

#[derive(Default)]
pub struct Servers {
    /// Until `claude` got them.
    all: Map<String, Value>,
    /// What Flab's server is called for this session.
    ours: Option<String>,
    /// The full names of the tools that run without asking, because they only read.
    allowed: Vec<String>,
    /// The full names of those that change something, for which a person said yes in Flab, or didn't.
    writes: Vec<String>,
    /// What Flab's server gets as variables, its key among them.
    env: Map<String, Value>,
    writing: Writing,
    /// When to ask again, and until when.
    waiting: Option<(Option<Instant>, Instant)>,
}

impl Servers {
    /// From `mcpServers` of ACP. Flab's gets a name that nobody can know before the session. A
    /// server of the same name, from the person's settings or a repository, must not be taken for
    /// it.
    pub fn given(servers: &Value, suffix: &str, writing: Writing) -> Self {
        let mut given = Self {
            writing,
            ..Self::default()
        };
        for server in servers.as_array().into_iter().flatten() {
            let (Some(name), Some(command)) = (server["name"].as_str(), server["command"].as_str())
            else {
                continue;
            };
            let env = server["env"].as_array().into_iter().flatten();
            let env: Map<String, Value> = env
                .filter_map(|one| Some((one["name"].as_str()?.to_owned(), one["value"].clone())))
                .collect();
            let name = if name == FLAB {
                let ours = format!("{FLAB}_{suffix}");
                given.ours = Some(ours.clone());
                given.env.clone_from(&env);
                ours
            } else {
                name.to_owned()
            };
            let server = json!({
                "type": "stdio", "command": command, "args": server["args"], "env": env,
                // Its tools are there from the first request on, and not only after a search.
                "alwaysLoad": true,
            });
            given.all.insert(name, server);
        }
        given
    }

    /// Whether this tool may run without asking anybody. Nothing if that isn't settled in Flab, so
    /// that the person is asked as for any other tool.
    ///
    /// The yes to those that write is looked up each time, because the person can take it back while
    /// a turn runs. The operation itself looks again before it does anything.
    pub fn may_run(&self, tool: &str) -> Option<Result<(), String>> {
        let is_in = |all: &[String]| all.iter().any(|one| one == tool);
        if is_in(&self.allowed) {
            return Some(Ok(()));
        }
        is_in(&self.writes).then(|| (self.writing.may)(&self.env))
    }

    /// The request that gives them to `claude`, if there are any.
    pub fn take(&mut self) -> Option<Value> {
        let all = std::mem::take(&mut self.all);
        (!all.is_empty()).then(|| json!({"subtype": "mcp_set_servers", "servers": all}))
    }

    /// `claude` got them. Returns whether there is something to wait for.
    pub fn added(&mut self, response: &Value) -> bool {
        let Some(ours) = &self.ours else { return false };
        let failed =
            response["subtype"] != "success" || response["response"]["errors"].get(ours).is_some();
        if failed {
            give_up("Claude Code didn't take them");
        } else {
            self.waiting = Some((None, Instant::now() + LIMIT));
        }
        !failed
    }

    /// From the answer to `mcp_status`. Returns whether the wait is over.
    pub fn status(&mut self, response: &Value) -> bool {
        let (Some(ours), Some((ask_at, _))) = (&self.ours, &mut self.waiting) else {
            return false;
        };
        let all = response["response"]["mcpServers"].as_array();
        let mut all = all.into_iter().flatten();
        // Only the one that Flab gave, and not one from a file that has the same name.
        let server =
            all.find(|server| server["name"] == ours.as_str() && server["scope"] == "dynamic");
        match server.and_then(|server| server["status"].as_str()) {
            Some("connected") => {
                let tools = server.and_then(|server| server["tools"].as_array());
                for tool in tools.into_iter().flatten() {
                    let Some(name) = tool["name"].as_str() else {
                        continue;
                    };
                    let full = format!("mcp__{ours}__{name}");
                    if self.writing.operations.contains(&name) {
                        self.writes.push(full);
                    // Only those that say that they change nothing.
                    } else if tool["annotations"]["readOnly"] == true
                        || self.writing.free.contains(&name)
                    {
                        self.allowed.push(full);
                    }
                }
            }
            Some("pending") | None => {
                *ask_at = Some(Instant::now() + POLL);
                return false;
            }
            Some(_) => give_up("Claude Code couldn't connect them"),
        }
        self.waiting = None;
        true
    }

    /// When something has to be done, if no answer comes before.
    pub fn wake_at(&self) -> Option<Instant> {
        self.waiting
            .map(|(ask_at, until)| ask_at.map_or(until, |ask_at| ask_at.min(until)))
    }

    /// At that time. Returns `true` to ask again, and `false` to wait no longer.
    pub fn wake(&mut self) -> bool {
        let Some((ask_at, until)) = &mut self.waiting else {
            return false;
        };
        if Instant::now() < *until {
            *ask_at = None;
            return true;
        }
        give_up("they weren't listed in time");
        self.waiting = None;
        false
    }
}

fn give_up(why: &str) {
    eprintln!("flab claude-acp: Flab's operations aren't there, because {why}");
}
