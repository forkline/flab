//! Reading one foreman for the page, through the connector as it comes with Flab.

use std::time::Duration;

use flab_core::tools::{NewChange, ThereEntries};
use flab_runner::asker::{Asker, Who};
use serde_json::{Value, json};

use super::{Bench, Fake, TOKEN, path, run, worker};
use crate::elsewhere::{person, said};

fn turn(n: usize, more: Value) -> Value {
    let turn = json!({
        "task_id": format!("turn-{n}"), "n": n, "kind": "reply", "status": "completed",
        "created_at": super::ago(1), "ended_at": super::ago(1),
    });
    super::merged(turn, Some(&more))
}

fn question(id: &str, text: &str) -> Value {
    json!({"id": id, "text": text, "options": ["Staging"], "asked_at": super::ago(1),
        "about": {"task_id": "w1", "title": "Change shop"}})
}

/// A foreman that asks, with one turn behind it.
fn asking() -> Fake {
    let mut fake = Fake {
        runs: vec![run("a", "needs_you", json!({}))],
        ..Fake::default()
    };
    let actions = json!({"can_answer": true, "can_reply": true, "can_cancel": true});
    fake.detail.insert(
        "a".into(),
        json!({"question": question("q1", "Which database?"), "actions": actions,
            "open_workers": [{"task_id": "w1", "title": "Change shop", "status": "suspended"}]}),
    );
    fake.workers
        .insert("a".into(), vec![worker("w1", "suspended", json!({}))]);
    let first = turn(0, json!({"owner_text": "Begin", "answer": "Done."}));
    fake.turns.insert("a".into(), vec![first]);
    fake
}

impl Bench {
    async fn read(&self) -> Value {
        let read = self.flab.tools.read_there("fl", "a", &person()).await;
        read.unwrap()["there"].clone()
    }

    async fn entries(&self) -> Vec<Value> {
        let wanted = ThereEntries {
            id: "a".into(),
            limit: Some(500),
            ..ThereEntries::default()
        };
        let read = self.flab.tools.entries_there("fl", wanted, &person()).await;
        read.unwrap()["entries"].as_array().unwrap().clone()
    }

    /// Flab asks again at the next read, as after a press.
    async fn send(&self, key: usize, text: &str) -> Value {
        let change = json!({"key": format!("key-0123456789-{key}"), "change": "reply",
            "id": "a", "text": text});
        let new: NewChange = serde_json::from_value(change).unwrap();
        let answer = self.flab.tools.change_through("fl", new, person()).await;
        serde_json::to_value(answer.unwrap()).unwrap()
    }
}

/// The messages, each with its mark.
fn messages(entries: &[Value]) -> Vec<(String, Option<String>)> {
    let message = entries.iter().filter(|one| one["type"] == "message");
    message
        .map(|one| {
            let mark = one["mark"].as_str().map(str::to_owned);
            (one["text"].as_str().unwrap().to_owned(), mark)
        })
        .collect()
}

fn plain(text: &str) -> (String, Option<String>) {
    (text.to_owned(), None)
}

