//! The runner with a scripted engine.

use std::fs;

use crate::bench::{Bench, changed, snapshot};
use serde_json::json;

#[test]
fn a_successful_stage_leaves_its_evidence() {
    let bench = Bench::new();
    let work = "echo bye >> greeting.txt; printf 'a\\0b' > new.bin; git add .; git commit -qm x; echo n > new.txt";
    let stage = bench.stage(
        json!([[{"run": work}, {"say": "All done"}, {"cost": 0.0}]]),
        json!([{"name": "test", "command": "echo checking; cat new.txt", "timeout_seconds": 5}]),
    );
    let report = bench.start(&stage);

    assert_eq!(report["state"], "finished");
    assert_eq!(report["outcome"], "passed");
    assert_eq!(report["session"], "s1");
    assert_eq!(report["unknown"], json!([]));
    assert_eq!(bench.show(), report);

    let diff = bench.read("evidence/1/diff.patch");
    for part in ["+bye", "b/new.bin", "GIT binary patch", "b/new.txt"] {
        assert!(diff.contains(part), "{part} is not in {diff}");
    }
    assert_eq!(bench.read("evidence/1/check-test.log"), "checking\nn\n");
    assert_eq!(bench.events_of("model.set")[0]["model"], "fake/model");

    // Tokens were used, so a cost of zero means that the engine doesn't know it.
    assert_eq!(report["usage"]["tokens"]["total"], 15);
    assert_eq!(report["usage"]["session_cost"], json!(null));
}

#[test]
fn a_known_cost_is_kept() {
    let bench = Bench::new();
    let report = bench.start(&bench.stage(json!([[{"cost": 0.25}]]), json!([])));
    assert_eq!(
        report["usage"]["session_cost"],
        json!({"amount": 0.25, "currency": "USD"})
    );
    // Nothing judged the work, so it is not a success.
    assert_eq!(report["outcome"], "unchecked");
}

#[test]
fn a_failing_check_keeps_the_diff_and_the_work_can_go_back() {
    let bench = Bench::new();
    let stage = bench.stage(
        json!([[{"run": "echo wrong > answer"}], [{"run": "echo right > answer"}]]),
        json!([
            {"name": "test", "command": "grep right answer", "timeout_seconds": 5},
            {"name": "lint", "command": "echo fine", "timeout_seconds": 5},
        ]),
    );
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "failed");
    assert_eq!(report["reason"], "failed checks: test");
    assert_eq!(report["checks"][0]["exit_code"], 1);
    assert_eq!(report["checks"][1]["exit_code"], 0);
    assert!(bench.read("evidence/1/diff.patch").contains("+wrong"));

    let report = bench.resume(&["--message", "The test failed"]);
    assert_eq!(report["outcome"], "passed");
    assert_eq!(report["attempt"], 2);
    assert_eq!(
        bench.events_of("prompt.sending")[1]["text"],
        "The test failed"
    );
    assert!(bench.read("evidence/1/diff.patch").contains("+wrong"));
    assert!(bench.read("evidence/2/diff.patch").contains("+right"));
}

#[test]
fn an_engine_crash_is_an_error_and_keeps_the_diff() {
    let bench = Bench::new();
    let stage = bench.stage(
        json!([[{"run": "echo half > answer"}, {"exit": 7}]]),
        json!([{"name": "test", "command": "true", "timeout_seconds": 5}]),
    );
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "error");
    assert_eq!(
        report["reason"],
        "the engine closed the connection (exit status: 7)"
    );
    assert_eq!(report["checks"], json!([]));
    assert_eq!(report["unknown"], json!(["the engine's turn"]));
    assert!(bench.read("evidence/1/diff.patch").contains("+half"));
}

#[test]
fn a_missing_engine_is_an_error() {
    let bench = Bench::new();
    let mut stage = bench.stage(json!([]), json!([]));
    stage["engine"] = json!(["no-such-engine"]);
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "error");
    assert!(
        report["reason"]
            .as_str()
            .unwrap()
            .contains("no-such-engine")
    );
}

