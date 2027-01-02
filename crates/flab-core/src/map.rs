//! The agents of runs and conversations as a map shows them: each one a `flab/agent`. See
//! `docs/decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is`. Flab is the only provider so far.

use std::collections::BTreeMap;

use flab_runner::run::{Agent, AgentState, AgentStop, Span, StopState};
use flab_runner::{Cost, Tokens};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Ref;

/// One agent, wherever it is. Whoever provides it fills in what it knows, and nothing is guessed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapAgent {
    #[serde(rename = "ref")]
    pub reference: Ref,
    /// The agent that started it. It can be one of another connection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<Ref>,
    /// Its name inside of its conversation or visit, as entries and requests say it.
    pub id: String,
    /// A model wrote it, so it can say anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub state: AgentState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started: Option<Timestamp>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<Timestamp>,
    /// The address of the repository that it works in: that of its run or conversation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repository: Vec<String>,
    /// Its latest tool call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// What it asks for, in the engine's words. It is answered in Flab's own part of the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asks: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tokens: Option<Tokens>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<Cost>,
    /// The worker of a factory that it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// The stage that it is in, by its name in the plan.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Where it is. Missing for this computer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// When Flab last heard of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<Timestamp>,
    /// When it worked, waited and asked, as far as that was recorded. Missing if only `started`
    /// and `ended` are known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spans: Option<Vec<Span>>,
    /// A person asked to stop this one, and what came of it. Only of a conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<AgentStop>,
    /// What can be done with it now.
    pub can: Vec<Ability>,
    /// Why the rest can't.
    pub cannot: BTreeMap<Ability, String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    Message,
    Answer,
    Stop,
    Wake,
}

/// Puts each ability into `can`, or says why it isn't there.
fn abilities(
    all: [(Ability, Option<&'static str>); 4],
) -> (Vec<Ability>, BTreeMap<Ability, String>) {
    let can = all.iter().filter(|(_, not)| not.is_none());
    let can = can.map(|(ability, _)| *ability).collect();
    let cannot = all
        .iter()
        .filter_map(|(ability, not)| Some((*ability, (*not)?.to_owned())));
    (can, cannot.collect())
}

fn answerable(state: AgentState) -> Option<&'static str> {
    (state != AgentState::Asking).then_some("It asks nothing")
}

/// A request of an engine in one line. A form says it in `message`, a permission by its tool call.
pub(crate) fn asked(request: &Value) -> Option<String> {
    let words = [&request["toolCall"]["title"], &request["message"]];
    let words = words.into_iter().find_map(Value::as_str)?;
    let line: String = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let line: String = line.chars().take(300).collect();
    (!line.is_empty()).then_some(line)
}

/// The agents of a conversation, the main one first.
pub(crate) fn of_conversation(
    conversation: &str,
    agents: Vec<Agent>,
    // Who asks, and what.
    open: &[(&str, &Value)],
    // Something works, so that "Stop" has something to end.
    works: bool,
    seen: Timestamp,
    // Why the conversation can't go on, if it can't.
    over: Option<&'static str>,
) -> Vec<MapAgent> {
    let name = |id: &str| Ref::local("flab/agent", format!("{conversation}/{id}"));
    let mapped = agents.into_iter().enumerate().map(|(index, agent)| {
        let main = index == 0 && agent.parent.is_none();
        let request = open.iter().find(|(by, _)| *by == agent.id);
        let message = (!main)
            .then_some("The engine takes messages for the agent that you talk to only")
            .or(over);
        let stopping = agent.stop.as_ref().map(|stop| stop.state) == Some(StopState::Stopping);
        let stop = match (main, works) {
            (false, _) if agent.stoppable => None,
            (false, _) if stopping => Some("It is being stopped"),
            (false, _) => Some("Stop ends all agents of the conversation, and not this one alone"),
            (true, false) => Some("Nothing works"),
            (true, true) => None,
        };
        let wake = Some(if main {
            over.unwrap_or("A message wakes it")
        } else {
            "It goes on by itself"
        });
        let (can, cannot) = abilities([
            (Ability::Message, message),
            (Ability::Answer, answerable(agent.state)),
            (Ability::Stop, stop),
            (Ability::Wake, wake),
        ]);
        MapAgent {
            repository: Vec::new(),
            reference: name(&agent.id),
            parent: agent.parent.as_deref().map(name),
            // The engine gives the one that you talk to no name.
            title: agent
                .title
                .or_else(|| main.then(|| "Main agent".to_owned())),
            state: agent.state,
            started: Some(agent.started),
            ended: agent.ended,
            doing: agent.doing,
            asks: request.and_then(|(_, request)| asked(request)),
            waits_for: agent.waits_for,
            tokens: agent.tokens,
            cost: agent.cost,
            role: None,
            stage: None,
            place: None,
            seen: Some(agent.ended.unwrap_or(seen)),
            // Of the main one, all turns are recorded, so an empty list says something too.
            spans: (main || !agent.spans.is_empty()).then_some(agent.spans),
            stop: agent.stop,
            can,
            cannot,
            id: agent.id,
        }
    });
    mapped.collect()
}

/// What a visit of a run says about the agent of its stage.
pub(crate) struct StageAgent<'a> {
    pub run: &'a str,
    pub stage: &'a str,
    pub visit: u64,
    /// The worker that does the stage.
    pub worker: &'a str,
    pub state: AgentState,
    pub started: Option<Timestamp>,
    pub ended: Option<Timestamp>,
    pub cost: Option<Cost>,
}

