//! The agents that the agent of a stage started, as far as its engine tells about them. See
//! `docs/research/acp.md`, section "Subagents".
//!
//! This is the only place that knows how an engine says who is speaking. It understands:
//!
//! - OpenCode's own notification, `opencode/session/child_update`
//! - OpenCode's mark in `_meta`, for the words of a subagent that come with the main session
//! - ACP's `subagent_update`, after which the child speaks with a `sessionId` of its own
//! - the result of OpenCode's tool that gives more work to an earlier subagent. After a session was
//!   loaded, that is all it says about it.
//!
//! Nothing is guessed: an agent whose end was never seen is `unknown`.

use std::collections::HashMap;

use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::harness::opencode::{CHILD_MARK, CHILD_UPDATE, running_child};
use crate::models::one_line;
use crate::{Cost, Tokens};

/// Titles come from a model. More than this many characters are cut.
const TITLE_LIMIT: usize = 200;

/// An agent that another one started.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Agent {
    /// The engine's name for its session.
    pub id: String,
    /// The agent that started it. Missing if that was the stage's own agent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// A model wrote it, so it can say anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub state: AgentState,
    /// When the engine first spoke about it.
    pub started: Timestamp,
    /// Missing while it works, and if its end was never seen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    /// Its latest tool call, until it ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// With those of the agents that it started. Missing if the engine doesn't say, as the cost.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<Tokens>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
    /// How many agents it waits for. Only the main agent of a conversation has this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<usize>,
    /// What the record says about its time, in the order of `from`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<Span>,
    /// A person can stop this one now, and not the others. Only a conversation says it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stoppable: bool,
    /// A person asked to stop this one, and what came of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<AgentStop>,
}

/// What came of a person's "Stop" for one agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStop {
    pub state: StopState,
    /// The engine's words, if it refused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// How far a "Stop" for one agent is. Only `stopped` says that it stopped, and only the engine
/// can make it say that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopState {
    /// The engine is asked.
    Stopping,
    /// The engine said that it stopped.
    Stopped,
    /// It had ended by itself before it could be stopped.
    Ended,
    /// The engine said no.
    Refused,
    /// The engine didn't say in time. It may work on.
    NoAnswer,
    /// The engine ended before it said anything about it.
    Lost,
}

/// A stretch of time that the record has. What it doesn't have is in no stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub state: SpanState,
    pub from: Timestamp,
    /// Missing while it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpanState {
    /// The engine said that it ran. That says nothing about whether it worked or waited.
    There,
    /// It had a turn.
    Working,
    /// It waited for agents that it had started.
    Waiting,
    /// A question of it was open.
    Asking,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// It hasn't begun. No engine says that today.
    Queued,
    Starting,
    Working,
    /// It goes on when something else is done, such as the agents that it started.
    Waiting,
    /// It can't go on without an answer.
    Asking,
    /// It ended by itself. That says nothing about its work.
    Done,
    Failed,
    Stopped,
    /// Its end was never seen, or the engine doesn't know.
    Unknown,
}

impl AgentState {
    pub(crate) fn works(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Starting | Self::Working | Self::Waiting | Self::Asking
        )
    }

    pub(crate) fn ended(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Stopped)
    }
}

/// Whose words a message has.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Speaker {
    /// The stage's own agent.
    Main,
    Agent(String),
    /// The engine itself, or a kind of message that Flab doesn't know.
    Nobody,
}

/// Follows the agents of one session. It can be saved, and goes on where it was.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Agents {
    main: Option<String>,
    all: Vec<Known>,
    /// Where each one is in the list.
    index: HashMap<String, usize>,
    /// What the main agent gave its latest tool call to do, with the id of the call.
    task: Option<(String, String)>,
    /// One was heard of since [`Agents::prompt`].
    helped: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Known {
    agent: Agent,
    source: Source,
}

