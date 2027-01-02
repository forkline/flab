//! Each test makes one mistake in a copy of the examples and expects exactly the problems it
//! causes, so a mistake that sets off unrelated complaints fails too.

use std::{fs, path::Path};

use flab_factory::{FINISHED, Factory, Route, Target, check};
use tempfile::TempDir;

const FEATURE: &str = "factories/feature/factory.yaml";
const MIGRATE: &str = "factories/migrate/factory.yaml";
const BUILDER: &str = "factories/feature/workers/builder.md";
const BILLING: &str = "products/billing/product.yaml";

/// A copy of the examples to make mistakes in.
struct Repository(TempDir);

impl Repository {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        copy(&examples, folder.path());
        Self(folder)
    }

    fn write(self, file: &str, content: &str) -> Self {
        let path = self.0.path().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
        self
    }

    fn replace(self, file: &str, from: &str, to: &str) -> Self {
        let content = fs::read_to_string(self.0.path().join(file)).unwrap();
        assert!(content.contains(from), "{file} doesn't contain {from:?}");
        self.write(file, &content.replacen(from, to, 1))
    }

    fn factory(&self, name: &str) -> Factory {
        Factory::load(&self.0.path().join("factories").join(name)).unwrap()
    }

    /// Expects these problems, each as `file:line: message` and a part of the fix.
    #[track_caller]
    fn expect(&self, expected: &[(&str, &str)]) {
        let problems: Vec<_> = check(self.0.path())
            .problems
            .into_iter()
            .map(|mut problem| {
                problem.file = problem.file.strip_prefix(self.0.path()).unwrap().into();
                problem.to_string()
            })
            .collect();
        let all = problems.join("\n");
        assert_eq!(problems.len(), expected.len(), "{all}");
        for (problem, (message, fix)) in problems.iter().zip(expected) {
            let (actual, actual_fix) = problem.split_once("\n  ").unwrap();
            assert_eq!(actual, *message);
            assert!(actual_fix.contains(fix), "{actual_fix:?} lacks {fix:?}");
        }
    }
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Replaces `from` with `to` in `file` and expects one problem there.
#[track_caller]
fn mistake(file: &str, from: &str, to: &str, message: &str, fix: &str) {
    Repository::new()
        .replace(file, from, to)
        .expect(&[(&format!("{file}:{message}"), fix)]);
}

#[test]
fn yaml() {
    mistake(
        FEATURE,
        "[test, lint]",
        "[test, lint",
        "9: This isn't valid YAML: illegal placement of ':' indicator.",
        "brackets",
    );
    mistake(
        FEATURE,
        "Accept this change?",
        "Ready: accept?",
        "14: This isn't valid YAML: mapping values are not allowed in this context.",
        "quotes",
    );
    mistake(
        FEATURE,
        "start: build",
        "start: &first build\nstart: build",
        "5: `start` is here twice. The first one is on line 4.",
        "Keep one",
    );
    mistake(
        FEATURE,
        "start: build",
        "start: !stage build",
        "4: This uses a YAML tag (`!stage`), which Flab doesn't support.",
        "Remove",
    );
    mistake(
        FEATURE,
        "reject: build }",
        "reject: build }\n---\nmore: 1",
        "17: This file has a second YAML document.",
        "Remove",
    );
    let deep = format!("start:\n  {}", "- ".repeat(100_000));
    mistake(
        FEATURE,
        "start: build",
        &deep,
        "5: This isn't valid YAML: it is nested too deeply.",
        "Check",
    );
    Repository::new()
        .replace(FEATURE, "worker: builder", "worker: &who builder")
        .replace(FEATURE, "worker: reviewer", "worker: *who")
        .expect(&[(
            "factories/feature/factory.yaml:11: This uses a YAML alias (`*name`), which Flab doesn't support.",
            "Write the value out",
        )]);
    Repository::new().write(FEATURE, "# nothing\n").expect(&[(
        "factories/feature/factory.yaml:1: There is nothing here.",
        "Add",
    )]);
}

