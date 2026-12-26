//! Flab's operations: `flab mcp`, which `claude` gets over its stdin.

use std::fs;

use flab_runner::talk::{Choice, State};
use serde_json::{Value, json};

use crate::bench::{Chat, say};

/// The request that gave `claude` the servers.
fn given(chat: &Chat) -> Value {
    let got = chat.got().into_iter();
    let mut got = got.map(|one| one["in"]["request"].clone());
    got.find(|request| request["subtype"] == "mcp_set_servers")
        .expect("servers")
}

fn files(chat: &Chat) -> Vec<(String, String)> {
    let mut folders = vec![chat.run_dir()];
    let mut files = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if let Ok(bytes) = fs::read(&path) {
                let text = String::from_utf8_lossy(&bytes).into_owned();
                files.push((path.display().to_string(), text));
            }
        }
    }
    files
}

#[test]
fn read_along_runs_without_a_question_and_the_key_is_only_on_stdin() {
    let chat = Chat::new(&json!({"connects": 3, "turns": [[
        {"flab": {"name": "read_along", "arguments": {"id": "m1/0"}}},
    ]]}));
    chat.say_with_card("Read it", "All of the long log.");
    chat.work();
    assert_eq!(chat.look().state, State::Ready, "{}", chat.log());
    assert!(
        chat.words().contains("All of the long log."),
        "{}",
        chat.words()
    );
    assert!(chat.events_of("permission.waiting").is_empty());

    let servers = given(&chat)["servers"].clone();
    let (name, server) = servers.as_object().unwrap().iter().next().unwrap();
    assert!(name.starts_with("flab_") && name.len() == 13, "{name}");
    assert_eq!(server["alwaysLoad"], true);
    let key = server["env"]["FLAB_AGENT_KEY"].as_str().unwrap();
    assert!(!key.is_empty());
    for start in chat.starts() {
        assert!(!start["args"].to_string().contains(key));
    }
    for (path, text) in files(&chat) {
        assert!(!text.contains(key), "{path}");
    }

    // The first message went out after `claude` had them.
    let told: Vec<_> = chat.got().iter().map(|one| one["in"].clone()).collect();
    let first = told.iter().position(|one| one["type"] == "user").unwrap();
    let asked = told[..first]
        .iter()
        .filter(|one| one["request"]["subtype"] == "mcp_status");
    assert_eq!(asked.count(), 3);
}

#[test]
fn no_other_tool_gets_that_right_also_of_a_server_with_the_same_name() {
    let ask = |id: &str, tool: &str| json!({"ask": {"id": id, "tool_name": tool, "tool_use_id": id, "input": {"id": "x"}}});
    let chat = Chat::new(&json!({"turns": [[
        // Of the person or of a repository.
        ask("a", "mcp__flab__read_along"),
        // Of Flab's server, but not said to only read.
        ask("b", "mcp__{server}__delete"),
        ask("c", "mcp__{server}__read_along_and_more"),
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    for request in ["r1", "r2", "r3"] {
        chat.wait_for_request(request);
        chat.answer(request, Choice::No);
    }
    assert!(runner.wait().unwrap().success());
    for id in ["a", "b", "c"] {
        assert_eq!(chat.told(id)["behavior"], "deny", "{id}");
    }
}

#[test]
fn a_server_under_flabs_name_that_flab_did_not_give_gets_no_right() {
    let chat = Chat::new(&json!({"scope": "project", "turns": [[
        {"ask": {"id": "a", "tool_name": "mcp__{server}__read_along", "tool_use_id": "u",
            "input": {"id": "x"}}},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    chat.answer("r1", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.told("a")["behavior"], "deny");
}

#[test]
fn a_session_does_not_wait_for_ever_for_them() {
    for connects in ["failed", "pending"] {
        let chat = Chat::new(&json!({"connects": connects, "turns": [say("Without them.")]}));
        chat.say("First");
        chat.work();
        assert_eq!(chat.words(), "Without them.");
        assert!(chat.log().contains("Flab's operations aren't there"));
    }
}
