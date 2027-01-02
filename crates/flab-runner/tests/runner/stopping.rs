//! A person stops one of the agents that the main one started, and the others go on. The record
//! says who asked, and what came of it. Nothing says that one stopped before the engine has.

use std::fs;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use flab_runner::asker::Asker;
use flab_runner::run::{Agent, AgentState, StopState};
use flab_runner::talk::{self, Place, State, What};
use serde_json::{Value, json};

use crate::agents::status;
use crate::bench::{Bench, report, wait_until};
use crate::talk::Chat;

/// Three agents of which one started another, and a turn that ends while they work. `after` is what
/// happens then.
fn chat(closes: &Value, after: &[Value]) -> (Chat, PathBuf) {
    let bench = Bench::new();
    let go = bench.path("go");
    let mut turn = vec![
        json!({"closes": closes}),
        json!({"busy": false}),
        status("outer", "s1", "running"),
        status("inner", "outer", "running"),
        status("other", "s1", "running"),
        json!({"say": "Started."}),
        json!("end_turn"),
    ];
    turn.extend(after.iter().cloned());
    turn.extend([
        json!({"until_exists": go}),
        // The runner works for as long as one of them does.
        status("inner", "outer", "completed"),
        status("outer", "s1", "completed"),
        status("other", "s1", "completed"),
        json!({"say": "Heard."}),
    ]);
    let command = bench.engine(&json!([turn]));
    (Chat::with(bench, command, None, Place::Empty), go)
}

fn agent(chat: &Chat, id: &str) -> Agent {
    let agents = chat.look().agents;
    let found = agents.into_iter().find(|one| one.id == id);
    found.unwrap_or_else(|| panic!("there is no agent {id}"))
}

fn press(chat: &Chat, id: &str) -> flab_runner::Result<()> {
    let agent = id.to_owned();
    chat.try_say(What::StopAgent { agent }).map(drop)
}

fn came(chat: &Chat) -> Vec<String> {
    let events = chat.bench.events_of("agent.stop_ended").into_iter();
    let said = events.map(|event| {
        let word = |name: &str| event[name].as_str().unwrap().to_owned();
        format!("{} {}", word("agent"), word("came"))
    });
    said.collect()
}

fn state_of_stop(chat: &Chat, id: &str) -> Option<StopState> {
    agent(chat, id).stop.map(|stop| stop.state)
}

fn closed(chat: &Chat) -> Vec<String> {
    serde_json::from_value(chat.engine()["closed"].clone()).unwrap()
}

fn begin(chat: &Chat) -> std::process::Child {
    chat.say("Let them look.");
    let runner = chat.runner("0.1");
    wait_until("the agents", || {
        let agents = chat.look().agents;
        agents.len() == 4 && chat.bench.events_of("turn.ended").len() == 1
    });
    runner
}

#[test]
fn only_the_one_that_was_asked_for_stops_with_what_is_below_it() {
    let (chat, go) = chat(&json!({}), &[json!({"until_closed": 2})]);
    let runner = begin(&chat);
    assert!(agent(&chat, "outer").stoppable);
    assert!(!agent(&chat, "main").stoppable);
    press(&chat, "outer").unwrap();
    wait_until("the stop", || !came(&chat).is_empty());
    // The lower one first, because one that ends wakes whoever started it.
    assert_eq!(closed(&chat), ["inner", "outer"]);
    assert_eq!(came(&chat), ["outer stopped"]);
    assert_eq!(agent(&chat, "inner").state, AgentState::Stopped);
    assert_eq!(agent(&chat, "other").state, AgentState::Working);
    assert_eq!(state_of_stop(&chat, "outer"), Some(StopState::Stopped));
    assert_eq!(state_of_stop(&chat, "inner"), None);
    assert!(!agent(&chat, "outer").stoppable);
    let said = talk::said(&chat.dir()).unwrap();
    let line = said
        .iter()
        .find(|one| matches!(one.what, What::StopAgent { .. }));
    assert_eq!(line.unwrap().by, Some(Asker::page(None)));
    // A press on one that has stopped is refused.
    let refused = press(&chat, "outer").unwrap_err().to_string();
    assert!(refused.contains("doesn't work"), "{refused}");
    fs::write(go, "").unwrap();
    let end = report(runner);
    assert_eq!(end["state"], "ready", "{end:#}");
    assert!(chat.words().contains(&"Heard.".to_owned()));
}

