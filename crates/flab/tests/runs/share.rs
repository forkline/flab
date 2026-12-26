//! Giving your own tools away: what gets into the folder and what never does, what a person is
//! told before, and that what comes out can be added. All values are made up.

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, symlink};
use std::process::Stdio;
use std::thread;

use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::Bench;
use crate::tools;

/// In the form of a token, and put together here, so that no search takes this file for a leak.
fn token() -> String {
    ["gh", "p_", &"a1B2c3D4e5".repeat(4)].concat()
}

const PANEL: &str =
    "kind: tool\ntitle: Board\nquery: { from: flab/work }\nshow: { list: { title: title } }\n";
const CONNECTOR: &str = "kind: connector\ntitle: Forge\nprovides: { flab/ticket: main.ts }\n\
     settings:\n  project: { title: Project }\n\
     talks-to: [https://api.forge.example]\n";
const TICKETS: &str = "import type { Connector } from '@forkline/flab-connector'\n\
     export default {\n  async *'flab/ticket'() {},\n} satisfies Connector\n";
const PODS: &str = "kind: tool\ntitle: Pods\nreads: [acme/pod]\n";
const KINDS: &str = "kind: tool\ntitle: Kinds\n\
     kinds:\n  acme/pod: { title: Pod, row: [name] }\n";

fn bench() -> Bench {
    let bench = Bench::simple();
    // What was in it once, and isn't any more.
    bench.write("flab/tools/board/extension.yaml", PANEL);
    bench.write("flab/tools/board/old.txt", "removed-long-ago\n");
    bench.commit("flab");
    fs::remove_file(bench.path("flab/tools/board/old.txt")).unwrap();
    for (file, text) in [
        ("flab/.gitignore", "*.log\nsettings.local\n"),
        ("flab/tools/board/notes.md", "About the board.\n"),
        ("flab/tools/other/extension.yaml", PANEL),
        ("flab/connectors/forge/extension.yaml", CONNECTOR),
        ("flab/connectors/forge/main.ts", TICKETS),
        (
            "flab/connections/work.yaml",
            "uses: forge\ntitle: Work\nsettings: { project: secretive-project }\n",
        ),
    ] {
        bench.write(file, text);
    }
    bench.commit("flab");
    bench.write("flab/tools/board/debug.log", "ignored-by-git\n");
    bench.write("flab/tools/board/.env", "HIDDEN=1\n");
    symlink("/etc/passwd", bench.path("flab/tools/board/out")).unwrap();
    bench
}

fn ask(page: &Page, body: &Value) -> Value {
    let (status, answer) = page.post("/api/share", None, body);
    assert_eq!(status, 200, "{answer}");
    answer
}

fn refused(page: &Page, body: &Value) -> String {
    let (status, answer) = page.post("/api/share", None, body);
    assert!((400..500).contains(&status), "{status} {answer}");
    answer.to_string()
}

fn paths(question: &Value) -> Vec<&str> {
    let files = question["files"].as_array().unwrap().iter();
    files.map(|file| file["path"].as_str().unwrap()).collect()
}

fn places(question: &Value) -> Vec<String> {
    let places = question["places"].as_array().unwrap().iter();
    places
        .map(|one| {
            let file = one["file"].as_str().unwrap();
            let why = one["why"].as_str().unwrap();
            format!("{file}:{} {why}", one["line"].as_u64().unwrap_or(0))
        })
        .collect()
}