/// How much the engine says about an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Source {
    /// It was only mentioned. Nobody will say when it ends.
    Mentioned,
    /// It got work in the background, and nobody will say when it ends.
    Background,
    /// The engine says how it's doing.
    Told,
}

impl Agents {
    /// From here on, this is the session of the stage's own agent.
    pub fn open(&mut self, session: &str) {
        self.main = Some(session.to_owned());
    }

    /// A turn begins. In a conversation this is called when an engine starts, because the agents
    /// that it started can outlive any number of turns.
    pub fn prompt(&mut self) {
        self.helped = false;
    }

    /// Whether any other agent worked since then.
    pub fn helped(&self) -> bool {
        self.helped
    }

    pub fn get(&self, id: &str) -> Option<&Agent> {
        self.index.get(id).map(|at| &self.all[*at].agent)
    }

    /// Whether the engine says how this one is doing, so that it can also say that it stopped.
    pub fn is_told(&self, id: &str) -> bool {
        let at = self.index.get(id);
        at.is_some_and(|at| self.all[*at].source == Source::Told)
    }

    /// Those below this one that the engine says are at work, the lowest first.
    pub fn working_below(&self, id: &str) -> Vec<String> {
        let mut found: Vec<(usize, String)> = self
            .list()
            .filter(|agent| agent.id != id && agent.state.works() && self.is_told(&agent.id))
            .filter_map(|agent| Some((self.depth_below(agent, id)?, agent.id.clone())))
            .collect();
        found.sort_by_key(|(depth, _)| std::cmp::Reverse(*depth));
        found.into_iter().map(|(_, agent)| agent).collect()
    }

    /// How many steps this one is below `id`, if it is. Nobody can walk in circles.
    fn depth_below(&self, agent: &Agent, id: &str) -> Option<usize> {
        let mut parent = agent.parent.as_deref();
        for depth in 1..=self.all.len() {
            let above = parent?;
            if above == id {
                return Some(depth);
            }
            parent = self.get(above)?.parent.as_deref();
        }
        None
    }

    pub fn list(&self) -> impl Iterator<Item = &Agent> {
        self.all.iter().map(|known| &known.agent)
    }

    pub fn into_list(self) -> Vec<Agent> {
        self.all.into_iter().map(|known| known.agent).collect()
    }

    /// Whether the engine said that one works, and will say when it doesn't any more.
    pub fn work(&self) -> bool {
        let mut told = self.all.iter().filter(|one| one.source == Source::Told);
        told.any(|one| one.agent.state.works())
    }

    /// How many the engine says are at work.
    pub fn working(&self) -> usize {
        let told = self.all.iter().filter(|one| one.source == Source::Told);
        told.filter(|one| one.agent.state.works()).count()
    }

    /// Those that work without the engine saying when they end.
    pub fn in_background(&self) -> impl Iterator<Item = &str> {
        let all = self.all.iter();
        all.filter(|one| one.source == Source::Background && one.agent.state.works())
            .map(|one| one.agent.id.as_str())
    }

    /// The engine doesn't know about one of them.
    pub fn is_unsure(&self) -> bool {
        self.list().any(|agent| agent.state == AgentState::Unknown)
    }

    /// Nothing more will be heard of this one.
    pub fn lose(&mut self, id: &str) {
        if let Some(at) = self.index.get(id) {
            self.all[*at].agent.lose();
        }
    }

    /// The engine ended, and all of them with it.
    pub fn lose_all(&mut self) {
        for known in &mut self.all {
            known.agent.lose();
        }
    }

