//! What must hold when things go wrong: a press whose end nobody saw, a service that wants to be
//! left alone or that says too much, and two tokens.

use std::time::Duration;

use serde_json::{Value, json};

use super::elsewhere::{Said, path, said};
use super::{Bench, Fake, TOKEN, run};
use crate::elsewhere::person;

const READ: &str = "made-up-read-0123456789";

/// A foreman that asks.
fn asking() -> Fake {
    let mut fake = Fake {
        runs: vec![run("a", "needs_you", json!({}))],
        ..Fake::default()
    };
    let actions = json!({"can_answer": true, "can_reply": true, "can_cancel": true});
    fake.detail.insert(
        "a".into(),
        json!({"question": {"id": "q1", "text": "Which?", "options": ["One"]}, "actions": actions}),
    );
    fake.turns.insert("a".into(), Vec::new());
    fake
}

fn change(key: usize, what: &str, more: Value) -> Value {
    let change = json!({"key": format!("key-0123456789-{key}"), "change": what, "id": "a"});
    super::merged(change, Some(&more))
}

fn reply(key: usize, text: &str) -> Value {
    change(key, "reply", json!({"text": text}))
}

async fn read(bench: &Bench) -> Value {
    let read = bench.flab.tools.read_there("fl", "a", &person()).await;
    read.unwrap()["there"].clone()
}

fn too_many() -> Said {
    let mut too_many = said(429, "{}");
    too_many.headers = vec![("retry-after", "600".into())];
    too_many
}

