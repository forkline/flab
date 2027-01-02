//! A message that goes into the turn that works, over HTTP: what a page sends and reads.

use std::fs;

use serde_json::{Value, json};

use crate::bench::{Bench, Server, id, wait_until};

fn start(server: &Server) -> String {
    let own = id(&server.post(
        "/api/conversations",
        &json!({"text": "First", "key": "first"}),
    ));
    wait_until("the first words", || {
        messages_and_words(server, &own).len() > 1
    });
    own
}

fn messages_and_words(server: &Server, own: &str) -> Vec<Value> {
    let entries = server.get(&format!("/api/conversations/{own}/entries"));
    let all = entries["entries"].as_array().unwrap().iter();
    all.filter(|one| one["type"] == "message" || one["type"] == "answer")
        .cloned()
        .collect()
}

/// The messages with what became of those that were added.
fn messages(server: &Server, own: &str) -> Vec<(String, u64, Value)> {
    let all = messages_and_words(server, own).into_iter();
    all.filter(|one| one["type"] == "message")
        .map(|one| {
            let text = one["text"].as_str().unwrap().to_owned();
            (text, one["turn"].as_u64().unwrap(), one["added"].clone())
        })
        .collect()
}

fn send(server: &Server, own: &str, text: &str, add: bool) -> Value {
    server.post(
        &format!("/api/conversations/{own}/messages"),
        &json!({"text": text, "key": text, "add": add}),
    )
}

fn now(server: &Server, own: &str) -> Value {
    server.get(&format!("/api/conversations/{own}"))
}

fn stop(server: &Server, own: &str) -> Value {
    server.post(
        &format!("/api/conversations/{own}/stop"),
        &json!({"turn": 1}),
    )
}

#[test]
fn a_message_is_added_or_waits_as_the_person_chose() {
    let bench = Bench::talking(&json!([
        [{"busy": true}, {"say": "one"}, {"until_added": 1}, Bench::wait_step()],
        [{"say": "two"}],
    ]));
    let server = bench.serve();
    let own = start(&server);
    send(&server, &own, "Later", false);
    send(&server, &own, "Now", true);
    // The same once more, as after an answer that got lost.
    send(&server, &own, "Now", true);
    wait_until("the message in the turn", || {
        messages(&server, &own).len() == 2
    });
    let added = ("Now".to_owned(), 1, json!("added"));
    assert_eq!(messages(&server, &own)[1], added);
    let between = now(&server, &own);
    let waiting = between["waiting"].as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{between}");
    assert_eq!(waiting[0]["text"], "Later");
    assert!(waiting[0].get("add").is_none() && waiting[0].get("why").is_none());
    bench.let_go();
    wait_until("the end", || {
        let now = now(&server, &own);
        now["state"] == "ready" && now["turns"] == 2
    });
    let all = messages(&server, &own);
    assert_eq!(all[2], ("Later".to_owned(), 2, Value::Null));
    assert_eq!(all.len(), 3, "{all:?}");
    let engine = fs::read(bench.path("talk.json")).unwrap();
    let engine: Value = serde_json::from_slice(&engine).unwrap();
    assert_eq!(engine["added"], json!(["Now"]));
}

#[test]
fn an_engine_that_cannot_add_lets_it_wait_and_the_page_reads_why() {
    let bench = Bench::talking(&json!([[{"say": "one"}, "until_cancelled"]]));
    let server = bench.serve();
    let own = start(&server);
    send(&server, &own, "Now", true);
    let now = now(&server, &own);
    let waiting = &now["waiting"][0];
    assert_eq!(waiting["add"], true, "{now}");
    let why = waiting["why"].as_str().unwrap();
    assert!(why.contains("running turn"), "{why}");
    let denied = &now["harness"]["operations"]["add_to_turn"];
    assert_eq!(
        (&denied["state"], &denied["reason"]),
        (&json!("cannot"), &json!(why))
    );
    let stopping = stop(&server, &own);
    assert_eq!(stopping["taken_back"][0]["text"], "Now", "{stopping}");
}

/// What the engine has can't come back into the field, and its entry says that it is still there.
#[test]
fn stop_gives_back_only_what_the_engine_does_not_have() {
    let bench = Bench::talking(&json!([
        [{"busy": true}, {"say": "one"}, "until_cancelled"],
    ]));
    let server = bench.serve();
    let own = start(&server);
    send(&server, &own, "Now", true);
    wait_until("the message in the turn", || {
        messages(&server, &own).len() == 2
    });
    send(&server, &own, "Later", false);
    let stopping = stop(&server, &own);
    let back = stopping["taken_back"].as_array().unwrap();
    assert_eq!(back.len(), 1, "{stopping}");
    assert_eq!(back[0]["text"], "Later");
    wait_until("the end", || now(&server, &own)["state"] == "ready");
    let kept = ("Now".to_owned(), 1, json!("kept"));
    assert_eq!(messages(&server, &own)[1], kept);
    let now = now(&server, &own);
    let can = &now["harness"]["operations"]["take_back_added"];
    assert_eq!(can["state"], "cannot", "{now}");
}
