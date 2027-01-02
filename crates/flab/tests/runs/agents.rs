//! What an agent in a run can do with Flab, and what it can't.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Stdio};

use serde_json::{Value, json};

use crate::bench::{Bench, approve, write};

fn flab(operation: &str, arguments: Value) -> Value {
    json!({"flab": [operation, arguments]})
}

pub(crate) const MODERN: &str = "2026-07-28";

/// Speaks with a server that some engine was told to start, by hand. Returns the answers in order.
pub(crate) fn start(bench: &Bench, server: &Value) -> Child {
    let mut command = bench.command(server["command"].as_str().unwrap());
    let args = server["args"].as_array().unwrap().iter();
    command.args(args.map(|arg| arg.as_str().unwrap()));
    for variable in server["env"].as_array().unwrap() {
        let part = |name: &str| variable[name].as_str().unwrap();
        command.env(part("name"), part("value"));
    }
    command.stdin(Stdio::piped()).stdout(Stdio::piped());
    command.spawn().unwrap()
}

/// Each message after the answer to the one before.
pub(crate) fn speak(bench: &Bench, server: &Value, messages: &[Value]) -> Vec<Value> {
    let mut process = start(bench, server);
    let mut stdin = process.stdin.take().unwrap();
    let mut stdout = BufReader::new(process.stdout.take().unwrap()).lines();
    let mut answers = Vec::new();
    for message in messages {
        writeln!(stdin, "{message}").unwrap();
        if message.get("id").is_some() {
            let line = stdout.next().unwrap().unwrap();
            answers.push(serde_json::from_str(&line).unwrap());
        }
    }
    drop(stdin);
    assert!(process.wait().unwrap().success());
    answers
}

pub(crate) fn request(method: &str, mut params: Value, version: &str) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": version,
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
}

pub(crate) fn call(bench: &Bench, server: &Value, operation: &str, arguments: Value) -> Value {
    let params = json!({"name": operation, "arguments": arguments});
    speak(bench, server, &[request("tools/call", params, MODERN)]).remove(0)
}

pub(crate) fn text_of(answer: &Value) -> &str {
    answer["result"]["content"][0]["text"].as_str().unwrap()
}

/// The builder keeps how to start the server, and waits until the test lets it go.
pub struct Held {
    pub bench: Bench,
    run: String,
    server: Value,
}

impl Held {
    pub fn new() -> Self {
        let bench = Bench::held();
        let kept = bench.path("server.json");
        let file = bench.data().join("settings.json");
        let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        let script = settings["engines"]["builder"][2].as_str().unwrap();
        let mut script: Value = serde_json::from_str(script).unwrap();
        let keep = json!({"keep_server": kept});
        script[0].as_array_mut().unwrap().insert(0, keep);
        settings["engines"]["builder"][2] = script.to_string().into();
        bench.settings(&settings);
        let run = bench.start();
        crate::bench::wait_until("the server", || {
            fs::read(&kept).is_ok_and(|json| serde_json::from_slice::<Value>(&json).is_ok())
        });
        let server = serde_json::from_slice(&fs::read(&kept).unwrap()).unwrap();
        Self { bench, run, server }
    }

    pub fn key(&self) -> &str {
        let env = self.server["env"].as_array().unwrap();
        let key = env.iter().find(|one| one["name"] == "FLAB_AGENT_KEY");
        key.unwrap()["value"].as_str().unwrap()
    }
}

