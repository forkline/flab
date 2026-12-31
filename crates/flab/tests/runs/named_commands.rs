//! The commands that a tool names: allowed by a person, run as they were allowed, and ended when
//! nobody waits for them.
//!
//! Every command here is harmless and ends by itself, also if Flab doesn't end it. Whether one is
//! still there shows in what it writes. No test looks for a process.

use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpStream;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::thread::sleep;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};
use crate::tools::{broken, messages, ready, serve, tool, wait_for};

const PODS: &str = "flab/tools/pods";
/// Prints each word it gets in brackets, so that two words never look like one.
const SAY: &str = "for word in \"$@\"; do printf '[%s]' \"$word\"; done\n";

/// A tool `pods` with these commands, which are the lines of a map in YAML, and these files.
fn with_commands(commands: &str, files: &[(&str, &str)]) -> Bench {
    let bench = Bench::simple();
    write_commands(&bench, commands);
    bench.write(&format!("{PODS}/main.ts"), "document.title = 'Pods'\n");
    for (name, text) in files {
        bench.write(&format!("{PODS}/{name}"), text);
    }
    bench
}

fn write_commands(bench: &Bench, commands: &str) {
    let text = format!("kind: tool\ntitle: Pods\ncommands:\n{commands}\n");
    bench.write(&format!("{PODS}/extension.yaml"), &text);
}

/// Asks for a command of `pods` with Flab's token.
fn run(server: &Server, name: &str, values: &Value) -> Value {
    server.post(&path(name, "run"), &json!({"values": values}))
}

fn path(name: &str, what: &str) -> String {
    format!("/api/tools/pods/commands/{name}/{what}")
}

/// What a person sees before the command runs.
fn question(server: &Server, name: &str, values: &Value) -> Value {
    let answer = run(server, name, values);
    assert_eq!(answer["result"], "asks", "{answer}");
    answer["question"].clone()
}

fn allow(page: &Page, question: &Value) -> (u16, Value) {
    let name = question["command"].as_str().unwrap();
    let body = json!({"content": question["content"]});
    page.post(&path(name, "allow"), None, &body)
}

/// Has a person allow the tool with a question about this command, if they haven't yet.
fn allowed(bench: &Bench, server: &Server, name: &str, values: &Value) {
    let known = tool(server, "pods")["allowed"].clone();
    if known.as_array().unwrap().contains(&json!(name)) {
        return;
    }
    let page = Page::open(bench, server);
    let question = question(server, name, values);
    assert_eq!(allow(&page, &question), (200, json!({})));
}

#[test]
fn nothing_runs_until_a_person_allowed_it() {
    let bench = with_commands("  say: bash say.sh {text}", &[("say.sh", SAY)]);
    let server = serve(&bench);
    let before = ready(&server, "pods");
    assert_eq!(before["commands"], json!({"say": "bash say.sh {text}"}));
    assert_eq!(before["allowed"], json!([]));
    let text = json!({"text": "hi"});
    let asked = question(&server, "say", &text);
    assert_eq!(asked["text"], "bash say.sh {text}");
    assert_eq!(asked["folder"], json!(bench.path(PODS)));
    assert_eq!(asked["values"], json!(["text"]));
    assert_eq!(asked["files"], json!({"say.sh": SAY}));
    assert_eq!(
        (&asked["seconds"], &asked["megabytes"]),
        (&json!(30), &json!(5))
    );
    assert_eq!(asked["counts_for"], "tool");

    // Only a page, and only for itself. Everyone else could say yes to their own question.
    let content = json!({"content": asked["content"]});
    let page = Page::open(&bench, &server);
    assert_eq!(
        server
            .request("POST", &path("say", "allow"), Some(&content))
            .0,
        403
    );
    assert_eq!(
        page.post(&path("say", "allow"), Some("local/pods"), &content)
            .0,
        403
    );
    question(&server, "say", &text);

    assert_eq!(allow(&page, &asked).0, 200);
    let done = json!({"result": "done", "output": "[hi]", "errors": ""});
    assert_eq!(run(&server, "say", &text), done);
    // Not again for another value, and not after a restart.
    assert_eq!(
        run(&server, "say", &json!({"text": 2.5}))["output"],
        "[2.5]"
    );
    assert_eq!(tool(&server, "pods")["allowed"], json!(["say"]));
    server.stop();
    let server = serve(&bench);
    assert_eq!(run(&server, "say", &text), done);

    // It is private, and nothing of it is in the Flab repository.
    let file = bench.data().join("approvals/pods.json");
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o077, 0, "{mode:o}");
    let approval: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        approval["*"]["by"],
        json!({"who": "person", "through": "page"})
    );
    let changed = bench.git("flab", &["status", "--porcelain", "--untracked-files=all"]);
    assert!(!changed.contains("approvals"), "{changed}");

    // What was taken back is asked for again, as if it was the first time.
    let page = Page::open(&bench, &server);
    assert_eq!(page.post(&path("say", "withdraw"), None, &json!({})).0, 200);
    assert_eq!(tool(&server, "pods")["allowed"], json!([]));
    question(&server, "say", &text);
}