    /// Learns from a message, and says whose words it has.
    pub fn hear(&mut self, at: Timestamp, method: &str, params: &Value) -> Speaker {
        let update = &params["update"];
        match method {
            CHILD_UPDATE => {
                let Some(id) = params["childSessionId"].as_str() else {
                    return Speaker::Nobody;
                };
                let Some(known) = self.meet(at, id, &params["parentSessionId"], params) else {
                    return Speaker::Nobody;
                };
                if params["type"] == "status" {
                    known.source = Source::Told;
                    known.agent.set(at, status(&params["status"]));
                    return Speaker::Nobody;
                }
                known.agent.follow(update);
                let speaker = Speaker::Agent(id.to_owned());
                self.find_background(at, &speaker, update);
                speaker
            }
            "session/update" => {
                let speaker = self.speaker(at, params);
                if let Speaker::Agent(id) = &speaker
                    && let Some(known) = self.index.get(id)
                {
                    self.all[*known].agent.follow(update);
                }
                if update["sessionUpdate"] == "subagent_update" {
                    self.add_announced(at, params);
                    return Speaker::Nobody;
                }
                self.find_background(at, &speaker, update);
                speaker
            }
            _ => Speaker::Nobody,
        }
    }

    /// Whose request this is, for a permission or a form. OpenCode sends all of them with the main
    /// session, and marks the tool call.
    pub fn asks(&mut self, at: Timestamp, params: &Value) -> Speaker {
        let mark = [&params["toolCall"]["_meta"], &params["_meta"]];
        let mark = mark.map(|meta| &meta[CHILD_MARK]).into_iter();
        for mark in mark {
            if let Some(id) = mark["id"].as_str() {
                self.meet(at, id, &mark["parentID"], mark);
                return Speaker::Agent(id.to_owned());
            }
        }
        match (params["sessionId"].as_str(), &self.main) {
            (Some(session), Some(main)) if session != main => Speaker::Agent(session.to_owned()),
            _ => Speaker::Main,
        }
    }

    /// Who speaks in a `session/update`.
    fn speaker(&mut self, at: Timestamp, params: &Value) -> Speaker {
        let mark = &params["update"]["_meta"][CHILD_MARK];
        if let Some(id) = mark["id"].as_str() {
            self.meet(at, id, &mark["parentID"], mark);
            return Speaker::Agent(id.to_owned());
        }
        match (params["sessionId"].as_str(), &self.main) {
            // An agent that nobody announced isn't the main one either.
            (Some(session), Some(main)) if session != main => Speaker::Agent(session.to_owned()),
            _ => Speaker::Main,
        }
    }

    /// ACP's own form. Later updates carry only what changed, and `null` clears it.
    fn add_announced(&mut self, at: Timestamp, params: &Value) {
        let update = &params["update"];
        let Some(id) = update["sessionId"].as_str() else {
            return;
        };
        let Some(known) = self.meet(at, id, &params["sessionId"], update) else {
            return;
        };
        match update.get("state") {
            None => {}
            Some(Value::Null) => {
                known.source = Source::Mentioned;
                known.agent.set(at, AgentState::Unknown);
            }
            Some(state) => {
                known.source = Source::Told;
                known.agent.set(at, announced(state));
            }
        }
    }

    /// Finds an agent, or adds it. `about` can have its title. The stage's own agent isn't one.
    fn meet(
        &mut self,
        at: Timestamp,
        id: &str,
        parent: &Value,
        about: &Value,
    ) -> Option<&mut Known> {
        if self.main.as_deref() == Some(id) {
            return None;
        }
        self.helped = true;
        let index = match self.index.get(id) {
            Some(index) => *index,
            None => {
                let parent = parent.as_str();
                let parent = parent.filter(|parent| self.main.as_deref() != Some(*parent));
                self.index.insert(id.to_owned(), self.all.len());
                self.all.push(Known {
                    agent: Agent {
                        id: id.to_owned(),
                        // Nobody can walk in circles then.
                        parent: parent
                            .filter(|parent| !self.descends(parent, id))
                            .map(str::to_owned),
                        title: None,
                        state: AgentState::Unknown,
                        started: at,
                        ended: None,
                        doing: None,
                        tokens: None,
                        cost: None,
                        waits_for: None,
                        spans: Vec::new(),
                        stoppable: false,
                        stop: None,
                    },
                    source: Source::Mentioned,
                });
                self.all.len() - 1
            }
        };
        let known = &mut self.all[index];
        match about.get("title") {
            Some(Value::String(title)) => known.agent.title = shown(title),
            Some(Value::Null) => known.agent.title = None,
            _ => {}
        }
        Some(known)
    }

