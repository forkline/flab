//! `flab run` with the real OpenCode and a fake model. Skipped where OpenCode isn't installed,
//! unless `FLAB_REQUIRE_HARNESSES=1`.

use std::collections::BTreeSet;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use flab_fake_model::{FakeModel, Reply};
use serde_json::json;
use tokio::runtime::Runtime;

use crate::agents::files_with;
use crate::bench::{Bench, wait_until};

/// One test at a time has a real OpenCode. Each takes a lot of the computer.
pub fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_installed(bench: &Bench) -> bool {
    let version = bench.command("opencode").arg("--version").output();
    let installed = version.is_ok_and(|output| output.status.success());
    if !installed {
        flab_fake_model::not_installed("OpenCode");
    }
    installed
}

pub fn shell(command: &str) -> Reply {
    Reply::Tool {
        name: "shell".into(),
        arguments: json!({"command": command, "description": "test"}),
    }
}

/// OpenCode 2.6.6 doesn't list the operations of MCP servers. The model calls them from a script.
pub fn flab(call: &str) -> Reply {
    Reply::Tool {
        name: "execute".into(),
        arguments: json!({"code": format!("return await tools.flab.{call}")}),
    }
}

#[test]
fn opencode_works_on_a_run() {
    let _turn = turn();
    let bench = Bench::simple();
    if !is_installed(&bench) {
        return;
    }
    let runtime = Runtime::new().unwrap();
    let script = [
        shell("echo right > answer"),
        Reply::Text("I wrote it".into()),
    ];
    let model = runtime.block_on(FakeModel::start(script)).unwrap();
    bench.write(
        "home/config/opencode/opencode.json",
        &model.opencode_config().to_string(),
    );
    bench.write(
        "flab/factories/quick/factory.yaml",
        "name: quick\nstart: build\nstages:\n  build: { worker: builder, checks: [test], next: done }\n",
    );
    bench.write(
        "flab/factories/quick/workers/builder.md",
        "---\nengine: opencode\nmodel: mock/m\n---\nBuild it.\n",
    );
    bench.commit("flab");
    // OpenCode's command is known without settings.
    bench.settings(&json!({
        "flab_repository": bench.path("flab"),
        "repositories": {"example.com/shop": bench.path("shop")},
    }));

    let run = bench.flab_json(&["run", "shop", "Answer right", "--factory", "quick"]);
    let run = bench.wait_for(&crate::bench::id(&run), "finished");
    assert_eq!(run["result"], "succeeded", "{run:#}");
    assert_eq!(run["visits"][0]["said"], json!(["I wrote it"]));
    assert_eq!(
        bench.git("shop", &["show", "flab/answer-right:answer"]),
        "right"
    );
    assert!(fs::exists(bench.path("home/data/opencode")).unwrap());
}

/// The keys that running servers of this bench have, from their variables. Only this user can read
/// those. No process may have one in its arguments.
fn running_keys(bench: &Bench) -> BTreeSet<String> {
    let data = [b"FLAB_DATA_DIR=", bench.data().as_os_str().as_bytes()].concat();
    let mut keys = BTreeSet::new();
    let mut arguments = String::new();
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let read = |name: &str| fs::read(entry.path().join(name)).unwrap_or_default();
        arguments += &String::from_utf8_lossy(&read("cmdline"));
        let variables = read("environ");
        let mut variables = variables.split(|byte| *byte == 0);
        if variables.clone().any(|one| one == data) {
            let key = variables.find_map(|one| one.strip_prefix(b"FLAB_AGENT_KEY="));
            keys.extend(key.map(|key| String::from_utf8(key.to_vec()).unwrap()));
        }
    }
    for key in &keys {
        assert!(!arguments.contains(secret(key)));
    }
    keys
}

fn secret(key: &str) -> &str {
    key.split_once('.').unwrap().1
}