#[test]
fn a_value_is_one_word_whatever_is_in_it() {
    let bench = with_commands(
        "  say: bash say.sh {text} --title={text}\n  rest: bash say.sh -- {text}",
        &[("say.sh", SAY)],
    );
    let evil = bench.path("evil");
    let touch = format!("touch {}", evil.display());
    let server = serve(&bench);
    ready(&server, "pods");
    for name in ["say", "rest"] {
        allowed(&bench, &server, name, &json!({"text": "x"}));
    }
    for hostile in [
        "two words".to_owned(),
        "it's \"quoted\"".to_owned(),
        format!("x; {touch}"),
        format!("$({touch}) `{touch}`"),
        format!("a\n{touch}\n"),
        format!("' ; {touch} ; '"),
        "* ~ $HOME \\".to_owned(),
        String::new(),
    ] {
        let answer = run(&server, "say", &json!({"text": hostile}));
        let expected = format!("[{hostile}][--title={hostile}]");
        assert_eq!(answer["output"], expected, "{answer}");
    }
    assert!(!evil.exists());

    let dash = json!({"values": {"text": "--all"}});
    let (status, refusal) = server.request("POST", &path("say", "run"), Some(&dash));
    assert_eq!(status, 400);
    assert!(
        refusal["error"]
            .as_str()
            .unwrap()
            .contains("begins with a dash"),
        "{refusal}"
    );
    assert_eq!(
        run(&server, "rest", &dash["values"])["output"],
        "[--][--all]"
    );

    for (values, expected) in [
        (json!({}), "it needs a value for `text`"),
        (
            json!({"text": "x", "more": "y"}),
            "it has no value called `more`",
        ),
        (json!({"text": ["x"]}), "should be a text or a number"),
        (json!({"text": "a\0b"}), "no program can get"),
    ] {
        let body = json!({"values": values});
        let (status, refusal) = server.request("POST", &path("say", "run"), Some(&body));
        assert_eq!(status, 400, "{refusal}");
        assert!(
            refusal["error"].as_str().unwrap().contains(expected),
            "{refusal}"
        );
    }
}

#[test]
fn one_yes_is_for_all_commands_of_the_tool_and_for_what_they_become() {
    let bench = with_commands(
        "  say: bash say.sh one\n  more: echo more",
        &[("say.sh", SAY)],
    );
    let server = serve(&bench);
    let first = ready(&server, "pods");
    let none = json!({});
    let asked = question(&server, "say", &none);
    assert_eq!(asked["others"], json!(["echo more"]));
    assert_eq!(allow(&Page::open(&bench, &server), &asked).0, 200);
    assert_eq!(tool(&server, "pods")["allowed"], json!(["say", "more"]));
    assert_eq!(run(&server, "more", &none)["output"], "more\n");

    // Another script, other words and limits, and a command that wasn't there.
    bench.write(&format!("{PODS}/say.sh"), "echo other \"$1\"\n");
    write_commands(
        &bench,
        "  say: { run: bash say.sh two, seconds: 60 }\n  new: echo new",
    );
    let changed = wait_for(&server, "pods", "other commands", |tool| {
        tool["version"] != first["version"] && tool["commands"]["new"].is_string()
    });
    assert_eq!(changed["allowed"], json!(["say", "new"]));
    wait_until("the new script", || {
        run(&server, "say", &none)["output"] == "other two\n"
    });
    assert_eq!(run(&server, "new", &none)["output"], "new\n");

    // Taking it back is for all of them too, whichever is named.
    let page = Page::open(&bench, &server);
    assert_eq!(page.post(&path("new", "withdraw"), None, &none).0, 200);
    question(&server, "say", &none);
    question(&server, "new", &none);
}