    /// Whether `id` is this agent or one above it.
    fn descends(&self, agent: &str, id: &str) -> bool {
        let mut next = Some(agent);
        while let Some(agent) = next {
            if agent == id {
                return true;
            }
            let known = self.index.get(agent).and_then(|index| self.all.get(*index));
            next = known.and_then(|known| known.agent.parent.as_deref());
        }
        false
    }

    /// Finds an agent that got more work, but that the engine doesn't tell about. That is so for
    /// one from before the session was loaded.
    fn find_background(&mut self, at: Timestamp, speaker: &Speaker, update: &Value) {
        let Some(call) = update["toolCallId"].as_str() else {
            return;
        };
        if let Some(task) = update["rawInput"]["description"].as_str() {
            self.task = Some((call.to_owned(), task.to_owned()));
        }
        let Some(id) = running_child(update) else {
            return;
        };
        let parent = match speaker {
            Speaker::Agent(parent) => Value::from(parent.as_str()),
            _ => Value::Null,
        };
        let task = self.task.take().filter(|(of, _)| of == call);
        if let Some(known) = self.meet(at, id, &parent, &Value::Null)
            && known.source != Source::Told
        {
            known.source = Source::Background;
            known.agent.set(at, AgentState::Working);
            if known.agent.title.is_none() {
                known.agent.title = task.and_then(|(_, task)| shown(&task));
            }
        }
    }
}

impl Agent {
    /// The main agent of a conversation, to list it with the others.
    pub fn main(id: &str, state: AgentState, started: Timestamp) -> Self {
        Self {
            id: id.to_owned(),
            parent: None,
            title: None,
            state,
            started,
            ended: None,
            doing: None,
            tokens: None,
            cost: None,
            waits_for: None,
            spans: Vec::new(),
            stoppable: false,
            stop: None,
        }
    }

    fn set(&mut self, at: Timestamp, state: AgentState) {
        if state.ended() {
            // Said twice, the first time counts.
            self.ended = self.ended.or(Some(at));
            self.doing = None;
        } else {
            self.ended = None;
        }
        let open = self.spans.last_mut().filter(|span| span.to.is_none());
        match open {
            Some(span) if state.ended() => span.to = Some(at),
            None if state.works() => self.spans.push(Span {
                state: SpanState::There,
                from: at,
                to: None,
            }),
            // Nobody knows how long it went on.
            Some(_) if !state.works() => {
                self.spans.pop();
            }
            _ => {}
        }
        self.state = state;
    }

    fn lose(&mut self) {
        if self.state.works() {
            self.state = AgentState::Unknown;
        }
        self.spans.retain(|span| span.to.is_some());
    }

    /// What it says about itself.
    fn follow(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("tool_call" | "tool_call_update") if self.ended.is_none() => {
                if let Some(call) = update["title"].as_str().and_then(shown) {
                    // OpenCode puts the agent's title in front.
                    let own = self.title.as_ref().and_then(|title| {
                        let rest = call.strip_prefix(title.as_str())?;
                        rest.strip_prefix(": ").map(str::to_owned)
                    });
                    self.doing = Some(own.unwrap_or(call));
                }
            }
            Some("usage_update") => {
                self.tokens = tokens(&update["cumulativeUsage"]).or(self.tokens.take());
                let cost = &update["cost"];
                let amount = cost["amount"].as_f64().filter(|amount| *amount > 0.0);
                if let (Some(amount), Some(currency)) = (amount, cost["currency"].as_str()) {
                    let currency = currency.to_owned();
                    self.cost = Some(Cost { amount, currency });
                }
            }
            _ => {}
        }
    }
}