#[test]
fn fields() {
    mistake(
        FEATURE,
        "checks:",
        "cheks:",
        "8: `cheks` isn't a field of stage `build`.",
        "Did you mean `checks`?",
    );
    mistake(
        FEATURE,
        "start: build",
        "start: build\nowner: me",
        "5: `owner` isn't a field of a factory.",
        "`name`, `limits`, `start`, `stages`",
    );
    mistake(
        FEATURE,
        "name: feature\n",
        "",
        "1: `name` is missing from a factory.",
        "`name: feature`",
    );
    mistake(
        FEATURE,
        "name: feature",
        "name: features",
        "2: The name is `features`, but the folder is `feature`.",
        "same name",
    );
    mistake(
        FEATURE,
        "start: build\n",
        "",
        "1: `start` is missing from a factory.",
        "`start: build`",
    );
    mistake(
        FEATURE,
        "start: build",
        "start:",
        "4: `start` is empty.",
        "Write a value",
    );
    mistake(
        FEATURE,
        "start: build",
        "start: [build]",
        "4: `start` should be a single value.",
        "plain text",
    );
    mistake(
        FEATURE,
        "[test, lint]",
        "test",
        "8: `checks` should be a list.",
        "brackets",
    );
    mistake(
        FEATURE,
        "[test, lint]",
        "[]",
        "8: `checks` is empty.",
        "at least one",
    );
    mistake(
        FEATURE,
        "[test, lint]",
        "[test, test]",
        "8: `checks` lists `test` twice.",
        "Remove",
    );
    mistake(
        FEATURE,
        "[test, lint]",
        "[test, cargo test]",
        "8: `cargo test` can't be used as the name of a check.",
        "letters",
    );
    Repository::new()
        .write(FEATURE, "name: feature\nstart: build\nstages:\n")
        .expect(&[(
            "factories/feature/factory.yaml:3: `stages` has no stages.",
            "Write each stage",
        )]);
}

#[test]
fn stage_kinds() {
    mistake(
        FEATURE,
        "    ask: Accept this change?\n",
        "",
        "13: Stage `ship` doesn't say what it does.",
        "`worker`, `run`, `ask`, `foreman`, `checks`",
    );
    mistake(
        FEATURE,
        "    ask: Accept this change?\n",
        "    ask: Accept this change?\n    run: just ship\n",
        "13: Stage `ship` does more than one thing: `run`, `ask`.",
        "Keep one",
    );
    mistake(
        FEATURE,
        "    ask: Accept this change?\n",
        "    ask: Accept this change?\n    checks: [test]\n",
        "15: `checks` only works in a stage with `worker`.",
        "Remove",
    );
    mistake(
        FEATURE,
        "    worker: reviewer\n",
        "    worker: reviewer\n    limits: { visits: 2 }\n",
        "12: `limits` only works in a stage with `foreman`.",
        "whole run",
    );
    mistake(
        MIGRATE,
        "    run: just test\n",
        "    run: just test\n    workers: [builder]\n",
        "13: `workers` only works in a stage with `foreman`.",
        "Remove",
    );
}

#[test]
fn a_stage_of_only_checks() {
    let only = |checks: &str, next: &str| {
        format!("name: feature\nstart: a\nstages:\n  a:\n    checks: {checks}\n    next: {next}\n")
    };
    Repository::new()
        .write(FEATURE, &only("[test]", "done"))
        .expect(&[]);
    // Nobody is there who could end it in another way.
    Repository::new()
        .write(FEATURE, &only("[test]", "{ fine: done }"))
        .expect(&[
            (
                "factories/feature/factory.yaml:6: The outcomes of stage `a` have to be `passed` and `failed`, because commands decide them.",
                "Replace `fine`",
            ),
        ]);
    Repository::new()
        .write(FEATURE, &only("[]", "done"))
        .expect(&[(
            "factories/feature/factory.yaml:5: `checks` is empty.",
            "at least one",
        )]);
}

