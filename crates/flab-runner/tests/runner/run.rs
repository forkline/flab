//! Whole runs with scripted engines.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Stdio;

use flab_runner::CancellationToken;
use flab_runner::run::{self, Request};
use serde_json::{Value, json};

use crate::bench::{Bench, Snapshot, report, snapshot, wait_until};

const FEATURE: &str = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
";
pub const BUILD_ONLY: &str = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: done, failed: build } }
";
pub const REVIEW_ONLY: &str = "
start: review
stages:
  review: { worker: reviewer, next: { approved: done, changes: stopped } }
";

/// A factory whose workers are scripted, and a run of it.
pub struct Line {
    pub bench: Bench,
    /// The arguments that define an engine for each worker.
    engines: Vec<String>,
}

impl Line {
    /// The builder and the reviewer each follow their own script, a list of turns.
    pub fn new(factory: &str, builder: Value, reviewer: Value) -> Self {
        let bench = Bench::new();
        let write = |name: &str, content: &str| {
            let path = bench.path(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        };
        write("factory/factory.yaml", &format!("name: line\n{factory}"));
        write(
            "product/product.yaml",
            "name: product\nrepositories: [example.com/product]\n\
             checks: { test: 'cat answer; grep -q right answer' }\n",
        );
        let mut engines = Vec::new();
        for (worker, mode, script) in [
            ("builder", "build", builder),
            ("reviewer", "plan", reviewer),
        ] {
            write(
                &format!("factory/workers/{worker}.md"),
                &format!(
                    "---\nengine: {worker}\nmodel: fake/{worker}\nmode: {mode}\n\
                     ---\nYou are the {worker}.\n"
                ),
            );
            let command = json!([
                env!("CARGO_BIN_EXE_fake-acp-agent"),
                bench.path(&format!("{worker}.json")),
                script.to_string(),
            ]);
            engines.push(format!("--engine={worker}={command}"));
        }
        Self { bench, engines }
    }

    /// Only checks, and no agent.
    fn checking(factory: &str, checks: &str) -> Self {
        let line = Self::new(factory, json!([]), json!([]));
        let product =
            format!("name: product\nrepositories: [example.com/product]\nchecks: {checks}\n");
        fs::write(line.bench.path("product/product.yaml"), product).unwrap();
        line
    }

    fn command(&self, verb: &str, args: &[&str]) -> std::process::Command {
        let mut command = self.bench.command(env!("CARGO_BIN_EXE_flab-runner"));
        command.args(["run", verb]).arg(self.bench.run_dir());
        command.args(args);
        command.stdin(Stdio::null()).stdout(Stdio::piped());
        command
    }

    pub fn start_command(&self) -> std::process::Command {
        let mut command = self.command("start", &["--work-item=Answer right"]);
        command.arg("--factory").arg(self.bench.path("factory"));
        command.arg("--product").arg(self.bench.path("product"));
        command.args(&self.engines);
        command
    }

    pub fn start(&self) -> Value {
        report(self.start_command().spawn().unwrap())
    }

    pub fn run(&self, verb: &str, args: &[&str]) -> Value {
        report(self.command(verb, args).spawn().unwrap())
    }

    /// What the runner says when it refuses.
    fn refusal(&self, mut command: std::process::Command) -> String {
        let output = command.stderr(Stdio::piped()).output().unwrap();
        assert!(!output.status.success());
        String::from_utf8(output.stderr).unwrap()
    }

    pub fn prompts(&self) -> Vec<String> {
        let prompts = self.bench.events_of("prompt.sending").into_iter();
        let prompts = prompts.map(|event| event["text"].as_str().unwrap().to_owned());
        prompts.collect()
    }

    /// Leaves the run as if its runner had died right after writing the first `count` events, with
    /// half of the next one.
    fn cut(&self, count: usize) {
        let events = self.bench.read("events.jsonl");
        let lines: Vec<_> = events.lines().filter(|line| !line.is_empty()).collect();
        let half = lines.get(count).map_or("", |line| &line[..line.len() / 2]);
        let left = format!("{}\n{half}", lines[..count].join("\n"));
        fs::write(self.bench.run_dir().join("events.jsonl"), left).unwrap();
        // An attempt is recorded before its folder is created.
        let attempts = self.bench.events_of("attempt.started").len();
        for entry in fs::read_dir(self.bench.run_dir().join("evidence")).unwrap() {
            let entry = entry.unwrap();
            let number: usize = entry.file_name().to_str().unwrap().parse().unwrap();
            if number > attempts {
                fs::remove_dir_all(entry.path()).unwrap();
            }
        }
    }

    /// The position after the nth event of a kind.
    fn after(&self, kind: &str, nth: usize) -> usize {
        let events = self.bench.events();
        let mut found = events.iter().enumerate();
        let mut found = found.by_ref().filter(|(_, event)| event["type"] == kind);
        found.nth(nth - 1).unwrap().0 + 1
    }
}

pub fn write(text: &str) -> Value {
    json!({"run": format!("echo {text} > answer")})
}

/// The stage and outcome of each visit.
pub fn path(report: &Value) -> Vec<String> {
    let visits = report["visits"].as_array().unwrap().iter();
    visits
        .map(|visit| {
            let outcome = visit["outcome"].as_str().unwrap_or("?");
            format!("{} {outcome}", visit["stage"].as_str().unwrap())
        })
        .collect()
}

fn approve() -> Value {
    json!([[{"say": "Looks good.\n\nOutcome: approved"}]])
}

#[test]
fn work_moves_through_the_stages_and_waits_for_a_person() {
    let builder = json!([[write("right"), {"say": "I wrote the answer."}]]);
    let line = Line::new(FEATURE, builder, approve());
    let waiting = line.start();

    assert_eq!(waiting["state"], "waiting", "{waiting:#}");
    assert_eq!(
        waiting["question"],
        json!({
            "id": 1, "about": "stage", "stage": "ship",
            "text": "Accept this change?", "options": ["accept", "reject"],
        })
    );
    assert_eq!(
        path(&waiting),
        ["build passed", "review approved", "ship ?"]
    );
    let tokens = |usage: &Value| usage["tokens"]["total"].clone();
    assert_eq!(tokens(&waiting["usage"]), 30);
    assert_eq!(tokens(&waiting["visits"][1]["usage"]), 15);
    assert_eq!(tokens(&waiting["visits"][2]["usage"]), 0);
    assert_eq!(line.run("show", &[]), waiting);
    // There is nothing to do before the answer.
    assert_eq!(line.run("resume", &[]), waiting);

    let prompts = line.prompts();
    assert_eq!(prompts.len(), 2);
    assert!(prompts[0].starts_with("You are the builder."));
    assert!(prompts[0].contains("Answer right"));
    // Its checks decide, so the builder isn't asked for an outcome.
    assert!(!prompts[0].contains("Outcome"), "{}", prompts[0]);
    for part in [
        "You are the reviewer.",
        "Answer right",
        "+right",
        "I wrote the answer.",
        "`test` passed.",
        "Outcome: approved\nOutcome: changes",
    ] {
        assert!(prompts[1].contains(part), "{part} is not in {}", prompts[1]);
    }

    let finished = line.run("answer", &["1", "accept"]);
    assert_eq!(finished["state"], "finished", "{finished:#}");
    assert_eq!(finished["result"], "succeeded");
    assert_eq!(path(&finished)[2], "ship accept");
    assert!(line.bench.read("evidence/2/diff.patch").contains("+right"));
}

#[test]
fn a_failed_check_goes_back_to_the_same_session() {
    let builder = json!([[write("wrong")], [write("right")]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let report = line.start();
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(path(&report), ["build failed", "build passed"]);
    assert_eq!(report["visits"][1]["visit"], 2);
    assert_eq!(report["visits"][1]["session"], "s1");
    assert_eq!(line.bench.events_of("session.loading").len(), 1);

    let feedback = &line.prompts()[1];
    assert!(feedback.starts_with("Your work came back."), "{feedback}");
    assert!(feedback.contains("`test` ended with exit code 1"));
    assert!(feedback.contains("<output>\nwrong\n</output>"));
    assert!(!feedback.contains("You are the builder."));
}

#[test]
fn a_reviewer_sends_work_back_and_looks_again_with_fresh_eyes() {
    let builder = json!([[write("right")], [write("right, really")]]);
    let reviewer = json!([
        [{"say": "It is too short.\nOutcome: changes"}],
        [{"say": "Outcome: approved"}],
    ]);
    let line = Line::new(FEATURE, builder, reviewer);
    let report = line.start();
    assert_eq!(
        path(&report),
        [
            "build passed",
            "review changes",
            "build passed",
            "review approved",
            "ship ?"
        ]
    );
    let session = |visit: usize| &report["visits"][visit]["session"];
    assert_eq!(session(0), session(2));
    assert_ne!(session(1), session(3));

    let prompts = line.prompts();
    assert!(prompts[2].contains("It is too short."), "{}", prompts[2]);
    assert!(prompts[3].contains("You are the reviewer."));
    assert!(prompts[3].contains("+right, really"));
    assert!(!prompts[3].contains("too short"), "{}", prompts[3]);
}

#[test]
fn only_the_first_answer_to_the_open_question_counts() {
    let builder = json!([[write("right")], [write("right again")]]);
    let reviewer = json!([[{"say": "Outcome: approved"}], [{"say": "Outcome: approved"}]]);
    let line = Line::new(FEATURE, builder, reviewer);
    line.start();
    let waiting = line.run("answer", &["1", "reject", "--message", "Say it again"]);
    assert_eq!(waiting["question"]["id"], 2, "{waiting:#}");
    let feedback = &line.prompts()[2];
    assert!(feedback.contains("They added: Say it again"), "{feedback}");

    let before = line.bench.read("events.jsonl");
    for (args, reason) in [
        (["1", "reject"], "question 1 is no longer open"),
        (["1", "accept"], "question 1 is no longer open"),
        (["3", "accept"], "there is no question 3"),
        (["2", "maybe"], "The options are accept, reject"),
    ] {
        let refusal = line.refusal(line.command("answer", &args));
        assert!(refusal.contains(reason), "{refusal}");
    }
    assert_eq!(line.bench.read("events.jsonl"), before);

    assert_eq!(line.run("answer", &["2", "accept"])["result"], "succeeded");
    let before = line.bench.read("events.jsonl");
    let refusal = line.refusal(line.command("answer", &["2", "accept"]));
    assert!(refusal.contains("no longer open"), "{refusal}");
    assert_eq!(line.bench.read("events.jsonl"), before);
}

#[test]
fn the_visit_limit_stops_a_loop_and_asks() {
    let wrong = json!([write("wrong")]);
    let builder = json!([wrong, wrong, wrong, wrong]);
    let line = Line::new(
        &format!("limits: {{ visits: 2 }}{BUILD_ONLY}"),
        builder,
        json!([]),
    );
    let waiting = line.start();
    assert_eq!(path(&waiting), ["build failed"; 2]);
    let question = &waiting["question"];
    assert_eq!(question["about"], json!({"limits": ["visits"]}));
    assert_eq!(question["options"], json!(["continue", "stop"]));

    assert_eq!(waiting["allowed"]["visits"], json!({"build": 2}));

    let waiting = line.run("answer", &["1", "continue", "--message", "Read the task"]);
    assert_eq!(waiting["allowed"]["visits"], json!({"build": 4}));
    assert_eq!(path(&waiting), ["build failed"; 4]);
    assert!(line.prompts()[2].contains("Read the task"));
    assert!(!line.prompts()[3].contains("Read the task"));

    let stopped = line.run("answer", &["2", "stop"]);
    assert_eq!(stopped["state"], "finished");
    assert_eq!(stopped["result"], "failed");
    let reason = stopped["reason"].as_str().unwrap();
    assert!(reason.contains("Stage `build` ran 4 times"), "{reason}");
}

#[test]
fn continue_gives_every_stage_as_much_again() {
    // Build fails twice and hits its limit of 2. Review has 0 visits.
    // "Continue" should give both build and review as much again (2 visits each).
    // After continue: build passes, review sends back, build passes, review sends back,
    // build passes, review tries to run a 3rd time and hits its limit.
    let wrong = json!([write("wrong")]);
    let right = json!([write("right")]);
    let builder = json!([wrong, wrong, right, right, right]);
    let reviewer = json!([
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: changes"}],
    ]);
    let line = Line::new(
        &format!("limits: {{ visits: 2 }}{FEATURE}"),
        builder,
        reviewer,
    );
    let waiting = line.start();
    // Build ran twice and hit its limit.
    assert_eq!(path(&waiting), ["build failed", "build failed"]);
    assert_eq!(waiting["question"]["about"], json!({"limits": ["visits"]}));
    assert_eq!(waiting["question"]["stage"], "build");
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(
        text.contains("every stage may run 2 more times"),
        "the question should say what continue does, with the real number: {text}"
    );

    // Continue: both build and review get 2 more visits.
    let waiting = line.run("answer", &["1", "continue"]);
    // Build passes (visit 3), review changes (visit 1), build passes (visit 4),
    // review changes (visit 2). Now build has 4 visits (allowed from 2), so it hits the limit.
    assert_eq!(
        path(&waiting),
        [
            "build failed",
            "build failed",
            "build passed",
            "review changes",
            "build passed",
            "review changes",
        ]
    );
    // The question is about build hitting its limit again.
    assert_eq!(waiting["question"]["stage"], "build", "{waiting:#}");
    assert_eq!(
        waiting["question"]["about"],
        json!({"limits": ["visits"]}),
        "{waiting:#}"
    );
    // But review also has a baseline now (2 visits). If we continue again, review can run
    // 2 more times from that point.
}

#[test]
fn continue_gives_review_a_baseline_too() {
    // After "continue" for build, review also gets a baseline: its visits so far.
    // Without it, review would have no baseline and hit its limit when trying to enter its
    // third visit (2 completed against an allowance of 0). With it, its baseline is 1, so
    // from there it may run 2 more times.
    const REVIEW_LOOPS: &str = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: done, changes: build } }
";
    let wrong = json!([write("wrong")]);
    let right = json!([write("right")]);
    // Build fails once, then passes three times. Review sends back twice, then approves.
    let builder = json!([wrong, right, right, right]);
    let reviewer = json!([
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: approved"}],
    ]);
    let line = Line::new(
        &format!("limits: {{ visits: 2 }}{REVIEW_LOOPS}"),
        builder,
        reviewer,
    );
    let waiting = line.start();
    // Build visit 1: wrong → failed → build
    // Build visit 2: right → passed → review
    // Review visit 1: changes → build
    // Build tries visit 3: limit reached (2 visits)
    assert_eq!(
        path(&waiting),
        ["build failed", "build passed", "review changes"]
    );
    assert_eq!(waiting["question"]["stage"], "build");

    // Continue: with the change, both build and review get baselines.
    // build baseline = 2, review baseline = 1.
    let waiting = line.run("answer", &["1", "continue"]);
    // Build visit 3: right → passed → review
    // Review visit 2: changes → build (with the change: entering it is 1-1=0 < 2, no limit;
    // without it, review had run once with an allowance of 0)
    // Build visit 4: right → passed → review
    // Entering review's third visit is 2-1=1 < 2, so it runs and approves. Without the
    // change, its allowance was still 0 and this would have been a second question (2-0 >= 2).
    assert_eq!(
        path(&waiting),
        [
            "build failed",
            "build passed",
            "review changes",
            "build passed",
            "review changes",
            "build passed",
            "review approved"
        ]
    );
    assert_eq!(waiting["state"], "finished");
    assert_eq!(waiting["result"], "succeeded");
}

#[test]
fn two_stages_near_their_limit_ask_once_per_round() {
    // When both build and review are near their limits, one round of work asks once (not twice),
    // because "continue" gives every stage as much again as it had.
    const TWO_STAGES: &str = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: done, changes: build } }
