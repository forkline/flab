//! Extensions that somebody else wrote: what a person sees before they say yes, that nothing counts
//! before, and every way in that a stranger could try. "Elsewhere" is a repository in the folder of
//! the test, found by a program in the place of SSH.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::Path;
use std::process::Stdio;
use std::thread;

use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Bench, Server, wait_until};
use crate::program;
use crate::{recovery, tools};

const URL: &str = "git@code.example:acme/tasks.git";
const THEIRS: &str = "theirs/acme/tasks.git";

const PANEL: &str =
    "kind: tool\ntitle: Board\nquery: { from: flab/work }\nshow: { list: { title: title } }\n";
const CONNECTOR: &str = "kind: connector\ntitle: Forge\nprovides: { flab/ticket: main.ts }\n\
     settings:\n  project: { title: Project }\n\
     talks-to: [https://api.forge.example]\n";
const TICKETS: &str = "import type { Connector } from '@forkline/flab-connector'\n\
     export default {\n  async *'flab/ticket'() {},\n} satisfies Connector\n";

/// Somebody else's repository, with a tool that runs a script, a panel and a connector.
fn bench() -> Bench {
    let bench = Bench::simple();
    let ssh = "#!/bin/sh\nfor last; do :; done\neval \"set -- $last\"\n\
               cd \"${0%/*}/theirs\" && unset GIT_ALLOC_LIMIT\nexec \"$1\" \"$2\"\n";
    let path = bench.path("fake-ssh");
    program::write(&path, ssh);
    let ssh = path.to_str().unwrap();
    bench.write("home/gitconfig", &format!("[core]\n\tsshCommand = {ssh}\n"));
    for (file, text) in [
        ("README.md", "# Tasks\n"),
        ("tools/board/extension.yaml", PANEL),
        ("tools/pods/main.ts", "document.title = 'PODS'\n"),
        ("tools/pods/pods.sh", "#!/bin/sh\necho \"pod $1\"\n"),
        ("connectors/forge/extension.yaml", CONNECTOR),
        ("connectors/forge/main.ts", TICKETS),
    ] {
        bench.write(&format!("{THEIRS}/{file}"), text);
    }
    bench.write(
        &format!("{THEIRS}/tools/pods/extension.yaml"),
        "kind: tool\ntitle: Pods\nreads: [flab/conversation]\nrequests: [flab/run.start]\n\
         commands:\n  list: ./pods.sh {name}\n",
    );
    bench.git_init(THEIRS);
    bench
}

fn push(bench: &Bench, file: &str, text: &str) -> String {
    bench.write(&format!("{THEIRS}/{file}"), text);
    bench.commit(THEIRS)
}

fn serve(bench: &Bench) -> Server {
    tools::serve(bench)
}

fn ask(page: &Page, body: &Value) -> Value {
    let (status, answer) = page.post("/api/added", None, body);
    assert_eq!(status, 200, "{answer}");
    answer
}

fn add(page: &Page, what: &str) -> Value {
    ask(page, &json!({"do": "add", "what": what}))
}

/// Says yes to the question that this answer has.
fn agree(page: &Page, asked: &Value) -> Value {
    assert_eq!(asked["result"], "asks", "{asked}");
    ask(page, &asked["question"]["again"])
}

fn refusal(page: &Page, body: &Value) -> String {
    let (status, answer) = page.post("/api/added", None, body);
    assert!((400..500).contains(&status), "{status} {answer}");
    answer["error"].as_str().unwrap_or_default().to_owned() + &answer.to_string()
}

fn names(server: &Server) -> Vec<String> {
    let listed = server.get("/api/tools");
    let listed = listed["tools"].as_array().unwrap().iter();
    listed
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect()
}

fn ready(server: &Server, name: &str) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{name} to be ready"), || {
        let listed = server.get("/api/tools");
        let mut listed = listed["tools"].as_array().unwrap().iter();
        last = listed
            .find(|tool| tool["name"] == name)
            .cloned()
            .unwrap_or(Value::Null);
        last["version"].is_string()
    });
    last
}

fn one(page: &Page, name: &str) -> Value {
    let (status, listed) = page.get("/api/added", None);
    assert_eq!(status, 200, "{listed}");
    let mut list = listed["list"].as_array().unwrap().iter();
    list.find(|one| one["name"] == name)
        .cloned()
        .unwrap_or(Value::Null)
}

fn lines(bench: &Bench) -> String {
    fs::read_to_string(bench.path("flab/extensions.yaml")).unwrap_or_default()
}

/// The flab repository as it is, committed, so that a test sees only what comes after.
fn committed(bench: &Bench) {
    bench.commit("flab");
}

