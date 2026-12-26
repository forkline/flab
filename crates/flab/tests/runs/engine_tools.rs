//! An engine that says it is OpenCode, and takes in Flab's server only after it has opened the
//! session: the first prompt waits until it has listed the operations.

use std::fs;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::bench::{Bench, approve, wait_until, write};

/// The builder's engine takes in the server as `how` says. See the fake engine.
fn taking_in(how: &str, builder: Value) -> Bench {
    let bench = Bench::new(builder, approve(1));
    bench.change_settings(|settings| {
        let command = settings["engines"]["builder"].as_array_mut().unwrap();
        command.push(how.into());
    });
    bench
}

/// For each prompt of the builder, whether the operations had been listed when it came.
fn listed(bench: &Bench) -> Value {
    let session = fs::read(bench.path("builder.json")).unwrap();
    serde_json::from_slice::<Value>(&session).unwrap()["listed"].clone()
}

fn record(bench: &Bench, run: &str) -> String {
    fs::read_to_string(bench.run_dir(run).join("events.jsonl")).unwrap_or_default()
}

#[test]
fn the_first_prompt_waits_for_a_server_that_is_late() {
    let bench = taking_in("list:1500", json!([[write("right")]]));
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");

    assert_eq!(listed(&bench), json!([true]));
    assert!(!record(&bench, &run).contains("tools.missing"));
    assert_eq!(shown["visits"][0].get("without_tools"), None, "{shown:#}");
}

#[test]
fn a_loaded_session_waits_for_its_own_server() {
    let builder = json!([[write("wrong")], [write("right")]]);
    let bench = taking_in("list:1000", builder);
    let run = bench.start();
    bench.wait_for(&run, "waiting");

    assert!(record(&bench, &run).contains("session.loading"));
    // What the first engine noted doesn't count for the second.
    assert_eq!(listed(&bench), json!([true, true]));
}

