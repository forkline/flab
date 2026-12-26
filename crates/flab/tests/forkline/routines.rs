//! The routines of Forkline, as `flab/automation`: what each start left, only as far as Forkline
//! says it, and what Flab does with a token that may not read them.

use super::*;

/// What the page gets once no connection is being asked any more.
async fn automations(bench: &Bench) -> Value {
    let by = elsewhere::person();
    let look = bench
        .flab
        .tools
        .look_at_automations(true, &by)
        .await
        .unwrap();
    serde_json::to_value(look).unwrap()
}

fn source(look: &Value) -> &Value {
    let all = look["sources"].as_array().unwrap();
    all.iter().find(|one| one["from"] == "connection").unwrap()
}

fn routine(id: &str, more: Value) -> Value {
    let routine = json!({
        "id": id, "name": format!("Routine {id}"), "status": "published",
        "spec": {"on": {"events": ["pr.opened"]}, "repositories": {"include": "all"}},
        "created_at": ago(48), "updated_at": ago(48),
        "last_run": {"created_at": ago(2), "outcome": "task_created", "reason": "ok"},
    });
    merged(routine, Some(&more))
}

fn start(task: &str, more: Value) -> Value {
    let start = json!({
        "id": format!("r-{task}"), "created_at": ago(2), "outcome": "task_created",
        "reason": "started", "repository": {"full_name": "acme/shop"},
        "task": {"id": task, "status": "completed"}, "trigger_source": "event",
    });
    merged(start, Some(&more))
}

fn done(id: &str, status: &str, more: Value) -> Value {
    let task = json!({
        "id": id, "status": status, "created_at": ago(2), "task_type": "routine",
        "repository_url": "https://github.com/acme/shop",
    });
    merged(task, Some(&more))
}

fn pull(number: u32) -> Value {
    json!({"posted": true, "posted_kind": "pull_request",
        "posted_url": format!("https://github.com/acme/shop/pull/{number}")})
}

fn fake() -> Fake {
    let mut fake = Fake::default();
    let mut add = |id: &str, start: Value, task: Option<Value>| {
        fake.routines.push(routine(id, json!({})));
        fake.starts.insert(id.to_owned(), vec![start]);
        fake.routine_tasks
            .insert(id.to_owned(), task.into_iter().collect());
    };
    add(
        "left",
        start("t1", json!({})),
        Some(done("t1", "completed", pull(1))),
    );
    add(
        "nothing",
        start("t2", json!({})),
        Some(done(
            "t2",
            "completed",
            json!({"posted": false, "not_posted_reason": "There is nothing to fix."}),
        )),
    );
    add(
        "failed",
        start("t3", json!({})),
        Some(done(
            "t3",
            "failed",
            json!({"posted": false, "error_message": "The runner ran out of time."}),
        )),
    );
    add(
        "skipped",
        start(
            "t4",
            json!({"outcome": "skipped_active", "task": null,
                "reason": "A run for #4 is still active."}),
        ),
        None,
    );
    add(
        "running",
        start("t5", json!({"task": {"id": "t5", "status": "running"}})),
        Some(done("t5", "running", json!({}))),
    );
    // Without `posted`, so nobody knows what it left.
    add(
        "missing",
        start("t6", json!({})),
        Some(done("t6", "completed", json!({}))),
    );
    fake
}

fn row<'a>(look: &'a Value, id: &str) -> &'a Value {
    let all = source(look)["automations"].as_array().unwrap();
    let found = all.iter().find(|one| one["id"] == id);
    found.unwrap_or_else(|| panic!("no {id}: {look:#}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn each_start_says_only_what_forkline_says_of_it() {
    let bench = Bench::new(fake()).await;
    let look = automations(&bench).await;
    assert_eq!(source(&look)["state"], "ready", "{look:#}");
    let first = |id| row(&look, id)["starts"][0].clone();
    let left = first("left");
    assert_eq!(left["outcome"], "left");
    assert_eq!(
        left["left"][0]["url"],
        "https://github.com/acme/shop/pull/1"
    );
    assert_eq!(left["left"][0]["what"], "pull_request");
    assert_eq!(left["repository"], "github.com/acme/shop");
    let nothing = first("nothing");
    assert_eq!(nothing["outcome"], "nothing");
    assert_eq!(nothing["why"], "There is nothing to fix.");
    let failed = first("failed");
    assert_eq!(failed["outcome"], "failed");
    assert_eq!(failed["why"], "The runner ran out of time.");
    let skipped = first("skipped");
    assert_eq!(skipped["outcome"], "skipped");
    assert_eq!(skipped["why"], "A run for #4 is still active.");
    for id in ["running", "missing"] {
        assert!(first(id).get("outcome").is_none(), "{id}: {look:#}");
    }
    assert_eq!(first("missing")["word"], "completed");
    let one = row(&look, "left");
    assert_eq!(one["when"], "On pr.opened");
    assert_eq!(one["covers"], "All repositories of the account");
    assert_eq!(one["on"], true);
    assert_eq!(one["days"], 7);
    assert_eq!(one["url"], "https://app.forkline.dev");
    assert!(one.get("next").is_none());
    // Only GET, and the look for agents doesn't ask for routines.
    let asked = bench.server.asked();
    assert!(asked.iter().all(|one| one.method == "GET"), "{asked:#?}");
    let before = asked.len();
    bench.look().await;
    let after = bench.server.asked().split_off(before);
    assert!(after.iter().all(|one| !one.path.contains("routines")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_without_the_scope_says_so_and_is_not_asked_again_at_every_look() {
    let mut fake = fake();
    fake.instead = vec![("/v1/routines", said(403, r#"{"code":"FORBIDDEN"}"#))];
    let bench = Bench::new(fake).await;
    let asked = || {
        let all = bench.server.asked();
        all.iter()
            .filter(|one| one.path.starts_with("/v1/routines"))
            .count()
    };
    for _ in 0..3 {
        let look = automations(&bench).await;
        assert_eq!(source(&look)["state"], "ready", "{look:#}");
        let notes = source(&look)["notes"].to_string();
        assert!(notes.contains("routines:read"), "{notes}");
        assert_eq!(source(&look)["automations"], json!([]));
    }
    assert_eq!(asked(), 1);
    // The connection works as before.
    assert_eq!(connection(&bench.look().await)["state"], "ready");
}

#[tokio::test(flavor = "multi_thread")]
async fn more_routines_than_a_look_reads_are_said_and_quiet_ones_cost_nothing() {
    let mut fake = Fake::default();
    for n in 0..23 {
        let quiet = json!({"last_run": null});
        fake.routines.push(routine(&format!("n{n}"), quiet));
    }
    let bench = Bench::new(fake).await;
    let look = automations(&bench).await;
    assert_eq!(source(&look)["automations"].as_array().unwrap().len(), 20);
    let notes = source(&look)["notes"].to_string();
    assert!(notes.contains("23 routines. Flab reads 20"), "{notes}");
    let asked = bench.server.asked();
    assert_eq!(asked.len(), 1, "{asked:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_asked_until_somebody_looks() {
    let bench = Bench::new(fake()).await;
    assert!(bench.server.asked().is_empty());
}
