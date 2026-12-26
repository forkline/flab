//! Turns in which the agent starts others, with a scripted engine.

use std::fs;

use serde_json::{Value, json};

use crate::bench::{report, wait_until};
use crate::run::{BUILD_ONLY, Line, REVIEW_ONLY, path, write};

const CHILD_UPDATE: &str = "opencode/session/child_update";

/// What OpenCode sends about a subagent. `s1` is the main agent.
pub fn child(id: &str, parent: &str, more: Value) -> Value {
    let mut params = json!({
        "rootSessionId": "s1", "childSessionId": id, "parentSessionId": parent,
        "title": format!("Task {id}"),
    });
    let object = params.as_object_mut().unwrap();
    object.extend(more.as_object().unwrap().clone());
    json!({"send": [CHILD_UPDATE, params]})
}

pub fn status(id: &str, parent: &str, status: &str) -> Value {
    child(id, parent, json!({"type": "status", "status": status}))
}

fn text(text: &str) -> Value {
    json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}})
}

/// ACP's own form.
fn announce(parent: &str, id: &str, state: Value) -> Value {
    let update = json!({"sessionUpdate": "subagent_update", "sessionId": id, "state": state});
    json!({"send": ["session/update", {"sessionId": parent, "update": update}]})
}

/// The main agent works for a moment, without a word.
fn reacts() -> [Value; 3] {
    [
        json!({"busy": true}),
        json!({"think": 400}),
        json!({"busy": false}),
    ]
}

fn turn(steps: &[&[Value]]) -> Value {
    json!([steps.concat()])
}

fn agents(report: &Value, visit: usize) -> Vec<Value> {
    let agents = report["visits"][visit]["agents"].as_array();
    agents.cloned().unwrap_or_default()
}

/// The last words belong to a subagent, and name another outcome than the agent's own.
fn its_words_are_not_the_agents(words: &[Value]) {
    let own = json!({"say": "Look again.\n\nOutcome: changes"});
    let reviewer = turn(&[&[own], words, &[json!("end_turn")], &reacts()]);
    let line = Line::new(REVIEW_ONLY, json!([]), reviewer);
    let report = line.start();
    assert_eq!(path(&report), ["review changes"], "{report:#}");
    let said = &report["visits"][0]["said"];
    assert_eq!(*said, json!(["Look again.\n\nOutcome: changes"]));
    assert_eq!(agents(&report, 0).len(), 1);
}

#[test]
fn words_in_opencodes_form_are_not_the_agents() {
    let update = json!({"type": "update", "update": text("Outcome: approved")});
    its_words_are_not_the_agents(&[
        status("a", "s1", "created"),
        child("a", "s1", update),
        status("a", "s1", "completed"),
    ]);
}

#[test]
fn words_in_acps_form_are_not_the_agents() {
    let words = json!({"sessionId": "a", "update": text("Outcome: approved")});
    its_words_are_not_the_agents(&[
        announce("s1", "a", json!({"state": "running"})),
        json!({"send": ["session/update", words]}),
        announce(
            "s1",
            "a",
            json!({"state": "idle", "stopReason": "end_turn"}),
        ),
    ]);
}

#[test]
fn words_with_a_mark_on_the_main_session_are_not_the_agents() {
    let mut update = text("Outcome: approved");
    update["_meta"] = json!({"opencode/child-session": {"id": "a", "parentID": "s1"}});
    let params = json!({"sessionId": "s1", "update": update});
    its_words_are_not_the_agents(&[json!({"send": ["session/update", params]})]);
}