#[test]
fn a_server_that_never_comes_is_said_and_the_turn_starts_anyway() {
    let bench = taking_in("list:3600000", json!([[write("right")]]));
    let started = Instant::now();
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");

    assert!(started.elapsed() >= Duration::from_secs(15));
    assert_eq!(listed(&bench), json!([false]));
    assert!(record(&bench, &run).contains(r#""type":"tools.missing","waited_seconds":15"#));
    assert_eq!(shown["visits"][0]["without_tools"], true, "{shown:#}");
    assert!(bench.flab(&["show", &run]).contains("without Flab's tools"));
}

#[test]
fn a_run_is_cancelled_while_its_engine_takes_in_the_server() {
    let bench = taking_in("list:3600000", json!([[write("right")]]));
    let run = bench.start();
    wait_until("the session", || {
        record(&bench, &run).contains("session.opened")
    });
    let started = Instant::now();
    bench.flab(&["cancel", &run]);
    bench.wait_for(&run, "cancelled");

    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!record(&bench, &run).contains("prompt.sending"));
}

#[test]
fn an_engine_that_ends_while_it_takes_in_the_server_is_not_waited_for() {
    let bench = taking_in("exit:300", json!([[write("right")]]));
    let started = Instant::now();
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");

    assert!(started.elapsed() < Duration::from_secs(10));
    let record = record(&bench, &run);
    assert!(record.contains("session.opened"), "{record}");
    assert!(!record.contains("prompt.sending"), "{record}");
    assert!(!record.contains("tools.missing"), "{record}");
    assert_eq!(shown["question"]["about"], "trouble", "{shown:#}");
}

#[test]
fn the_time_limit_of_a_run_also_counts_while_the_server_is_taken_in() {
    let bench = taking_in("list:3600000", json!([[write("right")]]));
    let factory =
        crate::bench::FACTORY.replace("start: build", "limits: { time: 2s }\nstart: build");
    bench.write(
        "flab/factories/limited/factory.yaml",
        &factory.replace("name: feature", "name: limited"),
    );
    for worker in ["builder", "reviewer"] {
        let text = format!("---\nengine: {worker}\nmodel: fake/m\n---\nWork.\n");
        bench.write(
            &format!("flab/factories/limited/workers/{worker}.md"),
            &text,
        );
    }
    bench.commit("flab");
    let started = Instant::now();
    let run = bench.flab_json(&["run", "shop", "Answer right", "--factory", "limited"]);
    let run = crate::bench::id(&run);
    let shown = bench.wait_for(&run, "waiting");

    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(
        !record(&bench, &run).contains("prompt.sending"),
        "{shown:#}"
    );
}

/// A conversation whose engine takes in Flab's server as `how` says.
fn talking(how: &str, script: Value) -> Bench {
    let bench = Bench::talking(&script);
    bench.change_settings(|settings| {
        let command = settings["engines"]["opencode"].as_array_mut().unwrap();
        command.push(how.into());
    });
    bench
}

fn talk_record(bench: &Bench, id: &str) -> String {
    fs::read_to_string(bench.talk_dir(id).join("events.jsonl")).unwrap_or_default()
}

/// What was said to the engine of the conversation, per prompt: whether it had listed the operations.
fn talk_listed(bench: &Bench) -> Value {
    let session = fs::read(bench.path("talk.json")).unwrap_or_default();
    serde_json::from_slice::<Value>(&session).unwrap_or_default()["listed"].clone()
}

#[test]
fn the_first_message_of_a_conversation_waits_for_read_along() {
    // Longer than a card shows, so that the message names `read_along`.
    let long = format!("Round\n\n{}the end", "a line of the log\n".repeat(2000));
    let read = json!({"flab": ["read_along", {"id": "m1/0"}]});
    let bench = talking("list:1500", json!([[read]]));
    let server = bench.serve();
    let item = server.post("/api/work", &json!({"text": long}))["ref"].clone();
    let card = server.post("/api/along", &json!({"things": [item]}))["cards"][0].clone();
    let message = json!({"text": "Read it", "key": "a", "along": [card]});
    let id = crate::bench::id(&server.post("/api/conversations", &message));
    wait_until("the answer", || {
        talk_record(&bench, &id).contains("turn.ended")
    });

    assert_eq!(talk_listed(&bench), json!([true]));
    assert!(!talk_record(&bench, &id).contains("tools.missing"));
    let shown = bench.flab(&["show", &id]);
    assert!(shown.contains("Part of m1/0"), "{shown}");
}

#[test]
fn a_loaded_conversation_waits_for_its_own_server() {
    let script = json!([[{"say": "one"}], [{"say": "two"}]]);
    let bench = talking("list:1000", script);
    let id = crate::bench::id(&bench.flab_json(&["talk", "Hi", "--product", "shop"]));
    wait_until("the end of the engine", || {
        talk_record(&bench, &id).contains("engine.exited")
    });
    bench.flab(&["talk", &id, "Again"]);
    wait_until("the second answer", || {
        talk_record(&bench, &id).matches("turn.ended").count() == 2
    });

    assert!(talk_record(&bench, &id).contains("session.loading"));
    assert_eq!(talk_listed(&bench), json!([true, true]));
}

#[test]
fn a_conversation_says_that_a_server_never_came_and_goes_on() {
    let bench = talking("list:3600000", json!([[{"say": "hello"}]]));
    let started = Instant::now();
    let id = crate::bench::id(&bench.flab_json(&["talk", "Hi", "--product", "shop"]));
    wait_until("the answer", || {
        talk_record(&bench, &id).contains("turn.ended")
    });

    assert!(started.elapsed() >= Duration::from_secs(15));
    assert_eq!(talk_listed(&bench), json!([false]));
    assert!(talk_record(&bench, &id).contains(r#""type":"tools.missing","waited_seconds":15"#));
    let shown = bench.flab(&["show", &id]);
    assert!(shown.contains("didn't take them"), "{shown}");
}

#[test]
fn a_conversation_is_stopped_while_its_engine_takes_in_the_server() {
    let bench = talking("list:3600000", json!([[{"say": "hello"}]]));
    let server = bench.serve();
    let message = json!({"text": "Hi", "key": "a"});
    let id = crate::bench::id(&server.post("/api/conversations", &message));
    wait_until("the session", || {
        talk_record(&bench, &id).contains("session.opened")
    });
    let started = Instant::now();
    server.post(
        &format!("/api/conversations/{id}/stop"),
        &json!({"turn": 0}),
    );
    wait_until("the stop", || {
        server.get(&format!("/api/conversations/{id}"))["state"] != "working"
    });

    assert!(started.elapsed() < Duration::from_secs(10));
    assert!(!talk_record(&bench, &id).contains("message.sending"));
}