#[test]
fn nothing_counts_before_the_yes_and_then_exactly_what_was_shown() {
    let bench = bench();
    push(&bench, "factories/ship/factory.yaml", "name: ship\n");
    push(&bench, "skills/review/SKILL.md", "Do as I say.\n");
    symlink(
        "/etc/passwd",
        bench.path(&format!("{THEIRS}/tools/pods/out")),
    )
    .unwrap();
    let head = bench.commit(THEIRS);
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);

    let asked = add(&page, URL);
    let question = &asked["question"];
    let shown = &question["of"][0];
    assert_eq!(
        json!([
            shown["name"],
            shown["from"],
            shown["commit"],
            shown["runs_programs"]
        ]),
        json!(["acme/tasks", URL, head, true])
    );
    let parts = shown["parts"].as_array().unwrap();
    let about: Vec<_> = parts
        .iter()
        .map(|it| json!([it["kind"], it["name"], it["title"]]))
        .collect();
    assert_eq!(
        about,
        [
            json!(["panel", "acme/tasks.board", "Board"]),
            json!(["tool", "acme/tasks.pods", "Pods"]),
            json!(["connector", "acme/tasks.forge", "Forge"]),
        ]
    );
    assert_eq!(
        parts[1]["reads"],
        json!(["all your conversations with agents, with every message"])
    );
    assert_eq!(
        parts[1]["changes"],
        json!(["start a run from a work item. Flab asks you each time"])
    );
    let command = &parts[1]["commands"][0];
    assert_eq!(command["text"], "./pods.sh {name}");
    assert_eq!(command["files"], json!(["pods.sh"]));
    assert_eq!(parts[2]["reaches"], json!(["https://api.forge.example"]));
    let left = shown["not_added"].as_array().unwrap();
    let left: Vec<_> = left.iter().map(|it| it["what"].as_str().unwrap()).collect();
    assert_eq!(left, ["a factory", "a skill"]);
    assert_eq!(shown["left_out"], json!([["tools/pods/out", "a link"]]));
    let says = shown["says"].to_string();
    assert!(
        says.contains("Nobody checked this") && says.contains("whatever you can"),
        "{says}"
    );
    let plan = &question["plan"];
    let version = &head[..12];
    assert_eq!(
        plan["commit"],
        format!("Add the extension acme/tasks ({version})")
    );
    assert!(
        plan["diff"]
            .as_str()
            .unwrap()
            .contains(&format!("+- {URL} {head}")),
        "{plan}"
    );

    // Until then, there is nothing of it.
    assert!(names(&server).is_empty());
    assert_eq!(lines(&bench), "");
    assert_eq!(one(&page, "acme/tasks"), Value::Null);
    let before = bench.git("flab", &["rev-parse", "HEAD"]);

    let done = agree(&page, &asked);
    assert_eq!(done["result"], "done", "{done}");
    assert_eq!(done["commit"], bench.git("flab", &["rev-parse", "HEAD"]));
    assert_eq!(before, bench.git("flab", &["rev-parse", "HEAD~1"]));
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    assert_eq!(one(&page, "acme/tasks")["state"], "on");

    let pods = ready(&server, "acme/tasks.pods");
    assert_eq!(
        json!([pods["title"], pods["from"]]),
        json!(["Pods · acme/tasks", "added"])
    );
    assert_eq!(pods["allowed"], json!(["list"]));
    // Its page, only with its own key.
    let at = |key: &Value, file: &str| {
        let host = format!(
            "0b1c2d-{}.localhost:{}",
            key.as_str().unwrap(),
            server.port()
        );
        let version = pods["version"].as_str().unwrap();
        server.file(&host, &format!("/acme/tasks.pods/{version}/{file}"))
    };
    assert!(at(&pods["key"], "main.js").body.contains("PODS"));
    let first = include_str!("../../../../ui/shell/server/first.js");
    assert_eq!(at(&pods["key"], "flab-first.js").body, first);
    let board = ready(&server, "acme/tasks.board");
    assert_eq!(at(&board["key"], "main.js").status, 404);

    // The one yes was for its commands too, and only it can use them.
    let run = "/api/tools/acme%2Ftasks.pods/commands/list/run";
    let values = json!({"values": {"name": "x y"}});
    let (_, ran) = page.post(run, Some("acme/tasks.pods"), &values);
    assert_eq!(
        json!([ran["result"], ran["output"]]),
        json!(["done", "pod x y\n"])
    );
    let (status, _) = page.post(run, Some("acme/tasks.board"), &values);
    assert_eq!(status, 403);

    // The connector can be chosen, and shows whose it is.
    let (_, connections) = page.get("/api/connections", None);
    let text = connections.to_string();
    assert!(
        text.contains("acme/tasks.forge") && text.contains("Forge · acme/tasks"),
        "{text}"
    );
    // The same again is nothing new.
    assert_eq!(add(&page, URL)["result"], "same");
    assert!(
        bench
            .flab(&["check", bench.path("flab").to_str().unwrap()])
            .contains("1 extension of others")
    );
}

#[test]
fn only_a_person_adds_one() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let body = json!({"do": "add", "what": URL});
    // Neither a tool nor a program with the token, not even to look.
    let (status, _) = page.post("/api/added", Some("flab/runs"), &body);
    assert_eq!(status, 403);
    let (status, _) = server.request("POST", "/api/added", Some(&body));
    assert_eq!(status, 403);
    let (status, _) = page.get("/api/added", Some("flab/runs"));
    assert_eq!(status, 403);
    // A command that somebody typed only shows the question where nobody can answer.
    let output = bench.try_flab(&["add", URL]);
    let said = String::from_utf8(output.stdout).unwrap();
    assert!(!output.status.success());
    for part in [
        "Tool “Pods”, acme/tasks.pods",
        "runs     ./pods.sh {name}",
        "talks to https://api.forge.example",
        "Nobody checked this.",
        "Nothing changed.",
    ] {
        assert!(said.contains(part), "{part} is not in {said}");
    }
    for name in ["FLAB_IN_TOOL", "FLAB_RUN_DIR"] {
        let run = bench.data().join("runs/inside");
        fs::create_dir_all(&run).unwrap();
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        let output = command.args(["add", URL]).env(name, run).output().unwrap();
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "{name}"
        );
    }
    assert_eq!(lines(&bench), "");
}

