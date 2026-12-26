//! What a person types.

use std::fs;

use serde_json::json;

use crate::bench::{Bench, FACTORY, approve, id, write};

#[test]
fn a_run_from_start_to_branch() {
    let bench = Bench::simple();
    assert!(bench.flab(&["list"]).starts_with("There are no runs yet."));
    let text = bench.flab(&["run", "shop", "Answer right"]);
    assert!(text.starts_with("Answer right\nRun "), "{text}");
    let run = &text.lines().nth(1).unwrap()[4..12];

    let waiting = bench.wait_for(run, "waiting");
    let factory = &waiting["factory"].as_str().unwrap()[..15];
    let list = bench.flab(&["list"]);
    let row: Vec<_> = list.lines().nth(1).unwrap().split_whitespace().collect();
    assert_eq!(row[..4], [run, "waiting", "shop", factory], "{list}");
    assert_eq!(row[6..], ["Answer", "right"], "{list}");
    assert_eq!(bench.flab_json(&["list"])["runs"][0]["state"], "waiting");

    let text = bench.flab(&["show", run]);
    let parts = [
        "It waits for you".to_owned(),
        "test passed".to_owned(),
        format!("Accept this change?\n  flab answer {run} accept\n  flab answer {run} reject\n"),
        "Used    20 tokens in and 10 out, unknown cost".to_owned(),
        bench
            .run_dir(run)
            .join("evidence/2/diff.patch")
            .display()
            .to_string(),
    ];
    for part in parts {
        assert!(text.contains(&part), "{part} is not in {text}");
    }

    let refusal = bench.refusal(&["answer", run, "maybe"]);
    assert!(
        refusal.contains("The options are accept, reject"),
        "{refusal}"
    );
    bench.flab(&["answer", run, "accept"]);
    bench.wait_for(run, "succeeded");
    let text = bench.flab(&["show", run]);
    assert!(text.contains("It succeeded\n"), "{text}");
    assert!(text.contains("Branch  flab/answer-right ("), "{text}");
    let refusal = bench.refusal(&["answer", run, "accept"]);
    assert!(refusal.contains("doesn't wait for an answer"), "{refusal}");
    let refusal = bench.refusal(&["show", "nothing"]);
    assert!(refusal.contains("there is no run"), "{refusal}");
}