fn marked(text: &str, mark: &str) -> (String, Option<String>) {
    (text.to_owned(), Some(mark.to_owned()))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_says_what_a_person_has_to_see_and_only_asks_while_somebody_reads() {
    let bench = Bench::new(asking()).await;
    assert_eq!(bench.server.asked().len(), 0);
    let there = bench.read().await;
    assert_eq!(there["question"]["id"], "q1", "{there}");
    assert_eq!(there["question"]["options"], json!(["Staging"]));
    assert_eq!(there["open"][0]["id"], "w1");
    assert_eq!(there["can"], json!(["answer", "reply", "cancel"]));
    assert_eq!(there["container"], "acme/shop");
    // One connection of its kind needs no name. With a second one, both do.
    assert!(there.get("name").is_none(), "{there}");
    let entries = bench.entries().await;
    assert_eq!(messages(&entries), [plain("Begin")]);
    let asked = bench.server.asked();
    assert!(asked.iter().all(|one| one.method == "GET"), "{asked:?}");
    // What was just read isn't read again.
    bench.read().await;
    assert_eq!(bench.server.asked().len(), asked.len());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_question_that_the_run_asks_now_is_open() {
    let mut fake = asking();
    // The turn is behind: its own question was replaced, and it doesn't say so yet.
    let old = json!({"id": "q0", "text": "Which colour?", "state": "open"});
    fake.turns.get_mut("a").unwrap()[0]["asked_question"] = old;
    let bench = Bench::new(fake).await;
    bench.read().await;
    let forms: Vec<_> = bench
        .entries()
        .await
        .into_iter()
        .filter(|one| one["type"] == "form")
        .map(|one| (one["state"].clone(), one["title"].clone()))
        .collect();
    let open = (json!("open"), json!("Which database? (about Change shop)"));
    assert!(forms.contains(&open), "{forms:?}");
    assert_eq!(forms.iter().filter(|(state, _)| state == "open").count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_that_forkline_doesnt_list_yet_comes_from_the_journal() {
    let bench = Bench::new(asking()).await;
    bench.read().await;
    assert_eq!(bench.send(1, "Go on").await["result"], "done");
    assert_eq!(bench.send(2, "And test it").await["result"], "done");
    // Forkline joins both with another turn, which it doesn't list.
    bench.fake().turns.get_mut("a").unwrap().truncate(1);
    bench.read().await;
    let shown = messages(&bench.entries().await);
    let waiting = [
        marked("Go on", "next_turn"),
        marked("And test it", "next_turn"),
    ];
    assert_eq!(shown, [[plain("Begin")].as_slice(), &waiting].concat());
}

#[tokio::test(flavor = "multi_thread")]
async fn after_an_unclear_end_a_new_message_with_those_words_means_that_it_arrived() {
    let bench = Bench::new(asking()).await;
    bench.read().await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", said(0, ""))];
    assert_eq!(bench.send(1, "Go on").await["result"], "unknown");
    let there = bench.read().await;
    assert_eq!(there["presses"][0]["result"], "unknown");
    let shown = messages(&bench.entries().await);
    assert_eq!(shown, [plain("Begin"), marked("Go on", "unknown")]);
    // It had arrived, and Forkline lists it at a later look.
    let listed = turn(
        1,
        json!({"owner_text": "Go on", "created_at": jiff::Timestamp::now().to_string()}),
    );
    bench.fake().turns.get_mut("a").unwrap().push(listed);
    bench.fake().instead.clear();
    bench.flab.tools.later(Duration::from_secs(31));
    let there = bench.read().await;
    assert_eq!(there["presses"][0]["result"], "done", "{there}");
    assert_eq!(
        messages(&bench.entries().await),
        [plain("Begin"), plain("Go on")]
    );
    // What confirmed it is in the journal, once, so that it stays when Flab has forgotten what it
    // saw: then nobody could say any more that the message is new, and it would show twice.
    let confirmed = |bench: &Bench| {
        let lines = bench.flab.journal().into_iter();
        lines
            .filter(|line| line["type"] == "change.confirmed")
            .collect::<Vec<_>>()
    };
    let lines = confirmed(&bench);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0]["task"], "turn-1");
    assert!(lines[0]["at"].is_string() && lines[0]["listed_at"].is_string());
    bench.flab.tools.later(Duration::from_secs(121));
    let there = bench.read().await;
    assert_eq!(there["presses"][0]["result"], "done", "{there}");
    assert_eq!(
        messages(&bench.entries().await),
        [plain("Begin"), plain("Go on")]
    );
    // And the same press again says so, and sends nothing.
    let posts = |bench: &Bench| {
        let asked = bench.server.asked().into_iter();
        asked.filter(|one| one.method == "POST").count()
    };
    let before = posts(&bench);
    assert_eq!(bench.send(1, "Go on").await["result"], "done");
    assert_eq!(posts(&bench), before);
    assert_eq!(confirmed(&bench).len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn yes_twice_is_not_settled_by_one_message() {
    let bench = Bench::new(asking()).await;
    bench.read().await;
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", said(0, ""))];
    bench.send(1, "Yes").await;
    bench.send(2, "Yes").await;
    let listed = turn(
        1,
        json!({"owner_text": "Yes", "created_at": jiff::Timestamp::now().to_string()}),
    );
    bench.fake().turns.get_mut("a").unwrap().push(listed);
    bench.fake().instead.clear();
    bench.flab.tools.later(Duration::from_secs(31));
    let there = bench.read().await;
    let results: Vec<_> = there["presses"].as_array().unwrap().iter().collect();
    assert!(
        results.iter().all(|one| one["result"] == "unknown"),
        "{there}"
    );
    let shown = messages(&bench.entries().await);
    let unknown = shown.iter().filter(|(_, mark)| mark.is_some()).count();
    assert_eq!(unknown, 2, "{shown:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_that_only_reads_can_do_nothing_and_says_what_to_do() {
    let mut fake = asking();
    fake.instead = vec![(
        "/v1/me/api-tokens/current",
        said(200, r#"{"scopes": ["runners:read"]}"#),
    )];
    let bench = Bench::new(fake).await;
    // With one token for both, what it may do is what a press may do.
    let there = bench.read().await;
    assert_eq!(there["can"], json!([]), "{there}");
    let todo = there["token"].as_str().unwrap();
    assert!(todo.contains("runners:write"), "{todo}");
    // With a token of its own for looking, that one says nothing about the other.
    let token = path(&bench.flab.token("token", TOKEN));
    let read_token = path(&bench.flab.token("read-token", TOKEN));
    let settings = json!({"server": bench.server.url, "token": token, "read_token": read_token});
    bench
        .flab
        .connect("fl", "forkline", "Forkline", &settings)
        .await;
    let there = bench.read().await;
    assert_eq!(
        there["can"],
        json!(["answer", "reply", "cancel"]),
        "{there}"
    );
    assert!(there.get("token").is_none(), "{there}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_can_neither_read_one_nor_press() {
    let bench = Bench::new(asking()).await;
    let tool = Asker {
        who: Who::Tool {
            claimed_name: "conversation".into(),
        },
        through: None,
    };
    let tools = &bench.flab.tools;
    assert!(tools.read_there("fl", "a", &tool).await.is_err());
    let new = json!({"key": "key-0123456789-1", "change": "reply", "id": "a", "text": "Hi"});
    let new: NewChange = serde_json::from_value(new).unwrap();
    assert!(tools.change_through("fl", new, tool).await.is_err());
    assert_eq!(bench.server.asked().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_two_connections_alike_the_name_says_which() {
    let bench = Bench::new(asking()).await;
    let token = path(&bench.flab.token("token", TOKEN));
    let settings = json!({"server": bench.server.url, "token": token});
    bench
        .flab
        .connect("second", "forkline", "Forkline", &settings)
        .await;
    assert_eq!(bench.read().await["name"], "fl");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runner_that_is_opened_is_not_called_unknown() {
    let fake = Fake {
        entries: vec![super::runner("a", "running", json!({}))],
        ..Fake::default()
    };
    let bench = Bench::new(fake).await;
    bench.look().await;
    let there = bench.read().await;
    let text = there.to_string();
    assert!(text.contains("This is a runner"), "{text}");
    assert!(!text.contains("know this any more"), "{text}");
    assert!(text.contains("Runner a"), "{text}");
}
