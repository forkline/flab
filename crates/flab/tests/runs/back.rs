//! Going back to before a message, and going on in a second conversation, over the server.

use std::fs;
use std::thread::sleep;
use std::time::{Duration, Instant};

use flab_fake_model::{FakeModel, Reply};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

use crate::asked::Page;
use crate::bench::{Bench, Server, id, wait_until};

fn first(key: &str) -> Value {
    json!({"text": "Make one", "key": key, "product": "shop"})
}

fn with_model(mut new: Value) -> Value {
    new["model"] = json!("mock/m");
    new
}

/// Says yes to whatever is asked on the way.
fn wait_for_turn(server: &Server, page: &Page, conversation: &str, turn: u64) -> Value {
    let path = format!("/api/conversations/{conversation}");
    let started = Instant::now();
    loop {
        let last = server.get(&path);
        if last["state"] == "ready" && last["turn"] == turn {
            return last;
        }
        for open in last["open"].as_array().into_iter().flatten() {
            let yes = json!({"request": open["id"], "answer": "once"});
            page.post(&format!("{path}/answer"), None, &yes);
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "turn {turn} of {conversation} didn't end: {last:#}"
        );
        sleep(Duration::from_millis(50));
    }
}

#[test]
fn only_a_person_on_the_page_goes_back_or_aside() {
    let bench = Bench::talking(&json!([[{"say": "ok"}]]));
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let made = id(&server.post("/api/conversations", &first("a")));
    wait_for_turn(&server, &page, &made, 1);
    let before = fs::read(bench.talk_dir(&made).join("said.jsonl")).unwrap();

    for (way, body) in [
        ("back", json!({"before": "m1"})),
        ("back/undo", json!({"back": "g1"})),
        ("aside", json!({"key": "b"})),
    ] {
        let path = format!("/api/conversations/{made}/{way}");
        // With the token, which programs and agents can have.
        let (status, answer) = server.request("POST", &path, Some(&body));
        assert_eq!(status, 403, "{way}: {answer}");
        let (status, answer) = page.post(&path, Some("runs"), &body);
        assert_eq!(status, 403, "{way}: {answer}");
    }
    // Flab can't copy the history of this engine.
    for (way, body) in [
        ("back", json!({"before": "m1"})),
        ("aside", json!({"key": "b"})),
    ] {
        let path = format!("/api/conversations/{made}/{way}");
        let (status, answer) = page.post(&path, None, &body);
        assert_eq!(status, 409, "{way}: {answer}");
        assert!(
            answer.to_string().contains("only for Claude Code"),
            "{answer}"
        );
    }
    let after = fs::read(bench.talk_dir(&made).join("said.jsonl")).unwrap();
    assert_eq!(after, before);
    let all = server.get("/api/conversations");
    assert_eq!(all["conversations"].as_array().unwrap().len(), 1, "{all}");
}

#[test]
fn a_person_goes_on_aside_and_back_with_opencode() {
    let _turn = crate::opencode::turn();
    let bench = Bench::simple();
    if !crate::opencode::is_installed(&bench) {
        return;
    }
    let runtime = Runtime::new().unwrap();
    let script = [
        crate::opencode::shell("echo one > one.txt"),
        Reply::Text("One.".into()),
        crate::opencode::shell("echo two > two.txt"),
        Reply::Text("Two.".into()),
        Reply::Text("Aside.".into()),
    ];
    let model = runtime.block_on(FakeModel::start(script)).unwrap();
    bench.write(
        "home/config/opencode/opencode.json",
        &model.opencode_config().to_string(),
    );
    let server = bench.serve();
    let page = Page::open(&bench, &server);
    let new = with_model(first("a"));
    let (status, made) = page.post("/api/conversations", None, &new);
    assert_eq!(status, 200, "{made}");
    let made = id(&made);
    wait_for_turn(&server, &page, &made, 1);
    let path = format!("/api/conversations/{made}/messages");
    let (status, answer) = page.post(&path, None, &json!({"text": "Make two", "key": "two"}));
    assert_eq!(status, 200, "{answer}");
    wait_for_turn(&server, &page, &made, 2);
    let files = bench.talk_dir(&made).join("worktree");
    assert!(files.join("two.txt").is_file());

    let aside = format!("/api/conversations/{made}/aside");
    let wanted = json!({"key": "b", "before": "m2", "text": "And from there?"});
    let (status, other) = page.post(&aside, None, &wanted);
    assert_eq!(status, 200, "{other}");
    let other = id(&other);
    let (status, again) = page.post(&aside, None, &wanted);
    assert_eq!((status, id(&again)), (200, other.clone()), "{again}");
    let (status, answer) = page.post(&aside, None, &json!({"key": "b"}));
    assert_eq!(status, 409, "{answer}");
    let seen = wait_for_turn(&server, &page, &other, 1);
    assert_eq!(seen["aside_of"]["conversation"], made, "{seen:#}");
    assert_eq!(seen["aside_of"]["before"], "m2");
    assert_eq!(seen["aside_of"]["ready"], true, "{seen:#}");
    let source = server.get(&format!("/api/conversations/{made}"));
    assert_eq!(seen["title"], source["title"], "{seen:#}");
    assert!(!seen["limits"].as_array().unwrap().is_empty(), "{seen:#}");
    let listed = server.get("/api/conversations");
    let listed = listed["conversations"].as_array().unwrap();
    let branched = listed.iter().find(|one| one["ref"]["id"] == other.as_str());
    let branched = branched.unwrap_or_else(|| panic!("{listed:#?}"));
    assert_eq!(branched["aside_of"]["conversation"], made, "{branched:#}");
    let copy = bench.talk_dir(&other).join("worktree");
    assert!(copy.join("one.txt").is_file());
    assert!(!copy.join("two.txt").exists());
    assert!(files.join("two.txt").is_file());
    let asked = model.requests().pop().unwrap()["messages"].to_string();
    assert!(asked.contains("Make one"), "{asked}");
    assert!(!asked.contains("Make two"), "{asked}");

    let back = format!("/api/conversations/{made}/back");
    let (status, answer) = page.post(&back, None, &json!({"before": "m2"}));
    assert_eq!(status, 200, "{answer}");
    let mut seen = Value::Null;
    wait_until("the files to go back", || {
        seen = server.get(&format!("/api/conversations/{made}"));
        seen["backs"][0]["state"] == "done" && seen["state"] == "ready"
    });
    assert_eq!(seen["backs"][0]["can_undo"], true, "{seen:#}");
    assert!(!files.join("two.txt").exists());
    let entries = server.get(&format!("/api/conversations/{made}/entries"));
    assert!(entries.to_string().contains("went_back"), "{entries:#}");

    let undo = format!("{back}/undo");
    let (status, answer) = page.post(&undo, None, &json!({"back": seen["backs"][0]["id"]}));
    assert_eq!(status, 200, "{answer}");
    wait_until("the files to come back", || files.join("two.txt").is_file());
}