/// The agent of a stage, and those that it started below it.
pub(crate) fn of_visit(main: StageAgent, below: &[Agent]) -> Vec<MapAgent> {
    const MAIN: &str = "main";
    let StageAgent {
        run, stage, visit, ..
    } = main;
    let name = |id: &str| Ref::local("flab/agent", format!("{run}/{stage}/{visit}/{id}"));
    let title = if visit > 1 {
        format!("{stage} ({visit})")
    } else {
        stage.to_owned()
    };
    // Nothing of a run works after its stage did, whatever was last heard.
    let over = !matches!(
        main.state,
        AgentState::Working | AgentState::Waiting | AgentState::Asking
    );
    let messages = (Ability::Message, Some("A run takes no messages"));
    let wake = (Ability::Wake, Some("A run goes on by itself"));
    let (can, cannot) = abilities([
        messages,
        (Ability::Answer, answerable(main.state)),
        (Ability::Stop, over.then_some("Nothing works")),
        wake,
    ]);
    let first = MapAgent {
        repository: Vec::new(),
        reference: name(MAIN),
        parent: None,
        id: MAIN.to_owned(),
        title: Some(title),
        state: main.state,
        started: main.started,
        ended: main.ended,
        doing: None,
        asks: None,
        waits_for: None,
        tokens: None,
        cost: main.cost,
        role: Some(main.worker.to_owned()),
        stage: Some(stage.to_owned()),
        place: None,
        seen: None,
        spans: None,
        stop: None,
        can,
        cannot,
    };
    let below = below.iter().cloned().map(|agent| {
        let state = match agent.state {
            AgentState::Queued
            | AgentState::Starting
            | AgentState::Working
            | AgentState::Waiting
            | AgentState::Asking
                if over =>
            {
                AgentState::Unknown
            }
            state => state,
        };
        let (can, cannot) = abilities([
            messages,
            (Ability::Answer, answerable(state)),
            (
                Ability::Stop,
                Some("Only the run can be stopped, and not one of its agents"),
            ),
            wake,
        ]);
        MapAgent {
            repository: Vec::new(),
            reference: name(&agent.id),
            parent: Some(name(agent.parent.as_deref().unwrap_or(MAIN))),
            title: agent.title,
            state,
            started: Some(agent.started),
            ended: agent.ended,
            doing: agent.doing,
            asks: None,
            waits_for: None,
            tokens: agent.tokens,
            cost: agent.cost,
            role: None,
            stage: Some(stage.to_owned()),
            place: None,
            seen: agent.ended,
            spans: (!agent.spans.is_empty()).then_some(agent.spans),
            stop: None,
            can,
            cannot,
            id: agent.id,
        }
    });
    std::iter::once(first).chain(below).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(second: i64) -> Timestamp {
        Timestamp::from_second(second).unwrap()
    }

    fn agent(id: &str, parent: Option<&str>, state: AgentState) -> Agent {
        let mut agent = Agent::main(id, state, at(1));
        agent.parent = parent.map(str::to_owned);
        agent
    }

    #[test]
    fn each_agent_of_a_conversation_says_who_and_what_can_be_done() {
        let agents = vec![
            agent("main", None, AgentState::Waiting),
            agent("a", Some("main"), AgentState::Asking),
            agent("b", Some("a"), AgentState::Working),
        ];
        let request = json!({"toolCall": {"title": "pnpm\n  migrate"}});
        let map = of_conversation("c1", agents, &[("a", &request)], true, at(9), None);
        let map = serde_json::to_value(map).unwrap();
        assert_eq!(map[0]["ref"]["kind"], "flab/agent");
        assert_eq!(map[0]["ref"]["id"], "c1/main");
        assert_eq!(map[2]["parent"]["id"], "c1/a");
        assert_eq!(map[0]["can"], json!(["message", "stop"]));
        assert_eq!(map[1]["can"], json!(["answer"]));
        assert_eq!(map[1]["asks"], "pnpm migrate");
        assert_eq!(map[2]["cannot"]["answer"], "It asks nothing");
        assert_eq!(map[2]["can"], json!([]));
        assert!(map[2]["cannot"]["message"].is_string());
    }

    #[test]
    fn nothing_works_after_its_stage_did() {
        let main = StageAgent {
            run: "r1",
            stage: "build",
            visit: 2,
            worker: "builder",
            state: AgentState::Done,
            started: Some(at(1)),
            ended: Some(at(4)),
            cost: None,
        };
        let map = of_visit(main, &[agent("a", None, AgentState::Working)]);
        assert_eq!(map[0].title.as_deref(), Some("build (2)"));
        assert_eq!(map[0].role.as_deref(), Some("builder"));
        assert_eq!(map[0].ended, Some(at(4)));
        assert_eq!(map[1].state, AgentState::Unknown);
        assert_eq!(map[1].parent.as_ref(), Some(&map[0].reference));
    }
}
