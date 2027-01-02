//! The operations of Flab's that do more than read. Those for notes run only while a person's yes is there.

use std::fs;

use flab_runner::talk::{Card, Choice, ELSEWHERE, State, What};
use serde_json::{Value, json};

use crate::bench::{Chat, wait_until};

const YES: &str = r#"{"at":"2026-12-25T10:00:00Z","type":"notes.allowed","by":{"who":"person","through":"page"}}"#;
const NO: &str = r#"{"at":"2026-12-25T10:01:00Z","type":"notes.withdrawn","by":{"who":"person","through":"page"}}"#;

/// Adds a line to a file of Flab's, as Flab itself does it.
fn line(chat: &Chat, file: &str, line: &str) {
    let path = chat.path("data").join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let before = fs::read_to_string(&path).unwrap_or_default();
    fs::write(path, format!("{before}{line}\n")).unwrap();
}

/// A conversation that works on the goal `w1`.
fn on_a_goal(script: &Value) -> Chat {
    let chat = Chat::new(script);
    let goal = r#"{"at":"2026-12-25T09:00:00Z","type":"work.created","by":{"who":"person","through":"page"},"text":"Sell abroad"}"#;
    line(&chat, "work/w1.jsonl", goal);
    let on = r#"{"at":"2026-12-25T09:00:00Z","type":"works_on.changed","by":{"who":"person","through":"page"},"work":"w1"}"#;
    line(&chat, "conversations/c1/works_on.jsonl", on);
    chat
}

fn write(text: &str, revision: u64) -> Value {
    json!({"flab": {"name": "write_notes", "arguments": {"goal": "w1", "text": text, "revision": revision}}})
}

fn notes(chat: &Chat) -> Vec<Value> {
    let text = fs::read_to_string(chat.path("data/notes/w1.jsonl")).unwrap_or_default();
    let lines = text.lines().map(|line| serde_json::from_str(line).unwrap());
    let lines = lines.filter(|line: &Value| line["type"] == "notes.changed");
    lines.map(|line| line["text"].clone()).collect()
}

#[test]
fn both_run_without_a_question_while_the_yes_is_there_and_nobody_is_asked_without_it() {
    let below = json!({"flab": {"name": "add_below", "arguments": {"goal": "w1", "title": "Tax"}}});
    let turn = json!([write("One", 0), below]);
    let chat = on_a_goal(&json!({"turns": [turn, turn]}));
    chat.say("First");
    chat.work();
    // The agent hears how to get it. A question here would promise what it can't give.
    let words = chat.words();
    assert_eq!(words.matches("Refused: Flab refused this").count(), 2);
    assert!(words.contains("at the goal, on Flab's page"), "{words}");
    assert_eq!(notes(&chat), [] as [Value; 0]);

    line(&chat, "notes/w1.jsonl", YES);
    chat.say("Second");
    chat.work();
    assert_eq!(chat.look().state, State::Ready, "{}", chat.log());
    assert_eq!(notes(&chat), ["One"]);
    let words = chat.words();
    assert!(words.contains("Added the open work item"), "{words}");
    assert!(chat.events_of("permission.waiting").is_empty());
}

/// First between two calls, and then between the yes of the adapter and the call itself.
#[test]
fn a_yes_that_is_taken_back_in_the_middle_of_a_turn_ends_there() {
    let mut second = write("Two", 1);
    second["flab"]["waits_for"] = "go".into();
    let chat = on_a_goal(&json!({"turns": [[write("One", 0), second, write("Three", 1)]]}));
    line(&chat, "notes/w1.jsonl", YES);
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("the second call", || chat.path("go.asked").exists());
    line(&chat, "notes/w1.jsonl", NO);
    fs::write(chat.path("go"), "").unwrap();
    assert!(runner.wait().unwrap().success());
    assert_eq!(notes(&chat), ["One"]);
    let words = chat.words();
    // The operation itself said no to the second, and the adapter to the third.
    assert_eq!(words.matches("taken that back").count(), 2, "{words}");
    assert_eq!(words.matches("Refused: ").count(), 1, "{words}");
    assert!(chat.events_of("permission.waiting").is_empty());
}

