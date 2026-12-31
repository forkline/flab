//! The tools of a person: found, built, built again after each save, and served only to their page.

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::bench::{Answer, Bench, Server, wait_until, with_first};

const NOTES: &str = "flab/tools/notes";

fn with_tool() -> Bench {
    let bench = Bench::simple();
    bench.write(
        &format!("{NOTES}/extension.yaml"),
        "kind: tool\ntitle: Notes\nreads: [flab/run]\n",
    );
    bench.write(
        &format!("{NOTES}/main.ts"),
        "import { connect } from '@forkline/flab-tool'\nimport { word } from './word'\n\
         await connect()\ndocument.title = word\n",
    );
    bench.write(&format!("{NOTES}/word.ts"), "export const word = 'FIRST'\n");
    bench
}

pub fn serve(bench: &Bench) -> Server {
    let ui = bench.ui();
    bench.serve_with(&["--ui", &ui])
}

pub fn tool(server: &Server, name: &str) -> Value {
    let tools = server.get("/api/tools");
    let mut tools = tools["tools"].as_array().unwrap().iter();
    let found = tools.find(|tool| tool["name"] == format!("local/{name}"));
    found.cloned().unwrap_or(Value::Null)
}

/// Waits until a tool is as expected, asking for the list as a page does.
pub fn wait_for(server: &Server, name: &str, what: &str, is: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    wait_until(&format!("{name}: {what}"), || {
        last = tool(server, name);
        is(&last)
    });
    last
}

pub fn ready(server: &Server, name: &str) -> Value {
    wait_for(server, name, "ready", |tool| {
        tool["version"].is_string() && tool["problems"] == json!([])
    })
}

pub fn broken(server: &Server, name: &str) -> Value {
    wait_for(server, name, "broken", |tool| {
        tool["problems"][0].is_object()
    })
}

/// Asks for a file as a frame of the tool does.
fn file(server: &Server, tool: &Value, file: &str) -> Answer {
    let part = |name: &str| tool[name].as_str().unwrap();
    let host = format!("0b1c2d-{}.localhost:{}", part("key"), server.port());
    server.file(
        &host,
        &format!("/{}/{}/{file}", part("name"), part("version")),
    )
}

pub fn messages(tool: &Value) -> Vec<String> {
    let problems = tool["problems"].as_array().unwrap().iter();
    let text = |problem: &Value| {
        let line = problem["line"].as_u64();
        let line = line.map_or(String::new(), |line| format!(":{line}"));
        format!(
            "{}{line}: {}",
            problem["file"].as_str().unwrap(),
            problem["message"].as_str().unwrap()
        )
    };
    problems.map(text).collect()
}

#[test]
fn a_new_tool_appears_and_a_save_builds_only_that_one() {
    let bench = Bench::simple();
    let server = serve(&bench);
    let list = server.get("/api/tools");
    assert_eq!(list["tools"], json!([]));
    assert_eq!(list["folder"], bench.path("flab/tools").to_str().unwrap());

    let mut events = server.events(None);
    assert_eq!(events.next().kind, "reset");
    bench.write(
        "flab/tools/other/extension.yaml",
        "kind: tool\ntitle: Other\n",
    );
    bench.write("flab/tools/other/main.ts", "document.title = 'OTHER'\n");
    let event = events.next();
    assert_eq!(
        (event.kind.as_str(), event.about.as_str()),
        ("tool.changed", "local/other")
    );
    let other = ready(&server, "other");

    for (path, text) in [
        (
            "extension.yaml",
            "kind: tool\ntitle: Notes\nreads: [flab/run]\ninputs: { run: flab/run }\n",
        ),
        (
            "main.ts",
            "import { word } from './word'\ndocument.title = word\n",
        ),
        ("word.ts", "export const word = 'FIRST'\n"),
    ] {
        bench.write(&format!("{NOTES}/{path}"), text);
    }
    assert_eq!(events.next().about, "local/notes");
    let first = ready(&server, "notes");
    assert_eq!(first["title"], "Notes");
    assert_eq!(first["from"], "repository");
    assert_eq!(first["reads"], json!(["flab/run"]));
    assert_eq!(first["inputs"], json!({"run": "flab/run"}));
    assert!(
        file(&server, &first, "")
            .body
            .contains("<title>Notes</title>")
    );
    assert!(file(&server, &first, "main.js").body.contains("FIRST"));

    bench.write(
        &format!("{NOTES}/word.ts"),
        "export const word = 'SECOND'\n",
    );
    assert_eq!(events.next().about, "local/notes");
    let second = ready(&server, "notes");
    assert_ne!(first["version"], second["version"]);
    assert!(file(&server, &second, "main.js").body.contains("SECOND"));
    // A page may still be loading the one before.
    assert!(file(&server, &first, "main.js").body.contains("FIRST"));
    assert_eq!(tool(&server, "other"), other);

    // Saving the same again is no news.
    bench.write(
        &format!("{NOTES}/word.ts"),
        "export const word = 'SECOND'\n",
    );
    std::thread::sleep(Duration::from_millis(600));
    bench.write("flab/tools/other/main.ts", "document.title = 'CHANGED'\n");
    assert_eq!(events.next().about, "local/other");
}