#[test]
fn stage_names() {
    mistake(
        FEATURE,
        "start: build\nstages:\n",
        "start: build\nstages:\n  done: { ask: Sure?, next: done }\n",
        "6: A stage can't be called `done`, because that name ends the run.",
        "another name",
    );
}

#[test]
fn outcomes() {
    mistake(
        FEATURE,
        "failed: build",
        "faild: build",
        "9: The outcomes of stage `build` have to be `passed` and `failed`, because commands decide them.",
        "Did you mean `failed`",
    );
    mistake(
        FEATURE,
        ", failed: build",
        "",
        "9: The outcomes of stage `build` have to be `passed` and `failed`, because commands decide them.",
        "`failed`",
    );
    mistake(
        FEATURE,
        "passed: review, failed: build",
        "good: review, bad: build",
        "9: The outcomes of stage `build` have to be `passed` and `failed`, because commands decide them.",
        "Replace `good`",
    );
    mistake(
        MIGRATE,
        "failed: migrate",
        "failed: migrate, unsure: help",
        "13: The outcomes of stage `verify` have to be `passed` and `failed`, because commands decide them.",
        "Replace `unsure`",
    );
    mistake(
        FEATURE,
        "    next: { accept: done, reject: build }",
        "",
        "13: `next` is missing from stage `ship`.",
        "`next: done`",
    );
    mistake(
        FEATURE,
        "{ accept: done, reject: build }",
        "{}",
        "15: `next` doesn't say where stage `ship` leads.",
        "each outcome",
    );
    mistake(
        FEATURE,
        "approved: ship",
        "not good: ship",
        "12: `not good` can't be used as an outcome.",
        "letters",
    );
}

#[test]
fn targets() {
    mistake(
        FEATURE,
        "approved: ship",
        "approved: shp",
        "12: `approved` leads to `shp`, but there is no such stage.",
        "Did you mean `ship`?",
    );
    mistake(
        FEATURE,
        "approved: ship",
        "approved: deploy",
        "12: `approved` leads to `deploy`, but there is no such stage.",
        "`build`, `review`, `ship`, `done`, `stopped`",
    );
    mistake(
        FEATURE,
        "start: build",
        "start: biuld",
        "4: `start` is `biuld`, but there is no such stage.",
        "Did you mean `build`?",
    );
}

#[test]
fn paths() {
    mistake(
        FEATURE,
        "approved: ship",
        "approved: done",
        "13: Nothing leads to stage `ship`.",
        "remove it",
    );
    mistake(
        FEATURE,
        "accept: done",
        "accept: stopped",
        "6: The run can never reach `done` from the first stage, `build`.",
        "`done`",
    );
}

#[test]
fn limits() {
    mistake(
        FEATURE,
        "10 USD",
        "$10",
        "3: `$10` isn't a valid `cost` limit.",
        "`10 USD`",
    );
    mistake(
        FEATURE,
        "10 USD",
        "0 USD",
        "3: `0 USD` isn't a valid `cost` limit.",
        "more than zero",
    );
    mistake(
        FEATURE,
        "2h",
        "2 hours",
        "3: `2 hours` isn't a valid `time` limit.",
        "`90m`",
    );
    mistake(
        FEATURE,
        "visits: 3",
        "visits: 0",
        "3: `0` isn't a valid `visits` limit.",
        "more than zero",
    );
    mistake(
        FEATURE,
        "visits: 3",
        "tokens: 1.5",
        "3: `1.5` isn't a valid `tokens` limit.",
        "whole number",
    );
    mistake(
        FEATURE,
        "visits: 3",
        "parallel: 3",
        "3: `parallel` isn't a field of `limits`.",
        "`visits`",
    );
    mistake(
        MIGRATE,
        "20 USD",
        "40 USD",
        "9: This stage's `cost` limit (40 USD) is above the limit of the whole run (30 USD).",
        "Lower",
    );
    mistake(
        MIGRATE,
        "20 USD",
        "20 EUR",
        "9: This stage's cost is in EUR, but the run's is in USD.",
        "one currency",
    );
    mistake(
        MIGRATE,
        "workers: 6",
        "time: 9h",
        "9: This stage's `time` limit (9h) is above the limit of the whole run (8h).",
        "Lower",
    );
    mistake(
        MIGRATE,
        "workers: 6",
        "workers: 2",
        "9: 3 workers can't run in parallel when only 2 may be started.",
        "`parallel`",
    );
}