#[test]
fn permissions_follow_the_policy() {
    for (policy, chosen) in [("reject", "reject_once"), ("allow", "allow_once")] {
        let bench = Bench::new();
        let mut stage = bench.stage(json!([["ask"]]), json!([]));
        stage["permissions"] = json!(policy);
        bench.start(&stage);
        assert_eq!(bench.events_of("permission.asked").len(), 1);
        assert_eq!(bench.events_of("permission.answering")[0]["option"], chosen);
        assert!(
            bench
                .read("events.jsonl")
                .contains(&format!("chosen: {chosen}"))
        );
    }
}

#[test]
fn a_turn_that_ends_with_a_no_goes_on_without_what_was_refused() {
    let bench = Bench::new();
    let stage = bench.stage(
        json!([["ask_or_stop"], [{"run": "echo right > answer"}]]),
        json!([{"name": "test", "command": "grep right answer", "timeout_seconds": 5}]),
    );
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "passed", "{report:#}");
    let prompts = bench.events_of("prompt.sending");
    assert_eq!(prompts.len(), 2);
    let second = prompts[1]["text"].as_str().unwrap();
    assert!(second.contains("nobody is here to allow it"), "{second}");
    assert_eq!(bench.events_of("session.creating").len(), 1);
    // What each of the two turns used counts.
    assert_eq!(bench.events_of("usage").len(), 2);
}

#[test]
fn an_agent_that_only_tries_the_same_again_comes_to_an_end() {
    let bench = Bench::new();
    let stage = bench.stage(json!(vec![["ask_or_stop"]; 10]), json!([]));
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "error", "{report:#}");
    assert_eq!(bench.events_of("prompt.sending").len(), 6);
}

#[test]
fn the_users_dirty_checkout_does_not_change() {
    let bench = Bench::new();
    let file = |name: &str| bench.repository().join(name);
    fs::write(file("greeting.txt"), "stashed\n").unwrap();
    bench.git(&["stash", "--quiet"]);
    fs::write(file("greeting.txt"), "staged\n").unwrap();
    bench.git(&["add", "."]);
    fs::write(file("greeting.txt"), "not staged\n").unwrap();
    fs::write(file("untracked.txt"), "mine\n").unwrap();
    let hook = file(".git/hooks/post-checkout");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\ntouch \"$(dirname \"$0\")/ran\"\n").unwrap();
    let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&hook, executable).unwrap();
    let before = snapshot(&bench.repository());

    // Everything here would reach the user's repository from a worktree of it.
    let work = "grep hello greeting.txt && echo agent > greeting.txt && git stash && git stash pop \
        && git branch -f main HEAD && git switch -c other && git commit -qam x && git tag t \
        && git config user.name agent && git gc -q && rm .git";
    let stage = bench.stage(
        json!([[{"run": work}]]),
        json!([{"name": "test", "command": "grep agent greeting.txt && test ! -e .git", "timeout_seconds": 5}]),
    );
    let report = bench.start(&stage);
    assert_eq!(report["outcome"], "passed", "{report}");
    assert!(bench.read("evidence/1/diff.patch").contains("+agent"));

    let after = snapshot(&bench.repository());
    assert!(before == after, "the checkout changed");
}

#[test]
fn a_run_needs_a_real_commit_and_a_folder_outside_the_repository() {
    let bench = Bench::new();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let start = |commit: &str, run_dir| {
        let mut stage = bench.stage(json!([[]]), json!([]));
        stage["commit"] = json!(commit);
        let stage = serde_json::from_value(stage).unwrap();
        let cancel = flab_runner::CancellationToken::new();
        runtime.block_on(flab_runner::start(stage, run_dir, cancel))
    };
    let before = snapshot(&bench.repository());
    let inside = bench.repository().join("runs/1");
    assert!(start("main", &inside).is_err());
    assert!(start("missing", &bench.run_dir()).is_err());
    assert!(!bench.run_dir().exists());
    assert_eq!(changed(&before, &snapshot(&bench.repository())), [""; 0]);
}