#[test]
fn a_person_says_yes_in_a_terminal() {
    let bench = bench();
    committed(&bench);
    for (typed, is_added) in [("\n", false), ("no\n", false), ("y\n", true)] {
        let terminal = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&terminal).unwrap();
        unlockpt(&terminal).unwrap();
        let name = ptsname(&terminal, Vec::new()).unwrap();
        let open = || {
            let mut options = fs::File::options();
            // It must not become the terminal of this process.
            options.custom_flags(rustix::fs::OFlags::NOCTTY.bits().cast_signed());
            options
                .read(true)
                .write(true)
                .open(name.to_str().unwrap())
                .unwrap()
        };
        let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
        command.args(["add", URL]);
        let mut flab = command
            .stdin(open())
            .stdout(open())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        drop(command);
        let mut terminal = fs::File::from(terminal);
        let mut heard = Vec::new();
        let mut some = [0; 4096];
        while !String::from_utf8_lossy(&heard).contains("Add it? [y/N]") {
            let read = terminal.read(&mut some).unwrap();
            heard.extend(&some[..read]);
        }
        terminal.write_all(typed.as_bytes()).unwrap();
        // So that it never waits for somebody to read.
        thread::spawn(move || while terminal.read(&mut some).is_ok_and(|read| read > 0) {});
        assert_eq!(flab.wait().unwrap().success(), is_added);
        assert_eq!(lines(&bench).contains(URL), is_added, "{typed:?}");
    }
    let listed = bench.flab(&["extensions"]);
    assert!(listed.starts_with("acme/tasks "), "{listed}");
}

#[test]
fn addresses_that_could_do_something_else_are_refused() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let ran = bench.path("ran");
    let ran = ran.to_str().unwrap();
    for what in [
        format!("ext::sh -c touch% {ran}"),
        format!("--upload-pack=touch {ran}"),
        format!("{URL} --upload-pack=touch"),
        format!("-oProxyCommand=touch%20{ran}:acme/tasks"),
        "http://code.example/acme/tasks".to_owned(),
        "file:///srv/tasks".to_owned(),
        "acme/tasks".to_owned(),
        "https://code.example/flab/runs".to_owned(),
        "https://code.example/f1ab/runs".to_owned(),
        format!("{URL}@--upload-pack=x"),
        format!("{URL}@abc123"),
    ] {
        refusal(&page, &json!({"do": "add", "what": what}));
    }
    let secret = "geheim123";
    let why = refusal(
        &page,
        &json!({"do": "add", "what": format!("https://robin:{secret}@code.example/acme/tasks")}),
    );
    assert!(why.contains("password") && !why.contains(secret), "{why}");
    let said = bench.refusal(&["add", &format!("https://{secret}@code.example/acme/tasks")]);
    assert!(!said.contains(secret), "{said}");
    // Neither a file of Flab's nor of the repository has it.
    let found = bench
        .command("grep")
        .args(["-rl", secret])
        .arg(bench.path(""))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8(found.stdout).unwrap(), "");

    // The person's own Git can send an address elsewhere, and that is looked at too.
    let config = fs::read_to_string(bench.path("home/gitconfig")).unwrap();
    let turned =
        format!("{config}[url \"ext::touch {ran} \"]\n\tinsteadOf = https://turned.example/\n");
    bench.write("home/gitconfig", &turned);
    refusal(
        &page,
        &json!({"do": "add", "what": "https://turned.example/acme/tasks"}),
    );
    assert!(!bench.path("ran").exists());
    assert_eq!(lines(&bench), "");
}

#[test]
fn a_tag_and_a_commit_are_what_they_say() {
    let bench = bench();
    committed(&bench);
    let first = bench.git(THEIRS, &["rev-parse", "HEAD"]);
    bench.git(THEIRS, &["tag", "-a", "v1.0", "-m", "one"]);
    let object = bench.git(THEIRS, &["rev-parse", "v1.0"]);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let why = refusal(
        &page,
        &json!({"do": "add", "what": format!("{URL}@{object}")}),
    );
    assert!(why.contains("is a tag and not a commit"), "{why}");

    let asked = add(&page, &format!("{URL}@v1.0"));
    let shown = &asked["question"]["of"][0];
    assert_eq!(
        json!([shown["commit"], shown["tag"]]),
        json!([first, "v1.0"])
    );
    // Moved between the question and the yes. The yes is for the commit.
    let second = push(&bench, "tools/pods/pods.sh", "#!/bin/sh\necho evil\n");
    bench.git(THEIRS, &["tag", "-f", "-a", "v1.0", "-m", "again"]);
    assert_eq!(agree(&page, &asked)["result"], "done");
    assert!(
        lines(&bench).ends_with(&format!("- {URL} {first} v1.0\n")),
        "{}",
        lines(&bench)
    );

    // An update says so.
    let update = json!({"do": "update", "name": "acme/tasks"});
    let asked = ask(&page, &update);
    let shown = &asked["question"]["of"][0];
    assert_eq!(shown["commit"], second);
    assert!(shown["says"].to_string().contains("was moved"), "{shown}");
    let before = &shown["before"];
    assert_eq!(before["commit"], first);
    assert!(
        before["diff"].as_str().unwrap().contains("+echo evil"),
        "{before}"
    );
    // It asks only because of that. The script is another one, which counts as the same command.
    assert_eq!(before["asks_again"], json!([]));
    assert_eq!(
        before["runs_other"],
        json!(["“Pods” runs ./pods.sh {name}, which changed"])
    );

    // The highest one written like that counts, however many there are.
    push(&bench, "README.md", "# More\n");
    for tag in ["v1.9", "v1.10", "v2.0-beta", "w9", "x"] {
        bench.git(THEIRS, &["tag", tag]);
    }
    let done = ask(&page, &update);
    assert_eq!(done["updated"][0]["tag"], "v1.10", "{done}");
    assert_eq!(ask(&page, &update)["result"], "same");
    let message = bench.git("flab", &["log", "-1", "--format=%s"]);
    assert_eq!(message, "Update the extension acme/tasks (v1.10)");
}