";
    let wrong = json!([write("wrong")]);
    let right = json!([write("right")]);
    // Build will fail once, then pass. Review will send back once, then approve.
    let builder = json!([wrong, right, right]);
    let reviewer = json!([
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: approved"}],
    ]);
    let line = Line::new(
        &format!("limits: {{ visits: 2 }}{TWO_STAGES}"),
        builder,
        reviewer,
    );

    // Round 1: build fails once, passes once, review sends back. Now both are at visit 1-2.
    let waiting = line.start();
    assert_eq!(
        path(&waiting),
        ["build failed", "build passed", "review changes"]
    );
    assert_eq!(waiting["question"]["stage"], "build");
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(
        text.contains("every stage may run 2 more times"),
        "the question names the real number: {text}"
    );

    // Continue: both stages get baselines. This is one question for the whole round.
    let waiting = line.run("answer", &["1", "continue"]);
    // Build visit 3 (baseline + 1), review visit 2 (baseline + 1). Review approves.
    assert_eq!(
        path(&waiting),
        [
            "build failed",
            "build passed",
            "review changes",
            "build passed",
            "review approved"
        ]
    );
    assert_eq!(waiting["result"], "succeeded");
}

#[test]
fn an_old_run_keeps_the_old_meaning_of_continue() {
    // A run recorded before the change to per-round visits has no marker for it in its
    // request. When a new runner takes over such a record, "continue" must again give as
    // much again only to the stage that was asked about — otherwise, replay would arrive
    // at steps different from those recorded.
    const REVIEW_LOOPS: &str = "
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: done, changes: build } }
";
    let wrong = json!([write("wrong")]);
    let right = json!([write("right")]);
    let builder = json!([wrong, right, right, right]);
    let reviewer = json!([
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: changes"}],
        [{"say": "Outcome: approved"}],
    ]);
    let line = Line::new(
        &format!("limits: {{ visits: 2 }}{REVIEW_LOOPS}"),
        builder,
        reviewer,
    );
    let waiting = line.start();
    assert_eq!(
        path(&waiting),
        ["build failed", "build passed", "review changes"]
    );
    assert_eq!(waiting["question"]["stage"], "build");

    // A new run records that its "continue" counts for every stage.
    let request: Value = serde_json::from_str(&line.bench.read("run.json")).unwrap();
    assert_eq!(request["continue_counts_all_stages"], json!(true));

    // But a record from before the change has no such field.
    let mut old = request;
    old.as_object_mut()
        .unwrap()
        .remove("continue_counts_all_stages");
    fs::write(
        line.bench.run_dir().join("run.json"),
        serde_json::to_vec_pretty(&old).unwrap(),
    )
    .unwrap();

    // A new runner replaying it treats "continue" the old way: only build gets more.
    let waiting = line.run("answer", &["1", "continue"]);
    // Review has no baseline, so its own question follows: the second one.
    assert_eq!(
        path(&waiting),
        [
            "build failed",
            "build passed",
            "review changes",
            "build passed",
            "review changes",
            "build passed"
        ]
    );
    assert_eq!(waiting["question"]["stage"], "review", "{waiting:#}");
    // The question states what continue does for this run: only the stage that was asked about.
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(
        text.contains("`review` may run 2 more times"),
        "the question says what continue does for this run: {text}"
    );
}