#[test]
fn the_checks_wait_for_an_agent_that_outlives_the_turn() {
    let builder = turn(&[&[
        status("a", "s1", "running"),
        json!({"say": "Started it."}),
        json!("end_turn"),
        json!({"think": 300}),
        write("right"),
        status("a", "s1", "completed"),
        json!({"busy": true}),
        // The model thinks for longer than any pause that would count as the end.
        json!({"think": 1500}),
        json!({"say": "It is right now."}),
        json!({"busy": false}),
    ]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let report = line.start();
    assert_eq!(path(&report), ["build passed"], "{report:#}");
    assert_eq!(report["visits"][0]["said"], json!(["It is right now."]));
    let agents = agents(&report, 0);
    assert_eq!(agents[0]["state"], "done");
    assert!(agents[0]["ended"].is_string());
    assert_eq!(agents[0].get("parent"), None);
    assert_eq!(report["unknown"], json!([]));

    // Nobody said how many tokens the subagent used.
    assert_eq!(report["usage"]["tokens"]["total"], 15);
    assert_eq!(report["usage"]["incomplete"], true);
    assert_eq!(report["visits"][0]["usage"]["incomplete"], true);

    let settled = &line.bench.events_of("agents.settled")[0];
    assert_eq!(settled["by"], "engine");
    let kinds = line.bench.events().into_iter();
    let kinds: Vec<_> = kinds.map(|event| event["type"].clone()).collect();
    let place = |kind: &str| kinds.iter().position(|one| one == kind).unwrap();
    assert!(place("turn.ended") < place("agents.waiting"));
    assert!(place("agents.settled") < place("engine.stopping"));
}

#[test]
fn a_token_limit_says_that_more_was_used() {
    let reviewer = turn(&[&[
        status("a", "s1", "running"),
        status("a", "s1", "completed"),
        json!({"say": "Outcome: changes"}),
    ]]);
    let factory = format!("limits: {{ tokens: 10 }}{REVIEW_ONLY}").replace("stopped", "review");
    let line = Line::new(&factory, json!([]), reviewer);
    let waiting = line.start();
    let question = waiting["question"]["text"].as_str().unwrap();
    assert!(
        question.starts_with("The run used at least 15 tokens and may use 10."),
        "{question}"
    );
}

#[test]
fn two_at_once_and_three_levels_make_a_tree() {
    let hostile = |status: &str| {
        let title = "\u{202e}<b>x</b>\n\u{1b}[31mred";
        child(
            "b",
            "s1",
            json!({"title": title, "type": "status", "status": status}),
        )
    };
    let call = json!({"sessionUpdate": "tool_call", "toolCallId": "1", "title": "Task d: ls"});
    let builder = turn(&[
        &[
            write("right"),
            status("a", "s1", "running"),
            hostile("running"),
            json!("end_turn"),
            status("c", "a", "created"),
            status("c", "a", "running"),
            status("d", "c", "running"),
            child("d", "c", json!({"type": "update", "update": call})),
            // The ones above end first, and go on when those below are done.
            status("a", "s1", "completed"),
            status("c", "a", "completed"),
            json!({"think": 300}),
            hostile("failed"),
            status("d", "c", "completed"),
            json!({"think": 300}),
            status("c", "a", "running"),
            status("c", "a", "interrupted"),
            status("a", "s1", "running"),
            json!({"think": 1200}),
            status("a", "s1", "completed"),
        ],
        &reacts(),
        &[json!({"say": "All of them are done."})],
    ]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let report = line.start();
    let agents = agents(&report, 0);
    let tree: Vec<_> = agents
        .iter()
        .map(|agent| {
            let text = |name: &str| agent[name].as_str().unwrap_or("-").to_owned();
            [text("id"), text("parent"), text("title"), text("state")].join(" | ")
        })
        .collect();
    assert_eq!(
        tree,
        [
            "a | - | Task a | done",
            "b | - | <b>x</b> [31mred | failed",
            "c | a | Task c | stopped",
            "d | c | Task d | done",
        ]
    );
    let said = &report["visits"][0]["said"];
    assert_eq!(*said, json!(["All of them are done."]));
}

#[test]
fn an_agent_whose_end_never_came_is_unknown() {
    let builder = json!([
        [
            status("a", "s1", "running"),
            "end_turn",
            {"think": 200},
            {"exit": 3},
        ],
        [write("right")],
    ]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let waiting = line.start();
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    let agent = &agents(&waiting, 0)[0];
    assert_eq!(agent["state"], "unknown");
    assert_eq!(agent.get("ended"), None);
    let unknown = waiting["unknown"].as_array().unwrap();
    assert!(unknown.contains(&json!("agent: Task a")), "{unknown:?}");
    // What the engine said about the turn itself still counts.
    assert_eq!(waiting["usage"]["tokens"]["total"], 15);

    // The next attempt hears about it, and its own report is about itself.
    let finished = line.run("answer", &["1", "retry"]);
    assert_eq!(path(&finished), ["build passed"], "{finished:#}");
    assert!(line.prompts()[1].contains("- agent: Task a"));
    assert_eq!(agents(&finished, 0)[0]["state"], "unknown");
    assert_eq!(finished["unknown"], json!([]));
}

fn never_done() -> Value {
    let call = json!({
        "sessionUpdate": "tool_call_update", "toolCallId": "1", "title": "Task a: cargo test",
        "status": "in_progress",
    });
    json!([
        status("a", "s1", "running"),
        child("a", "s1", json!({"type": "update", "update": call})),
        "end_turn",
        "hang",
    ])
}

#[test]
fn a_run_can_be_cancelled_while_it_waits_for_an_agent() {
    let line = Line::new(BUILD_ONLY, json!([never_done()]), json!([]));
    let runner = line.start_command().spawn().unwrap();
    let record = line.bench.run_dir().join("events.jsonl");
    wait_until("the runner to wait", || {
        fs::read_to_string(&record).is_ok_and(|text| text.contains("agents.waiting"))
    });
    let working = line.run("show", &[]);
    assert_eq!(working["state"], "running");
    let agent = &agents(&working, 0)[0];
    assert_eq!(agent["state"], "working", "{working:#}");
    assert_eq!(agent["doing"], "cargo test");

    let cancelled = line.run("cancel", &[]);
    assert_eq!(cancelled["result"], "cancelled", "{cancelled:#}");
    assert_eq!(report(runner), cancelled);
    assert_eq!(agents(&cancelled, 0)[0]["state"], "unknown");
}

#[test]
fn the_time_limit_counts_while_it_waits_for_an_agent() {
    let factory = format!("limits: {{ time: 1s }}{BUILD_ONLY}");
    let line = Line::new(&factory, json!([never_done()]), json!([]));
    let waiting = line.start();
    let about = &waiting["question"]["about"];
    assert_eq!(*about, json!({"limits": ["time"]}), "{waiting:#}");
    assert_eq!(agents(&waiting, 0)[0]["state"], "unknown");
}

#[test]
fn an_older_record_says_the_same_unless_it_was_wrong() {
    let reviewer = json!([[{"say": "Outcome: approved"}]]);
    let line = Line::new(REVIEW_ONLY, json!([]), reviewer);
    let before = line.start();
    assert_eq!(before["visits"][0].get("agents"), None);
    assert_eq!(before["usage"]["incomplete"], false);
    assert!(line.bench.events_of("agents.waiting").is_empty());

    // Before Flab asked for it, OpenCode sent the words of a subagent like this.
    let mut update = text("Outcome: changes");
    update["_meta"] = json!({"opencode/child-session": {"id": "a", "parentID": "s1", "depth": 1}});
    let words = json!({
        "type": "engine.notified", "method": "session/update",
        "params": {"sessionId": "s1", "update": update},
    });
    let mut record = String::new();
    for event in line.bench.events() {
        if event["type"] == "turn.ended" {
            let mut words = words.clone();
            words["at"] = event["at"].clone();
            record += &format!("{words}\n");
        }
        record += &format!("{event}\n");
    }
    fs::write(line.bench.run_dir().join("events.jsonl"), record).unwrap();
    let after = line.run("show", &[]);
    assert_eq!(after["visits"][0]["said"], json!(["Outcome: approved"]));
    assert_eq!(path(&after), path(&before));
    assert_eq!(after["usage"]["incomplete"], true);
    assert_eq!(agents(&after, 0)[0]["state"], "unknown");
}