#[test]
fn the_question_comes_again_when_the_other_commands_are_others_by_then() {
    let bench = with_commands("  say: echo one\n  more: echo two", &[]);
    let server = serve(&bench);
    ready(&server, "pods");
    let none = json!({});
    let page = Page::open(&bench, &server);
    let seen = question(&server, "say", &none);
    assert_eq!(seen["others"], json!(["echo two"]));

    write_commands(
        &bench,
        "  say: echo one\n  more: echo two\n  last: echo three",
    );
    wait_for(&server, "pods", "one more command", |tool| {
        tool["commands"]["last"].is_string()
    });
    let (status, refusal) = allow(&page, &seen);
    assert_eq!(status, 409, "{refusal}");
    assert_eq!(tool(&server, "pods")["allowed"], json!([]));

    let again = question(&server, "say", &none);
    assert_eq!(again["others"], json!(["echo two", "echo three"]));
    assert_eq!(allow(&page, &again).0, 200);
    assert_eq!(run(&server, "last", &none)["output"], "three\n");
}

/// Flab wrote down a yes to each command before.
#[test]
fn a_yes_to_one_command_from_before_still_counts_for_it() {
    let bench = with_commands("  say: echo one\n  more: echo more", &[]);
    let yes = |folder| {
        json!({
            "content": "of what it was then", "folder": folder,
            "shown": {"entry": "run: echo zero\n", "files": {}},
            "at": "2026-12-24T10:00:00Z", "by": {"who": "person", "through": "page"},
        })
    };
    let old = json!({"say": yes(bench.path(PODS)), "more": yes(bench.path("elsewhere"))});
    fs::create_dir_all(bench.data().join("approvals")).unwrap();
    fs::write(bench.data().join("approvals/pods.json"), old.to_string()).unwrap();
    let server = serve(&bench);
    assert_eq!(ready(&server, "pods")["allowed"], json!(["say"]));
    let none = json!({});
    assert_eq!(run(&server, "say", &none)["output"], "one\n");
    question(&server, "more", &none);
}

#[test]
fn nobody_allows_something_that_changed_while_they_read() {
    let bench = with_commands("  say: bash say.sh one", &[("say.sh", SAY)]);
    let server = serve(&bench);
    let first = ready(&server, "pods");
    let asked = question(&server, "say", &json!({}));
    bench.write(&format!("{PODS}/say.sh"), "echo other\n");
    wait_for(&server, "pods", "a changed script", |tool| {
        tool["version"] != first["version"]
    });
    let page = Page::open(&bench, &server);
    let (status, refusal) = allow(&page, &asked);
    assert_eq!(status, 409, "{refusal}");
    let again = question(&server, "say", &json!({}));
    assert_eq!(again["files"]["say.sh"], "echo other\n");
}

#[test]
fn the_last_version_that_worked_keeps_its_commands_and_scripts() {
    let bench = with_commands("  say: bash say.sh one", &[("say.sh", SAY)]);
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "say", &json!({}));
    // The page is broken, and the script and the command are other ones by now.
    bench.write(&format!("{PODS}/main.ts"), "const = = 1\n");
    bench.write(&format!("{PODS}/say.sh"), "echo other\n");
    write_commands(&bench, "  say: bash say.sh two");
    broken(&server, "pods");
    assert_eq!(run(&server, "say", &json!({}))["output"], "[one]");

    fs::rename(bench.path(PODS), bench.path("elsewhere")).unwrap();
    let body = json!({"values": {}});
    let (status, refusal) = server.request("POST", &path("say", "run"), Some(&body));
    assert_eq!(status, 404, "{refusal}");
}

