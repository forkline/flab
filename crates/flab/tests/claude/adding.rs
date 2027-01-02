//! A message that somebody sends while Claude Code works: read in the turn, made the next one, or
//! taken back by "Stop".

use flab_runner::talk::{Choice, State, What};
use serde_json::{Value, json};

use crate::bench::{Chat, say, wait_until};

fn add(chat: &Chat, text: &str) -> String {
    chat.say_it(What::Message {
        text: text.to_owned(),
        along: Vec::new(),
        pictures: Vec::new(),
        add: true,
    })
}

/// What the record says of the messages: what the runner writes, and then what Claude Code says.
fn became(chat: &Chat) -> Vec<String> {
    let word = |said: &Value, name: &str| said[name].as_str().unwrap().to_owned();
    let written = chat.events_of("message.added").into_iter();
    let written =
        written.map(|event| format!("{} {}", word(&event, "message"), word(&event, "became")));
    let later = chat.updates("session_info_update").into_iter();
    let later = later.map(|update| update["_meta"]["flab/steered"].clone());
    let later = later.filter(|said| !said.is_null());
    let later = later.map(|said| format!("{} {}", word(&said, "message"), word(&said, "state")));
    written.chain(later).collect()
}

/// A turn of a `claude` that says when it works, as it does in all of them then.
fn states_and_says(text: &str) -> Value {
    json!([{"state": "running"}, {"say": text}, {"result": null}, {"state": "idle"}])
}

/// The messages that `claude` got.
fn messages(chat: &Chat) -> Vec<String> {
    let got = chat.got().into_iter().map(|one| one["in"].clone());
    let messages = got.filter(|one| one["type"] == "user");
    let text = |one: Value| {
        let text = &one["message"]["content"][0]["text"];
        text.as_str().unwrap().to_owned()
    };
    messages.map(text).collect()
}

#[test]
fn the_model_reads_it_in_the_turn_and_both_have_one_end() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"}, {"say": "I look."}, {"until_queued": 2}, {"take": true},
        {"say": "Both."}, {"result": null}, {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("words", || chat.words() == "I look.");
    add(&chat, "Second");
    add(&chat, "Third");
    assert!(runner.wait().unwrap().success());
    assert_eq!(messages(&chat), ["First", "Second", "Third"]);
    assert_eq!(chat.words(), "I look.Both.");
    assert_eq!(chat.events_of("turn.ended").len(), 1);
    let mut all = became(&chat);
    all.sort();
    // `claude` can read one before the runner has written that it has it. That stays true.
    all.retain(|one| !one.ends_with(" added"));
    assert_eq!(all, ["m2 read", "m3 read"]);
    assert_eq!(chat.look().state, State::Ready);
}

#[test]
fn one_that_comes_while_it_answers_gets_the_next_answer_and_no_second_sending() {
    let chat = Chat::new(&json!({"turns": [
        [{"state": "running"}, {"say": "I answer."}, {"until_queued": 1}, {"result": null}],
        [{"say": "And this."}, {"result": null}, {"state": "idle"}],
        states_and_says("Later."),
    ]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("words", || chat.words() == "I answer.");
    add(&chat, "Second");
    chat.say("Third");
    assert!(runner.wait().unwrap().success());
    assert_eq!(messages(&chat), ["First", "Second", "Third"]);
    assert_eq!(chat.words(), "I answer.And this.Later.");
    assert_eq!(became(&chat).last().unwrap(), "m2 next");
    // For Flab it belongs to the turn that it was added to.
    let ends = chat.events_of("turn.ended").into_iter();
    let ends: Vec<_> = ends.map(|end| end["turn"].clone()).collect();
    assert_eq!(ends, [1, 2]);
    // All three answers count: 2 input, 5 output, 100 read and 10 written each.
    assert_eq!(chat.look().usage.tokens.unwrap().total, 351);
}

#[test]
fn stop_takes_back_what_the_model_did_not_get() {
    let chat = Chat::new(&json!({"turns": [
        [{"state": "running"}, {"say": "Counting."}, {"until_queued": 1},
            {"until_interrupted": true}, {"result": null}, {"state": "idle"}],
        states_and_says("Still here."),
    ]}));
    chat.say("Count");
    let mut runner = chat.runner("0.5");
    wait_until("words", || chat.words() == "Counting.");
    add(&chat, "Second");
    wait_until("the message", || became(&chat) == ["m2 added"]);
    chat.stop();
    chat.wait_for(State::Ready);
    assert_eq!(became(&chat), ["m2 added", "m2 taken_back"]);
    chat.say("Go on");
    assert!(runner.wait().unwrap().success());
    // It never ran, and it isn't sent again.
    assert_eq!(messages(&chat), ["Count", "Second", "Go on"]);
    assert_eq!(chat.words(), "Counting.Still here.");
}

#[test]
fn a_question_stays_open_while_a_message_comes() {
    let chat = Chat::new(&json!({"turns": [[
        {"state": "running"},
        {"ask": {"id": "q", "tool_name": "Bash", "tool_use_id": "t1",
            "input": {"command": "git push"}}},
        {"take": true}, {"say": "Read."}, {"result": null}, {"state": "idle"},
    ]]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    chat.wait_for_request("r1");
    add(&chat, "yes, do it");
    wait_until("the message", || became(&chat) == ["m2 added"]);
    assert!(chat.told_all("q").is_empty());
    assert_eq!(chat.look().open.len(), 1);
    chat.answer("r1", Choice::No);
    assert!(runner.wait().unwrap().success());
    assert_eq!(chat.told("q")["behavior"], "deny");
    assert_eq!(became(&chat), ["m2 added", "m2 read"]);
}

/// An older one doesn't say when it works, so nobody would know when this message is answered.
#[test]
fn a_claude_code_that_does_not_say_when_it_works_gets_it_afterwards() {
    let chat = Chat::new(&json!({"turns": [
        [{"say": "One."}, {"sleep": 800}], say("Two."),
    ]}));
    chat.say("First");
    let mut runner = chat.runner("0.1");
    wait_until("words", || chat.words() == "One.");
    add(&chat, "Second");
    assert!(runner.wait().unwrap().success());
    assert_eq!(messages(&chat), ["First", "Second"]);
    assert_eq!(became(&chat), ["m2 waits"]);
    assert_eq!(chat.events_of("turn.ended").len(), 2);
}