#[test]
fn a_second_press_asks_the_engine_once_and_it_may_not_answer() {
    let (chat, go) = chat(&json!({"ignores": true}), &[]);
    let runner = begin(&chat);
    press(&chat, "other").unwrap();
    let again = press(&chat, "other").unwrap_err().to_string();
    assert!(again.contains("being stopped already"), "{again}");
    assert_eq!(state_of_stop(&chat, "other"), Some(StopState::Stopping));
    wait_until("the limit", || !came(&chat).is_empty());
    assert_eq!(came(&chat), ["other no_answer"]);
    // Nothing claims that it stopped, and it can be asked again.
    let other = agent(&chat, "other");
    assert_eq!(other.state, AgentState::Working);
    assert!(other.stoppable);
    assert_eq!(closed(&chat), ["other"]);
    fs::write(go, "").unwrap();
    report(runner);
    assert_eq!(state_of_stop(&chat, "other"), Some(StopState::Ended));
}

#[test]
fn one_that_ended_by_itself_meanwhile_is_said_to_have_ended() {
    let closes = json!({"completed": true, "refuses": "there is no such session"});
    let (chat, go) = chat(&closes, &[]);
    let runner = begin(&chat);
    press(&chat, "other").unwrap();
    wait_until("the end", || !came(&chat).is_empty());
    assert_eq!(came(&chat), ["other ended"]);
    assert_eq!(agent(&chat, "other").state, AgentState::Done);
    fs::write(go, "").unwrap();
    report(runner);
}

#[test]
fn an_engine_that_refuses_is_said_so_and_the_agent_works_on() {
    let (chat, go) = chat(&json!({"refuses": "not this one"}), &[]);
    let runner = begin(&chat);
    press(&chat, "other").unwrap();
    wait_until("the refusal", || !came(&chat).is_empty());
    assert_eq!(came(&chat), ["other refused"]);
    let other = agent(&chat, "other");
    assert_eq!(other.state, AgentState::Working);
    let why = other.stop.unwrap().why.unwrap();
    assert!(why.contains("not this one"), "{why}");
    fs::write(go, "").unwrap();
    report(runner);
}

#[test]
fn stop_for_the_turn_at_the_same_time_claims_nothing() {
    let (chat, go) = chat(&json!({"ignores": true}), &[]);
    let runner = begin(&chat);
    press(&chat, "other").unwrap();
    wait_until("the request", || {
        !chat.bench.events_of("agent.stopping").is_empty()
    });
    sleep(Duration::from_millis(200));
    // The main agent waits for them, and "Stop" ends the engine with all of them.
    chat.stop();
    chat.wait_for(State::Ready);
    assert_eq!(came(&chat), ["other lost"]);
    assert_eq!(agent(&chat, "other").state, AgentState::Unknown);
    assert_eq!(state_of_stop(&chat, "other"), Some(StopState::Lost));
    fs::write(go, "").unwrap();
    report(runner);
}

#[test]
fn an_engine_that_cannot_stop_one_is_never_asked() {
    let bench = Bench::new();
    let go = bench.path("go");
    let turn = [
        status("a", "s1", "running"),
        json!({"say": "one"}),
        json!({"until_exists": go}),
        status("a", "s1", "completed"),
    ];
    let command = bench.engine(&json!([turn]));
    let chat = Chat::with(bench, command, None, Place::Empty);
    chat.say("First");
    let runner = chat.runner("0.1");
    chat.wait_for_event("engine.notified", 1);
    wait_until("the agent", || chat.look().agents.len() == 2);
    let refused = press(&chat, "a").unwrap_err().to_string();
    assert!(refused.contains("stops one agent"), "{refused}");
    assert!(!agent(&chat, "a").stoppable);
    fs::write(go, "").unwrap();
    report(runner);
}

#[test]
fn a_question_of_the_stopped_one_is_not_asked_any_more() {
    let mark = json!({"opencode/child-session": {"id": "other", "parentID": "s1"}});
    let call = json!({"toolCallId": "x", "title": "ls", "_meta": mark});
    let after = [
        json!({"request": call}),
        json!({"until_closed": 1}),
        json!("answered"),
    ];
    let (chat, go) = chat(&json!({}), &after);
    let runner = begin(&chat);
    wait_until("the question", || !chat.look().open.is_empty());
    press(&chat, "other").unwrap();
    wait_until("the stop", || !came(&chat).is_empty());
    assert!(chat.look().open.is_empty());
    assert_eq!(came(&chat), ["other stopped"]);
    fs::write(go, "").unwrap();
    report(runner);
    assert!(chat.words().iter().any(|words| words.contains("cancelled")));
}