#[test]
fn workers() {
    mistake(
        FEATURE,
        "worker: builder",
        "worker: bilder",
        "7: There is no worker `bilder` (`workers/bilder.md`).",
        "Did you mean `builder`?",
    );
    mistake(
        BUILDER,
        "---\n",
        "",
        "1: The settings at the top are missing or not closed.",
        "`---`",
    );
    mistake(
        BUILDER,
        "engine:",
        "engin:",
        "2: `engin` isn't a field of a worker.",
        "Did you mean `engine`?",
    );
    mistake(
        BUILDER,
        "model: provider/model\n",
        "",
        "2: `model` is missing from a worker.",
        "`model: provider/model`",
    );
    mistake(
        "factories/feature/workers/reviewer.md",
        "mode: plan",
        "mode: [plan]",
        "4: `mode` should be a single value.",
        "plain text",
    );
    mistake(
        "factories/feature/workers/reviewer.md",
        "mode: plan",
        "mod: plan",
        "4: `mod` isn't a field of a worker.",
        "Did you mean `mode`?",
    );
    mistake(
        BUILDER,
        "Implement the work item. Add a test that fails without your change.",
        "",
        "4: The prompt is empty.",
        "Write what",
    );
}

#[test]
fn foremen() {
    mistake(
        MIGRATE,
        "[builder, reviewer]",
        "[builder, lead]",
        "8: The foreman `lead` lists itself as a worker.",
        "Remove",
    );
    mistake(
        MIGRATE,
        "[builder, reviewer]",
        "[]",
        "8: `workers` is empty.",
        "at least one",
    );
    mistake(
        MIGRATE,
        "    workers: [builder, reviewer]\n",
        "",
        "6: `workers` is missing from stage `migrate`.",
        "`workers: [builder]`",
    );
    mistake(
        MIGRATE,
        "    run: just test\n    next: { passed: ship, failed: migrate }",
        "    foreman: reviewer\n    workers: [builder]\n    next: { good: ship, bad: migrate }",
        "8: `reviewer` is a foreman, and a foreman can't start another one.",
        "different foreman",
    );
}