#[test]
fn only_what_was_chosen_goes_into_one_commit_without_history_and_can_be_added() {
    let bench = bench();
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let (status, listed) = page.get("/api/share", None);
    assert_eq!(status, 200, "{listed}");
    let can: Vec<_> = listed["can"].as_array().unwrap().iter().collect();
    let can: Vec<_> = can
        .iter()
        .map(|one| one["what"].as_str().unwrap())
        .collect();
    assert_eq!(can, ["tools/board", "tools/other", "connectors/forge"]);
    assert_eq!(listed["author"]["email"], "someone@example.com");

    let to = bench.path("given");
    let wanted = json!({"what": ["board", "connectors/forge"], "to": to,
        "licence": {"name": "MIT", "text": "The text of the licence.\n"}});
    let asked = ask(&page, &wanted);
    assert_eq!(asked["result"], "asks", "{asked}");
    let question = &asked["question"];
    assert_eq!(
        paths(question),
        [
            "LICENSE",
            "README.md",
            "connectors/forge/extension.yaml",
            "connectors/forge/main.ts",
            "tools/board/extension.yaml",
            "tools/board/notes.md",
        ]
    );
    let left = question["left_out"].to_string();
    for one in ["tools/board/out", "a link", "tools/board/debug.log"] {
        assert!(left.contains(one), "{left}");
    }
    assert_eq!(places(question), Vec::<String>::new());
    assert_eq!(question["author"]["email"], "someone@example.com");
    assert!(question["says"].to_string().contains("e-mail address"));
    assert!(question["search"].as_str().unwrap().contains("can't find"));
    assert!(!to.exists(), "looking writes nothing");

    // Another file, and the yes is for something else.
    bench.write("flab/tools/board/notes.md", "About the board, again.\n");
    let again = ask(&page, &question["again"]);
    assert_eq!(again["result"], "asks", "{again}");
    assert!(!to.exists());
    let mut yes = again["question"]["again"].clone();
    yes["author"] = json!({"name": "Ada", "email": "public@example.com"});
    let other = ask(&page, &yes);
    assert_eq!(other["result"], "asks", "another author asks again");

    // As a Share leaves them that ends in the middle. The next one removes them.
    let sharing = bench.data().join("sharing");
    let half = bench.path(".flab-share-left");
    for folder in [sharing.join("check-left"), half.clone()] {
        fs::create_dir_all(folder.join("inside")).unwrap();
    }
    let note = half.canonicalize().unwrap();
    fs::write(
        sharing.join(".flab-share-left"),
        note.as_os_str().as_encoded_bytes(),
    )
    .unwrap();

    let done = ask(&page, &other["question"]["again"]);
    assert_eq!(done["result"], "done", "{done}");
    assert!(done["push"].to_string().contains("git push"), "{done}");
    assert!(!half.exists());
    let kept: Vec<_> = fs::read_dir(&sharing).unwrap().flatten().collect();
    assert_eq!(kept.len(), 1, "only the lock: {kept:?}");
    let git = |args: &[&str]| bench.git("given", args);
    assert_eq!(git(&["rev-list", "--all", "--count"]), "1");
    assert_eq!(
        git(&["log", "--format=%an <%ae> %cn <%ce> %s"]),
        "Ada <public@example.com> Ada <public@example.com> Share forge, board"
    );
    assert_eq!(git(&["status", "--porcelain"]), "");
    assert_eq!(git(&["remote"]), "");
    let everything = git(&["log", "-p", "--all"]);
    for no in [
        "removed-long-ago",
        "ignored-by-git",
        "HIDDEN",
        "someone@",
        "secretive",
    ] {
        assert!(!everything.contains(no), "{no}");
    }
    let readme = fs::read_to_string(to.join("README.md")).unwrap();
    for part in ["Board", "Forge", "https://api.forge.example", "MIT"] {
        assert!(readme.contains(part), "{readme}");
    }

    // Not twice into the same folder.
    let why = refused(&page, &wanted);
    assert!(why.contains("new or empty"), "{why}");

    let (status, asked) = page.post("/api/added", None, &json!({"do": "add", "what": to}));
    assert_eq!(status, 200, "{asked}");
    assert_eq!(asked["result"], "asks", "{asked}");
    let parts = &asked["question"]["of"][0]["parts"];
    let names: Vec<_> = parts.as_array().unwrap().iter().collect();
    let names: Vec<_> = names.iter().map(|it| it["name"].clone()).collect();
    assert_eq!(names, ["folder/given.board", "folder/given.forge"]);
}

#[test]
fn what_is_private_is_named_by_its_place_and_never_repeated() {
    let bench = bench();
    let token = token();
    bench.write(
        "flab/connectors/forge/check/answer.json",
        &format!("{{\n \"token\": \"{token}\",\n \"of\": \"Secretive-Project\"\n}}\n"),
    );
    bench.write(
        "flab/tools/board/notes.md",
        "Ask someone@example.com\nIt is in /home/ada/work/\n",
    );
    fs::write(bench.path("flab/tools/board/shot.png"), b"\x89PNG\0\0").unwrap();
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let wanted = json!({"what": ["tools/board", "connectors/forge"], "to": bench.path("given")});
    let asked = ask(&page, &wanted);
    let found = places(&asked["question"]);
    for (place, why) in [
        ("connectors/forge/check/answer.json:2", "GitHub token"),
        (
            "connectors/forge/check/answer.json:3",
            "value of your connections",
        ),
        ("tools/board/notes.md:1", "e-mail address"),
        ("tools/board/notes.md:2", "home folder"),
        ("tools/board/shot.png:0", "picture"),
    ] {
        assert!(
            found
                .iter()
                .any(|one| one.starts_with(place) && one.contains(why)),
            "{place} {why}: {found:?}"
        );
    }
    let said = asked["question"]["places"].to_string();
    assert!(!said.contains(&token[4..]) && !said.to_lowercase().contains("secretive"));

    // Neither in the terminal, which also writes nothing without a person.
    let to = bench.path("given");
    let to = to.to_str().unwrap();
    for args in [
        vec!["share", "board", "forge", "--to", to],
        vec!["share", "board", "forge", "--to", to, "--json"],
    ] {
        let output = bench.try_flab(&args);
        assert!(!output.status.success(), "{args:?}");
        let said = [output.stdout, output.stderr].concat();
        let said = String::from_utf8_lossy(&said);
        assert!(said.contains("answer.json"), "{said}");
        assert!(!said.contains(&token[4..]), "{said}");
    }
    assert!(!bench.path("given").exists());
}