#[test]
fn the_last_version_that_worked_stays_also_after_a_restart() {
    let bench = with_tool();
    let server = serve(&bench);
    let good = ready(&server, "notes");

    bench.write(
        &format!("{NOTES}/word.ts"),
        "export const word =\n\n= 'SECOND'\n",
    );
    let bad = broken(&server, "notes");
    assert_eq!(bad["version"], good["version"]);
    assert_eq!(messages(&bad), ["tools/notes/word.ts:3: Unexpected token."]);
    assert!(file(&server, &bad, "main.js").body.contains("FIRST"));

    server.stop();
    let server = serve(&bench);
    // Already in the first answer, without building anything.
    assert_eq!(tool(&server, "notes")["problems"], bad["problems"]);
    assert_eq!(tool(&server, "notes")["version"], good["version"]);
    assert!(file(&server, &bad, "main.js").body.contains("FIRST"));

    // A mistake in its description doesn't change what the last version may do.
    bench.write(&format!("{NOTES}/word.ts"), "export const word = 'FIRST'\n");
    bench.write(
        &format!("{NOTES}/extension.yaml"),
        "kind: tool\ntitle: Notes\nreads: [flab/run, flab/product]\nrequests: [flab/run.anser]\n",
    );
    let bad = wait_for(&server, "notes", "another mistake", |tool| {
        messages(tool)
            .first()
            .is_some_and(|text| text.contains("extension.yaml"))
    });
    assert_eq!(
        messages(&bad),
        [
            "tools/notes/extension.yaml:4: There is nothing to ask for that is called `flab/run.anser`."
        ]
    );
    assert_eq!(bad["reads"], json!(["flab/run"]));
    assert_eq!(bad["requests"], json!([]));

    bench.write(
        &format!("{NOTES}/extension.yaml"),
        "kind: tool\ntitle: Notes\nreads: [flab/run]\n",
    );
    assert_eq!(ready(&server, "notes")["version"], good["version"]);
}

#[test]
fn a_tool_that_never_worked_may_do_nothing() {
    let bench = Bench::simple();
    bench.write(
        &format!("{NOTES}/extension.yaml"),
        "kind: tool\ntitle: Notes\nreads: [flab/run]\nrequests: [flab/run.answer]\n",
    );
    let server = serve(&bench);
    let tool = broken(&server, "notes");
    assert_eq!(
        messages(&tool),
        ["tools/notes/main.ts: This file doesn't exist."]
    );
    assert_eq!(tool["version"], Value::Null);
    assert_eq!(tool["title"], "notes");
    assert_eq!(
        (&tool["reads"], &tool["requests"]),
        (&json!([]), &json!([]))
    );
}

/// An editor can empty a file before it writes it again, or put a new one in its place.
#[test]
fn a_save_in_steps_is_never_seen_half_done() {
    let bench = with_tool();
    let server = serve(&bench);
    ready(&server, "notes");
    let mut events = server.events(None);
    assert_eq!(events.next().kind, "reset");
    let word = bench.path(&format!("{NOTES}/word.ts"));
    for n in 0..3 {
        fs::write(&word, "").unwrap();
        std::thread::sleep(Duration::from_millis(150));
        fs::write(&word, "export const word = '").unwrap();
        std::thread::sleep(Duration::from_millis(150));
        fs::remove_file(&word).unwrap();
        std::thread::sleep(Duration::from_millis(150));
        fs::write(&word, format!("export const word = 'N{n}'\n")).unwrap();
        // Only one thing is ever announced: that it works.
        assert_eq!(events.next().about, "local/notes");
        let tool = tool(&server, "notes");
        assert_eq!(tool["problems"], json!([]));
        assert!(
            file(&server, &tool, "main.js")
                .body
                .contains(&format!("N{n}"))
        );
    }
}