#[test]
fn a_message_reaches_the_next_worker() {
    let bench = Bench::new(json!([[write("right")], [write("right")]]), approve(2));
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.flab(&["answer", &run, "reject", "--message", "Say \"it\" --again"]);
    let record = || fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    crate::bench::wait_until("the second question", || {
        bench.flab_json(&["show", &run])["question"]["id"] == 2
    });
    assert!(record().contains(r#"They added: Say \"it\" --again"#));
}

#[test]
fn a_run_is_cancelled_while_it_works() {
    let bench = Bench::held();
    let run = bench.start();
    bench.wait_for(&run, "running");
    let refusal = bench.refusal(&["resume", &run]);
    assert!(refusal.contains("is already running"), "{refusal}");
    let text = bench.flab(&["cancel", &run]);
    assert!(text.contains("It was cancelled with a command\n"), "{text}");
    // The runner did it, not this command.
    assert!(!flab_runner::run::has_runner(&bench.run_dir(&run)).unwrap());
    let record = fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    assert_eq!(record.matches("runner.started").count(), 1);
    // Again is fine.
    assert_eq!(bench.flab_json(&["cancel", &run])["result"], "cancelled");
}

#[test]
fn a_factory_is_read_from_its_commit() {
    let bench = Bench::simple();
    let pinned = bench.git("flab", &["rev-parse", "HEAD"]);
    // The next version stops after the review, and then someone breaks it without committing.
    let file = "flab/factories/feature/factory.yaml";
    let shorter = FACTORY.replace("approved: ship", "approved: done");
    let shorter = shorter.split("  ship:").next().unwrap();
    bench.write(file, shorter);
    bench.write(
        "flab/factories/broken/factory.yaml",
        "name: broken\nstart: nowhere\n",
    );
    let latest = bench.commit("flab");
    bench.write(file, "nonsense");

    let run = bench.start();
    let waiting = bench.wait_for(&run, "waiting");
    assert_eq!(waiting["factory"], format!("feature@{pinned}"));

    fs::remove_file(bench.path("builder.json")).unwrap();
    fs::remove_file(bench.path("reviewer.json")).unwrap();
    let run = bench.flab_json(&["run", "shop", "Answer right", "--factory", "feature"]);
    let run = crate::bench::id(&run);
    let finished = bench.wait_for(&run, "succeeded");
    assert_eq!(finished["factory"], format!("feature@{latest}"));

    let refusal = bench.refusal(&["run", "shop", "x", "--factory", "broken"]);
    assert!(
        refusal.contains(&format!("broken@{}/factory.yaml:1", &latest[..7])),
        "{refusal}"
    );
}

#[test]
fn missing_settings_are_explained() {
    let bench = Bench::simple();
    let file = bench.data().join("settings.json");
    let refusal = |settings| {
        bench.settings(&settings);
        let refusal = bench.refusal(&["run", "shop", "x"]);
        assert!(refusal.contains(file.to_str().unwrap()), "{refusal}");
        refusal
    };
    assert!(refusal(json!({})).contains("where your Flab repository is"));
    assert!(refusal(json!({"flab": 1})).contains("unknown field `flab`"));
    let flab = bench.path("flab");
    let text = refusal(json!({"flab_repository": flab}));
    assert!(text.contains("where example.com/shop is"), "{text}");
    // It could mean a different place each time.
    refusal(json!({"flab_repository": flab, "repositories": {"example.com/shop": "../shop"}}));
}

#[test]
fn a_run_starts_from_an_existing_work_item() {
    let bench = Bench::simple();
    let item = id(&bench.flab_json(&["add", "Answer right", "--product", "shop"]));

    // --work with the product given explicitly.
    let run = bench.flab_json(&["run", "--work", &item, "shop"]);
    let run_id = id(&run);
    assert_eq!(run["work"]["id"], item);
    bench.wait_for(&run_id, "waiting");

    // --work without a product: the work item names one.
    let item2 = id(&bench.flab_json(&["add", "Answer right", "--product", "shop"]));
    let run = bench.flab_json(&["run", "--work", &item2]);
    let run_id2 = id(&run);
    assert_eq!(run["work"]["id"], item2);
    bench.wait_for(&run_id2, "waiting");
}

#[test]
fn run_with_work_errors() {
    let bench = Bench::simple();

    // Neither --work nor text.
    let refusal = bench.refusal(&["run"]);
    assert!(
        refusal.contains("give either --work <id> or <product> <text>"),
        "{refusal}"
    );

    // Both --work and text.
    let refusal = bench.refusal(&["run", "--work", "abc", "shop", "some text"]);
    assert!(
        refusal.contains("give either --work <id> or <product> <text>, not both"),
        "{refusal}"
    );

    // Unknown work item id.
    let refusal = bench.refusal(&["run", "--work", "nonexistent"]);
    assert!(
        refusal.contains("there is no work item nonexistent"),
        "{refusal}"
    );

    // A run id, not a work item.
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let refusal = bench.refusal(&["run", "--work", &run]);
    assert!(refusal.contains("is a run, not a work item"), "{refusal}");

    // --work without product, and the work item has none.
    let item = id(&bench.flab_json(&["add", "Something", "--as-is"]));
    let refusal = bench.refusal(&["run", "--work", &item]);
    assert!(
        refusal.contains("the work item") && refusal.contains("has no product"),
        "{refusal}"
    );
    assert!(
        refusal.contains(&format!("flab run --work {item} <product>")),
        "{refusal}"
    );
}