#[test]
fn the_token_limit_counts_what_earlier_runners_used() {
    let builder = json!([[write("right")], [write("right")]]);
    let reviewer = json!([[{"say": "Outcome: approved"}], [{"say": "Outcome: approved"}]]);
    let line = Line::new(
        &format!("limits: {{ tokens: 20 }}{FEATURE}"),
        builder,
        reviewer,
    );
    // Asking a person needs no tokens, so that question comes first.
    let waiting = line.start();
    assert_eq!(waiting["question"]["stage"], "ship");
    let waiting = line.run("answer", &["1", "reject"]);
    assert_eq!(waiting["question"]["about"], json!({"limits": ["tokens"]}));
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(text.contains("used 30 tokens and may use 20"), "{text}");
    assert_eq!(line.prompts().len(), 2);
    assert_eq!(waiting["allowed"]["tokens"], 20);

    let waiting = line.run("answer", &["2", "continue"]);
    assert_eq!(waiting["question"]["stage"], "ship", "{waiting:#}");
    assert_eq!(waiting["usage"]["tokens"]["total"], 60);
    // What was used when the person allowed more, and the limit again.
    assert_eq!(waiting["allowed"]["tokens"], 50);
}

#[test]
fn an_unknown_cost_asks_when_nothing_else_limits_spending() {
    let line = Line::new(
        &format!("limits: {{ cost: 1 USD }}{FEATURE}"),
        json!([[write("right"), {"cost": 0.0}]]),
        approve(),
    );
    let waiting = line.start();
    assert_eq!(path(&waiting), ["build passed"]);
    assert_eq!(waiting["question"]["about"], json!({"limits": ["cost"]}));
    assert_eq!(waiting["usage"]["cost"], json!(null));
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(text.contains("cost of the run is unknown"), "{text}");
    // Once accepted, it isn't asked again.
    let waiting = line.run("answer", &["1", "continue"]);
    assert_eq!(waiting["question"]["stage"], "ship", "{waiting:#}");

    let line = Line::new(
        &format!("limits: {{ cost: 1 USD, tokens: 1000 }}{FEATURE}"),
        json!([[write("right")]]),
        approve(),
    );
    assert_eq!(line.start()["question"]["stage"], "ship");
}