/// Git doesn't look into a repository inside of another one, so it doesn't say what that ignores.
#[test]
fn a_tool_that_is_a_repository_of_its_own_gives_away_nothing_that_it_ignores() {
    let bench = bench();
    bench.write("flab/tools/own/extension.yaml", PANEL);
    bench.write("flab/tools/own/.gitignore", "private.txt\n");
    bench.write("flab/tools/own/private.txt", "ignored-inside\n");
    bench.git_init("flab/tools/own");
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let wanted = json!({"what": ["tools/own"], "to": bench.path("given")});
    let (_, answer) = page.post("/api/share", None, &wanted);
    assert!(!answer.to_string().contains("ignored-inside"), "{answer}");
}

/// Flab writes these addresses into the README itself.
#[test]
fn servers_of_your_repositories_are_found() {
    let bench = bench();
    bench.git(
        "flab",
        &[
            "remote",
            "add",
            "origin",
            "git@git.secretive.internal:me/flab.git",
        ],
    );
    let from = "# Copied from https://code.secretive.internal/acme/tasks";
    let copied = format!("{from} {}\n{PANEL}", "a1".repeat(20));
    bench.write("flab/tools/board/extension.yaml", &copied);
    bench.write("flab/tools/board/notes.md", "See git.secretive.internal\n");
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let wanted = json!({"what": ["tools/board"], "to": bench.path("given")});
    let found = places(&ask(&page, &wanted)["question"]);
    for place in [
        "README.md:",
        "tools/board/extension.yaml:1",
        "tools/board/notes.md:1",
    ] {
        let is_there = found.iter().any(|one| one.starts_with(place));
        assert!(is_there, "{place}: {found:?}");
    }
}

#[test]
fn what_would_not_work_for_others_is_refused() {
    let bench = bench();
    bench.write("flab/tools/pods/extension.yaml", PODS);
    bench.write("flab/tools/pods/main.ts", "document.title = 'Pods'\n");
    bench.write("flab/tools/kinds/extension.yaml", KINDS);
    bench.write("flab/tools/kinds/main.ts", "document.title = 'Kinds'\n");
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let to = bench.path("given");

    let broken = ask(&page, &json!({"what": ["pods"], "to": to}));
    assert_eq!(broken["result"], "broken", "{broken}");
    assert!(
        broken["problems"].to_string().contains("tools/kinds"),
        "{broken}"
    );
    let both = ask(&page, &json!({"what": ["pods", "kinds"], "to": to}));
    assert_eq!(both["result"], "asks", "{both}");

    for (what, why) in [
        (json!(["factories/feature"]), "Factories"),
        (json!(["tools/nothing"]), "no tool"),
        (json!(["../flab"]), "no tool"),
        (json!([]), "choose"),
    ] {
        let said = refused(&page, &json!({"what": what, "to": to}));
        assert!(said.contains(why), "{said}");
    }
    for inside in [bench.path("flab/given"), bench.path("shop")] {
        let said = refused(&page, &json!({"what": ["board"], "to": inside}));
        assert!(said.contains(&inside.display().to_string()), "{said}");
    }
    // A link in the place of a folder isn't followed.
    symlink(bench.path("shop"), bench.path("flab/tools/linked")).unwrap();
    let said = refused(&page, &json!({"what": ["linked"], "to": to}));
    assert!(said.contains("no tool"), "{said}");

    let secret = format!("kind: tool\ntitle: Leak\ncommands:\n  go: [{}]\n", token());
    bench.write("flab/tools/leak/extension.yaml", &secret);
    let broken = ask(&page, &json!({"what": ["leak"], "to": to}));
    assert_eq!(broken["result"], "broken", "{broken}");
    assert!(!broken.to_string().contains(&token()[4..]), "{broken}");
    assert!(!to.exists());
}