/// Tidying up after the first save must not take away what was built from the second.
#[test]
fn a_save_right_after_another_one_is_not_lost() {
    let bench = with_tool();
    let server = serve(&bench);
    ready(&server, "notes");
    let versions = || {
        let entries = fs::read_dir(bench.data().join("tools/notes")).unwrap();
        let names = entries.map(|entry| entry.unwrap().file_name());
        names.filter(|name| name.len() == 16).count()
    };
    let word = format!("{NOTES}/word.ts");

    // Something else writes to the index, so the first save is built but can't be announced yet.
    let index = rusqlite::Connection::open(bench.data().join("flab.db")).unwrap();
    index.execute_batch("BEGIN IMMEDIATE").unwrap();
    bench.write(&word, "export const word = 'SECOND'\n");
    wait_until("the first save", || versions() == 2);
    bench.write(&word, "export const word = 'THIRD'\n");
    std::thread::sleep(Duration::from_secs(1));
    index.execute_batch("ROLLBACK").unwrap();

    wait_until("the second save", || {
        let tool = tool(&server, "notes");
        tool["version"].is_string() && file(&server, &tool, "main.js").body.contains("THIRD")
    });
}

#[test]
fn a_tool_that_goes_away_can_come_back() {
    let bench = with_tool();
    let server = serve(&bench);
    let before = ready(&server, "notes");
    let mut events = server.events(None);
    assert_eq!(events.next().kind, "reset");
    fs::rename(bench.path(NOTES), bench.path("elsewhere")).unwrap();
    assert_eq!(events.next().about, "local/notes");
    assert_eq!(tool(&server, "notes"), Value::Null);
    fs::rename(bench.path("elsewhere"), bench.path(NOTES)).unwrap();
    assert_eq!(events.next().about, "local/notes");
    assert_eq!(ready(&server, "notes")["version"], before["version"]);
}

#[test]
fn two_tools_with_one_name() {
    let bench = with_tool();
    for (folder, word) in [
        ("more/notes", "MORE"),
        ("more/extra", "EXTRA"),
        ("flab/tools/runs", "MINE"),
    ] {
        bench.write(
            &format!("{folder}/extension.yaml"),
            "kind: tool\ntitle: Runs\n",
        );
        bench.write(
            &format!("{folder}/main.ts"),
            &format!("document.title = '{word}'\n"),
        );
    }
    let (ui, more) = (bench.ui(), bench.path("more"));
    let server = bench.serve_with(&["--ui", &ui, "--tools", more.to_str().unwrap()]);
    let notes = ready(&server, "notes");
    assert!(file(&server, &notes, "main.js").body.contains("FIRST"));
    let extra = ready(&server, "extra");
    assert!(file(&server, &extra, "main.js").body.contains("EXTRA"));
    let problems = &server.get("/api/tools")["problems"];
    assert_eq!(problems.as_array().unwrap().len(), 1);
    let message = problems[0]["message"].as_str().unwrap();
    assert!(
        message.starts_with("There is another tool `notes` in "),
        "{message}"
    );

    // One with the name of a tool of Flab is another tool, and Flab's own stays what it is.
    let runs = ready(&server, "runs");
    assert_eq!(
        (&runs["name"], &runs["from"]),
        (&json!("local/runs"), &json!("repository"))
    );
    let page = format!("localhost:{}", server.port());
    let own: Value = serde_json::from_str(&server.file(&page, "/tools.json").body).unwrap();
    assert_eq!(own.as_array().unwrap().len(), 1);
    assert_eq!(
        (&own[0]["name"], &own[0]["from"]),
        (&json!("flab/runs"), &json!("flab"))
    );
    let host = format!("0b1c.localhost:{}", server.port());
    assert_eq!(
        server.file(&host, "/runs/").body,
        with_first("<title>Runs</title>")
    );
}