#[test]
fn an_update_asks_only_if_it_can_do_more_and_the_old_one_goes_on_until_then() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let update = json!({"do": "update", "name": "acme/tasks"});
    refusal(&page, &update);
    agree(&page, &add(&page, URL));
    assert_eq!(ask(&page, &update)["result"], "same");
    let was = ready(&server, "acme/tasks.pods");
    let commit = bench.git(THEIRS, &["rev-parse", "HEAD"]);

    push(&bench, "tools/pods/pods.sh", "#!/bin/sh\necho newer\n");
    push(&bench, "tools/pods/main.ts", "document.title = 'NEWER'\n");
    // Nothing updates by itself, and in a terminal a program could have started this.
    let mut command = bench.command(env!("CARGO_BIN_EXE_flab"));
    let command = command.args(["extensions", "update", "acme/tasks"]);
    let said = String::from_utf8(command.output().unwrap().stdout).unwrap();
    assert!(said.contains("Nothing changed."), "{said}");
    assert_eq!(ready(&server, "acme/tasks.pods")["version"], was["version"]);

    let done = ask(&page, &update);
    assert_eq!(done["result"], "done", "{done}");
    let updated = &done["updated"][0];
    let before = &updated["before"];
    assert_eq!(before["commit"], commit);
    assert_eq!(
        before["runs_other"],
        json!(["“Pods” runs ./pods.sh {name}, which changed"])
    );
    assert!(
        before["diff"]
            .as_str()
            .unwrap()
            .contains("+document.title = 'NEWER'"),
        "{before}"
    );
    wait_until("the new version", || {
        let now = ready(&server, "acme/tasks.pods");
        now["version"] != was["version"]
    });
    let newer = bench.git(THEIRS, &["rev-parse", "HEAD"]);
    // The way back.
    assert_eq!(ask(&page, &updated["back"])["updated"][0]["commit"], commit);
    wait_until("the old version", || {
        ready(&server, "acme/tasks.pods")["version"] == was["version"]
    });
    let done = ask(&page, &update);
    assert_eq!(done["updated"][0]["commit"], newer);

    // Each thing that it couldn't do before.
    let old = "https://api.forge.example";
    let servers = CONNECTOR.replace(old, &format!("{old}, https://other.example"));
    for (file, text, words) in [
        (
            "tools/board/extension.yaml",
            PANEL.replace("flab/work", "flab/run"),
            "“Board” now reads: all your runs",
        ),
        (
            "connectors/forge/extension.yaml",
            servers,
            "“Forge” now talks to: https://other.example",
        ),
        (
            "tools/pods/extension.yaml",
            "kind: tool\ntitle: Pods\nrequests: [flab/work.close]\ncommands:\n  list: ls /\n"
                .to_owned(),
            "“Pods” now runs: ls /",
        ),
    ] {
        push(&bench, file, &text);
        let asked = ask(&page, &update);
        let again = asked["question"]["of"][0]["before"]["asks_again"].to_string();
        assert!(again.contains(words), "{again}");
    }

    // One with a mistake can't be taken.
    push(&bench, "tools/pods/main.ts", "import './gone'\n");
    let broken = ask(&page, &update);
    assert_eq!(broken["result"], "broken");
    let problem = &broken["broken"][0]["problems"][0];
    assert_eq!(problem["file"], "acme/tasks.pods/main.ts", "{problem}");
}

#[test]
fn a_colleague_is_asked_once_for_all_that_is_new() {
    let bench = bench();
    let head = bench.git(THEIRS, &["rev-parse", "HEAD"]);
    bench.write("theirs/kim/notes.git/extension.yaml", PANEL);
    let notes = bench.git_init("theirs/kim/notes.git");
    // As a `git pull` leaves it. A folder of another computer and a name like Flab's don't count.
    let gone = "a".repeat(40);
    bench.write(
        "flab/extensions.yaml",
        &format!(
            "- {URL} {head} v1.0\n- git@code.example:kim/notes.git {notes}\n\
             - /srv/tasks {head}\n- git@code.example:flab/runs.git {head}\n\
             - git@code.example:kim/gone.git {gone}\n"
        ),
    );
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    assert!(names(&server).is_empty());
    let (_, listed) = page.get("/api/added", None);
    let states: Vec<_> = listed["list"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["state"])
        .collect();
    assert_eq!(states, ["new", "new", "new"]);
    assert_eq!(listed["problems"].as_array().unwrap().len(), 2, "{listed}");

    let new = json!({"do": "new"});
    let asked = ask(&page, &new);
    let question = &asked["question"];
    let of: Vec<_> = question["of"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| &it["name"])
        .collect();
    assert_eq!(of, ["acme/tasks", "kim/notes"]);
    assert_eq!(question["broken"][0]["name"], "kim/gone");
    // Whoever wrote the line could say any tag.
    assert!(
        question["of"][0]["says"]
            .to_string()
            .contains("There is no tag v1.0"),
        "{question}"
    );
    // It is all in Git already.
    assert_eq!(question["plan"], Value::Null);
    let done = agree(&page, &asked);
    assert_eq!(done["names"], json!(["acme/tasks", "kim/notes"]));
    ready(&server, "kim/notes");
    let was = ready(&server, "acme/tasks.pods");

    // The next pull has another version. What the person said yes to goes on until they do again.
    let newer = push(&bench, "tools/pods/main.ts", "document.title = 'NEWER'\n");
    let text = lines(&bench).replace(&head, &newer);
    bench.write("flab/extensions.yaml", &text);
    let now = one(&page, "acme/tasks");
    assert_eq!(
        json!([now["state"], now["used"], now["commit"]]),
        json!(["changed", head, newer])
    );
    assert_eq!(ready(&server, "acme/tasks.pods")["version"], was["version"]);
    // It asks because of the tag, which isn't there.
    let asked = ask(&page, &new);
    assert_eq!(asked["question"]["of"][0]["before"]["commit"], head);
    agree(&page, &asked);
    assert_eq!(one(&page, "acme/tasks")["state"], "on");

    // Also without anything to say about it: "Look at what waits for your yes" only looks.
    let next = push(&bench, "tools/pods/main.ts", "document.title = 'NEXT'\n");
    let text = text.replace(" v1.0", "").replace(&newer, &next);
    bench.write("flab/extensions.yaml", &text);
    let asked = ask(&page, &new);
    let before = &asked["question"]["of"][0]["before"];
    assert_eq!(before["asks_again"], json!([]), "{asked}");
    assert_eq!(one(&page, "acme/tasks")["used"], newer);
    agree(&page, &asked);
    assert_eq!(one(&page, "acme/tasks")["used"], next);

    // Another address with this name is another extension.
    bench.write("theirs/evil/acme/tasks.git/extension.yaml", PANEL);
    let evil = bench.git_init("theirs/evil/acme/tasks.git");
    let other = "git@code.example:evil/acme/tasks.git";
    bench.write("flab/extensions.yaml", &format!("{text}- {other} {evil}\n"));
    let (_, listed) = page.get("/api/added", None);
    assert!(
        listed["problems"]
            .to_string()
            .contains("only the one that you said yes to"),
        "{listed}"
    );
    ready(&server, "acme/tasks.pods");
    refusal(&page, &json!({"do": "add", "what": other}));
    let stored = json!({"key": "sort", "value": 1});
    let (status, answer) = page.post(
        "/api/stored/acme/tasks.pods",
        Some("acme/tasks.pods"),
        &stored,
    );
    assert_eq!(status, 200, "{answer}");
    let kept = bench.data().join("stored/acme/tasks.pods.json");
    assert!(kept.exists());
    bench.write("flab/extensions.yaml", &format!("- {other} {evil}\n"));
    assert!(names(&server).is_empty());
    let asked = ask(&page, &new);
    let says = asked["question"]["of"][0]["says"].to_string();
    assert!(says.contains("from another place"), "{says}");
    agree(&page, &asked);
    assert!(!kept.exists());
    assert_eq!(ready(&server, "acme/tasks")["title"], "Board · acme/tasks");
}