#[test]
fn the_cost_of_every_session_counts() {
    // An engine reports the cost of the whole session, so the builder's two turns cost 0.3.
    let builder = json!([
        [write("wrong"), {"cost": 0.2}],
        [write("right"), {"cost": 0.3}],
        [write("right"), {"cost": 0.4}],
    ]);
    let reviewer = json!([[{"cost": 0.1}, {"say": "Outcome: changes"}]]);
    let line = Line::new(
        &format!("limits: {{ cost: 0.4 USD }}{FEATURE}"),
        builder,
        reviewer,
    );
    let waiting = line.start();
    assert_eq!(
        path(&waiting),
        ["build failed", "build passed", "review changes"]
    );
    assert_eq!(
        waiting["usage"]["cost"],
        json!({"amount": 0.4, "currency": "USD"})
    );
    let visits = waiting["visits"].as_array().unwrap().iter();
    let costs: Vec<_> = visits
        .map(|visit| &visit["usage"]["cost"]["amount"])
        .collect();
    assert_eq!(costs, [0.2, 0.1, 0.1]);
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(
        text.contains("cost 0.40 USD and may cost 0.40 USD"),
        "{text}"
    );
}

#[test]
fn a_worker_without_a_valid_outcome_is_reminded_once() {
    let reviewer = json!([
        [{"say": "The name is wrong. I would answer changes."}],
        [{"say": "Outcome: changes"}],
    ]);
    let line = Line::new(
        FEATURE,
        json!([[write("right")], [write("right")]]),
        reviewer,
    );
    let report = line.start();
    assert_eq!(path(&report)[1], "review changes", "{report:#}");
    assert_eq!(report["visits"][1]["attempts"], json!([2, 3]));
    let prompts = line.prompts();
    assert!(prompts[2].contains("didn't end with a valid outcome"));
    assert!(prompts[2].contains("Outcome: approved\nOutcome: changes"));
    // The builder still gets what the reviewer said first.
    assert!(prompts[3].contains("The name is wrong."), "{}", prompts[3]);
}

#[test]
fn flab_never_guesses_an_outcome() {
    let vague = json!([{"say": "approved"}]);
    let reviewer = json!([vague, vague, [{"say": "Outcome: approved"}]]);
    let line = Line::new(REVIEW_ONLY, json!([]), reviewer);
    let waiting = line.start();
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    assert_eq!(waiting["question"]["options"], json!(["retry", "stop"]));
    assert_eq!(path(&waiting), ["review ?"]);
    assert_eq!(line.run("answer", &["1", "retry"])["result"], "succeeded");
}