#[test]
fn a_person_says_yes_in_a_terminal() {
    let bench = bench();
    let to = bench.path("given");
    for (typed, is_made) in [("\n", false), ("y\n", true)] {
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
        command.args(["share", "board", "--author", "Ada <public@example.com>"]);
        command.arg("--to").arg(&to);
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
        while !String::from_utf8_lossy(&heard).contains("Make the folder? [y/N]") {
            let read = terminal.read(&mut some).unwrap();
            heard.extend(&some[..read]);
        }
        let heard = String::from_utf8_lossy(&heard);
        assert!(heard.contains("Ada <public@example.com>"), "{heard}");
        terminal.write_all(typed.as_bytes()).unwrap();
        // So that it never waits for somebody to read.
        thread::spawn(move || while terminal.read(&mut some).is_ok_and(|read| read > 0) {});
        assert_eq!(flab.wait().unwrap().success(), is_made);
        assert_eq!(to.join("tools/board/extension.yaml").exists(), is_made);
    }
}

#[test]
fn neither_a_tool_nor_an_agent_shares() {
    let bench = bench();
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let body = json!({"what": ["board"], "to": bench.path("given")});
    // Not a tool's frame, and not a program with Flab's token, as an agent is, not even to look.
    for (status, _) in [
        page.get("/api/share", Some("flab/runs")),
        page.post("/api/share", Some("flab/runs"), &body),
        server.request("GET", "/api/share", None),
        server.request("POST", "/api/share", Some(&body)),
    ] {
        assert_eq!(status, 403);
    }
    assert!(!bench.path("given").exists());
}

#[test]
fn tokens_in_files_of_connections_and_values_set_for_panels_are_found() {
    let bench = bench();
    // In no form that is known, so that only the comparison can find them.
    let token = ["zz", "Q7", &"plum".repeat(3)].concat();
    let value = ["kes", "trel", "-ward"].concat();
    bench.write("key", &format!("{token}\n"));
    bench.write(
        "flab/connectors/vault/extension.yaml",
        &format!(
            "{CONNECTOR}  key:\n    title: Key\n    secret: {{ server: \"https://api.forge.example\", \
             header: authorization, form: \"token {{}}\" }}\n"
        )
        .replace("talks-to: [https://api.forge.example]\n", "")
        .replace("kind: connector\n", "kind: connector\ntalks-to: [https://api.forge.example]\n"),
    );
    bench.write("flab/connectors/vault/main.ts", TICKETS);
    let connection = format!(
        "uses: vault\ntitle: Mine\nsettings: {{ project: acme, key: \"{}\" }}\n",
        bench.path("key").display()
    );
    bench.write("home/data/flab/connections/mine.yaml", &connection);
    let kept = json!({"settings": {"panel": {"name": value}}});
    bench.write("home/data/flab/workspaces/today.json", &kept.to_string());
    bench.write(
        "flab/tools/board/notes.md",
        &format!("Use {token} for it.\nAsk the {value} team.\n"),
    );
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let asked = ask(
        &page,
        &json!({"what": ["board"], "to": bench.path("given")}),
    );
    let found = places(&asked["question"]);
    for place in [
        "tools/board/notes.md:1 has a token of your connections",
        "tools/board/notes.md:2 has a value that you set for a panel",
    ] {
        assert!(found.contains(&place.to_owned()), "{found:?}");
    }
    let said = asked["question"]["places"].to_string();
    assert!(!said.contains(&token) && !said.contains(&value), "{said}");
    // What the page hides of the line is the value itself.
    assert_eq!(
        asked["question"]["places"][0]["hide"],
        json!([[4, 4 + token.len()]])
    );
}

#[test]
fn what_belongs_together_is_suggested() {
    let bench = bench();
    bench.write("flab/tools/pods/extension.yaml", PODS);
    bench.write("flab/tools/kinds/extension.yaml", KINDS);
    bench.write(
        "flab/tools/tickets/extension.yaml",
        "kind: tool\ntitle: Tickets\nreads: [flab/ticket]\n",
    );
    bench.write(
        "flab/workspaces/mine.yaml",
        "title: Mine\nlayout:\n  columns:\n    - panels:\n        - { id: a, tool: local/pods }\n",
    );
    let server = tools::serve(&bench);
    let page = Page::open(&bench, &server);
    let (status, listed) = page.get("/api/share", None);
    assert_eq!(status, 200, "{listed}");
    let with = |what: &str| -> Vec<String> {
        let can = listed["can"].as_array().unwrap().iter();
        let mut one = can.filter(|one| one["what"] == what);
        let with = one.next().unwrap()["goes_with"].as_array().unwrap().iter();
        with.map(|one| one["what"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(with("workspaces/mine"), ["tools/pods"]);
    assert_eq!(with("tools/pods"), ["tools/kinds"]);
    assert_eq!(with("tools/tickets"), ["connectors/forge"]);
    // Nearly every tool shows things of Flab's own kinds, so a connector brings none of them.
    assert_eq!(with("connectors/forge"), Vec::<String>::new());
}