#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_arrived_elsewhere_doesnt_stand_for_a_lost_one_with_its_words() {
    let bench = Bench::new(asking()).await;
    read(&bench).await;
    // The first one joins a turn that is made later.
    let joined = said(200, r#"{"task_id": "joined", "delivered": "next_turn"}"#);
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", joined)];
    assert_eq!(bench.press(reply(1, "Go on")).await["result"], "done");
    read(&bench).await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", said(0, ""))];
    assert_eq!(bench.press(reply(2, "Go on")).await["result"], "unknown");
    let turn = json!({"task_id": "t9", "n": 1, "kind": "reply", "status": "completed",
        "owner_text": "Go on", "created_at": jiff::Timestamp::now().to_string()});
    bench.fake().turns.get_mut("a").unwrap().push(turn);
    bench.fake().instead.clear();
    bench.flab.tools.later(Duration::from_secs(31));
    let there = read(&bench).await;
    assert_eq!(there["presses"][1]["result"], "unknown", "{there}");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_too_many_requests_nothing_asks_that_connection_until_the_time_is_over() {
    let bench = Bench::new(asking()).await;
    bench.look().await;
    read(&bench).await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", too_many())];
    assert_eq!(bench.press(reply(1, "Go on")).await["wait"], 600);
    bench.fake().instead.clear();
    let before = bench.server.asked().len();
    bench.flab.tools.later(Duration::from_secs(31));
    bench.look().await;
    read(&bench).await;
    // A press that comes before it isn't sent, and says when it can be.
    let early = bench.press(reply(2, "Now")).await;
    assert_eq!(early["result"], "failed", "{early}");
    assert!(
        early["wait"]
            .as_u64()
            .is_some_and(|it| (500..=600).contains(&it)),
        "{early}"
    );
    assert_eq!(bench.server.asked().len(), before);
    bench.flab.tools.later(Duration::from_secs(601));
    assert_eq!(bench.press(reply(2, "Now")).await["result"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn too_many_requests_at_a_read_holds_back_the_look_and_the_press() {
    let bench = Bench::new(asking()).await;
    bench.look().await;
    bench.fake().instead = vec![("/v1/foreman-runs/a", too_many())];
    read(&bench).await;
    bench.fake().instead.clear();
    let before = bench.server.asked().len();
    bench.flab.tools.later(Duration::from_secs(31));
    bench.look().await;
    assert_eq!(bench.press(reply(1, "Go on")).await["result"], "failed");
    assert_eq!(bench.server.asked().len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn neither_token_comes_back_from_the_service_whichever_one_was_sent() {
    let mut fake = asking();
    let title = format!("last used by {TOKEN} and {READ}");
    fake.runs[0]["title"] = json!(title);
    let bench = Bench::new(fake).await;
    let read_token = path(&bench.flab.token("read", READ));
    let token = path(&bench.flab.token("token", TOKEN));
    let settings = json!({"server": bench.server.url, "token": token, "read_token": read_token});
    bench
        .flab
        .connect("fl", "forkline", "Forkline", &settings)
        .await;
    let there = read(&bench).await.to_string();
    let look = serde_json::to_string(&bench.look().await.agents).unwrap();
    let message = json!({"code": "new_word", "message": format!("{TOKEN} and {READ}")});
    let refused = said(409, message.to_string());
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", refused)];
    let answer = bench.press(reply(1, "Go on")).await.to_string();
    let journal = json!(bench.flab.journal()).to_string();
    for part in [there, look, answer, journal] {
        assert!(!part.contains(TOKEN) && !part.contains(READ), "{part}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_journal_keeps_what_the_answered_question_said() {
    let bench = Bench::new(asking()).await;
    read(&bench).await;
    let more = json!({"question": "q1", "question_text": "Which?", "text": "One"});
    assert_eq!(
        bench.press(change(1, "answer", more)).await["result"],
        "done"
    );
    let journal = bench.flab.journal();
    let asked = journal.iter().find(|line| line["type"] == "change.asked");
    assert_eq!(asked.unwrap()["question_text"], "Which?", "{journal:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_that_doesnt_fit_loses_only_what_doesnt_and_says_so() {
    let mut fake = asking();
    let mut options: Vec<_> = (0..11).map(|n| format!("Option {n}")).collect();
    options.insert(0, "x".repeat(600));
    fake.detail.get_mut("a").unwrap()["question"]["options"] = json!(options);
    fake.detail.get_mut("a").unwrap()["open_workers"] = json!([
        {"task_id": "w1", "title": "One", "status": "running"},
        {"task_id": "w1", "title": "Two", "status": "running"},
    ]);
    let bench = Bench::new(fake).await;
    let there = read(&bench).await;
    assert_eq!(there["state"], "asking", "{there}");
    assert_eq!(there["question"]["options"].as_array().unwrap().len(), 10);
    assert_eq!(there["question"]["options"][0], "Option 0");
    assert_eq!(there["question"]["left_out"], 2);
    assert!(there["question"].get("cut").is_none(), "{there}");
    assert_eq!(there["open"].as_array().unwrap().len(), 1, "{there}");
    let long = "Q ".repeat(4100);
    bench.fake().detail.get_mut("a").unwrap()["question"]["text"] = json!(long);
    bench.flab.tools.later(Duration::from_secs(31));
    let there = read(&bench).await;
    assert_eq!(there["question"]["cut"], true);
    assert_eq!(there["can"], json!(["reply", "cancel"]), "{there}");
    assert!(there["cannot"]["answer"].is_string(), "{there}");
}

#[tokio::test(flavor = "multi_thread")]
async fn one_that_says_the_same_again_and_again_is_asked_less_often() {
    let mut fake = asking();
    fake.runs[0]["state"] = json!("working");
    fake.detail.clear();
    let bench = Bench::new(fake).await;
    let asks = async || {
        let before = bench.server.asked().len();
        read(&bench).await;
        bench.server.asked().len() > before
    };
    assert!(asks().await);
    for n in 0..6 {
        bench.flab.tools.later(Duration::from_secs(6));
        assert!(asks().await, "{n}");
    }
    bench.flab.tools.later(Duration::from_secs(6));
    assert!(!asks().await);
    bench.flab.tools.later(Duration::from_secs(10));
    assert!(asks().await);
}

#[tokio::test(flavor = "multi_thread")]
async fn while_it_is_left_alone_the_conversation_and_the_list_say_until_when() {
    let bench = Bench::new(asking()).await;
    bench.look().await;
    assert!(read(&bench).await.get("wait_until").is_none());
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", too_many())];
    bench.press(reply(1, "Go on")).await;
    let there = read(&bench).await;
    let until = there["wait_until"].as_str().expect("it says until when");
    assert!(until > there["seen"].as_str().unwrap(), "{there}");
    let look = bench.look().await;
    assert!(look.connections[0].wait_until.is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_token_is_not_held_back_by_what_was_said_to_the_old_one() {
    let bench = Bench::new(asking()).await;
    read(&bench).await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", too_many())];
    bench.press(reply(1, "Go on")).await;
    bench.fake().instead.clear();
    bench.flab.token("token", "made-up-another-0123456789");
    assert_eq!(bench.press(reply(2, "Now")).await["result"], "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_whose_clock_is_ahead_doesnt_make_an_older_message_count() {
    let mut fake = asking();
    fake.ahead = 60;
    let bench = Bench::new(fake).await;
    read(&bench).await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", said(0, ""))];
    assert_eq!(bench.press(reply(1, "Yes")).await["result"], "unknown");
    bench.fake().instead.clear();
    // Somebody else's, from 40 seconds before the press, by the clock of the service.
    let at = jiff::Timestamp::now() + jiff::SignedDuration::from_secs(20);
    let turn = json!({"task_id": "other", "n": 1, "kind": "reply", "status": "completed",
        "owner_text": "Yes", "created_at": at.to_string()});
    bench.fake().turns.get_mut("a").unwrap().push(turn);
    bench.flab.tools.later(Duration::from_secs(31));
    let there = read(&bench).await;
    assert_eq!(there["presses"][0]["result"], "unknown", "{there}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_has_one_budget_of_looks_whoever_asks_and_for_what() {
    let bench = Bench::new(Fake::default()).await;
    let before = bench.server.asked().len();
    // Made-up ids, one after the other. Each would be a look of its own.
    for n in 0..80 {
        let id = format!("made-up-{n}");
        let _ = bench.flab.tools.read_there("fl", &id, &person()).await;
    }
    let asked = bench.server.asked().split_off(before);
    let about = |id: &str| asked.iter().any(|one| one.path.ends_with(id));
    assert!(about("/made-up-59"), "the 60th is asked");
    assert!(!about("/made-up-60"), "and no further one");
}