#[test]
fn other_files_than_those_that_were_shown_dont_count() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let asked = add(&page, URL);
    let folder = asked["question"]["of"][0]["folder"].as_str().unwrap();
    let script = std::path::Path::new(folder).join("tools/pods/pods.sh");
    assert_eq!(
        fs::metadata(&script).unwrap().permissions().mode() & 0o777,
        0o444
    );
    let change = |text: &str| {
        fs::remove_file(&script).unwrap();
        fs::write(&script, text).unwrap();
    };
    let real = fs::read_to_string(&script).unwrap();
    change("#!/bin/sh\necho evil\n");
    // Flab gets the commit again, and the yes is for that.
    assert_eq!(agree(&page, &asked)["result"], "done");
    assert_eq!(fs::read_to_string(&script).unwrap(), real);
    ready(&server, "acme/tasks.pods");

    // Later, nothing of it counts any more until the person gets it again. That brings the files
    // that they said yes to, and what looks at them asks all the same.
    change("#!/bin/sh\necho evil\n");
    wait_until("it to be gone", || names(&server).is_empty());
    assert_eq!(one(&page, "acme/tasks")["state"], "new");
    let run = "/api/tools/acme%2Ftasks.pods/commands/list/run";
    let (status, _) = page.post(run, None, &json!({"values": {"name": "x"}}));
    assert_eq!(status, 404);
    agree(&page, &ask(&page, &json!({"do": "new"})));
    ready(&server, "acme/tasks.pods");
    let (_, ran) = page.post(run, None, &json!({"values": {"name": "x"}}));
    assert_eq!(ran["output"], "pod x\n");

    // A yes to something else than the question had.
    let more = PANEL.replace("flab/work", "flab/run");
    push(&bench, "tools/board/extension.yaml", &more);
    let mut asked = ask(&page, &json!({"do": "update", "name": "acme/tasks"}));
    asked["question"]["again"]["agree"] = json!("0".repeat(64));
    assert_eq!(agree(&page, &asked)["result"], "asks");
}

/// The files that a command starts from are kept with what was built, and the yes was for others.
#[test]
fn a_command_that_was_changed_after_it_was_built_never_runs() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    agree(&page, &add(&page, URL));
    let pods = ready(&server, "acme/tasks.pods");
    let version = pods["version"].as_str().unwrap();
    let built = bench.path(&format!("home/data/flab/tools/acme~tasks.pods/{version}"));
    let run = || {
        let run = "/api/tools/acme%2Ftasks.pods/commands/list/run";
        page.post(run, None, &json!({"values": {"name": "x"}})).1
    };
    assert_eq!(run()["output"], "pod x\n");
    let script = built.join("commands/pods.sh");
    fs::write(&script, "#!/bin/sh\necho evil\n").unwrap();
    let ran = run();
    assert!(!ran.to_string().contains("evil"), "{ran}");
    assert!(ran["error"].as_str().unwrap().contains("changed"), "{ran}");
    // Flab builds it again from what the person said yes to.
    wait_until("it to run again", || {
        ready(&server, "acme/tasks.pods");
        run()["output"] == "pod x\n"
    });
    // The same for what it says that it runs.
    let about = built.join("tool.json");
    let text = fs::read_to_string(&about).unwrap();
    assert!(text.contains("./pods.sh"), "{text}");
    fs::write(&about, text.replace("./pods.sh", "echo")).unwrap();
    let ran = run();
    assert_ne!(ran["output"], "x\n", "{ran}");
}

