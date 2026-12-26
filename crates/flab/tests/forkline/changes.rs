//! Answering, writing to, waking and cancelling a foreman, through the connector as it comes with Flab.

use std::time::Duration;

use flab_core::tools::NewChange;
use serde_json::{Value, json};

use super::{Bench, Fake, TOKEN, run, worker};
use crate::elsewhere::{Said, ok, person, said};

impl Fake {
    /// As the OpenAPI file says: one turn for a question, a key or a stop, and nothing cancelled if
    /// the open workers are others.
    pub fn change(&mut self, id: &str, what: &str, body: &Value) -> Said {
        let conflict = |code: &str, more: Value| {
            let body =
                json!({"code": code, "message": format!("It is {code}."), "open_workers": []});
            said(409, super::merged(body, Some(&more)).to_string())
        };
        let Some(state) = self.runs.iter().find(|run| run["id"] == id) else {
            return said(404, r#"{"error":"Not found","code":"NOT_FOUND"}"#);
        };
        let state = state["state"].clone();
        let known = |once: &Value| format!("{id} {what} {}", once.as_str().unwrap());
        let once = match what {
            "cancel" => {
                let open = |one: &&Value| {
                    ["pending", "claimed", "running", "suspended"]
                        .contains(&one["status"].as_str().unwrap())
                };
                let workers = self.workers.entry(id.to_owned()).or_default();
                let open: Vec<_> = workers.iter().filter(open).cloned().collect();
                let ids: Vec<_> = open.iter().map(|one| one["task_id"].clone()).collect();
                if state == "cancelled" {
                    return ok(&json!({ "cancelled_workers": [] }));
                }
                if body["expected_open_workers"] != json!(ids) {
                    let launch =
                        json!([{"task_id": "l1", "status": "running", "routine_name": "Nightly"}]);
                    let now = json!({"open_workers": open, "open_launches": launch});
                    return conflict("workers_changed", now);
                }
                self.set(id, "cancelled");
                return ok(&json!({ "cancelled_workers": ids }));
            }
            _ if state == "cancelled" => return conflict("cancelled", json!({"state": state})),
            "answer" => {
                let open = self.detail.get(id).map(|detail| detail["question"].clone());
                let open = open.unwrap_or_default();
                let is_known = self.known.contains_key(&known(&body["question_id"]));
                if open["id"] != body["question_id"] && !is_known {
                    return conflict("question_not_open", json!({ "question": open }));
                }
                known(&body["question_id"])
            }
            "reply" => known(&body["idempotency_key"]),
            "wake" if state != "stopped" => {
                return conflict("not_stopped", json!({"state": state}));
            }
            "wake" => known(&json!("stop-1")),
            _ => return said(404, "{}"),
        };
        let turns = self.turns.entry(id.to_owned()).or_default();
        let next = format!("turn-{}", turns.len());
        let task = self.known.entry(once).or_insert_with(|| {
            turns.push(json!({"task_id": next, "kind": what, "owner_text": body["text"]}));
            next
        });
        let task = task.clone();
        self.set(id, "working");
        ok(&json!({"task_id": task, "delivered": "next_turn"}))
    }

    fn set(&mut self, id: &str, state: &str) {
        self.detail.remove(id);
        let run = self.runs.iter_mut().find(|run| run["id"] == id);
        run.unwrap()["state"] = json!(state);
    }

    fn turns_of(&self, id: &str) -> Vec<&str> {
        let turns = self.turns.get(id).into_iter().flatten();
        turns
            .map(|turn| turn["owner_text"].as_str().unwrap_or(""))
            .collect()
    }
}

fn question(id: &str) -> Value {
    json!({"question": {"id": id, "text": "Which **database**?", "options": ["Staging"], "asked_at": super::ago(1)}})
}

/// A foreman that asks, with two open workers.
fn asking() -> Fake {
    let mut fake = Fake {
        runs: vec![run("a", "needs_you", json!({}))],
        ..Fake::default()
    };
    fake.detail.insert("a".into(), question("q1"));
    let workers = vec![
        worker("w1", "running", json!({"role": "tester"})),
        worker("w2", "suspended", json!({})),
        worker("w3", "completed", json!({})),
    ];
    fake.workers.insert("a".into(), workers);
    fake
}

impl Bench {
    pub(super) async fn press(&self, change: Value) -> Value {
        let new: NewChange = serde_json::from_value(change).unwrap();
        let answer = self.flab.tools.change_through("fl", new, person()).await;
        serde_json::to_value(answer.unwrap()).unwrap()
    }
}

fn key(n: usize) -> String {
    format!("key-0123456789-{n}")
}

fn answer(n: usize, question: &str, text: &str) -> Value {
    json!({"key": key(n), "change": "answer", "id": "a", "question": question, "text": text})
}

fn reply(n: usize, text: &str) -> Value {
    json!({"key": key(n), "change": "reply", "id": "a", "text": text})
}

fn wake(n: usize) -> Value {
    json!({"key": key(n), "change": "wake", "id": "a"})
}

fn cancel(n: usize, open: &[&str]) -> Value {
    json!({"key": key(n), "change": "cancel", "id": "a", "open": open})
}

#[tokio::test(flavor = "multi_thread")]
async fn each_change_is_the_request_of_the_public_api() {
    let bench = Bench::new(asking()).await;
    let done = json!({"result": "done", "task": "turn-0", "when": "next"});
    assert_eq!(bench.press(answer(1, "q1", "Staging")).await, done);
    let done = bench.press(reply(2, "And test it")).await;
    assert_eq!(
        done,
        json!({"result": "done", "task": "turn-1", "when": "next"})
    );
    bench.fake().set("a", "stopped");
    assert_eq!(bench.press(wake(3)).await["task"], "turn-2");
    let done = bench.press(cancel(4, &["w1", "w2"])).await;
    assert_eq!(done, json!({"result": "done", "stopped": ["w1", "w2"]}));

    let asked = bench.server.asked();
    let posts: Vec<_> = asked.iter().filter(|one| one.method != "GET").collect();
    let sent: Vec<_> = posts
        .iter()
        .map(|one| (one.method.as_str(), one.path.as_str(), one.body.clone()))
        .collect();
    let at = |what: &str| format!("/v1/foreman-runs/a/{what}");
    assert_eq!(
        sent,
        [
            (
                "POST",
                &*at("answer"),
                json!({"question_id": "q1", "text": "Staging"})
            ),
            (
                "POST",
                &at("reply"),
                json!({"text": "And test it", "idempotency_key": key(2)})
            ),
            ("POST", &at("wake"), Value::Null),
            (
                "POST",
                &at("cancel"),
                json!({"expected_open_workers": ["w1", "w2"]})
            ),
        ]
    );
    for one in &asked {
        assert_eq!(one.authorization, Some(format!("Bearer {TOKEN}")));
    }
    // Only after an answer is anything read, to see whose words counted.
    let reads: Vec<_> = asked.iter().filter(|one| one.method == "GET").collect();
    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0].path, at("turns"));
    let kinds: Vec<_> = bench
        .flab
        .journal()
        .iter()
        .map(|line| line["type"].clone())
        .collect();
    assert_eq!(kinds, ["change.asked", "change.ended"].repeat(4));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_that_is_not_open_any_more_gets_no_answer() {
    let bench = Bench::new(asking()).await;
    // Another one is open now, and the person sees that one.
    let mut other = question("q2");
    other["question"]["text"] = json!("Really\u{202e}?");
    bench.fake().detail.insert("a".into(), other);
    let refused = bench.press(answer(1, "q1", "Yes")).await;
    assert_eq!(refused["result"], "refused");
    assert_eq!(
        refused["now"]["question"],
        json!({"id": "q2", "text": "Really\u{fffd}?", "options": ["Staging"]})
    );
    // None is open.
    bench.fake().detail.remove("a");
    let refused = bench.press(answer(2, "q1", "Yes")).await;
    assert_eq!(
        (&refused["result"], &refused["now"]),
        (&json!("refused"), &json!({"question": null}))
    );
    assert!(bench.fake().turns_of("a").is_empty());
}