#[test]
fn products() {
    mistake(
        BILLING,
        "repositories: [github.com/acme/billing]\n",
        "",
        "1: `repositories` is missing from a product.",
        "`repositories:",
    );
    mistake(
        BILLING,
        "{ test: just test, lint: just lint }",
        "[test, lint]",
        "3: `checks` should give each check a command.",
        "`name: command`",
    );
    mistake(
        BILLING,
        "lint: just lint",
        "lint:",
        "3: The command for `lint` is empty.",
        "Write a value",
    );
    mistake(
        BILLING,
        "feature@4f1c2ab",
        "feature",
        "4: `feature` doesn't name a version of a factory.",
        "`feature@4f1c2ab`",
    );
    mistake(
        BILLING,
        "feature@4f1c2ab",
        "feature@latest",
        "4: `feature@latest` doesn't name a version of a factory.",
        "commit",
    );
    mistake(
        BILLING,
        "feature@",
        "featur@",
        "4: There is no factory `featur` (`factories/featur`).",
        "Did you mean `feature`?",
    );
    mistake(
        BILLING,
        "overlap: queue",
        "overlap: queu",
        "8: `queu` isn't a way to handle overlapping runs.",
        "Did you mean `queue`?",
    );
    mistake(
        BILLING,
        "    overlap: queue\n",
        "",
        "6: `overlap` is missing from an automation.",
        "`overlap: skip`",
    );
    mistake(
        BILLING,
        "event: github/issue.opened, labels: [migration]",
        "labels: [migration]",
        "7: `when` doesn't say what starts the automation.",
        "`event` or `schedule`",
    );
    mistake(
        BILLING,
        "event: github/issue.opened",
        "event: github/issue.opened, schedule: 0 6 * * 1",
        "7: `when` has both an `event` and a `schedule`.",
        "two automations",
    );
    mistake(
        BILLING,
        "labels: [migration]",
        "timezone: UTC",
        "7: `timezone` only works together with `schedule`.",
        "Remove",
    );
    mistake(
        BILLING,
        "github/issue.opened",
        "issue.opened",
        "7: `issue.opened` doesn't name an event.",
        "`github/issue.opened`",
    );
    mistake(
        BILLING,
        "0 6 * * 1",
        "0 25 * * 1",
        "10: `0 25 * * 1` isn't a valid schedule.",
        "five fields",
    );
    mistake(
        BILLING,
        "0 6 * * 1",
        "0 0 6 * * 1",
        "10: `0 0 6 * * 1` isn't a valid schedule.",
        "five fields",
    );
    mistake(
        BILLING,
        ", timezone: Europe/Madrid",
        "",
        "10: `timezone` is missing from `when`.",
        "`timezone: Europe/Madrid`",
    );
    mistake(
        BILLING,
        "Europe/Madrid",
        "Europe/Madird",
        "10: There is no time zone `Europe/Madird`.",
        "Did you mean `Europe/Madrid`?",
    );
}

#[test]
fn missing_files() {
    let repository = Repository::new();
    fs::remove_file(repository.0.path().join(FEATURE)).unwrap();
    repository.expect(&[(
        "factories/feature/factory.yaml: This file doesn't exist.",
        "Create it",
    )]);

    let empty = tempfile::tempdir().unwrap();
    let report = check(empty.path());
    assert_eq!(report.problems.len(), 1);
    assert!(report.problems[0].message.contains("no Flab repository"));
}

#[test]
fn all_mistakes_are_reported_at_once() {
    Repository::new()
        .replace(FEATURE, "visits: 3", "visits: many")
        .replace(FEATURE, "worker: builder", "wroker: bilder")
        .replace(FEATURE, "approved: ship", "approved: done")
        .replace(BUILDER, "engine: opencode", "engine:")
        .replace(BUILDER, "model: provider/model", "model:")
        .replace(BILLING, "name: billing", "name: Billing")
        .expect(&[
            ("factories/feature/factory.yaml:3: `many` isn't a valid `visits` limit.", "whole number"),
            ("factories/feature/factory.yaml:7: `wroker` isn't a field of stage `build`.", "`worker`"),
            ("factories/feature/factory.yaml:7: There is no worker `bilder` (`workers/bilder.md`).", "`builder`"),
            ("factories/feature/factory.yaml:13: Nothing leads to stage `ship`.", "remove it"),
            ("factories/feature/workers/builder.md:2: `engine` is empty.", "Write a value"),
            ("factories/feature/workers/builder.md:3: `model` is empty.", "Write a value"),
            ("products/billing/product.yaml:1: The name is `Billing`, but the folder is `billing`.", "same name"),
        ]);
}

/// YAML 1.1 parsers turn these into booleans, numbers and nothing.
#[test]
fn names_are_always_text() {
    let next = "{ yes: done, no: build, on: build, true: done, null: stopped, 1: done }";
    let repository = Repository::new().replace(FEATURE, "{ accept: done, reject: build }", next);
    let factory = repository.factory("feature");
    let ship = factory.stage("ship").unwrap();
    let outcomes: Vec<_> = ship.next.iter().map(|r| r.outcome.as_str()).collect();
    assert_eq!(outcomes, ["yes", "no", "on", "true", "null", "1"]);
}