#[test]
fn a_script_from_elsewhere_is_never_used() {
    let bench = with_commands("  say: bash say.sh", &[]);
    bench.write("elsewhere.sh", "echo outside\n");
    symlink(
        bench.path("elsewhere.sh"),
        bench.path(&format!("{PODS}/say.sh")),
    )
    .unwrap();
    let server = serve(&bench);
    let said = messages(&broken(&server, "pods"));
    assert_eq!(
        said,
        ["tools/pods/extension.yaml:4: `say.sh` is a link that leads out of the tool's folder."]
    );
    let body = json!({"values": {}});
    assert_eq!(
        server.request("POST", &path("say", "run"), Some(&body)).0,
        409
    );

    // A link that takes the place of a script that was allowed doesn't get anywhere either.
    fs::remove_file(bench.path(&format!("{PODS}/say.sh"))).unwrap();
    bench.write(&format!("{PODS}/say.sh"), "echo inside\n");
    ready(&server, "pods");
    allowed(&bench, &server, "say", &json!({}));
    fs::remove_file(bench.path(&format!("{PODS}/say.sh"))).unwrap();
    symlink(
        bench.path("elsewhere.sh"),
        bench.path(&format!("{PODS}/say.sh")),
    )
    .unwrap();
    assert_eq!(run(&server, "say", &json!({}))["output"], "inside\n");
    broken(&server, "pods");
    assert_eq!(run(&server, "say", &json!({}))["output"], "inside\n");
}

#[test]
fn a_command_starts_with_only_the_files_that_were_allowed() {
    let list = "ls -A; . ./lib.sh\n";
    let bench = with_commands(
        "  without: bash list.sh\n  with: { run: ./list.sh, files: [lib.sh] }\n  empty: ls -A",
        &[
            ("list.sh", &format!("#!/bin/sh\n{list}")),
            ("lib.sh", "echo found\n"),
        ],
    );
    let server = serve(&bench);
    ready(&server, "pods");
    let none = json!({});
    for name in ["without", "with", "empty"] {
        allowed(&bench, &server, name, &none);
    }
    let without = run(&server, "without", &none);
    assert_eq!(without["result"], "failed", "{without}");
    assert_eq!(without["output"], "list.sh\n");
    assert!(
        without["reason"].as_str().unwrap().contains("lib.sh"),
        "{without}"
    );
    assert_eq!(
        run(&server, "with", &none)["output"],
        "lib.sh\nlist.sh\nfound\n"
    );
    assert_eq!(run(&server, "empty", &none)["output"], "");
    let left = fs::read_dir(bench.data().join("running")).unwrap();
    assert_eq!(left.count(), 0);
}

#[test]
fn a_command_gets_only_the_variables_it_names() {
    let bench = with_commands(
        "  usual: env\n  more: { run: env, environment: [SOME_TOKEN, MISSING] }",
        &[],
    );
    let ui = bench.ui();
    let variables = [
        ("SOME_TOKEN", "secret-1"),
        ("OTHER_TOKEN", "secret-2"),
        ("LC_TIME", "C"),
    ];
    let server = bench.serve_in(&["--ui", &ui], &variables);
    ready(&server, "pods");
    let none = json!({});
    let asked = question(&server, "more", &none);
    assert_eq!(asked["environment"], json!(["SOME_TOKEN", "MISSING"]));
    assert!(!asked.to_string().contains("secret"), "{asked}");
    for name in ["usual", "more"] {
        allowed(&bench, &server, name, &none);
    }
    let home = format!("HOME={}\n", bench.path("home").display());
    let usual = run(&server, "usual", &none)["output"].to_string();
    let usual: String = serde_json::from_str(&usual).unwrap();
    assert!(usual.contains(&home) && usual.contains("PATH=") && usual.contains("LC_TIME=C"));
    assert!(!usual.contains("secret"), "{usual}");
    // The only one from Flab. It says that `flab` can't do here what only a person may do.
    let from_flab: Vec<_> = usual
        .lines()
        .filter(|line| line.starts_with("FLAB_"))
        .collect();
    assert_eq!(from_flab, ["FLAB_IN_TOOL=yes"]);
    let more = run(&server, "more", &none)["output"].to_string();
    assert!(
        more.contains("SOME_TOKEN=secret-1") && !more.contains("secret-2"),
        "{more}"
    );
}