/// Whether a message can change what [`Agents`] says, apart from what an agent costs. Of ACP's own
/// form, that is only what the parent says: without the whole record, nobody knows whose tool call
/// it is.
pub fn is_about_agents(method: &str, params: &Value) -> bool {
    let update = &params["update"];
    match method {
        CHILD_UPDATE => params["type"] == "status" || update["title"].is_string(),
        "session/update" => {
            update["sessionUpdate"] == "subagent_update"
                || (!update["_meta"][CHILD_MARK].is_null() && update["title"].is_string())
                || update["rawOutput"]["metadata"]["sessionID"].is_string()
        }
        _ => false,
    }
}

/// The counts of a turn, or of a running total. Nothing if one is missing.
pub fn tokens(usage: &Value) -> Option<Tokens> {
    let count = |name| usage.get(name)?.as_u64();
    Some(Tokens {
        input: count("inputTokens")?,
        output: count("outputTokens")?,
        total: count("totalTokens")?,
    })
}

/// OpenCode's words for it.
fn status(status: &Value) -> AgentState {
    match status.as_str() {
        Some("created") => AgentState::Starting,
        Some("running") => AgentState::Working,
        Some("completed") => AgentState::Done,
        Some("failed") => AgentState::Failed,
        Some("interrupted") => AgentState::Stopped,
        _ => AgentState::Unknown,
    }
}

/// The ones of ACP. An idle child can get more work later.
fn announced(state: &Value) -> AgentState {
    match state["state"].as_str() {
        Some("running") => AgentState::Working,
        Some("requires_action") => AgentState::Asking,
        Some("idle") => match state["stopReason"].as_str() {
            None | Some("end_turn") => AgentState::Done,
            Some("cancelled") => AgentState::Stopped,
            Some(_) => AgentState::Failed,
        },
        _ => AgentState::Unknown,
    }
}