#[test]
fn short_next() {
    let route = |outcome: &str, to: Target| Route {
        outcome: outcome.to_owned(),
        to,
    };
    let factory = Repository::new()
        .replace(FEATURE, "{ passed: review, failed: build }", "review")
        .replace(FEATURE, "{ approved: ship, changes: build }", "ship")
        .factory("feature");
    let review = Target::Stage("review".to_owned());
    assert_eq!(
        factory.stage("build").unwrap().next,
        [route("passed", review), route("failed", Target::Stopped)]
    );
    let ship = Target::Stage("ship".to_owned());
    assert_eq!(
        factory.stage("review").unwrap().next,
        [route(FINISHED, ship)]
    );
}

#[test]
fn windows_line_endings() {
    let repository = Repository::new();
    for file in [FEATURE, BUILDER] {
        let path = repository.0.path().join(file);
        let content = fs::read_to_string(&path).unwrap().replace('\n', "\r\n");
        fs::write(path, content).unwrap();
    }
    repository.expect(&[]);
}

/// A declared automation is read strictly, because its texts are shown as they are.
#[test]
fn automations_elsewhere() {
    let address = "https://ci.example.com/schedules/dependencies";
    for (to, message, fix) in [
        (
            "http://ci.example.com/s",
            "13: `elsewhere` isn't an `https` address.",
            "https://ci.example.com",
        ),
        (
            "https://ci.example.com/a b",
            "13: `elsewhere` isn't the address of a page.",
            "without spaces",
        ),
        (
            "https://someone:made-up@ci.example.com/s",
            "13: `elsewhere` has a user name, a password or a token in it, and Flab neither keeps nor shows it.",
            "without it",
        ),
        (
            "https://ci.example.com/s?access_token=made-up",
            "13: `elsewhere` has a user name, a password or a token in it, and Flab neither keeps nor shows it.",
            "without it",
        ),
    ] {
        mistake(BILLING, address, to, message, fix);
    }
    mistake(
        BILLING,
        "title: Update dependencies",
        "title: \"Update\\u202e dependencies\"",
        "14: `title` has a line break or a character that nobody can see.",
        "plain characters",
    );
    mistake(
        BILLING,
        "branches: deps/",
        "branches: \"deps /\"",
        "16: `branches` isn't how the name of a branch can begin.",
        "`deps/`",
    );
    mistake(
        BILLING,
        "    starts: Mondays at 6\n",
        "",
        "13: `starts` is missing from an automation elsewhere.",
        "starts: Mondays at 6",
    );
    mistake(
        BILLING,
        "branches: deps/",
        "branch: deps/",
        "16: `branch` isn't a field of an automation elsewhere.",
        "branches",
    );
}

#[test]
fn what_prepares_a_copy() {
    let with = |prepare: &str| format!("repositories: [github.com/acme/billing]\n{prepare}\n");
    let plain = "repositories: [github.com/acme/billing]\n";
    for (prepare, message, fix) in [
        (
            "prepare: [pnpm install]",
            "3: Expected the fields of `prepare` here.",
            "commands",
        ),
        (
            "prepare: {}",
            "3: `commands` is missing from `prepare`.",
            "pnpm install",
        ),
        (
            "prepare: { commands: [] }",
            "3: `commands` is empty.",
            "one",
        ),
        (
            "prepare: { commands: [a, a] }",
            "3: `commands` lists `a` twice.",
            "",
        ),
        (
            "prepare: { commands: [a], timeout: soon }",
            "3: `soon` isn't a time limit.",
            "15m",
        ),
        (
            "prepare: { commands: [a], timeout: 0s }",
            "3: `0s` isn't a time limit.",
            "15m",
        ),
        (
            "prepare: { commands: [\"echo \\u202e\"] }",
            "3: A command of `prepare` is too long, or has characters that can't be seen.",
            "script",
        ),
    ] {
        mistake(BILLING, plain, &with(prepare), message, fix);
    }
}