#[test]
fn a_command_says_how_it_ended() {
    let bench = with_commands(
        "  fails: bash fails.sh\n  missing: no-such-program-here {a}",
        &[(
            "fails.sh",
            "echo some; echo 'first' >&2; echo 'it broke' >&2; exit 3\n",
        )],
    );
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "fails", &json!({}));
    allowed(&bench, &server, "missing", &json!({"a": 1}));
    assert_eq!(
        run(&server, "fails", &json!({})),
        json!({
            "result": "failed", "code": 3, "output": "some\n", "errors": "first\nit broke\n",
            "reason": "“fails” ended with the code 3: it broke",
        })
    );
    let missing = run(&server, "missing", &json!({"a": 1}));
    assert_eq!(
        (&missing["result"], &missing["code"]),
        (&json!("failed"), &Value::Null)
    );
    let reason = missing["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("Flab couldn’t start “no-such-program-here”: "),
        "{reason}"
    );
}

#[test]
fn a_command_that_never_ends_is_ended() {
    let bench = with_commands("  waits: { run: sleep 20, seconds: 1 }", &[]);
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "waits", &json!({}));
    let start = Instant::now();
    let answer = run(&server, "waits", &json!({}));
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "{:?}",
        start.elapsed()
    );
    assert_eq!(
        (&answer["result"], &answer["by"]),
        (&json!("stopped"), &json!("time"))
    );
    assert_eq!(
        answer["reason"],
        "“waits” took longer than 1 seconds, so Flab ended it."
    );
}

#[test]
fn endless_output_is_cut_at_the_limit() {
    // Both would end by themselves after 3 MB.
    let bench = with_commands(
        "  prints: { run: head -c 3000000 /dev/zero, megabytes: 1 }\n  \
         complains: { run: bash complains.sh, megabytes: 1 }\n  \
         fits: { run: head -c 1000000 /dev/zero, megabytes: 1 }",
        &[("complains.sh", "exec head -c 3000000 /dev/zero >&2\n")],
    );
    let server = serve(&bench);
    ready(&server, "pods");
    for (name, field) in [("prints", "output"), ("complains", "errors")] {
        allowed(&bench, &server, name, &json!({}));
        let answer = run(&server, name, &json!({}));
        assert_eq!(
            (&answer["result"], &answer["by"]),
            (&json!("stopped"), &json!("output"))
        );
        assert_eq!(answer[field].as_str().unwrap().len(), 1_000_000);
    }
    allowed(&bench, &server, "fits", &json!({}));
    let answer = run(&server, "fits", &json!({}));
    assert_eq!(answer["result"], "done");
    assert_eq!(answer["output"].as_str().unwrap().len(), 1_000_000);
}

/// Something that a command left in the background keeps the output open. Flab doesn't wait for it,
/// and doesn't end it.
#[test]
fn what_a_command_leaves_behind_holds_up_nobody() {
    let bench = with_commands(
        "  leaves: bash leaves.sh",
        &[(
            "leaves.sh",
            "(sleep 3; echo late > \"$HOME/late\") &\necho done\n",
        )],
    );
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "leaves", &json!({}));
    let start = Instant::now();
    let answer = run(&server, "leaves", &json!({}));
    assert_eq!(
        (&answer["result"], &answer["output"]),
        (&json!("done"), &json!("done\n"))
    );
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "{:?}",
        start.elapsed()
    );
    let late = bench.path("home/late");
    assert!(!late.exists());
    wait_until("what was left behind", || late.exists());
}