#[test]
fn a_broken_engine_is_not_an_outcome() {
    let builder = json!([[write("half"), {"exit": 7}], [write("right")]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let waiting = line.start();
    assert_eq!(path(&waiting), ["build ?"]);
    assert_eq!(waiting["question"]["about"], "trouble");
    assert_eq!(waiting["unknown"], json!(["the engine's turn"]));
    assert_eq!(waiting["usage"]["incomplete"], true);

    let report = line.run("answer", &["1", "retry"]);
    assert_eq!(report["result"], "succeeded", "{report:#}");
    // It is the same visit, in the same session.
    assert_eq!(path(&report), ["build passed"]);
    assert_eq!(line.bench.events_of("session.loading").len(), 1);
}

#[test]
fn a_command_decides_by_its_exit_code() {
    let factory = "
start: build
stages:
  build: { worker: builder, next: verify }
  verify: { run: 'echo checked; touch new.txt; grep -q right answer', next: { passed: publish, failed: build } }
  publish: { run: 'exit 3', next: done }
";
    let builder = json!([[write("wrong")], [write("right")]]);
    let line = Line::new(factory, builder, json!([]));
    let report = line.start();
    assert_eq!(
        path(&report),
        [
            "build finished",
            "verify failed",
            "build finished",
            "verify passed",
            "publish failed"
        ]
    );
    assert_eq!(report["result"], "failed");
    assert_eq!(report["reason"], "stage `publish` ended with `failed`");
    assert!(line.prompts()[1].contains("<output>\nchecked\n</output>"));
    assert_eq!(line.bench.read("evidence/2/check-verify.log"), "checked\n");
    assert!(line.bench.read("evidence/2/diff.patch").contains("new.txt"));
}

const ONLY_CHECKS: &str = "
start: check
stages:
  check: { checks: [test, lint], next: done }
";

#[test]
fn checks_decide_without_an_agent_and_leave_nothing() {
    let checks =
        "{ test: 'cat greeting.txt; echo x > left; echo y > greeting.txt', lint: 'exit 0' }";
    let line = Line::checking(ONLY_CHECKS, checks);
    let before = snapshot(&line.bench.repository());
    let report = line.start();
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(path(&report), ["check passed"]);
    assert_eq!(report["visits"][0]["checks"][1]["name"], "lint");
    assert!(
        line.bench
            .read("evidence/1/check-test.log")
            .contains("hello")
    );
    // What a check wrote is no change of anybody, so it is no result.
    assert_eq!(report["branch"], Value::Null);
    assert_eq!(changed(&line, &before), [""; 0]);
    assert!(line.prompts().is_empty());

    // Every one of them runs, also after one that fails.
    let line = Line::checking(ONLY_CHECKS, "{ test: 'exit 3', lint: 'echo looked' }");
    let report = line.start();
    assert_eq!(report["result"], "failed", "{report:#}");
    assert_eq!(report["reason"], "stage `check` ended with `failed`");
    assert_eq!(line.bench.read("evidence/1/check-lint.log"), "looked\n");
}

#[test]
fn a_check_without_an_exit_code_neither_passed_nor_failed() {
    let line = Line::checking(ONLY_CHECKS, "{ test: 'exec sleep 60', lint: 'exit 0' }");
    let mut start = line.start_command();
    start.arg("--command-timeout=1");
    let waiting = report(start.spawn().unwrap());
    assert_eq!(path(&waiting), ["check ?"], "{waiting:#}");
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(text.contains("check test took more than 1 s"), "{text}");
    let stopped = line.run("answer", &["1", "stop"]);
    assert_eq!(stopped["result"], "failed");
    assert_eq!(path(&stopped), ["check ?"]);

    let line = Line::checking(ONLY_CHECKS, "{ test: 'kill -KILL $$', lint: 'exit 0' }");
    let waiting = line.start();
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(text.contains("a signal ended check test"), "{text}");

    // One that says no is enough to know.
    let line = Line::checking(ONLY_CHECKS, "{ test: 'exec sleep 60', lint: 'exit 1' }");
    let mut start = line.start_command();
    start.arg("--command-timeout=1");
    assert_eq!(path(&report(start.spawn().unwrap())), ["check failed"]);
}

#[test]
fn interrupted_checks_are_not_repeated_without_asking() {
    let line = Line::checking(ONLY_CHECKS, "{ test: 'echo x >> ../ran', lint: 'exit 0' }");
    assert_eq!(line.start()["result"], "succeeded");
    line.cut(line.after("check.starting", 1));
    let waiting = line.run("resume", &[]);
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(text.contains("interrupted"), "{text}");
    assert_eq!(line.bench.read("ran"), "x\n");
    assert_eq!(line.run("answer", &["1", "retry"])["result"], "succeeded");
    assert_eq!(line.bench.read("ran"), "x\nx\n");
}

#[test]
fn checks_that_run_again_begin_with_the_commit_and_not_with_what_they_left() {
    // The first time it changes a file of the commit, and leaves one that makes it pass.
    let checks = "{ test: 'test -e left && exit 0; echo x > left; kill -KILL $$', lint: 'exit 0' }";
    let line = Line::checking(ONLY_CHECKS, checks);
    assert_eq!(path(&line.start()), ["check ?"]);
    let again = line.run("answer", &["1", "retry"]);
    assert_eq!(path(&again), ["check ?"], "{again:#}");

    // Also in a factory that comes back to them.
    let factory = "
start: check
stages:
  check: { checks: [test], next: { passed: done, failed: again } }
  again: { ask: Again?, next: { yes: check, no: stopped } }
";
    let line = Line::checking(
        factory,
        "{ test: 'test -e left && exit 0; echo x > left; exit 1' }",
    );
    line.start();
    let again = line.run("answer", &["1", "yes"]);
    assert_eq!(
        path(&again),
        ["check failed", "again yes", "check failed", "again ?"]
    );
}

#[test]
fn a_worker_after_checks_hears_how_they_ended() {
    let factory = "
start: check
stages:
  check: { checks: [test], next: { passed: stopped, failed: review } }
  review: { worker: reviewer, next: { approved: done, changes: stopped } }
";
    let line = Line::new(factory, json!([]), approve());
    let report = line.start();
    assert_eq!(path(&report), ["check failed", "review approved"]);
    let prompt = &line.prompts()[0];
    for part in [
        "Stage `check` ended with `failed`.",
        "`test` ended with exit code",
    ] {
        assert!(prompt.contains(part), "{part} is not in {prompt}");
    }
}

#[test]
fn the_time_limit_stops_a_turn_and_waiting_is_free() {
    // The turn that hangs takes all of this. The one after it has to start an engine, work and be
    // checked within the same time, also on a busy computer.
    let line = Line::new(
        &format!("limits: {{ time: 10s }}{BUILD_ONLY}"),
        json!([["hang"], [write("right")]]),
        json!([]),
    );
    let waiting = line.start();
    assert_eq!(waiting["question"]["about"], json!({"limits": ["time"]}));
    assert_eq!(path(&waiting), ["build ?"]);
    let report = line.run("answer", &["1", "continue"]);
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(path(&report), ["build passed"]);
}

#[test]
fn a_new_runner_goes_on_where_the_record_stops() {
    let builder = json!([[write("right")]]);
    let reviewer = json!([[{"say": "Outcome: approved"}], [{"say": "Outcome: approved"}]]);

    // Between two stages: the next one starts, and the finished one isn't repeated.
    let line = Line::new(FEATURE, builder.clone(), reviewer.clone());
    line.start();
    line.cut(line.after("stage.finished", 1));
    let report = line.run("show", &[]);
    assert_eq!(report["state"], "unknown", "{report:#}");
    assert_eq!(report["unknown"], json!([]));
    let report = line.run("resume", &[]);
    assert_eq!(path(&report), ["build passed", "review approved", "ship ?"]);
    assert_eq!(line.prompts().len(), 2);

    // During a turn: its result is unknown, and the same session continues.
    let line = Line::new(FEATURE, builder, reviewer);
    line.start();
    line.cut(line.after("prompt.sending", 2));
    let report = line.run("show", &[]);
    assert_eq!(report["state"], "unknown");
    assert_eq!(report["unknown"], json!(["the engine's turn"]));
    assert_eq!(report["usage"]["incomplete"], true);
    assert_eq!(path(&report), ["build passed", "review ?"]);
    let report = line.run("resume", &[]);
    assert_eq!(path(&report), ["build passed", "review approved", "ship ?"]);
    assert_eq!(report["visits"][1]["attempts"], json!([2, 3]));
    assert_eq!(line.bench.events_of("session.loading").len(), 1);
    let prompts = line.prompts();
    assert_eq!(prompts.len(), 3);
    assert!(prompts[2].starts_with("The previous attempt was interrupted."));
}

#[test]
fn an_interrupted_command_is_not_repeated_without_asking() {
    let factory = "
start: publish
stages:
  publish: { run: 'echo x >> ../published', next: done }
";
    let line = Line::new(factory, json!([]), json!([]));
    assert_eq!(line.start()["result"], "succeeded");
    line.cut(line.after("check.starting", 1));
    let report = line.run("show", &[]);
    assert_eq!(report["state"], "unknown");
    assert_eq!(report["unknown"], json!(["check: publish"]));

    let waiting = line.run("resume", &[]);
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    assert_eq!(line.bench.read("published"), "x\n");
    assert_eq!(line.run("answer", &["1", "retry"])["result"], "succeeded");
    assert_eq!(line.bench.read("published"), "x\nx\n");
}

#[test]
fn a_record_cut_after_any_event_claims_nothing_extra() {
    let builder = json!([[write("wrong")], [write("right")]]);
    let line = Line::new(FEATURE, builder, approve());
    line.start();
    line.run("answer", &["1", "accept"]);
    let events = line.bench.events();
    for count in (0..events.len()).rev() {
        line.cut(count);
        let report = serde_json::to_value(run::inspect(&line.bench.run_dir()).unwrap()).unwrap();
        let started = events[..count]
            .iter()
            .any(|event| event["type"] == "stage.started");
        let last = count.checked_sub(1).map(|last| &events[last]["type"]);
        let expected = if last.is_some_and(|last| last == "question.asked") {
            "waiting"
        } else if started {
            "unknown"
        } else {
            "queued"
        };
        // The runner that delivers the answer records itself after it.
        assert_eq!(report["state"], expected, "after {count} events: {last:?}");
        let finished = events[..count].iter();
        let finished = finished
            .filter(|event| event["type"] == "stage.finished")
            .count();
        let outcomes = path(&report);
        let outcomes = outcomes
            .iter()
            .filter(|visit| !visit.ends_with('?'))
            .count();
        assert_eq!(outcomes, finished);
    }
}

#[test]
fn a_run_can_be_cancelled_while_it_works() {
    let builder = json!([[{"run": "touch started"}, "hang"]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let runner = line.start_command().spawn().unwrap();
    let started = line.bench.run_dir().join("worktree/started");
    wait_until("the turn to start", || started.exists());
    assert_eq!(line.run("show", &[])["state"], "running");

    let cancelled = line.run("cancel", &[]);
    assert_eq!(cancelled["state"], "finished");
    assert_eq!(cancelled["result"], "cancelled");
    assert_eq!(report(runner), cancelled);
    assert!(line.bench.read("evidence/1/diff.patch").contains("started"));
    assert_eq!(line.run("resume", &[]), cancelled);
}

#[test]
fn a_waiting_run_can_be_cancelled_and_a_finished_one_stays_as_it_is() {
    let line = Line::new(FEATURE, json!([[write("right")]]), approve());
    line.start();
    assert_eq!(line.run("cancel", &[])["result"], "cancelled");
    let refusal = line.refusal(line.command("answer", &["1", "accept"]));
    assert!(refusal.contains("no longer open"), "{refusal}");

    let line = Line::new(BUILD_ONLY, json!([[write("right")]]), json!([]));
    let finished = line.start();
    assert_eq!(line.run("cancel", &[]), finished);
}

#[test]
fn stopping_the_runner_does_not_end_the_run() {
    let builder = json!([[{"run": "touch started"}, "hang"], [write("right")]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let run_dir = line.bench.run_dir();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let report = runtime.block_on(async {
        let request = request(&line.bench.path("factory"), &line);
        let queued = run::create(request, &run_dir).await.unwrap();
        assert_eq!(queued.state, run::State::Queued);

        let context = run::Context {
            shutdown: CancellationToken::new(),
            server: None,
        };
        let started = run_dir.join("worktree/started");
        let stop = async {
            while !started.exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            context.shutdown.cancel();
        };
        let (report, ()) = tokio::join!(run::resume(&run_dir, None, &context), stop);
        report.unwrap()
    });
    assert_eq!(report.state, run::State::Unknown);
    let report = line.run("resume", &[]);
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(line.bench.events_of("session.loading").len(), 1);
}

#[test]
fn a_run_that_could_not_finish_does_not_start() {
    let line = Line::new(FEATURE, json!([]), json!([]));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factories");
    for (factory, problem) in [
        (
            "feature",
            "stage `build` needs the check `lint`, which the product doesn't define",
        ),
        ("feature", "stage `review` needs the engine `opencode`"),
        (
            "migrate",
            "stage `migrate` needs a foreman, which Flab can't run yet",
        ),
    ] {
        let request = request(&examples.join(factory), &line);
        let error = runtime.block_on(run::create(request, &line.bench.run_dir()));
        let error = error.unwrap_err().to_string();
        assert!(error.contains(problem), "{error}");
        assert!(!line.bench.run_dir().exists());
    }
}

fn request(factory: &Path, line: &Line) -> Request {
    let engines = line.engines.iter().map(|argument| {
        let (name, command) = argument["--engine=".len()..].split_once('=').unwrap();
        (name.to_owned(), serde_json::from_str(command).unwrap())
    });
    Request {
        prepare: None,
        factory: flab_factory::Factory::load(factory).unwrap(),
        checks: flab_factory::Product::load(&line.bench.path("product"))
            .unwrap()
            .checks,
        repository: line.bench.repository(),
        commit: "main".into(),
        work_item: "Answer right".into(),
        goal: None,
        notes: None,
        engines: engines.collect(),
        turn_timeout_seconds: 20,
        command_timeout_seconds: 20,
        allowed_commands: Vec::new(),
        continue_counts_all_stages: true,
        is_fetched: false,
    }
}

#[test]
fn a_worker_works_in_its_mode() {
    let line = Line::new(FEATURE, json!([[write("right")]]), approve());
    line.start();
    let modes = line.bench.events_of("mode.set");
    let modes: Vec<_> = modes.iter().map(|event| &event["mode"]).collect();
    assert_eq!(modes, ["build", "plan"]);

    let line = Line::new(REVIEW_ONLY, json!([]), json!([]));
    let worker = line.bench.path("factory/workers/reviewer.md");
    let settings = fs::read_to_string(&worker).unwrap();
    fs::write(worker, settings.replace("plan", "careful")).unwrap();
    let waiting = line.start();
    assert_eq!(waiting["question"]["about"], "trouble");
    let text = waiting["question"]["text"].as_str().unwrap();
    assert!(
        text.contains("this engine has no mode `careful`: it has build, plan"),
        "{text}"
    );
    assert!(line.prompts().is_empty());
}

/// What differs in the user's repository, apart from new objects. Git also updates the time of an
/// object that it would otherwise write again.
fn changed(line: &Line, before: &Snapshot) -> Vec<String> {
    let after = snapshot(&line.bench.repository());
    let paths: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let paths = paths.into_iter().filter_map(|path| {
        let name = path.strip_prefix(line.bench.repository()).unwrap();
        let same = if name.starts_with(".git/objects") {
            let old = before.get(path);
            old.is_none_or(|old| after.get(path).is_some_and(|new| new.0 == old.0))
        } else {
            before.get(path) == after.get(path)
        };
        (!same).then(|| name.to_str().unwrap().to_owned())
    });
    paths.collect()
}

#[test]
fn the_result_is_a_new_branch_and_nothing_else_changes() {
    let builder = json!([[write("right"), {"run": "git add . && git commit -qm Agent"}, write("right, again")]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let file = |name: &str| line.bench.repository().join(name);
    fs::write(file("greeting.txt"), "stashed\n").unwrap();
    line.bench.git(&["stash", "--quiet"]);
    fs::write(file("greeting.txt"), "staged\n").unwrap();
    line.bench.git(&["add", "."]);
    fs::write(file("greeting.txt"), "not staged\n").unwrap();
    fs::write(file("untracked.txt"), "mine\n").unwrap();
    for hook in ["reference-transaction", "post-commit", "pre-commit"] {
        let hook = file(".git/hooks").join(hook);
        fs::create_dir_all(hook.parent().unwrap()).unwrap();
        fs::write(&hook, "#!/bin/sh\ntouch \"$0.ran\"\n").unwrap();
        let executable = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        fs::set_permissions(&hook, executable).unwrap();
    }
    let before = snapshot(&line.bench.repository());

    let report = line.start();
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(report["branch"]["name"], "flab/answer-right");
    assert_eq!(
        changed(&line, &before),
        [
            ".git/refs/heads",
            ".git/refs/heads/flab",
            ".git/refs/heads/flab/answer-right",
        ]
    );

    let log = ["log", "--format=%an <%ae> %s", "main..flab/answer-right"];
    let person = "Someone <someone@example.com>";
    assert_eq!(
        line.bench.ask_git(&log),
        format!("{person} Answer right\n{person} Agent")
    );
    assert_eq!(
        line.bench.ask_git(&["show", "flab/answer-right:answer"]),
        "right, again"
    );
    let commit = line.bench.ask_git(&["rev-parse", "flab/answer-right"]);
    assert_eq!(report["branch"]["commit"], commit);
    line.bench.git(&["fsck", "--strict", "--no-dangling"]);
}

/// A private repository with a commit that the user's doesn't have, as Flab makes one of a branch.
fn fetched(line: &Line) -> (std::path::PathBuf, String) {
    let at = line.bench.path("their.git");
    let git = |args: &[&str]| {
        let mut command = line.bench.command("git");
        let output = command.arg("-C").arg(&at).args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    fs::create_dir(&at).unwrap();
    let source = line.bench.repository();
    git(&[
        "clone",
        "-q",
        "--bare",
        "--shared",
        source.to_str().unwrap(),
        ".",
    ]);
    fs::write(line.bench.path("theirs"), "right, by robin\n").unwrap();
    let blob = git(&["hash-object", "-w", "../theirs"]);
    let index = line.bench.path("their.index");
    let staged = |args: &[&str]| {
        let mut command = line.bench.command("git");
        command.arg("-C").arg(&at).args(args);
        let output = command.env("GIT_INDEX_FILE", &index).output().unwrap();
        assert!(output.status.success(), "{args:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    staged(&["read-tree", "main"]);
    let entry = format!("100644,{blob},answer");
    staged(&["update-index", "--add", "--cacheinfo", &entry]);
    let tree = staged(&["write-tree"]);
    let commit = git(&["commit-tree", &tree, "-p", "main", "-m", "Theirs"]);
    (at, commit)
}

/// Creates a run that begins at such a commit, and returns it.
fn create_fetched(line: &Line) -> String {
    let (at, commit) = fetched(line);
    let mut wanted = request(&line.bench.path("factory"), line);
    wanted.commit.clone_from(&commit);
    let run_dir = line.bench.run_dir();
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let created = runtime.block_on(run::create_from(wanted, &run_dir, Some(&at)));
    created.unwrap();
    // It is a part of the run now.
    assert!(!at.exists());
    commit
}

#[test]
fn a_commit_from_elsewhere_is_worked_on_and_the_repository_does_not_get_it() {
    let line = Line::new(ONLY_CHECKS, json!([]), json!([]));
    let checks = "{ test: 'grep -q robin answer', lint: 'exit 0' }";
    let product = format!("name: product\nrepositories: [a]\nchecks: {checks}\n");
    fs::write(line.bench.path("product/product.yaml"), product).unwrap();
    let before = snapshot(&line.bench.repository());
    let commit = create_fetched(&line);
    let report = line.run("resume", &[]);
    assert_eq!(report["result"], "succeeded", "{report:#}");
    assert_eq!(snapshot(&line.bench.repository()), before);
    let mut known = line.bench.command("git");
    known.arg("-C").arg(line.bench.repository());
    known
        .args(["cat-file", "-e", &commit])
        .stderr(Stdio::null());
    assert!(!known.status().unwrap().success());
}

#[test]
fn work_on_a_commit_from_elsewhere_leaves_a_branch_with_all_that_it_needs() {
    let builder = json!([[write("right, too")]]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let commit = create_fetched(&line);
    let report = line.run("resume", &[]);
    assert_eq!(report["branch"]["name"], "flab/answer-right", "{report:#}");
    let parent = line.bench.ask_git(&["rev-parse", "flab/answer-right^"]);
    assert_eq!(parent, commit);
    line.bench.git(&["fsck", "--strict", "--no-dangling"]);
}

#[test]
fn a_branch_that_exists_is_left_alone() {
    let line = Line::new(BUILD_ONLY, json!([[write("right")]]), json!([]));
    line.bench.git(&["branch", "flab/answer-right"]);
    line.bench.git(&["branch", "flab/answer-right-2/mine"]);
    let main = line.bench.ask_git(&["rev-parse", "main"]);
    assert_eq!(line.start()["branch"]["name"], "flab/answer-right-3");
    let branch = line.bench.ask_git(&["rev-parse", "flab/answer-right"]);
    assert_eq!(branch, main);
}

#[test]
fn a_restart_does_not_create_a_second_branch() {
    let line = Line::new(BUILD_ONLY, json!([[write("right")]]), json!([]));
    let finished = line.start();
    // The branch was created, but nobody got to record it.
    line.cut(line.after("branch.creating", 1));
    let report = line.run("show", &[]);
    assert_eq!(report["state"], "unknown");
    assert_eq!(report["branch"], json!(null));
    assert_eq!(report["unknown"], json!(["branch: flab/answer-right"]));
    assert_eq!(line.run("resume", &[])["branch"], finished["branch"]);

    // The branch was never created.
    line.cut(line.after("branch.creating", 1));
    line.bench
        .git(&["branch", "-D", "--quiet", "flab/answer-right"]);
    assert_eq!(line.run("resume", &[])["branch"], finished["branch"]);
    let branches = line.bench.ask_git(&["branch", "--list", "flab/*"]);
    assert_eq!(branches, "flab/answer-right");
}

#[test]
fn a_branch_that_cannot_be_created_asks() {
    let line = Line::new(BUILD_ONLY, json!([[write("right")]]), json!([]));
    // In git, `flab` and `flab/answer-right` can't both exist.
    line.bench.git(&["branch", "flab"]);
    let waiting = line.start();
    assert_eq!(path(&waiting), ["build passed"]);
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    line.bench.git(&["branch", "-D", "--quiet", "flab"]);
    let report = line.run("answer", &["1", "retry"]);
    assert_eq!(report["branch"]["name"], "flab/answer-right");
    assert_eq!(report["result"], "succeeded");
}

#[test]
fn only_a_successful_change_leaves_a_branch() {
    let changes = json!([[write("something"), {"say": "Outcome: changes"}]]);
    let line = Line::new(REVIEW_ONLY, json!([]), changes);
    let failed = line.start();
    assert_eq!(failed["result"], "failed");
    assert!(
        line.bench
            .read("evidence/1/diff.patch")
            .contains("+something")
    );
    assert_eq!(failed["branch"], json!(null));

    let line = Line::new(REVIEW_ONLY, json!([]), approve());
    let nothing = line.start();
    assert_eq!(nothing["result"], "succeeded");
    assert_eq!(nothing["branch"], json!(null));
    assert_eq!(line.bench.ask_git(&["branch", "--list", "flab/*"]), "");
}

/// A branch would get only a link to such a repository, and the checks and a reviewer would have
/// judged files that it doesn't have.
#[test]
fn a_repository_that_the_agent_made_inside_the_copy_never_becomes_a_branch() {
    let inner = "git init -q inner && cd inner && echo work > made.txt && git add . \
                 && git -c user.name=a -c user.email=a@example.com commit -qm inner";
    let worktree = "git worktree add -q --detach wt && echo more > wt/also.txt";
    let builder = json!([[write("right"), {"run": inner}, {"run": worktree}], []]);
    let line = Line::new(BUILD_ONLY, builder, json!([]));
    let waiting = line.start();

    assert_eq!(waiting["result"], json!(null), "{waiting:#}");
    assert_eq!(waiting["question"]["about"], "trouble", "{waiting:#}");
    let text = waiting["question"]["text"].as_str().unwrap();
    let copy = line.bench.run_dir().join("worktree");
    assert!(
        text.contains("\"inner\" is a repository of its own"),
        "{text}"
    );
    assert!(text.contains(copy.to_str().unwrap()), "{text}");
    assert_eq!(line.bench.ask_git(&["branch", "--list", "flab/*"]), "");
    // No check ran on files that no branch would have, and nothing was saved for a reviewer.
    assert!(line.bench.events_of("check.starting").is_empty());
    assert!(line.bench.events_of("diff.saved").is_empty());

    // The person keeps the files: without their `.git`, they are part of the result.
    fs::remove_dir_all(copy.join("inner/.git")).unwrap();
    fs::remove_file(copy.join("wt/.git")).unwrap();
    let report = line.run("answer", &["1", "retry"]);
    assert_eq!(report["result"], "succeeded", "{report:#}");
    let tree = line.bench.ask_git(&["ls-tree", "-r", "flab/answer-right"]);
    assert!(!tree.contains("160000"), "{tree}");
    assert!(
        tree.contains("inner/made.txt") && tree.contains("wt/also.txt"),
        "{tree}"
    );
}
