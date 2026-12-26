//! What survives when a core ends, and what is said when something is missing.

use std::fs::{self, OpenOptions};

use serde_json::{Value, json};

use crate::bench::{Bench, approve, id, write};

fn cut(bench: &Bench, run: &str, file: &str, length: impl Fn(u64) -> u64) {
    let path = bench.run_dir(run).join(file);
    let file = OpenOptions::new().write(true).open(path).unwrap();
    file.set_len(length(file.metadata().unwrap().len()))
        .unwrap();
}

#[test]
fn a_run_goes_on_without_the_core_and_is_found_again() {
    let bench = Bench::held();
    let server = bench.serve();
    let new = json!({"product": "shop", "text": "Answer right"});
    let run = id(&server.post("/api/runs", &new));
    server.stop();
    assert!(flab_runner::run::has_runner(&bench.run_dir(&run)).unwrap());
    // Pressing Ctrl-C reaches a whole process group, so the runner has to lead another one.
    let record = fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    let events = record
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok());
    let mut started = events.filter(|event| event["type"] == "runner.started");
    let runner = started.next().unwrap()["runner_pid"].to_string();
    let about = fs::read_to_string(format!("/proc/{runner}/stat")).unwrap();
    let group = about
        .rsplit_once(") ")
        .unwrap()
        .1
        .split(' ')
        .nth(2)
        .unwrap();
    assert_eq!(group, runner);

    let server = bench.serve();
    let path = format!("/api/runs/{run}");
    assert_eq!(server.get(&path)["state"], "running");
    server.stop();
    bench.let_go();
    bench.wait_for(&run, "waiting");
    // The same runner did all of it.
    let record = fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    assert_eq!(record.matches("runner.started").count(), 1);

    let server = bench.serve();
    assert_eq!(server.get(&path)["question"]["id"], 1);
    server.post(
        &format!("{path}/answer"),
        &json!({"question": 1, "answer": "accept"}),
    );
    server.stop();
    assert_eq!(
        bench.wait_for(&run, "succeeded")["branch"]["name"],
        "flab/answer-right"
    );
}

#[test]
fn the_index_is_rebuilt_from_the_run_folders() {
    let bench = Bench::new(json!([[write("right")], [write("right")]]), approve(2));
    let first = bench.start();
    bench.wait_for(&first, "waiting");
    bench.flab(&["answer", &first, "accept"]);
    bench.wait_for(&first, "succeeded");
    let second = bench.start();
    bench.wait_for(&second, "waiting");

    let all = || {
        let server = bench.serve();
        let all = (server.get("/api/runs"), server.get("/api/work"));
        server.stop();
        all
    };
    let before = all();
    assert_eq!(before.0["runs"].as_array().unwrap().len(), 2);
    fs::remove_file(bench.data().join("flab.db")).unwrap();
    assert_eq!(all(), before);

    fs::remove_dir_all(bench.run_dir(&first)).unwrap();
    let runs = bench.flab_json(&["list"]);
    let runs = runs["runs"].as_array().unwrap();
    assert_eq!(runs.iter().map(id).collect::<Vec<_>>(), [second]);
}

#[test]
fn a_damaged_run_claims_nothing_extra() {
    let bench = Bench::simple();
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.flab(&["answer", &run, "accept"]);
    bench.wait_for(&run, "succeeded");
    let listed = || bench.flab_json(&["list"])["runs"][0].clone();
    assert_eq!(listed()["result"], "succeeded");

    // The index knew better, but the record doesn't say so any more.
    cut(&bench, &run, "events.jsonl", |length| length - 10);
    let damaged = listed();
    assert_eq!(damaged["state"], "unknown");
    assert_eq!(damaged.get("result"), None);
    assert_eq!(
        damaged["problems"],
        json!(["one line of the record can't be read"])
    );
    let text = bench.flab(&["show", &run]);
    assert!(
        text.contains("Problem: one line of the record can't be read"),
        "{text}"
    );
    assert!(!text.contains("succeeded"), "{text}");

    cut(&bench, &run, "run.json", |length| length / 2);
    let damaged = listed();
    assert_eq!(
        (&damaged["state"], &damaged["title"]),
        (&json!("unknown"), &json!("Answer right"))
    );
    assert!(
        damaged["problems"][0]
            .as_str()
            .unwrap()
            .contains("run.json")
    );
    cut(&bench, &run, "origin.json", |_| 0);
    let damaged = bench.flab_json(&["show", &run]);
    assert_eq!(damaged["state"], "unknown");
    assert_eq!(damaged["problems"].as_array().unwrap().len(), 2);
    bench.flab(&["list"]);
}

#[test]
fn a_run_without_a_runner_waits_until_someone_resumes_it() {
    let bench = Bench::new(json!([[write("right")]]), approve(2));
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.wait_until_gone(&run);
    // As if its runner had ended after the first stage.
    let record = fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    let end = record.find(r#""stage.finished""#).unwrap();
    let end = end + record[end..].find('\n').unwrap() + 1;
    cut(&bench, &run, "events.jsonl", |_| end as u64);

    // Evidence is never overwritten, so with this in the way a new runner gives up, sooner or later.
    bench.try_flab(&["resume", &run]);
    crate::bench::wait_until("the runner to give up", || {
        let problems = &bench.flab_json(&["show", &run])["problems"];
        problems[0]
            .as_str()
            .is_some_and(|problem| problem.contains("evidence/2/engine.log"))
    });
    bench.wait_until_gone(&run);
    fs::remove_dir_all(bench.run_dir(&run).join("evidence/2")).unwrap();
    cut(&bench, &run, "events.jsonl", |_| end as u64);

    let server = bench.serve();
    let path = format!("/api/runs/{run}");
    let stages = |run: &Value| run["visits"].as_array().unwrap().len();
    let unknown = server.get(&path);
    assert_eq!(
        (&unknown["state"], stages(&unknown)),
        (&json!("unknown"), 1)
    );
    let text = bench.flab(&["show", &run]);
    assert!(text.contains(&format!("flab resume {run}")), "{text}");
    server.post(&format!("{path}/resume"), &json!({}));
    assert_eq!(stages(&bench.wait_for(&run, "waiting")), 3);
}

#[test]
fn a_program_that_crashes_leaves_no_copy_of_its_memory() {
    let limit = json!([[{"run": "ulimit -c > answer; echo right >> answer"}]]);
    let bench = Bench::new(limit, approve(1));
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let diff = fs::read_to_string(bench.run_dir(&run).join("evidence/1/diff.patch")).unwrap();
    assert!(diff.contains("\n+0\n+right\n"), "{diff}");
}