/// Writes a line every 20 ms for at most 12 seconds.
const TICKS: &str = "for i in $(seq 600); do echo tick >> \"$HOME/ticks\"; sleep 0.02; done\n";

fn ticks(bench: &Bench) -> usize {
    fs::read_to_string(bench.path("home/ticks")).map_or(0, |text| text.lines().count())
}

/// Waits until nothing is written any more, much earlier than the command would end by itself.
fn assert_ends(bench: &Bench) {
    let start = Instant::now();
    let mut before = ticks(bench);
    loop {
        sleep(Duration::from_millis(400));
        let now = ticks(bench);
        if now == before {
            break;
        }
        before = now;
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "it goes on: {now}"
        );
    }
    assert!(before < 500, "it ended by itself");
}

#[test]
fn a_command_ends_when_its_request_goes_away() {
    let bench = with_commands("  ticks: bash ticks.sh", &[("ticks.sh", TICKS)]);
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "ticks", &json!({}));
    let token = format!("Bearer {}", server.token);
    let headers = [("Host", server.address.as_str()), ("Authorization", &token)];
    let body = json!({"values": {}});
    let request = server.open("POST", &path("ticks", "run"), &headers, Some(&body));
    wait_until("the first ticks", || ticks(&bench) > 5);
    drop(request);
    assert_ends(&bench);
    let running = bench.data().join("running");
    wait_until("its folder to go away", || {
        fs::read_dir(&running).unwrap().count() == 0
    });
}

#[test]
fn a_command_ends_with_flab() {
    let bench = with_commands("  ticks: bash ticks.sh", &[("ticks.sh", TICKS)]);
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "ticks", &json!({}));
    let token = format!("Bearer {}", server.token);
    let headers = [("Host", server.address.as_str()), ("Authorization", &token)];
    let body = json!({"values": {}});
    let _request = server.open("POST", &path("ticks", "run"), &headers, Some(&body));
    wait_until("the first ticks", || ticks(&bench) > 5);
    server.stop();
    assert_ends(&bench);
}

#[test]
fn a_tool_reaches_only_its_own_commands() {
    let bench = with_commands("  say: echo pods", &[]);
    bench.write(
        "flab/tools/other/extension.yaml",
        "kind: tool\ntitle: Other\ncommands: { secret: echo other }\n",
    );
    bench.write("flab/tools/other/main.ts", "1\n");
    let server = serve(&bench);
    ready(&server, "pods");
    ready(&server, "other");
    allowed(&bench, &server, "say", &json!({}));
    let page = Page::open(&bench, &server);
    let body = json!({"values": {}});
    let ask = |path: &str, tool| page.post(path, Some(tool), &body);
    assert_eq!(ask(&path("say", "run"), "local/pods").0, 200);
    // One that it doesn't name, one of another tool, and in the name of another tool.
    assert_eq!(ask(&path("secret", "run"), "local/pods").0, 404);
    let other = "/api/tools/other/commands/secret/run";
    assert_eq!(ask(other, "local/pods").0, 403);
    assert_eq!(ask(&path("say", "run"), "flab/pods").0, 403);
    for (tool, command) in [("..", "say"), ("no", "say"), ("pods", "../say")] {
        let path = format!(
            "/api/tools/{tool}/commands/{}/run",
            command.replace('/', "%2F")
        );
        assert_eq!(server.request("POST", &path, Some(&body)).0, 404, "{path}");
    }

    // The same command in a tool of the same name, somewhere else, is another one.
    fs::create_dir(bench.path("more")).unwrap();
    fs::rename(bench.path(PODS), bench.path("more/pods")).unwrap();
    server.stop();
    let (ui, more) = (bench.ui(), bench.path("more"));
    let server = bench.serve_with(&["--ui", &ui, "--tools", more.to_str().unwrap()]);
    wait_for(&server, "pods", "ready in its new place", |tool| {
        tool["version"].is_string()
    });
    question(&server, "say", &json!({}));
}