#[test]
fn folders_that_are_no_tools_say_why() {
    let bench = Bench::simple();
    bench.write("elsewhere/extension.yaml", "kind: tool\ntitle: Elsewhere\n");
    bench.write("elsewhere/main.ts", "1\n");
    bench.write(
        "flab/tools/my tool/extension.yaml",
        "kind: tool\ntitle: x\n",
    );
    bench.write("flab/tools/a;b/extension.yaml", "kind: tool\ntitle: x\n");
    bench.write("flab/tools/forgot/main.ts", "1\n");
    bench.write(
        "flab/tools/.hidden/extension.yaml",
        "kind: tool\ntitle: x\n",
    );
    bench.write(
        "flab/tools/node_modules/x/extension.yaml",
        "kind: tool\ntitle: x\n",
    );
    bench.write("flab/tools/readme.md", "Not a folder");
    fs::create_dir(bench.path("flab/tools/new")).unwrap();
    symlink(bench.path("elsewhere"), bench.path("flab/tools/linked")).unwrap();
    bench.write("flab/tools/huge/extension.yaml", "kind: tool\ntitle: x\n");
    for n in 0..2_001 {
        bench.write(&format!("flab/tools/huge/data/{n}"), "");
    }
    let server = serve(&bench);
    assert_eq!(
        messages(&broken(&server, "forgot")),
        ["tools/forgot/extension.yaml: This file doesn't exist."]
    );
    assert_eq!(
        messages(&broken(&server, "linked")),
        ["tools/linked: This folder is a link, and Flab only reads tools that are really in here."]
    );
    assert_eq!(
        messages(&broken(&server, "huge")),
        ["tools/huge: This folder has more than 2000 files, so Flab doesn't load it."]
    );
    let list = server.get("/api/tools");
    assert_eq!(list["tools"].as_array().unwrap().len(), 3);
    assert_eq!(
        messages(&list),
        [
            "tools/a;b: `a;b` can't be used as the name of a tool.",
            "tools/my tool: `my tool` can't be used as the name of a tool.",
        ]
    );

    // The whole folder can't be a link either.
    fs::rename(bench.path("flab/tools"), bench.path("moved")).unwrap();
    symlink(bench.path("moved"), bench.path("flab/tools")).unwrap();
    let list = server.get("/api/tools");
    assert_eq!(list["tools"], json!([]));
    assert!(messages(&list)[0].contains("This is a link"), "{list}");
}

#[test]
fn a_folder_that_cannot_be_read_says_so() {
    let bench = with_tool();
    let folder = bench.path(NOTES);
    let allow = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    let server = serve(&bench);
    let good = ready(&server, "notes");
    allow(0o000);
    if fs::read_dir(&folder).is_ok() {
        // Whoever runs this may read everything, so there is nothing to see.
        return;
    }
    let tool = broken(&server, "notes");
    allow(0o755);
    assert!(
        messages(&tool)[0].starts_with("tools/notes: This folder can't be read: "),
        "{tool}"
    );
    assert_eq!(tool["version"], good["version"]);
    assert_eq!(ready(&server, "notes")["version"], good["version"]);
}

#[test]
fn only_a_page_that_is_signed_in_gets_the_files_of_a_tool() {
    let bench = with_tool();
    bench.write(
        "flab/tools/other/extension.yaml",
        "kind: tool\ntitle: Other\n",
    );
    bench.write("flab/tools/other/main.ts", "1\n");
    let server = serve(&bench);
    let (notes, other) = (ready(&server, "notes"), ready(&server, "other"));
    let page = format!("localhost:{}", server.port());
    assert_eq!(
        server
            .ask("GET", "/api/tools", &[("Host", &page)], None)
            .status,
        401
    );
    // They aren't in the list that needs no key.
    assert!(!server.file(&page, "/tools.json").body.contains("local/"));

    let version = notes["version"].as_str().unwrap();
    let path = format!("/local/notes/{version}/main.js");
    let key = notes["key"].as_str().unwrap();
    assert_eq!(key.len(), 32);
    let host = |name: &str| format!("{name}.localhost:{}", server.port());
    assert_eq!(
        server.file(&host(&format!("0b1c-{key}")), &path).status,
        200
    );
    let wrong = format!("0b1c-{}", other["key"].as_str().unwrap());
    let short = format!("0b1c-{}", &key[..31]);
    for name in ["0b1c", "0b1c-", key, &wrong, &short, &format!("{key}-0b1c")] {
        let answer = server.file(&host(name), &path);
        assert_eq!((answer.status, answer.body.as_str()), (404, ""), "{name}");
    }

    // The key opens nothing else.
    let right = host(&format!("0b1c-{key}"));
    for path in [
        format!(
            "/local/other/{}/main.js",
            other["version"].as_str().unwrap()
        ),
        format!("/local/notes/{version}/../tool.json"),
        format!("/local/notes/{version}/%2e%2e/tool.json"),
        format!("/local/notes/{version}/tool.json"),
        "/local/notes/files/main.js".to_owned(),
        "/local/notes/state.json".to_owned(),
        "/local/notes/../../token".to_owned(),
        "/local/../../token".to_owned(),
        "/api/tools".to_owned(),
    ] {
        let answer = server.file(&right, &path);
        assert_eq!((answer.status, answer.body.as_str()), (404, ""), "{path}");
    }

    // The rules for its frame are the same as for Flab's own tools.
    let own = server.file(&right, "/runs/");
    let local = file(&server, &notes, "");
    let policy = |answer: &Answer| answer.headers["content-security-policy"].clone();
    let real_host = format!("0b1c2d-{key}.localhost:{}", server.port());
    assert_eq!(
        policy(&local),
        policy(&own)
            .replace("/runs/", &format!("/local/notes/{version}/"))
            .replace(&right, &real_host)
    );
    for header in [
        "connection-allowlist",
        "referrer-policy",
        "x-content-type-options",
    ] {
        assert_eq!(local.headers[header], own.headers[header]);
    }
}