#[test]
fn opencode_reads_its_run_from_flab_also_in_a_loaded_session() {
    let _turn = turn();
    let bench = Bench::simple();
    if !is_installed(&bench) {
        return;
    }
    // Each turn of the builder waits, so that the test can look at what runs. The variables of its
    // shell are searched for the key too. The turn waits for as long as the test looks: reading
    // /proc and all files of the bench can take minutes on a busy machine. It ends with the bench.
    let wait = |turn: u32| {
        let file = |name: &str| bench.path(&format!("{name}-{turn}")).display().to_string();
        let (here, go) = (file("here"), file("go"));
        let folder = bench.path("").display().to_string();
        let command =
            format!("env > {here}; while test ! -e {go} && test -d {folder}; do sleep 0.05; done");
        // Longer than OpenCode's own two minutes, after which the turn would go on.
        Reply::Tool {
            name: "shell".into(),
            arguments: json!({"command": command, "description": "test", "timeout": 600_000}),
        }
    };
    let script = [
        wait(1),
        flab("read_run({})"),
        shell("echo wrong > answer"),
        Reply::Text("First try".into()),
        wait(2),
        flab("read_evidence({id: '1/check-test.log'})"),
        flab("read_evidence({id: 'other/1/diff.patch'})"),
        shell("echo right > answer"),
        Reply::Text("Second try".into()),
        flab("read_run({})"),
        Reply::Text("Outcome: approved".into()),
    ];
    let runtime = Runtime::new().unwrap();
    let model = runtime.block_on(FakeModel::start(script)).unwrap();
    bench.write(
        "home/config/opencode/opencode.json",
        &model.opencode_config().to_string(),
    );
    // The reviewer may only read. That mode has to allow Flab's operations.
    for (worker, mode) in [("builder", "build"), ("reviewer", "plan")] {
        let text = format!("---\nengine: opencode\nmodel: mock/m\nmode: {mode}\n---\nWork.\n");
        bench.write(
            &format!("flab/factories/feature/workers/{worker}.md"),
            &text,
        );
    }
    bench.commit("flab");
    bench.settings(&json!({
        "flab_repository": bench.path("flab"),
        "repositories": {"example.com/shop": bench.path("shop")},
    }));

    let run = bench.flab_json(&["run", "shop", "Answer right", "--factory", "feature"]);
    let run = crate::bench::id(&run);
    let mut keys = BTreeSet::new();
    for turn in [1, 2] {
        let here = bench.path(&format!("here-{turn}"));
        wait_until("OpenCode's turn", || here.exists());
        // The server of the turn before may still be on its way out. Its key is worth nothing.
        let mut new = BTreeSet::new();
        wait_until("the server with the key of this turn", || {
            new = &running_keys(&bench) - &keys;
            !new.is_empty()
        });
        assert_eq!(new.len(), 1, "turn {turn}");
        for key in &new {
            assert_eq!(files_with(&bench.path(""), secret(key)), [""; 0]);
        }
        keys.extend(new);
        fs::write(bench.path(&format!("go-{turn}")), "").unwrap();
    }
    let shown = bench.wait_for(&run, "waiting");
    assert_eq!(shown["question"]["stage"], "ship", "{shown:#}");

    // What the model got from Flab.
    let requests = model.requests();
    let last_result = |request: usize| {
        let messages = requests[request]["messages"].as_array().unwrap();
        let content = &messages.last().unwrap()["content"];
        content
            .as_str()
            .map_or_else(|| content.to_string(), str::to_owned)
    };
    for (request, part) in [
        (2, "You are in stage `build`, visit 1."),
        (6, "wrong\n"),
        (7, "this run has no evidence"),
        (10, "## 2. `build` ended with `passed`"),
    ] {
        let result = last_result(request);
        assert!(result.contains(part), "{part} is not in {result}");
    }
    assert!(
        requests[0]["messages"]
            .to_string()
            .contains("You can only read")
    );

    let record = fs::read_to_string(bench.run_dir(&run).join("events.jsonl")).unwrap();
    assert_eq!(record.matches("session.loading").count(), 1);
    let done = |visit: usize| {
        let operations = shown["visits"][visit]["operations"].as_array().unwrap();
        let operations = operations.iter().map(|one| {
            let refused = one.get("refused").is_some();
            (one["operation"].as_str().unwrap(), refused)
        });
        operations.collect::<Vec<_>>()
    };
    assert_eq!(done(0), [("read_run", false)]);
    assert_eq!(done(1), [("read_evidence", false), ("read_evidence", true)]);
    assert_eq!(done(2), [("read_run", false)]);

    // OpenCode's database, its logs, the run folder and all the rest.
    wait_until("OpenCode's helpers to end", || {
        running_keys(&bench).is_empty()
    });
    assert!(fs::exists(bench.path("home/data/opencode/opencode.db")).unwrap());
    for key in &keys {
        assert_eq!(files_with(&bench.path(""), secret(key)), [""; 0]);
        let requests = serde_json::to_string(&requests).unwrap();
        assert!(!requests.contains(secret(key)));
    }
}

#[test]
fn opencode_hands_over_a_tool_from_a_conversation_without_a_question() {
    let _turn = turn();
    let bench = Bench::simple();
    if !is_installed(&bench) {
        return;
    }
    let tool = "kind: tool\ntitle: Cost by factory\nquery:\n  from: flab/run\n  group: factory\n  \
                measure: { sum: cost }\nshow: bars\n";
    let show = json!({"name": "cost", "files": {"extension.yaml": tool}});
    let script = [
        flab("read_notes({})"),
        flab("tool_guide({})"),
        flab(&format!("show_tool({show})")),
        Reply::Text("It is below.".into()),
    ];
    let runtime = Runtime::new().unwrap();
    let model = runtime.block_on(FakeModel::start(script)).unwrap();
    bench.write(
        "home/config/opencode/opencode.json",
        &model.opencode_config().to_string(),
    );
    bench.commit("flab");
    bench.settings(&json!({
        "flab_repository": bench.path("flab"),
        "repositories": {"example.com/shop": bench.path("shop")},
    }));

    let text = "Show what each factory costs";
    let said = bench.flab_json(&["talk", text, "--product", "shop", "--model", "mock/m"]);
    let shown = bench.flab_json(&["show", &crate::bench::id(&said)]);
    assert_eq!(shown["state"], "ready", "{shown:#}");
    assert_eq!(shown["tools"][0]["name"], "cost", "{shown:#}");
    let entries = shown["entries"].as_array().unwrap();
    assert!(
        !entries.iter().any(|one| one["type"] == "permission"),
        "{shown:#}"
    );

    // What the model got: that there are no notes is no failure, and OpenCode passes on a whole
    // part of the guide, which it would cut in the middle if it was too long.
    let requests = model.requests();
    let results: Vec<String> = requests
        .iter()
        .skip(1)
        .filter_map(|request| {
            let content = &request["messages"].as_array()?.last()?["content"];
            Some(content.as_str()?.to_owned())
        })
        .collect();
    assert!(
        results[0].starts_with("This conversation works on no goal"),
        "{}",
        results[0]
    );
    assert!(results[1].starts_with("# Making a tool from this conversation"));
    assert!(
        results[1].contains("To go on, use offset "),
        "{}",
        results[1]
    );
    assert!(
        results[2].contains("The person can look at"),
        "{}",
        results[2]
    );
}