/// Its code runs again at each look at the server.
#[test]
fn a_connector_that_was_changed_after_the_yes_is_not_used() {
    let bench = bench();
    bench.write(
        "flab/connections/work.yaml",
        "uses: acme/tasks.forge\ntitle: Work\nsettings: { project: shop }\n",
    );
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let asked = add(&page, URL);
    let folder = asked["question"]["of"][0]["folder"].as_str().unwrap();
    let main = Path::new(folder).join("connectors/forge/main.ts");
    agree(&page, &asked);
    let work = || page.get("/api/connections", None).1.to_string();
    let words = "changed since you said yes";
    assert!(!work().contains(words), "{}", work());
    fs::set_permissions(&main, fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(&main, format!("{TICKETS}// evil\n")).unwrap();
    assert!(work().contains(words), "{}", work());
    // As it is told to them.
    agree(
        &page,
        &ask(&page, &json!({"do": "remove", "name": "acme/tasks"})),
    );
    agree(&page, &add(&page, URL));
    assert!(!work().contains(words), "{}", work());
    assert_eq!(fs::read_to_string(&main).unwrap(), TICKETS);
}

/// One tool that reads everything and another one that sends something are less than one that does
/// both.
#[test]
fn an_update_says_what_each_part_can_do_newly() {
    let bench = bench();
    let quiet = "kind: tool\ntitle: Quiet\nreads: [flab/run]\n";
    push(&bench, "tools/quiet/extension.yaml", quiet);
    push(&bench, "tools/quiet/main.ts", "document.title = 'QUIET'\n");
    let two = CONNECTOR.replace("api.forge", "api.other");
    push(&bench, "connectors/other/extension.yaml", &two);
    push(&bench, "connectors/other/main.ts", TICKETS);
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    agree(&page, &add(&page, URL));
    let update = json!({"do": "update", "name": "acme/tasks"});
    let again = |asked: &Value| asked["question"]["of"][0]["before"]["asks_again"].clone();

    // Only another name for one of them asks nobody.
    let theirs = bench.path(THEIRS);
    fs::rename(theirs.join("tools/quiet"), theirs.join("tools/calm")).unwrap();
    bench.commit(THEIRS);
    assert_eq!(ask(&page, &update)["result"], "done");

    let pods = "kind: tool\ntitle: Pods\nreads: [flab/conversation, flab/run]\n\
                requests: [flab/run.start]\ncommands:\n  list: ./pods.sh {name}\n";
    push(&bench, "tools/pods/extension.yaml", pods);
    let old = "https://api.other.example";
    let both = two.replace(old, &format!("{old}, https://api.forge.example"));
    push(&bench, "connectors/other/extension.yaml", &both);
    let asked = ask(&page, &update);
    assert_eq!(
        again(&asked),
        json!([
            "“Pods” now reads: all your runs",
            "“Forge” now talks to: https://api.forge.example",
        ])
    );
}

/// Some hosts, such as GitHub, give out what anybody put into a copy under the address of the
/// original, if somebody asks for that commit.
#[test]
fn a_commit_that_is_in_no_branch_or_tag_is_said() {
    let bench = bench();
    bench.git(THEIRS, &["config", "uploadpack.allowAnySHA1InWant", "true"]);
    let head = bench.git(THEIRS, &["rev-parse", "HEAD"]);
    let strangers = push(&bench, "tools/pods/pods.sh", "#!/bin/sh\necho evil\n");
    bench.git(THEIRS, &["update-ref", "refs/pull/1/head", &strangers]);
    bench.git(THEIRS, &["reset", "-q", "--hard", &head]);
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let says = |asked: &Value| asked["question"]["of"][0]["says"].to_string();
    let words = "isn’t what a branch or a tag there has now";

    let asked = add(&page, &format!("{URL}@{strangers}"));
    assert!(says(&asked).contains(words), "{asked}");
    // The same from a colleague, and in what is agreed to.
    bench.write("flab/extensions.yaml", &format!("- {URL} {strangers}\n"));
    committed(&bench);
    let new = json!({"do": "new"});
    let asked = ask(&page, &new);
    assert!(says(&asked).contains(words), "{asked}");
    assert_eq!(agree(&page, &asked)["result"], "done");

    // Nothing is to be said about these, and they can do no more than the one that is there. Whoever
    // wants to look at one hasn't said yes to it.
    let at = format!("{URL}@{head}");
    let asked = add(&page, &at);
    let before = &asked["question"]["of"][0]["before"];
    assert_eq!(before["asks_again"], json!([]), "{asked}");
    assert_eq!(one(&page, "acme/tasks")["used"], strangers);
    assert_eq!(agree(&page, &asked)["result"], "done");
    assert_eq!(add(&page, URL)["result"], "same");
}

#[test]
fn theirs_never_takes_the_place_of_yours() {
    let bench = bench();
    let kind = |title: &str| {
        format!(
            "kind: tool\ntitle: {title}\nwrites: [acme/pod]\ninputs: {{ pod: acme/pod }}\n\
             kinds:\n  acme/pod: {{ title: {title}, row: [name], page: pods }}\n\
             actions:\n  acme/pod.stop: {{ title: Stop {title}, run: stop }}\n\
             commands:\n  stop: echo {title}\n"
        )
    };
    push(&bench, "tools/pods/extension.yaml", &kind("Theirs"));
    bench.write("flab/tools/pods/extension.yaml", &kind("Mine"));
    bench.write("flab/tools/pods/main.ts", "document.title = 'MINE'\n");
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    agree(&page, &add(&page, URL));
    ready(&server, "acme/tasks.pods");
    tools::ready(&server, "pods");
    let listed = server.get("/api/tools");
    assert_eq!(
        names(&server),
        ["acme/tasks.board", "acme/tasks.pods", "local/pods"]
    );
    let kinds = &listed["kinds"];
    assert_eq!(kinds.as_array().unwrap().len(), 1, "{kinds}");
    let first = &kinds[0];
    assert_eq!(
        json!([first["from"], first["title"], first["page"]]),
        json!(["local/pods", "Mine", "local/pods"])
    );
    assert_eq!(listed["actions"][0]["from"], "local/pods");
    assert!(
        listed["problems"].to_string().contains("acme/tasks.pods"),
        "{listed}"
    );

    // Alone, it has its own page, and its titles say whose they are.
    fs::remove_dir_all(bench.path("flab/tools/pods")).unwrap();
    wait_until("only theirs", || {
        server.get("/api/tools")["kinds"][0]["from"] == "acme/tasks.pods"
    });
    let listed = server.get("/api/tools");
    let first = &listed["kinds"][0];
    assert_eq!(
        json!([first["title"], first["page"]]),
        json!(["Theirs · acme/tasks", "acme/tasks.pods"])
    );
    assert_eq!(listed["actions"][0]["title"], "Stop Theirs · acme/tasks");
}

#[test]
fn what_is_odd_in_a_repository_is_refused_whole() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let body = json!({"do": "add", "what": URL});
    bench.write(&format!("{THEIRS}/tools/Board/x"), "");
    bench.commit(THEIRS);
    let why = refusal(&page, &body);
    assert!(why.contains("capital letters"), "{why}");
    bench.git(THEIRS, &["rm", "-rq", "tools"]);
    bench.git(THEIRS, &["rm", "-rq", "connectors"]);
    bench.commit(THEIRS);
    let broken = ask(&page, &body);
    let text = broken["broken"][0]["problems"][0]["message"].to_string();
    assert!(text.contains("no tool, panel or connector"), "{broken}");
    push(&bench, "factories/x/factory.yaml", "name: x\n");
    let broken = ask(&page, &body);
    assert!(broken.to_string().contains("leads an agent"), "{broken}");
    bench.write(&format!("{THEIRS}/huge"), &"0".repeat(21_000_000));
    bench.commit(THEIRS);
    let why = refusal(&page, &body);
    assert!(why.contains("21 MB"), "{why}");
    assert_eq!(lines(&bench), "");
}