#[test]
fn an_error_leads_to_the_line_of_the_source() {
    let bench = with_tool();
    bench.write(
        &format!("{NOTES}/word.ts"),
        "export interface Unused {\n  a: string\n}\n\nexport const word = 'HERE'\n",
    );
    let server = serve(&bench);
    let tool = ready(&server, "notes");
    let code = file(&server, &tool, "main.js").body;
    let place = |text: &str| {
        let (line, content) = (1..)
            .zip(code.lines())
            .find(|(_, line)| line.contains(text))
            .unwrap();
        format!("main.js:{line}:{}", content.find(text).unwrap() + 1)
    };
    let ask = |at: &str| {
        let version = tool["version"].as_str().unwrap();
        server.request(
            "GET",
            &format!("/api/tools/notes/source?version={version}&at={at}"),
            None,
        )
    };
    let here = place("\"HERE\"");
    assert_eq!(
        ask(&here),
        (200, json!({"place": {"file": "word.ts", "line": 5}}))
    );
    // The person's own line is worth more than the one in the library that failed.
    let library = place("applyTheme(");
    let (_, only) = ask(&library);
    assert!(
        only["place"]["file"]
            .as_str()
            .unwrap()
            .starts_with("@forkline/flab-tool/src/"),
        "{only}"
    );
    assert_eq!(
        ask(&format!("{library},{here}")).1["place"]["file"],
        "word.ts"
    );
    assert_eq!(ask("main.js:999999:1").1, json!({"place": null}));
    assert_eq!(ask("../tool.json:1:1").1, json!({"place": null}));
    assert_eq!(ask("nonsense").0, 400);
    let missing = "/api/tools/notes/source?version=0123456789abcdef&at=main.js:1:1";
    assert_eq!(server.request("GET", missing, None).0, 404);
}

#[test]
fn a_build_of_its_own_is_followed_too() {
    let bench = Bench::simple();
    bench.write("flab/tools/big/extension.yaml", "kind: tool\ntitle: Big\n");
    bench.write("flab/tools/big/package.json", "{}");
    bench.write("flab/tools/big/src/main.ts", "1");
    let server = serve(&bench);
    let tool = broken(&server, "big");
    let fix = tool["problems"][0]["fix"].as_str().unwrap();
    assert!(fix.contains("dist/index.html"), "{fix}");

    bench.write("flab/tools/big/dist/index.html", "<title>ONE</title>");
    let one = ready(&server, "big");
    assert_eq!(
        file(&server, &one, "").body,
        with_first("<title>ONE</title>")
    );
    // Its source isn't what the page is made of.
    bench.write("flab/tools/big/src/main.ts", "2");
    bench.write("flab/tools/big/dist/index.html", "<title>TWO</title>");
    bench.write("flab/tools/big/dist/flab-first.js", "not Flab's");
    let two = wait_for(&server, "big", "changed", |tool| {
        tool["version"] != one["version"]
    });
    assert_eq!(
        file(&server, &two, "").body,
        with_first("<title>TWO</title>")
    );
    let first = include_str!("../../../../ui/shell/server/first.js");
    assert_eq!(file(&server, &two, "flab-first.js").body, first);
}

#[test]
fn nothing_is_built_while_nobody_looks() {
    let bench = with_tool();
    let server = serve(&bench);
    std::thread::sleep(Duration::from_millis(700));
    assert!(!bench.data().join("tools").exists());
    let start = Instant::now();
    ready(&server, "notes");
    println!("the first build took {:?}", start.elapsed());
}