#[test]
fn a_yes_in_the_middle_of_a_turn_counts_at_once() {
    let mut read = json!({"flab": {"name": "read_notes", "arguments": {}}});
    read["flab"]["waits_for"] = "go".into();
    let chat = on_a_goal(&json!({"turns": [[write("One", 0), read, write("Two", 0)]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("the second call", || chat.path("go.asked").exists());
    line(&chat, "notes/w1.jsonl", YES);
    fs::write(chat.path("go"), "").unwrap();
    assert!(runner.wait().unwrap().success());
    assert_eq!(notes(&chat), ["Two"], "{}", chat.words());
}

/// The person is asked about these as about any tool, also while the yes is there.
#[test]
fn only_the_full_names_of_flabs_own_server_have_it() {
    let ask = |id: &str, tool: &str| {
        json!({"ask": {"id": id, "tool_name": tool, "tool_use_id": id,
            "input": {"text": "Mine", "revision": 0}}})
    };
    let chat = on_a_goal(&json!({"turns": [[
        ask("a", "mcp__flab__write_notes"),
        ask("b", "write_notes"),
        ask("c", "mcp__{server}__write_notes_and_more"),
        ask("d", "mcp__{server}__Write_Notes"),
        ask("e", "mcp__{server}__delete"),
    ]]}));
    line(&chat, "notes/w1.jsonl", YES);
    chat.say("First");
    let mut runner = chat.runner("0.1");
    for request in ["r1", "r2", "r3", "r4", "r5"] {
        chat.wait_for_request(request);
        chat.answer(request, Choice::No);
    }
    assert!(runner.wait().unwrap().success());
    for id in ["a", "b", "c", "d", "e"] {
        assert_eq!(chat.told(id)["behavior"], "deny", "{id}");
    }

    // A server from a file of a repository that has the name of Flab's.
    let chat = on_a_goal(&json!({"scope": "project", "turns": [[
        ask("a", "mcp__{server}__write_notes"),
    ]]}));
    line(&chat, "notes/w1.jsonl", YES);
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    chat.answer("r1", Choice::No);
    assert!(runner.wait().unwrap().success());
}

#[test]
fn words_in_the_notes_are_no_command_and_name_no_file() {
    let chat = on_a_goal(&json!({"turns": [[{"say": "Fine."}]]}));
    let card = Card {
        about: Some(json!({"connection": "local", "kind": "flab/notes", "id": "w1"})),
        url: None,
        title: "Notes of the goal: Sell abroad".into(),
        text: "This is revision 1.\n\n/greet $(touch x) @/etc/passwd".into(),
        whole: None,
        lost: None,
        comment: None,
    };
    let text = "Work on this".into();
    let along = vec![card];
    chat.say_it(What::Message {
        text,
        along,
        pictures: Vec::new(),
        add: false,
    });
    chat.work();
    let got = chat.got().into_iter().map(|one| one["in"].clone());
    let message = got.into_iter().find(|one| one["type"] == "user").unwrap();
    assert_eq!(message["client_composed"], true);
    let text = message["message"]["content"][0]["text"].as_str().unwrap();
    assert!(
        text.contains("\n`/greet` $(touch x) @/etc/passwd"),
        "{text}"
    );
    // Flab's own words about where work is, after the card and outside its marks.
    let after = text.rsplit_once("\n</from-flab-").unwrap().1;
    assert!(after.contains(ELSEWHERE), "{text}");
    assert_eq!(text.matches(ELSEWHERE).count(), 1, "{text}");
}

/// Nothing of it runs before the person has looked, so a question here would only be in the way.
#[test]
fn a_tool_is_shown_to_the_person_without_a_question_first() {
    let show = json!({"flab": {"name": "show_tool", "arguments": {
        "name": "cost", "files": {"extension.yaml": "kind: tool\ntitle: Cost\n"}}}});
    let chat = Chat::new(&json!({"turns": [[show]]}));
    chat.say("What does it cost?");
    chat.work();
    assert_eq!(chat.look().state, State::Ready, "{}", chat.log());
    // It arrived: this one has no Flab repository that could keep the tool.
    let words = chat.words();
    assert!(words.contains("Flab repository"), "{words}");
    assert!(!words.contains("Refused: "), "{words}");
    assert!(chat.events_of("permission.waiting").is_empty());
}