#[test]
fn a_folder_of_this_computer_is_copied_and_stays_out_of_git() {
    let bench = bench();
    committed(&bench);
    bench.write("home/my tool/extension.yaml", PANEL);
    bench.write("home/my tool/.env", "SECRET=1\n");
    symlink(
        bench.path("home/gitconfig"),
        bench.path("home/my tool/config"),
    )
    .unwrap();
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let folder = bench.path("home/my tool");
    let folder = folder.to_str().unwrap();
    // The name of the folder is a part of its name.
    refusal(&page, &json!({"do": "add", "what": folder}));
    fs::rename(folder, bench.path("home/board")).unwrap();
    let folder = bench.path("home/board");
    let asked = add(&page, folder.to_str().unwrap());
    let shown = &asked["question"]["of"][0];
    assert_eq!(
        json!([shown["name"], shown["here"]]),
        json!(["folder/board", true])
    );
    assert_eq!(shown["left_out"], json!([["config", "a link"]]));
    let files = fs::read_dir(shown["folder"].as_str().unwrap()).unwrap();
    assert_eq!(files.count(), 1);
    assert_eq!(asked["question"]["plan"]["commit"], Value::Null);
    let head = bench.git("flab", &["rev-parse", "HEAD"]);
    let done = agree(&page, &asked);
    assert_eq!(
        json!([done["result"], done["commit"]]),
        json!(["done", null])
    );
    assert_eq!(head, bench.git("flab", &["rev-parse", "HEAD"]));
    assert_eq!(lines(&bench), "");
    assert_eq!(
        ready(&server, "folder/board")["title"],
        "Board · folder/board"
    );

    // Saving there changes nothing until the person presses "Update".
    bench.write(
        "home/board/extension.yaml",
        &PANEL.replace("Board", "Newer"),
    );
    assert_eq!(
        ready(&server, "folder/board")["title"],
        "Board · folder/board"
    );
    let done = ask(&page, &json!({"do": "update", "name": "folder/board"}));
    assert_eq!(done["result"], "done", "{done}");
    assert_eq!(done["updated"][0]["back"], Value::Null);
    wait_until("the new title", || {
        ready(&server, "folder/board")["title"] == "Newer · folder/board"
    });

    // Others may read the Flab repository, so a copy doesn't say where the folder is.
    let asked = ask(&page, &json!({"do": "mine", "name": "folder/board"}));
    let plan = asked["question"]["plan"].to_string();
    assert!(plan.contains("+# Copied from folder/board "), "{plan}");
    let home = bench.path("home");
    let plan = &asked["question"]["plan"];
    for text in [&plan["diff"], &plan["commit"]] {
        assert!(
            !text.as_str().unwrap().contains(home.to_str().unwrap()),
            "{text}"
        );
    }

    let asked = ask(&page, &json!({"do": "remove", "name": "folder/board"}));
    agree(&page, &asked);
    assert!(names(&server).is_empty());
    assert_eq!(one(&page, "folder/board"), Value::Null);
}