/// Flab doesn't look at the other files of a tool with a build of its own, but at these.
#[test]
fn a_changed_script_is_noticed_next_to_a_build_of_its_own() {
    let bench = with_commands("  say: bash scripts/say.sh one", &[]);
    fs::remove_file(bench.path(&format!("{PODS}/main.ts"))).unwrap();
    bench.write(&format!("{PODS}/dist/index.html"), "<title>Pods</title>");
    bench.write(&format!("{PODS}/scripts/say.sh"), SAY);
    let server = serve(&bench);
    ready(&server, "pods");
    allowed(&bench, &server, "say", &json!({}));
    assert_eq!(run(&server, "say", &json!({}))["output"], "[one]");
    bench.write(&format!("{PODS}/scripts/say.sh"), "echo other\n");
    wait_until("the changed script", || {
        run(&server, "say", &json!({}))["output"] == "other\n"
    });
}

/// Asks for a command and gets what it prints as it comes.
fn follow(server: &Server, name: &str) -> BufReader<TcpStream> {
    let token = format!("Bearer {}", server.token);
    let headers = [("Host", server.address.as_str()), ("Authorization", &token)];
    let body = json!({"values": {}, "follow": true});
    let stream = server.open("POST", &path(name, "run"), &headers, Some(&body));
    BufReader::new(stream)
}

/// The next line of JSON. The lines between them belong to HTTP.
fn piece(from: &mut BufReader<TcpStream>) -> Value {
    loop {
        let mut line = String::new();
        assert_ne!(from.read_line(&mut line).unwrap(), 0, "there is no more");
        if line.starts_with('{') {
            return serde_json::from_str(&line).unwrap();
        }
    }
}

/// Waits for a part of the answer that is only a line break. It fails if none comes.
fn empty_line(from: &mut BufReader<TcpStream>) {
    from.get_ref()
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    // As a chunk of HTTP: its length, and then the line break.
    let mut seen = Vec::new();
    let mut byte = [0];
    while !seen.ends_with(b"1\r\n\n\r\n") {
        from.read_exact(&mut byte).expect("an empty line");
        seen.extend(byte);
    }
}

#[test]
fn a_command_that_follows_prints_as_it_goes() {
    let script = "echo one\nuntil test -e \"$HOME/go\"; do sleep 0.02; done\n\
                  printf 'two €'\necho 'no more' >&2\nexit 3\n";
    let commands = "  lines: { run: bash lines.sh, follows: true }\n  short: echo short";
    let bench = with_commands(commands, &[("lines.sh", script)]);
    let server = serve(&bench);
    ready(&server, "pods");
    let body = json!({"values": {}, "follow": true});
    // It asks first, like any other.
    let asked = server.post(&path("lines", "run"), &body);
    assert_eq!(asked["result"], "asks", "{asked}");
    assert_eq!(asked["question"]["follows"], true);
    let page = Page::open(&bench, &server);
    assert_eq!(allow(&page, &asked["question"]).0, 200);
    allowed(&bench, &server, "short", &json!({}));

    let mut lines = follow(&server, "lines");
    assert_eq!(piece(&mut lines), json!({"text": "one\n"}));
    // An empty line follows, so that WebKit doesn't hold the piece back while the command waits.
    empty_line(&mut lines);
    bench.write("home/go", "");
    assert_eq!(piece(&mut lines), json!({"text": "two €"}));
    let ended = piece(&mut lines)["ended"].clone();
    assert_eq!(ended["result"], "failed", "{ended}");
    assert!(ended["reason"].as_str().unwrap().contains("no more"));

    // Each kind is only for its own way of asking.
    let whole = json!({"values": {}});
    for (name, body, hint) in [
        ("lines", &whole, "onText"),
        ("short", &body, "follows: true"),
    ] {
        let (status, answer) = server.request("POST", &path(name, "run"), Some(body));
        assert_eq!(status, 400, "{answer}");
        assert!(answer["error"].as_str().unwrap().contains(hint), "{answer}");
    }
}