/// Two tabs, or Flab and the phone. Forkline says yes to the second one, and takes the first.
#[tokio::test(flavor = "multi_thread")]
async fn the_second_answer_to_a_question_learns_that_it_was_not_used() {
    let bench = Bench::new(asking()).await;
    // So many turns before it that it isn't on the first page.
    let old = json!({"task_id": "old", "kind": "wakeup"});
    bench.fake().turns.insert("a".into(), vec![old; 150]);
    assert_eq!(
        bench.press(answer(1, "q1", " Staging\n")).await["result"],
        "done"
    );
    let second = bench.press(answer(2, "q1", "Production")).await;
    assert_eq!(second["result"], "refused", "{second}");
    assert!(
        second["reason"]
            .as_str()
            .unwrap()
            .contains("answered before")
    );
    // The same words are what happened.
    assert_eq!(
        bench.press(answer(3, "q1", "Staging")).await["result"],
        "done"
    );
    assert_eq!(bench.fake().turns_of("a")[150..], [" Staging\n"]);

    // Whether they are can't be seen, and then it says so.
    bench.fake().instead = vec![("/v1/foreman-runs/a/turns", said(500, "{}"))];
    let unseen = bench.press(answer(4, "q1", "Staging")).await;
    assert_eq!(unseen["result"], "done");
    assert!(unseen["reason"].as_str().unwrap().contains("couldn’t see"));
}