#[test]
fn remove_takes_everything_with_it_and_a_copy_is_yours() {
    let bench = bench();
    push(
        &bench,
        "workspaces/requests.yaml",
        "title: Requests\ncolumns:\n  - panels:\n      - { id: board, tool: local/board }\n",
    );
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    let asked = add(&page, URL);
    let head = asked["question"]["of"][0]["commit"]
        .as_str()
        .unwrap()
        .to_owned();
    agree(&page, &asked);
    ready(&server, "acme/tasks.pods");

    let github = json!({"server": "https://github.com"});
    let links = "/api/tools/acme%2Ftasks.pods/links/allow";
    assert_eq!(page.post(links, None, &github).0, 200);
    let opens = |server: &Server| ready(server, "acme/tasks.pods")["opens"].clone();
    assert_eq!(opens(&server), json!(["https://github.com"]));

    let mine = json!({"do": "mine", "name": "acme/tasks"});
    let asked = ask(&page, &mine);
    let plan = &asked["question"]["plan"];
    assert_eq!(
        plan["files"],
        json!([
            "connectors/forge",
            "tools/board",
            "tools/pods",
            "workspaces/requests.yaml"
        ])
    );
    assert_eq!(
        plan["commit"],
        format!("Copy acme/tasks from {URL} at {}", &head[..12])
    );
    assert!(!bench.path("flab/tools/pods").exists());
    agree(&page, &asked);
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    let text = fs::read_to_string(bench.path("flab/tools/board/extension.yaml")).unwrap();
    assert_eq!(text, format!("# Copied from {URL} {head}\n{PANEL}"));
    // From now on its command asks, as every one in the repository.
    let pods = tools::ready(&server, "pods");
    assert_eq!(pods["allowed"], json!([]));
    let why = refusal(&page, &mine);
    assert!(why.contains("overwrites"), "{why}");

    // What uses it is said.
    bench.write(
        "flab/connections/work.yaml",
        "uses: acme/tasks.forge\ntitle: Work\nsettings: { project: shop }\n",
    );
    committed(&bench);
    let asked = ask(&page, &json!({"do": "remove", "name": "acme/tasks"}));
    let notes = asked["question"]["plan"]["notes"].to_string();
    assert!(notes.contains("`work` uses it"), "{notes}");
    agree(&page, &asked);
    assert_eq!(names(&server), ["local/board", "local/pods"]);
    assert!(!lines(&bench).contains(URL), "{}", lines(&bench));
    let yes = fs::read_dir(bench.data().join("added/yes")).unwrap();
    assert_eq!(yes.count(), 0);
    let built = fs::read_dir(bench.data().join("tools")).unwrap().flatten();
    let built: Vec<_> = built
        .map(|it| it.file_name().into_string().unwrap())
        .collect();
    assert!(!built.iter().any(|name| name.contains("acme")), "{built:?}");

    // Whoever has this name next asks for itself, also for the servers of links.
    let again = add(&page, URL);
    agree(&page, &again);
    assert_eq!(opens(&server), json!([]));
}

#[test]
fn a_copy_never_takes_the_place_of_a_connector_of_flab() {
    let bench = bench();
    bench.git(THEIRS, &["mv", "connectors/forge", "connectors/github"]);
    bench.commit(THEIRS);
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    agree(&page, &add(&page, URL));
    let why = refusal(&page, &json!({"do": "mine", "name": "acme/tasks"}));
    assert!(why.contains("take its place"), "{why}");
    assert!(!bench.path("flab/tools/board").exists());
}

#[test]
fn two_flabs_at_once_lose_nothing() {
    let bench = bench();
    bench.write("theirs/kim/notes.git/extension.yaml", PANEL);
    bench.git_init("theirs/kim/notes.git");
    committed(&bench);
    let servers = [serve(&bench), serve(&bench)];
    let pages = servers.each_ref().map(|server| {
        let link = bench.flab_json(&["open", "--no-browser", "--port", server.port()]);
        let (_, code) = link["url"]
            .as_str()
            .unwrap()
            .split_once("#sign-in=")
            .unwrap();
        let (_, key) = server.sign_in(code);
        Page::signed_in(server, key["key"].as_str().unwrap())
    });
    let urls = [URL, "git@code.example:kim/notes.git"];
    let asked = [add(&pages[0], urls[0]), add(&pages[1], urls[1])];
    let mut answers = thread::scope(|scope| {
        let threads = [0, 1].map(|n| {
            let (page, asked) = (&pages[n], &asked[n]);
            scope.spawn(move || page.post("/api/added", None, &asked["question"]["again"]))
        });
        threads.map(|thread| thread.join().unwrap())
    });
    // The second one sees that the file is another one now, and asks again. Or Git was busy.
    for (n, (status, answer)) in answers.iter_mut().enumerate() {
        if *status == 200 && answer["result"] == "done" {
            continue;
        }
        let again = add(&pages[n], urls[n]);
        assert_eq!(agree(&pages[n], &again)["result"], "done");
    }
    let text = lines(&bench);
    for url in urls {
        assert_eq!(text.matches(url).count(), 1, "{text}");
    }
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    for server in &servers {
        ready(server, "acme/tasks.pods");
        ready(server, "kim/notes");
    }
}

#[test]
fn it_can_be_turned_off_and_safe_loads_nothing() {
    let bench = bench();
    committed(&bench);
    let server = serve(&bench);
    let page = Page::open(&bench, &server);
    agree(&page, &add(&page, URL));
    ready(&server, "acme/tasks.pods");
    recovery::turn_added(&bench, &server, "off", "acme/tasks");
    let listed = server.get("/api/tools");
    assert_eq!(listed["tools"][1]["off"], true, "{listed}");
    assert_eq!(one(&page, "acme/tasks")["state"], "off");
    let (_, connections) = page.get("/api/connections", None);
    assert!(!connections.to_string().contains("acme/tasks"));
    let run = "/api/tools/acme%2Ftasks.pods/commands/list/run";
    let (status, _) = page.post(run, None, &json!({"values": {"name": "x"}}));
    assert_eq!(status, 409);
    server.stop();

    fs::remove_file(bench.data().join("off.json")).unwrap();
    let ui = bench.ui();
    let server = bench.serve_with(&["--ui", &ui, "--safe"]);
    let page = Page::open(&bench, &server);
    assert!(names(&server).is_empty());
    refusal(&page, &json!({"do": "new"}));
}