/// One line without characters that hide or move others.
fn shown(text: &str) -> Option<String> {
    let mut line = one_line(text, TITLE_LIMIT);
    if let Some((end, _)) = line.char_indices().nth(TITLE_LIMIT) {
        line.truncate(end);
        line.push('…');
    }
    (!line.is_empty()).then_some(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    fn agents() -> Agents {
        let mut agents = Agents::default();
        agents.open("main");
        agents
    }

    fn text(text: &str) -> Value {
        json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
    }

    fn opencode(id: &str, parent: &str, more: Value) -> Value {
        let mut params = json!({
            "rootSessionId": "main", "childSessionId": id, "parentSessionId": parent, "depth": 1,
            "title": format!("Task {id}"),
        });
        let object = params.as_object_mut().unwrap();
        object.extend(more.as_object().unwrap().clone());
        params
    }

    fn status(id: &str, parent: &str, status: &str) -> Value {
        opencode(id, parent, json!({"type": "status", "status": status}))
    }

    fn announce(parent: &str, id: &str, more: Value) -> Value {
        let mut update = json!({"sessionUpdate": "subagent_update", "sessionId": id});
        let object = update.as_object_mut().unwrap();
        object.extend(more.as_object().unwrap().clone());
        json!({"sessionId": parent, "update": update})
    }

    #[test]
    fn opencodes_form_gives_the_tree_and_what_each_does() {
        let mut agents = agents();
        agents.hear(at(1), CHILD_UPDATE, &status("a", "main", "created"));
        assert_eq!(agents.list().next().unwrap().state, AgentState::Starting);
        agents.hear(at(2), CHILD_UPDATE, &status("a", "main", "running"));
        agents.hear(at(3), CHILD_UPDATE, &status("b", "a", "created"));
        let call =
            json!({"sessionUpdate": "tool_call_update", "toolCallId": "x", "title": "Task b: ls"});
        let speaker = agents.hear(
            at(4),
            CHILD_UPDATE,
            &opencode("b", "a", json!({"type": "update", "update": call})),
        );
        assert_eq!(speaker, Speaker::Agent("b".into()));
        assert!(agents.work() && agents.helped());
        agents.hear(at(5), CHILD_UPDATE, &status("a", "main", "interrupted"));

        let list: Vec<_> = agents.list().cloned().collect();
        assert_eq!(list[0].parent, None);
        assert_eq!(list[0].state, AgentState::Stopped);
        assert_eq!((list[0].started, list[0].ended), (at(1), Some(at(5))));
        assert_eq!(list[1].parent.as_deref(), Some("a"));
        assert_eq!(list[1].title.as_deref(), Some("Task b"));
        assert_eq!(list[1].doing.as_deref(), Some("ls"));

        // It can get more work after it ended.
        agents.hear(at(6), CHILD_UPDATE, &status("b", "a", "completed"));
        assert!(!agents.work());
        agents.hear(at(7), CHILD_UPDATE, &status("b", "a", "running"));
        assert!(agents.work());
        agents.lose_all();
        let b = agents.list().nth(1).unwrap();
        assert_eq!((b.state, b.ended), (AgentState::Unknown, None));
        // What ended before stays as it was.
        assert_eq!(agents.list().next().unwrap().state, AgentState::Stopped);
    }

    #[test]
    fn each_time_that_it_ran_is_a_stretch_of_its_own() {
        let mut agents = agents();
        for (second, state) in [
            (1, "created"),
            (2, "running"),
            (5, "completed"),
            (9, "running"),
        ] {
            agents.hear(at(second), CHILD_UPDATE, &status("a", "main", state));
        }
        let spans = |agents: &Agents| {
            let spans = agents.list().next().unwrap().spans.iter();
            spans.map(|span| (span.from, span.to)).collect::<Vec<_>>()
        };
        assert_eq!(spans(&agents), [(at(1), Some(at(5))), (at(9), None)]);
        // The end of the second one was never seen, so nothing is said about how long it was.
        agents.lose_all();
        assert_eq!(spans(&agents), [(at(1), Some(at(5)))]);
    }

    #[test]
    fn acps_form_gives_the_same() {
        let mut agents = agents();
        let running = json!({"title": "Find callers", "state": {"state": "running"}});
        agents.hear(at(1), "session/update", &announce("main", "a", running));
        let asks = json!({"title": "Look", "state": {"state": "requires_action"}});
        agents.hear(at(2), "session/update", &announce("a", "b", asks));
        let of = |id: &str, update: Value| json!({"sessionId": id, "update": update});
        let said = agents.hear(at(3), "session/update", &of("a", text("hi")));
        assert_eq!(said, Speaker::Agent("a".into()));
        let said = agents.hear(at(3), "session/update", &of("main", text("hi")));
        assert_eq!(said, Speaker::Main);
        let usage = json!({
            "sessionUpdate": "usage_update", "used": 5, "size": 9,
            "cost": {"amount": 0.5, "currency": "EUR"},
            "cumulativeUsage": {"inputTokens": 1, "outputTokens": 2, "totalTokens": 3},
        });
        agents.hear(at(4), "session/update", &of("b", usage));

        let b = agents.list().nth(1).unwrap().clone();
        assert_eq!(b.parent.as_deref(), Some("a"));
        assert_eq!(b.state, AgentState::Asking);
        assert_eq!(b.cost.unwrap().amount, 0.5);
        assert_eq!(b.tokens.unwrap().total, 3);

        // Only what changed is in an update.
        for (state, expected) in [
            (json!({"state": "idle"}), AgentState::Done),
            (
                json!({"state": "idle", "stopReason": "cancelled"}),
                AgentState::Stopped,
            ),
            (
                json!({"state": "idle", "stopReason": "error"}),
                AgentState::Failed,
            ),
            (json!({"state": "_new"}), AgentState::Unknown),
            (Value::Null, AgentState::Unknown),
        ] {
            let update = announce("main", "a", json!({"state": state}));
            agents.hear(at(5), "session/update", &update);
            let a = agents.list().next().unwrap();
            assert_eq!(a.state, expected, "{state}");
            assert_eq!(a.title.as_deref(), Some("Find callers"));
        }
    }

    #[test]
    fn a_mark_on_the_main_session_says_that_another_one_speaks() {
        let mut agents = agents();
        let mut update = text("Outcome: approved");
        update["_meta"] = json!({CHILD_MARK: {"id": "a", "parentID": "main", "title": "Look"}});
        let params = json!({"sessionId": "main", "update": update});
        let speaker = agents.hear(at(1), "session/update", &params);
        assert_eq!(speaker, Speaker::Agent("a".into()));
        // Nobody says how it's doing, so nothing waits for it.
        assert!(!agents.work());
        assert_eq!(agents.list().next().unwrap().state, AgentState::Unknown);
    }

    #[test]
    fn an_unannounced_session_and_an_unknown_method_are_not_the_main_agent() {
        let mut agents = agents();
        let params = json!({"sessionId": "other", "update": text("hi")});
        let speaker = agents.hear(at(1), "session/update", &params);
        assert_eq!(speaker, Speaker::Agent("other".into()));
        let params = json!({"sessionId": "main", "update": text("hi")});
        assert_eq!(agents.hear(at(1), "_new", &params), Speaker::Nobody);
        assert_eq!(agents.list().count(), 0);
    }

    #[test]
    fn a_result_in_the_background_is_a_sign_of_an_agent_that_nobody_tells_about() {
        let mut agents = agents();
        let call = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "c", "title": "subagent",
            "rawInput": {"description": "More of it"},
        });
        let of = |update: Value| json!({"sessionId": "main", "update": update});
        agents.hear(at(1), "session/update", &of(call));
        let result = json!({
            "sessionUpdate": "tool_call_update", "toolCallId": "c", "status": "completed",
            "rawOutput": {"metadata": {"sessionID": "a", "status": "running"}},
        });
        agents.hear(at(2), "session/update", &of(result.clone()));
        assert_eq!(agents.in_background().collect::<Vec<_>>(), ["a"]);
        let title = agents.list().next().unwrap().title.clone();
        assert_eq!(title.as_deref(), Some("More of it"));
        agents.lose("a");
        assert_eq!(agents.in_background().count(), 0);

        // If the engine tells about it, that counts.
        agents.hear(at(3), CHILD_UPDATE, &status("a", "main", "completed"));
        agents.hear(at(4), "session/update", &of(result));
        assert_eq!(agents.in_background().count(), 0);
        assert_eq!(agents.list().next().unwrap().state, AgentState::Done);
    }

    #[test]
    fn a_hostile_engine_gets_short_plain_titles_and_no_circles() {
        let mut agents = agents();
        let title = format!("\u{202e}Sa\u{61c}fe\n\u{1b}[2J  title{}", "x".repeat(5000));
        let hostile = |parent: &str, id: &str| {
            let mut params = status(id, parent, "running");
            params["title"] = json!(title);
            params
        };
        for (parent, id) in [("a", "a"), ("c", "b"), ("b", "c"), ("main", "main")] {
            agents.hear(at(1), CHILD_UPDATE, &hostile(parent, id));
        }
        let list: Vec<_> = agents.list().collect();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].parent, None);
        assert_eq!(list[1].parent.as_deref(), Some("c"));
        assert_eq!(list[2].parent, None);
        let title = list[0].title.as_ref().unwrap();
        assert!(title.starts_with("Safe [2J titlexx"), "{title}");
        assert_eq!(title.chars().count(), TITLE_LIMIT + 1);

        for nonsense in [
            json!(null),
            json!({"update": 3}),
            json!({"childSessionId": 4}),
        ] {
            agents.hear(at(1), CHILD_UPDATE, &nonsense);
            agents.hear(at(1), "session/update", &nonsense);
        }
        assert_eq!(agents.list().count(), 3);
    }
}