#[test]
fn a_silent_command_that_follows_ends_with_its_request_and_with_flab() {
    let commands = "  ticks: { run: bash ticks.sh, follows: true }";
    let bench = with_commands(commands, &[("ticks.sh", TICKS)]);
    let server = serve(&bench);
    ready(&server, "pods");
    let page = Page::open(&bench, &server);
    let body = json!({"values": {}, "follow": true});
    let asked = server.post(&path("ticks", "run"), &body);
    assert_eq!(allow(&page, &asked["question"]).0, 200);

    let lines = follow(&server, "ticks");
    wait_until("the first ticks", || ticks(&bench) > 5);
    drop(lines);
    assert_ends(&bench);
    let running = bench.data().join("running");
    wait_until("its folder to go away", || {
        fs::read_dir(&running).unwrap().count() == 0
    });

    fs::remove_file(bench.path("home/ticks")).unwrap();
    let _lines = follow(&server, "ticks");
    wait_until("the first ticks", || ticks(&bench) > 5);
    server.stop();
    assert_ends(&bench);
}

#[test]
fn a_command_that_prints_faster_than_somebody_reads_waits() {
    // Without an end, it would fill the memory or the disk if anything kept it all.
    let script = "n=0\nwhile [ $n -lt 40000 ]; do n=$((n + 1)); echo \"line $n of many, many more\"; \
                  done\necho done > \"$HOME/done\"\n";
    let commands = "  many: { run: bash many.sh, follows: true }";
    let bench = with_commands(commands, &[("many.sh", script)]);
    let server = serve(&bench);
    ready(&server, "pods");
    let page = Page::open(&bench, &server);
    let body = json!({"values": {}, "follow": true});
    let asked = server.post(&path("many", "run"), &body);
    assert_eq!(allow(&page, &asked["question"]).0, 200);

    let mut lines = follow(&server, "many");
    let mut text = String::new();
    loop {
        let next = piece(&mut lines);
        match next["text"].as_str() {
            Some(more) => text += more,
            None => break assert_eq!(next["ended"]["result"], "done", "{next}"),
        }
    }
    // Nothing is missing, twice or in another order.
    let numbers = text.lines().map(|line| line.split(' ').nth(1).unwrap());
    let numbers: Vec<usize> = numbers.map(|number| number.parse().unwrap()).collect();
    assert_eq!(numbers, (1..=40_000).collect::<Vec<_>>());
}

/// What a tool shows can come from anywhere, and an address can carry out what it read.
#[test]
fn only_a_person_says_which_servers_a_tool_may_open_pages_of_and_that_lasts() {
    let bench = with_commands("  say: echo one", &[]);
    let server = serve(&bench);
    assert_eq!(ready(&server, "pods")["opens"], json!([]));
    let github = json!({"server": "https://github.com"});
    let allow = "/api/tools/pods/links/allow";
    // A key of Flab's in a terminal, which an agent can have too.
    assert_eq!(server.request("POST", allow, Some(&github)).0, 403);
    let page = Page::open(&bench, &server);
    let wrong = json!({"server": "https://github.com/a"});
    assert_eq!(page.post(allow, None, &wrong).0, 400);
    assert_eq!(page.post(allow, None, &github).0, 200);
    let opens = || tool(&server, "pods")["opens"].clone();
    assert_eq!(opens(), json!(["https://github.com"]));

    // It isn't a yes to the commands, and theirs doesn't end with it or the other way round.
    let asked = question(&server, "say", &json!({}));
    assert_eq!(self::allow(&page, &asked).0, 200);
    assert_eq!(opens(), json!(["https://github.com"]));
    let withdraw = "/api/tools/pods/links/withdraw";
    assert_eq!(page.post(withdraw, None, &json!({})).0, 200);
    assert_eq!(opens(), json!([]));
    assert_eq!(tool(&server, "pods")["allowed"], json!(["say"]));
}