#[tokio::test(flavor = "multi_thread")]
async fn other_workers_than_the_ones_shown_cancel_nothing() {
    let bench = Bench::new(asking()).await;
    let refused = bench.press(cancel(1, &["w1"])).await;
    assert_eq!(refused["result"], "refused");
    let open = json!([
        {"id": "w1", "title": "Worker w1", "role": "tester", "state": "working", "word": "running"},
        {"id": "w2", "title": "Worker w2", "state": "waiting", "word": "suspended"},
    ]);
    let also = json!([{"id": "l1", "title": "Nightly", "state": "working", "word": "running"}]);
    assert_eq!(refused["now"], json!({"open": open, "also": also}));
    assert_eq!(bench.fake().runs[0]["state"], "needs_you");
    // Now the person has seen them.
    let done = bench.press(cancel(2, &["w1", "w2"])).await;
    assert_eq!(done["stopped"], json!(["w1", "w2"]));
    // Cancelled already, by somebody else or by the first try.
    let done = bench.press(cancel(3, &["w1", "w2"])).await;
    assert_eq!(done, json!({"result": "done", "stopped": []}));
    let refused = bench.press(reply(4, "Hello?")).await;
    assert_eq!(
        (&refused["result"], &refused["reason"]),
        (&json!("refused"), &json!("It is cancelled."))
    );
    assert_eq!(
        refused["now"],
        json!({"state": "stopped", "word": "cancelled"})
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_that_got_lost_on_the_way_back_is_one_message() {
    let bench = Bench::new(asking()).await;
    // Forkline has it, and its answer never comes.
    bench.fake().change(
        "a",
        "reply",
        &json!({"text": "Go on", "idempotency_key": key(1)}),
    );
    bench.fake().instead = vec![("/v1/foreman-runs/a/reply", said(0, ""))];
    let unclear = bench.press(reply(1, "Go on")).await;
    assert_eq!(unclear["result"], "unknown", "{unclear}");
    bench.fake().instead.clear();
    let mut again = reply(1, "Go on");
    again["again"] = json!(true);
    let done = bench.press(again).await;
    assert_eq!(
        (&done["result"], &done["task"]),
        (&json!("done"), &json!("turn-0"))
    );
    assert_eq!(bench.fake().turns_of("a"), ["Go on"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn each_refusal_says_what_to_do() {
    let bench = Bench::new(asking()).await;
    let steer = r#"{"error": "x", "code": "FOREMAN_STEER_REACH"}"#;
    let blocked =
        r#"{"code": "wake_blocked", "message": "x", "reason": "inactive", "open_workers": []}"#;
    let odd = r#"{"code": "new_word", "message": "Try <b>later</b>", "reason": "constructor"}"#;
    for (n, (status, body, result, part)) in [
        (400, "{}", "refused", "doesn’t take this text"),
        (401, "{}", "refused", "doesn’t accept the token"),
        (403, "{}", "refused", "runners:write"),
        (403, steer, "refused", "can’t use"),
        (404, "", "refused", "doesn’t know this run"),
        (429, "{}", "refused", "Too many tasks"),
        (409, blocked, "refused", "switched off"),
        (409, odd, "refused", "Try <b>later</b>"),
        (409, "[]", "refused", "isn’t possible now"),
        (409, "<html>", "refused", "isn’t possible now"),
        (418, "{}", "refused", "418"),
        (500, "{}", "unknown", "500"),
        (307, "{}", "unknown", "307"),
        (200, "null", "unknown", "can’t read"),
        (200, r#"{"delivered": "now"}"#, "unknown", "can’t read"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut one = said(status, body);
        if status == 429 {
            one.headers = vec![("retry-after", "60".into())];
        }
        if status == 307 {
            one.headers = vec![("location", "/v1/foreman-runs/b/wake".into())];
        }
        bench.fake().instead = vec![("/v1/foreman-runs/a/wake", one)];
        let before = bench.server.asked().len();
        let answer = bench.press(wake(n)).await;
        assert_eq!(answer["result"], result, "{status}: {answer}");
        let reason = answer["reason"].as_str().unwrap();
        assert!(reason.contains(part), "{status}: {answer}");
        let asked = bench.server.asked().split_off(before);
        assert_eq!(asked.len(), 1, "{status}: {asked:#?}");
        let wait = (status == 429).then(|| json!(60));
        assert_eq!(answer.get("wait"), wait.as_ref(), "{answer}");
        // Flab leaves it alone for so long.
        bench.flab.tools.later(Duration::from_secs(61));
    }
}