/// The files below a folder that have this text in them.
pub fn files_with(folder: &Path, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() {
                let content = fs::read(&path).unwrap_or_default();
                let text = text.as_bytes();
                if content.windows(text.len()).any(|part| part == text) {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    found
}

#[test]
fn an_agent_reads_its_own_run() {
    // Nothing serves here: `flab mcp` works by itself.
    let bench = Bench::new(
        json!([
            [write("wrong")],
            [write("right"), flab("read_run", json!({}))]
        ]),
        json!([
            [
                flab("read_run", json!({})),
                {"say": "\n---\n"},
                flab("read_evidence", json!({"id": "1/check-test.log"})),
                flab("read_evidence", json!({"id": "2/diff.patch"})),
                {"say": "\n\nOutcome: changes"}
            ],
        ]),
    );
    let run = bench.start();
    let shown = bench.wait_for(&run, "waiting");
    // The builder's third turn has no script, so the run asks what to do.
    let review = &shown["visits"][2];
    let said = review["said"][0].as_str().unwrap();
    let commit = bench.git("shop", &["rev-parse", "HEAD"]);
    for part in [
        "# Work item\n\nAnswer right\n",
        "Name: shop\nRepositories: example.com/shop\nCheck `test`: `cat answer; grep -q right answer`\n",
        &format!("Starting commit: {commit}\n"),
        "You are in stage `review`, visit 1.\n",
        "## 1. `build` ended with `failed`\n- All changes since the starting commit: evidence `1/diff.patch`, ",
        "- Output of `test`, which failed: evidence `1/check-test.log`, 6 bytes\n",
        "## 2. `build` ended with `passed`\n",
        // The report of the second visit is what its agent got from Flab.
        "<report>\n# Work item",
        "You are in stage `build`, visit 2.\n",
        "\n---\nwrong\n",
        "+right\n",
    ] {
        assert!(said.contains(part), "{part} is not in {said}");
    }

    // It is recorded with the visit.
    let done = |visit: usize| {
        let operations = shown["visits"][visit]["operations"].as_array();
        let operations = operations.into_iter().flatten().map(|one| {
            assert_eq!(one.get("refused"), None, "{one}");
            (one["operation"].as_str().unwrap(), one["target"].as_str())
        });
        operations.collect::<Vec<_>>()
    };
    assert_eq!(done(0), []);
    assert_eq!(done(1), [("read_run", None)]);
    assert_eq!(
        done(2),
        [
            ("read_run", None),
            ("read_evidence", Some("1/check-test.log")),
            ("read_evidence", Some("2/diff.patch")),
        ]
    );
    let record = bench.run_dir(&run).join("operations.jsonl");
    let record = fs::read_to_string(record).unwrap();
    let first: Value = serde_json::from_str(record.lines().next().unwrap()).unwrap();
    assert_eq!(
        (&first["run"], &first["stage"], &first["visit"]),
        (&json!(run), &json!("build"), &json!(2))
    );
}

#[test]
fn an_agent_reads_what_people_answered() {
    let bench = Bench::new(
        json!([[write("right")], [flab("read_run", json!({}))]]),
        approve(2),
    );
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.flab(&["answer", &run, "reject", "--message", "Use capitals"]);
    crate::bench::wait_until("the second question", || {
        bench.flab_json(&["show", &run])["question"]["id"] == 2
    });
    let shown = bench.flab_json(&["show", &run]);
    let said = shown["visits"][3]["said"][0].as_str().unwrap();
    let answer = "- Stage `ship` asked: Accept this change?\n  The answer: reject\n  They added: Use capitals";
    assert!(said.contains(answer), "{said}");
}

#[test]
fn an_agent_can_not_reach_another_run() {
    let held = Held::new();
    let (bench, server) = (&held.bench, &held.server);
    // Another run, with evidence worth reading. Its workers have scripts of their own.
    let other = Bench::simple();
    let finished = other.start();
    other.wait_for(&finished, "waiting");
    let copy = std::process::Command::new("cp")
        .arg("-r")
        .args([other.run_dir(&finished), bench.run_dir(&finished)])
        .status();
    assert!(copy.unwrap().success());
    assert_eq!(bench.flab_json(&["show", &finished])["state"], "waiting");

    let other_id = format!("{finished}/1/diff.patch");
    for id in [
        other_id.as_str(),
        &format!("../{other_id}"),
        &format!("../../{finished}/evidence/1/diff.patch"),
        "../run.json",
        "/etc/passwd",
        "",
    ] {
        let answer = call(bench, server, "read_evidence", json!({"id": id}));
        assert_eq!(answer["result"]["isError"], true, "{id}: {answer}");
        assert!(
            text_of(&answer).contains("this run has no evidence"),
            "{answer}"
        );
    }
    // There is no way to name another run, and nothing that changes one.
    for (operation, arguments) in [
        ("read_run", json!({"run": finished})),
        (
            "read_evidence",
            json!({"id": "1/diff.patch", "run": finished}),
        ),
        ("answer", json!({"question": 1, "answer": "accept"})),
        ("cancel", json!({})),
        ("start", json!({"product": "shop", "text": "More"})),
    ] {
        let answer = call(bench, server, operation, arguments);
        assert_eq!(answer["error"]["code"], -32602, "{answer}");
    }
    // The run in the key is part of what was hashed.
    let mut changed = server.clone();
    for variable in changed["env"].as_array_mut().unwrap() {
        if variable["name"] == "FLAB_AGENT_KEY" {
            let key = variable["value"].as_str().unwrap();
            variable["value"] = key.replace(&held.run, &finished).into();
        }
    }
    let answer = call(bench, &changed, "read_run", json!({}));
    assert!(text_of(&answer).contains("doesn't work"), "{answer}");

    // What was refused is in the run of the agent that tried, and the other one is as it was.
    let shown = bench.flab_json(&["show", &held.run]);
    let operations = shown["visits"][0]["operations"].as_array().unwrap();
    assert_eq!(operations.len(), 6, "{operations:#?}");
    assert_eq!(operations[0]["target"], other_id);
    assert!(operations[0]["refused"].is_string());
    assert!(!bench.run_dir(&finished).join("operations.jsonl").exists());

    // Over HTTP, Flab knows whose key it is, and refuses it for everything.
    let http = bench.serve();
    let key = format!("Bearer {}", held.key());
    let headers = [("Host", http.address.as_str()), ("Authorization", &key)];
    let own = format!("/api/runs/{}", held.run);
    for (method, path) in [
        ("GET", "/api/runs".to_owned()),
        ("GET", format!("/api/runs/{finished}")),
        ("GET", own.clone()),
        ("POST", format!("{own}/cancel")),
        ("POST", format!("/api/runs/{finished}/cancel")),
        // The key of an agent gets nothing of Setup, which also sets up this computer.
        ("GET", "/api/ready".to_owned()),
        ("POST", "/api/ready/change".to_owned()),
        ("POST", "/api/ready/setting".to_owned()),
        ("POST", "/api/ready/choose-folder".to_owned()),
        // What the person looks at keeps a notification back.
        ("POST", "/api/looking".to_owned()),
    ] {
        let (status, refusal) = http.send(method, &path, &headers, Some(&json!({})));
        assert_eq!(status, 403, "{path}: {refusal}");
        assert!(refusal["error"].as_str().unwrap().contains("over MCP"));
    }
    assert_eq!(http.get(&own)["state"], "running");
}

#[test]
fn a_command_inside_a_run_is_refused() {
    let held = Held::new();
    let bench = &held.bench;
    let inside = |dir: &Path, args: &[&str]| {
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        command
            .env("FLAB_RUN_DIR", dir)
            .args(args)
            .output()
            .unwrap()
    };
    let own = bench.run_dir(&held.run);
    for args in [
        &["cancel", &held.run][..],
        &["run", "shop", "More"],
        &["list"],
        &["open", "--no-browser"],
    ] {
        let output = inside(&own, args);
        assert!(!output.status.success(), "{args:?}");
        let refusal = crate::bench::text(&output.stderr);
        assert!(
            refusal.contains(&format!("inside run {}", held.run)),
            "{refusal}"
        );
    }
    // A run of another Flab, for instance when Flab works on Flab itself.
    let elsewhere = bench.path("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    assert!(inside(&elsewhere, &["list"]).status.success());
    assert_eq!(bench.flab_json(&["show", &held.run])["state"], "running");
}

#[test]
fn a_key_ends_with_its_turn() {
    let held = Held::new();
    let (bench, server) = (&held.bench, &held.server);
    let works = |answer: &Value| answer["result"]["isError"] != true;
    let before = call(bench, server, "read_run", json!({}));
    assert!(works(&before), "{before}");
    assert!(text_of(&before).contains("No stage has finished before this one."));
    let operations = || {
        let record = bench.run_dir(&held.run).join("operations.jsonl");
        fs::read_to_string(record).unwrap().lines().count()
    };
    assert_eq!(operations(), 1);

    bench.let_go();
    // The next worker has a turn, and then a person is asked.
    bench.wait_for(&held.run, "waiting");
    for end in ["waiting", "succeeded"] {
        for (operation, arguments) in [
            ("read_run", json!({})),
            ("read_evidence", json!({"id": "1/diff.patch"})),
        ] {
            let after = call(bench, server, operation, arguments);
            assert!(!works(&after), "{end}: {after}");
            assert!(text_of(&after).contains("has ended"), "{after}");
        }
        assert!(!bench.run_dir(&held.run).join("agent.json").exists());
        if end == "waiting" {
            // As if a runner had died in the middle of a turn.
            fs::write(bench.run_dir(&held.run).join("agent.json"), "{}").unwrap();
            bench.flab(&["answer", &held.run, "accept"]);
            bench.wait_for(&held.run, "succeeded");
        }
    }
    // Nothing is added to a run that ended.
    assert_eq!(operations(), 1);
    let http = bench.serve();
    let key = format!("Bearer {}", held.key());
    let headers = [("Host", http.address.as_str()), ("Authorization", &key)];
    assert_eq!(http.send("GET", "/api/runs", &headers, None).0, 401);
}

#[test]
fn the_key_is_nowhere_on_disk_or_in_arguments() {
    let held = Held::new();
    let bench = &held.bench;
    let secret = held.key().split_once('.').unwrap().1;
    assert_eq!(secret.len(), 64);
    // The search finds what is there.
    assert!(!files_with(&bench.data(), &held.run).is_empty());
    // While it works, in Flab's data and in the arguments of every process.
    assert_eq!(files_with(&bench.data(), secret), [""; 0]);
    let mut seen_engine = false;
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        let arguments = fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let arguments = String::from_utf8_lossy(&arguments).into_owned();
        assert!(!arguments.contains(secret), "{arguments}");
        seen_engine |= arguments.contains(bench.path("builder.json").to_str().unwrap());
    }
    assert!(seen_engine);
    call(bench, &held.server, "read_run", json!({}));
    bench.let_go();
    bench.wait_for(&held.run, "waiting");
    assert_eq!(files_with(&bench.data(), secret), [""; 0]);
}

#[test]
fn large_evidence_comes_in_parts() {
    let kept = |bench: &Bench| bench.path("server.json");
    let gate = "for i in $(seq 3000); do test -e ../../../../../../go && break; sleep 0.02; done";
    let bench = Bench::new(
        json!([[{"run": "seq 5000 > many; echo right > answer"}]]),
        json!([]),
    );
    // The reviewer's script needs the path of the bench.
    let file = bench.data().join("settings.json");
    let mut settings: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let gate = gate.replace("../../../../../../go", bench.path("go").to_str().unwrap());
    let script = json!([[
        {"keep_server": kept(&bench)}, {"run": gate}, {"say": "Outcome: approved"}
    ]]);
    settings["engines"]["reviewer"][2] = script.to_string().into();
    bench.settings(&settings);
    let run = bench.start();
    crate::bench::wait_until("the server", || {
        fs::read(kept(&bench)).is_ok_and(|json| serde_json::from_slice::<Value>(&json).is_ok())
    });
    let server = serde_json::from_slice(&fs::read(kept(&bench)).unwrap()).unwrap();

    let whole = fs::read_to_string(bench.run_dir(&run).join("evidence/1/diff.patch")).unwrap();
    let (mut text, mut parts) = (String::new(), 0);
    loop {
        let arguments = json!({"id": "1/diff.patch", "offset": text.len()});
        let answer = call(&bench, &server, "read_evidence", arguments);
        let part = text_of(&answer);
        parts += 1;
        assert!(part.len() < 31_000 && part.lines().count() < 1_005);
        let Some((part, note)) = part.split_once("\n[This is a part: ") else {
            text += part;
            break;
        };
        text += part;
        let size = whole.len();
        assert!(
            note.contains(&format!("of {size}. To go on, use offset {}.", text.len())),
            "{note}"
        );
    }
    assert!(text == whole, "{} of {}", text.len(), whole.len());
    assert_eq!(parts, 6);
    let past = call(
        &bench,
        &server,
        "read_evidence",
        json!({"id": "1/diff.patch", "offset": 1_000_000_000}),
    );
    assert!(text_of(&past).contains("this is the end"));
    let wrong = call(
        &bench,
        &server,
        "read_evidence",
        json!({"id": "1/diff.patch", "offset": -1}),
    );
    assert_eq!(wrong["error"]["code"], -32602);
    bench.let_go();
    bench.wait_for(&run, "waiting");
}

#[test]
fn both_kinds_of_clients_find_two_operations() {
    let held = Held::new();
    let (bench, server) = (&held.bench, &held.server);
    let modern = speak(
        bench,
        server,
        &[
            request("server/discover", json!({}), MODERN),
            request("tools/list", json!({}), MODERN),
            request("tools/list", json!({}), "1900-01-01"),
        ],
    );
    let discovered = &modern[0]["result"];
    let versions = discovered["supportedVersions"].as_array().unwrap();
    assert!(versions.contains(&json!(MODERN)), "{discovered}");
    assert!(
        discovered["instructions"]
            .as_str()
            .unwrap()
            .contains("only read")
    );
    assert_eq!(modern[2]["error"]["code"], -32022, "{}", modern[2]);

    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"},
    }});
    let older = speak(
        bench,
        server,
        &[
            hello,
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        ],
    );
    assert_eq!(older[0]["result"]["protocolVersion"], "2025-11-25");
    let tools = &modern[1]["result"]["tools"];
    assert_eq!(tools, &older[1]["result"]["tools"]);
    let names: Vec<_> = tools
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| &tool["name"])
        .collect();
    assert_eq!(names, ["read_run", "read_evidence"]);
    // What every agent pays for having them.
    assert!(
        tools.to_string().len() < 1_500,
        "{}",
        tools.to_string().len()
    );
    for tool in tools.as_array().unwrap() {
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
    }
}
