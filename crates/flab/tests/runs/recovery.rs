//! The recovery screen, asked as a browser asks it: who gets in, that a button does only what was on
//! the screen, that hostile text stays text, and that it works when other things are broken.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::{Answer, Bench, Server, id, wait_until};

const HOSTILE: &str = "<script>alert(1)</script> \"'& \u{202e}txt.exe";
/// The same as it has to appear.
const ESCAPED: &str = "&lt;script&gt;alert(1)&lt;/script&gt; &quot;&#39;&amp; ⟨202E⟩txt.exe";

fn form_data(fields: &[(&str, &str)]) -> String {
    let encode = |text: &str| {
        text.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() {
                    char::from(byte).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect::<String>()
    };
    let fields: Vec<_> = fields
        .iter()
        .map(|(name, value)| format!("{}={}", encode(name), encode(value)))
        .collect();
    fields.join("&")
}

fn send(server: &Server, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Answer {
    let mut request = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for (name, value) in headers {
        request += &format!("{name}: {value}\r\n");
    }
    request += "Content-Type: application/x-www-form-urlencoded\r\n";
    request += &format!("Content-Length: {}\r\n\r\n{body}", body.len());
    let mut stream = TcpStream::connect(&server.address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let (first, headers) = head.split_once("\r\n").unwrap();
    let headers = headers.lines().map(|line| line.split_once(": ").unwrap());
    Answer {
        status: first.split(' ').nth(1).unwrap().parse().unwrap(),
        headers: headers
            .map(|(name, value)| (name.to_lowercase(), value.to_owned()))
            .collect(),
        body: body.to_owned(),
    }
}

fn host(server: &Server) -> String {
    format!("localhost:{}", server.port())
}

/// A form, as a browser sends one of this screen.
fn post(server: &Server, fields: &[(&str, &str)]) -> Answer {
    let host = host(server);
    let origin = format!("http://{host}");
    let headers = [
        ("Host", host.as_str()),
        ("Origin", &origin),
        ("Sec-Fetch-Site", "same-origin"),
        ("Sec-Fetch-Dest", "document"),
    ];
    send(server, "POST", "/recovery", &headers, &form_data(fields))
}

/// The hidden fields and the label of each form of a screen.
fn forms(html: &str) -> Vec<(BTreeMap<String, String>, String)> {
    let plain = |text: &str| {
        text.replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&#10;", "\n")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    };
    html.split("<form ")
        .skip(1)
        .map(|form| {
            let form = form.split("</form>").next().unwrap();
            let fields = form.split("<input type=\"hidden\" name=\"").skip(1);
            let fields = fields.map(|input| {
                let (name, rest) = input.split_once("\" value=\"").unwrap();
                let value = rest.split_once('"').unwrap().0;
                (name.to_owned(), plain(value))
            });
            let buttons = form.split("<button").skip(1);
            let buttons = buttons.map(|button| {
                let label = button.split_once('>').unwrap().1;
                plain(label.split('<').next().unwrap())
            });
            (fields.collect(), buttons.collect::<Vec<_>>().join(" "))
        })
        .collect()
}

/// Presses the button of an extension of somebody else there.
pub fn turn_added(bench: &Bench, server: &Server, action: &str, name: &str) {
    let screen = enter(bench, server);
    let fields = [("kind", "extension"), ("name", name)];
    let key = key_in(&screen);
    let screen = post(server, &[("key", &key), ("do", "extensions")]);
    let turned = press(server, &form_of(&screen.body, action, &fields), &[]);
    assert_eq!(turned.status, 200, "{}", turned.body);
}

/// What the screen's form with this action, button and fields would send.
fn form_of(screen: &str, action: &str, with: &[(&str, &str)]) -> Vec<(String, String)> {
    let found = forms(screen).into_iter().find(|(fields, _)| {
        fields.get("do").map(String::as_str) == Some(action)
            && with
                .iter()
                .all(|(name, value)| fields.get(*name).map(String::as_str) == Some(*value))
    });
    let (fields, _) = found.unwrap_or_else(|| panic!("no form {action} {with:?} in:\n{screen}"));
    fields.into_iter().collect()
}

fn press(server: &Server, fields: &[(String, String)], more: &[(&str, &str)]) -> Answer {
    let mut all: Vec<(&str, &str)> = fields
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    all.extend(more);
    post(server, &all)
}

/// Signs in with a link of `flab open` and gives back the first screen.
fn enter(bench: &Bench, server: &Server) -> String {
    let screen = post(server, &[("code", &bench.code())]);
    assert_eq!(screen.status, 200, "{}", screen.body);
    screen.body
}

fn key_in(screen: &str) -> String {
    forms(screen)[0].0["key"].clone()
}

fn page_key(bench: &Bench, server: &Server) -> String {
    let (status, key) = server.sign_in(&bench.code());
    assert_eq!(status, 200);
    key["key"].as_str().unwrap().to_owned()
}

#[test]
fn only_the_person_gets_in_and_the_key_is_in_no_address() {
    let bench = Bench::simple();
    let server = bench.serve();
    let host = host(&server);
    let run = bench.start();
    bench.wait_for(&run, "waiting");

    // By `GET` there is only the form to sign in, whatever the address says.
    let path = format!("/recovery?do=cancel&run={run}&key={}", server.token);
    let asked = send(&server, "GET", &path, &[("Host", &host)], "");
    assert_eq!(asked.status, 200);
    assert!(
        asked.body.contains("flab open --no-browser"),
        "{}",
        asked.body
    );
    assert!(
        !asked.body.contains("Accept this change?"),
        "{}",
        asked.body
    );
    for header in [
        ("cache-control", "no-store"),
        ("referrer-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
    ] {
        assert_eq!(asked.headers[header.0], header.1, "{header:?}");
    }
    let policy = &asked.headers["content-security-policy"];
    for part in [
        "default-src 'none'",
        "frame-ancestors 'none'",
        "base-uri 'none'",
        &format!("form-action http://{host}/recovery"),
    ] {
        assert!(policy.contains(part), "{policy}");
    }
    assert!(!policy.contains("script"), "{policy}");

    let elsewhere = format!("127.0.0.1:{}", server.port());
    let moved = send(&server, "GET", &path, &[("Host", &elsewhere)], "");
    assert_eq!(moved.status, 307);
    assert_eq!(moved.headers["location"], format!("http://{host}/recovery"));
    assert_eq!(moved.headers["cache-control"], "no-store");
    assert_eq!(moved.headers["referrer-policy"], "no-referrer");
    for other in ["evil.example", &format!("abc.localhost:{}", server.port())] {
        let refused = send(&server, "GET", "/recovery", &[("Host", other)], "");
        assert!(matches!(refused.status, 403 | 404), "{other}: {refused:?}");
        assert!(!refused.body.contains("flab open"), "{}", refused.body);
    }

    let screen = enter(&bench, &server);
    let key = key_in(&screen);
    assert_eq!(key.len(), 64);
    let cancel = [("key", key.as_str()), ("do", "cancel"), ("run", &run)];

    // Sent from anywhere else, the right key does nothing.
    let own = format!("http://{host}");
    let port = server.port();
    let tool = format!("http://abc-def.localhost:{port}");
    let other = format!("http://localhost:{}", port.parse::<u16>().unwrap() ^ 1);
    for origin in [
        None,
        Some("null"),
        Some("http://evil.example"),
        Some(&tool),
        Some(&other),
    ] {
        let mut headers = vec![("Host", host.as_str())];
        headers.extend(origin.map(|origin| ("Origin", origin)));
        let refused = send(&server, "POST", "/recovery", &headers, &form_data(&cancel));
        assert_eq!(refused.status, 403, "{origin:?}");
        assert_eq!(refused.headers["referrer-policy"], "no-referrer");
    }
    for header in [
        ("Sec-Fetch-Site", "cross-site"),
        ("Sec-Fetch-Site", "same-site"),
        ("Sec-Fetch-Dest", "iframe"),
    ] {
        let headers = [("Host", host.as_str()), ("Origin", &own), header];
        let refused = send(&server, "POST", "/recovery", &headers, &form_data(&cancel));
        assert_eq!(refused.status, 403, "{header:?}");
    }
    let headers = [("Host", elsewhere.as_str()), ("Origin", &own)];
    let refused = send(&server, "POST", "/recovery", &headers, &form_data(&cancel));
    assert_eq!(refused.status, 403);

    // No key, a guess, the token of programs and the key of the page open nothing.
    let page = page_key(&bench, &server);
    for wrong in ["", &"0".repeat(64), &server.token, &page] {
        let refused = post(&server, &[("key", wrong), ("do", "cancel"), ("run", &run)]);
        assert_eq!(refused.status, 401, "{wrong}");
        assert!(!refused.body.contains("Accept this change?"));
    }
    assert_eq!(bench.flab_json(&["show", &run])["state"], "waiting");

    // The key of this screen is no key of the API.
    let bearer = format!("Bearer {key}");
    let headers = [("Host", host.as_str()), ("Authorization", &bearer)];
    assert_eq!(server.send("GET", "/api/runs", &headers, None).0, 401);

    // From Flab's page: its pass in a form gets a key of this screen, and never shows.
    let page = crate::sign_in::pass(&server, &page);
    let entered = post(&server, &[("page_key", &page)]);
    assert_eq!(entered.status, 200);
    assert!(!entered.body.contains(&page));
    assert_ne!(key_in(&entered.body), key);
    for value in entered.headers.values() {
        assert!(!value.contains(&key_in(&entered.body)), "{value}");
    }
    assert!(!entered.headers.contains_key("set-cookie"));
    assert!(
        !entered.body.contains("action=\"/recovery?"),
        "{}",
        entered.body
    );
    for link in entered.body.split("href=\"").skip(1) {
        let address = link.split('"').next().unwrap();
        assert!(["/", "data:,"].contains(&address), "{address}");
    }
    assert!(!entered.body.contains("<script"), "{}", entered.body);

    // A link works once. A second use ends what came of the first.
    let code = bench.code();
    let first = post(
        &server,
        &[("code", &format!("http://{host}/#sign-in={code}/work"))],
    );
    assert_eq!(first.status, 200);
    let again = post(&server, &[("code", &code)]);
    assert_eq!(again.status, 401);
    assert!(again.body.contains("used before"), "{}", again.body);
    assert_eq!(post(&server, &[("key", &key_in(&first.body))]).status, 401);

    // It ends with the server.
    assert_eq!(post(&server, &[("key", &key)]).status, 200);
    server.stop();
    let server = bench.serve();
    let old = post(&server, &[("key", &key)]);
    assert_eq!(old.status, 401);
    assert!(old.body.contains("started again"), "{}", old.body);
}

/// The policy of Flab's page lets its forms go to this screen and nowhere else, and that of a tool
/// lets them go nowhere.
#[test]
fn only_the_page_may_send_a_form_here() {
    let bench = Bench::simple();
    let ui = bench.ui();
    let server = bench.serve_with(&["--ui", &ui]);
    let page = server.file(&host(&server), "/").headers["content-security-policy"].clone();
    let only = format!("form-action http://{}/recovery;", host(&server));
    assert!(page.contains(&only), "{page}");
    let frame = format!("abc.localhost:{}", server.port());
    let tool = server.file(&frame, "/runs/index.html");
    let policy = &tool.headers["content-security-policy"];
    assert!(policy.contains("form-action 'none'"), "{policy}");
    assert!(policy.starts_with("sandbox allow-scripts;"), "{policy}");
    assert_eq!(server.file(&frame, "/recovery").status, 404);
}

#[test]
fn a_question_is_answered_and_a_run_is_cancelled_once() {
    let bench = Bench::simple();
    let server = bench.serve();
    let run = id(&bench.flab_json(&["run", "shop", &format!("{HOSTILE} right")]));
    bench.wait_for(&run, "waiting");
    let screen = enter(&bench, &server);
    assert!(screen.contains("Accept this change?"), "{screen}");
    assert!(screen.contains(ESCAPED), "{screen}");
    assert!(!screen.contains("<script"), "{screen}");
    assert!(!screen.contains('\u{202e}'));

    // What was shown has to be what is asked.
    let answer = form_of(&screen, "answer-run", &[("run", &run)]);
    let mut stale = answer.clone();
    for (name, value) in &mut stale {
        if name == "seen" {
            *value = "0".repeat(32);
        }
    }
    let refused = press(&server, &stale, &[("answer", "accept")]);
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert!(refused.body.contains("Nothing was done"));
    assert!(
        refused.body.contains("Accept this change?"),
        "what is asked now"
    );
    let refused = press(&server, &answer, &[("answer", "something else")]);
    assert_eq!(refused.status, 409);
    assert_eq!(bench.flab_json(&["show", &run])["state"], "waiting");

    // The run page has its evidence as text, and as a file that no browser draws.
    let look = press(&server, &form_of(&screen, "run", &[("run", &run)]), &[]);
    let evidence = forms(&look.body).into_iter().find(|(fields, label)| {
        fields.get("do").is_some_and(|one| one == "evidence") && label == "Diff"
    });
    let (evidence, _) = evidence.unwrap_or_else(|| panic!("{}", look.body));
    let evidence: Vec<_> = evidence.into_iter().collect();
    let shown = press(&server, &evidence, &[]);
    assert!(shown.body.contains("+right"), "{}", shown.body);
    let download = form_of(&shown.body, "download", &[]);
    let file = press(&server, &download, &[]);
    assert_eq!(file.headers["content-type"], "text/plain; charset=utf-8");
    assert!(file.headers["content-disposition"].starts_with("attachment; filename=\""));
    assert_eq!(file.headers["x-content-type-options"], "nosniff");
    assert_eq!(file.headers["referrer-policy"], "no-referrer");
    assert!(file.body.contains("+right"));
    // Nothing leads out of the evidence.
    let key = key_in(&screen);
    for id in [
        "../../../token".to_owned(),
        format!("{run}/1/../../../../token"),
        format!("{run}/../../token"),
        "/etc/passwd".to_owned(),
    ] {
        for action in ["evidence", "download"] {
            let answer = post(&server, &[("key", &key), ("do", action), ("evidence", &id)]);
            assert!(!answer.body.contains(&server.token), "{id}");
            assert!(!answer.body.contains("root:"), "{id}");
            assert!(!answer.headers.contains_key("content-disposition"), "{id}");
        }
    }

    let done = press(&server, &answer, &[("answer", "accept"), ("message", "go")]);
    assert_eq!(done.status, 200, "{}", done.body);
    assert!(done.body.contains("You answered"));
    bench.wait_for(&run, "succeeded");
    // Pressed twice.
    let twice = press(&server, &answer, &[("answer", "accept")]);
    assert_eq!(twice.status, 409, "{}", twice.body);

    let second = bench.start();
    bench.wait_for(&second, "waiting");
    let screen = press(&server, &form_of(&screen, "home", &[]), &[]).body;
    let sure = press(
        &server,
        &form_of(&screen, "ask-cancel", &[("run", &second)]),
        &[],
    );
    assert!(sure.body.contains("can’t be undone"), "{}", sure.body);
    assert_eq!(bench.flab_json(&["show", &second])["state"], "waiting");
    let cancel = form_of(&sure.body, "cancel", &[("run", &second)]);
    assert_eq!(press(&server, &cancel, &[]).status, 200);
    bench.wait_for(&second, "cancelled");
    assert_eq!(press(&server, &cancel, &[]).status, 409);
}

#[test]
fn a_permission_is_shown_whole_and_allowed_only_once() {
    let command = format!("rm -rf /tmp/x # {HOSTILE}\u{a0}end");
    let ask = json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "execute", "title": HOSTILE,
        "locations": [{"path": "/copy"}],
        "rawInput": {"command": command, "cwd": "/copy", "timeout": 7},
        "content": [{"type": "diff", "path": "a<b>.txt", "oldText": "one\n", "newText": HOSTILE}],
    }});
    let bench = Bench::talking(&json!([[ask, "answered"]]));
    let server = bench.serve();
    let conversation = id(&bench.flab_json(&["talk", "Do it", "--no-wait"]));
    let path = format!("/api/conversations/{conversation}");
    wait_until("the question", || server.get(&path)["state"] == "asking");

    let screen = enter(&bench, &server);
    assert!(!screen.contains("<script"), "{screen}");
    assert!(!screen.contains("<b>"), "{screen}");
    assert!(!screen.contains('\u{202e}'));
    for part in [
        format!("rm -rf /tmp/x # {ESCAPED}⟨00A0⟩end"),
        "/copy".to_owned(),
        "&quot;timeout&quot;: 7".to_owned(),
        "<pre>\na&lt;b&gt;.txt\n".to_owned(),
        "-one".to_owned(),
        "To allow it for the whole conversation, answer on Flab’s page.".to_owned(),
    ] {
        assert!(screen.contains(&part), "{part} in:\n{screen}");
    }
    // The answers come after all of it, and "for the conversation" isn't one.
    let last = screen.find("The engine calls this").unwrap();
    assert!(screen.find(">No</button>").unwrap() > last);
    assert!(screen.find(">Allow once</button>").unwrap() > last);
    assert!(!screen.contains(">Allow here<"));

    let allow = form_of(&screen, "allow", &[("conversation", &conversation)]);
    let change = |name: &str, to: &str| {
        let fields = allow.iter().map(|(field, value)| {
            let value = if field == name { to } else { value };
            (field.clone(), value.to_owned())
        });
        fields.collect::<Vec<_>>()
    };
    for stale in [change("seen", "0"), change("request", "r9")] {
        let refused = press(&server, &stale, &[]);
        assert_eq!(refused.status, 409, "{}", refused.body);
        assert!(refused.body.contains("rm -rf"), "what is asked now");
    }
    assert_eq!(server.get(&path)["state"], "asking");
    let done = press(&server, &allow, &[]);
    assert_eq!(done.status, 200, "{}", done.body);
    assert!(done.body.contains("You allowed it once."));
    wait_until("the answer", || server.get(&path)["state"] == "ready");
    assert_eq!(press(&server, &allow, &[]).status, 409);
}

#[test]
fn a_working_conversation_is_stopped_and_a_picture_is_not_allowed() {
    let picture = json!({"request": {
        "toolCallId": "1", "name": "shell", "kind": "other",
        "rawInput": {"x": 1},
        "content": [{"type": "content", "content": {"type": "image", "data": "aGk=", "mimeType": "image/png"}}],
    }});
    let bench = Bench::talking(&json!([[picture, "until_cancelled"]]));
    let server = bench.serve();
    let conversation = id(&bench.flab_json(&["talk", "Do it", "--no-wait"]));
    let path = format!("/api/conversations/{conversation}");
    wait_until("the question", || server.get(&path)["state"] == "asking");
    let screen = enter(&bench, &server);
    assert!(screen.contains("Flab can’t show all of it"), "{screen}");
    assert!(!screen.contains(">Allow once<"), "{screen}");
    // Also not with a form that somebody writes.
    let deny = form_of(&screen, "deny", &[("conversation", &conversation)]);
    let forced: Vec<_> = deny
        .iter()
        .map(|(name, value)| {
            let value = if name == "do" { "allow" } else { value };
            (name.clone(), value.to_owned())
        })
        .collect();
    let refused = press(&server, &forced, &[]);
    assert_eq!(refused.status, 409);
    assert!(
        refused.body.contains("doesn&#39;t offer that answer"),
        "{}",
        refused.body
    );
    assert_eq!(server.get(&path)["state"], "asking");

    let stop = form_of(&screen, "stop", &[("conversation", &conversation)]);
    let stopped = press(&server, &stop, &[]);
    assert_eq!(stopped.status, 200, "{}", stopped.body);
    wait_until("it to stop", || server.get(&path)["state"] == "ready");
    assert_eq!(press(&server, &stop, &[]).status, 409);
}

#[test]
fn it_works_when_the_rest_is_broken() {
    let bench = Bench::simple();
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    bench.write("flab/tools/broken/extension.yaml", "kind: tool\ntitle: [\n");
    bench.write(
        "flab/connectors/odd/extension.yaml",
        &format!("{HOSTILE}: ["),
    );
    bench.write(
        "flab/workspaces/mine.yaml",
        "title: Mine\nlayout:\n  columns:\n    - panels:\n        - { id: a, tool: local/nothing }\n",
    );
    bench.write("flab/themes/dark.yaml", "not: [a theme");
    bench.write("flab/tools/dusk/extension.yaml", "kind: theme\ntitle: [\n");
    // There is no `ui` folder, and this `flab` has no page inside.
    let server = bench.serve();
    let page = server.file(&host(&server), "/");
    assert_eq!(page.status, 503);
    assert!(page.body.contains("href=\"/recovery\""), "{}", page.body);
    let screen = enter(&bench, &server);
    for part in [
        "Accept this change?",
        "broken",
        "odd",
        "mine",
        "dusk",
        "which isn’t there",
    ] {
        assert!(screen.contains(part), "{part} in:\n{screen}");
    }
    assert!(!screen.contains("<script"), "{screen}");
    let key = key_in(&screen);
    let again = || post(&server, &[("key", &key)]);

    fs::write(bench.data().join("off.json"), "{").unwrap();
    let screen = again();
    assert!(
        screen.body.contains("list of what is off can’t be read"),
        "{}",
        screen.body
    );
    // Too large to be a list of names, or no file at all.
    let huge = json!({"tools": ["x".repeat(2 * 1024 * 1024)]}).to_string();
    fs::write(bench.data().join("off.json"), huge).unwrap();
    let screen = again();
    assert_eq!(screen.status, 200);
    assert!(
        screen.body.contains("list of what is off can’t be read"),
        "{}",
        screen.body
    );
    fs::remove_file(bench.data().join("off.json")).unwrap();
    fs::create_dir(bench.data().join("off.json")).unwrap();
    let screen = again();
    assert!(
        screen.body.contains("list of what is off can’t be read"),
        "{}",
        screen.body
    );
    assert!(screen.body.contains("Accept this change?"));
    fs::remove_dir(bench.data().join("off.json")).unwrap();

    fs::rename(bench.path("flab"), bench.path("gone")).unwrap();
    let screen = again();
    assert_eq!(screen.status, 200);
    assert!(
        screen.body.contains("There is no folder"),
        "{}",
        screen.body
    );
    assert!(
        screen.body.contains("Accept this change?"),
        "{}",
        screen.body
    );

    fs::write(bench.data().join("settings.json"), "{ not json").unwrap();
    let screen = again();
    assert!(
        screen.body.contains("settings can’t be read"),
        "{}",
        screen.body
    );
    assert!(
        screen.body.contains("Accept this change?"),
        "{}",
        screen.body
    );
}

/// The tools of `/api/tools` by name.
fn tool(server: &Server, name: &str) -> Value {
    let all = server.get("/api/tools");
    let tools = all["tools"].as_array().unwrap();
    let found = tools.iter().find(|tool| tool["name"] == name);
    found.cloned().unwrap_or(Value::Null)
}

#[test]
fn off_and_on_again_changes_nothing_in_git() {
    let bench = Bench::simple();
    let ui = bench.ui();
    let manifest = "kind: tool\ntitle: Notes\ncommands: { hello: echo hello }\n";
    bench.write("flab/tools/notes/extension.yaml", manifest);
    bench.write(
        "flab/tools/notes/main.ts",
        "document.body.textContent = 'one'\n",
    );
    bench.write(
        "flab/workspaces/mine.yaml",
        "title: Mine\nlayout:\n  columns:\n    - panels:\n        - { id: a, tool: local/notes }\n",
    );
    bench.commit("flab");
    let server = bench.serve_with(&["--ui", &ui]);
    wait_until("the tool to be built", || {
        !tool(&server, "local/notes")["version"].is_null()
    });
    let built = tool(&server, "local/notes");
    let head = bench.git("flab", &["rev-parse", "HEAD"]);
    let status = bench.git("flab", &["status", "--porcelain"]);
    let frame = format!(
        "abc-{}.localhost:{}",
        built["key"].as_str().unwrap(),
        server.port()
    );
    let file = format!(
        "/local/notes/{}/index.html",
        built["version"].as_str().unwrap()
    );
    assert_eq!(server.file(&frame, &file).status, 200);

    let screen = enter(&bench, &server);
    let fields = [("kind", "tool"), ("name", "notes")];
    let off = press(&server, &form_of(&screen, "off", &fields), &[]);
    assert_eq!(off.status, 200, "{}", off.body);
    assert!(off.body.contains("Nothing in Git changed."));
    let listed = tool(&server, "local/notes");
    assert_eq!(listed["off"], true);
    assert_eq!(listed["version"], Value::Null);
    assert_eq!(listed["building"], false);
    assert_eq!(server.file(&frame, &file).status, 404);
    let path = "/api/tools/notes/commands/hello/run";
    let (code, refusal) = server.request("POST", path, Some(&json!({"values": {}})));
    assert_eq!(code, 409, "{refusal}");

    let fields = [("kind", "workspace"), ("name", "mine")];
    let screen = press(&server, &form_of(&screen, "home", &[]), &[]).body;
    press(&server, &form_of(&screen, "off", &fields), &[]);
    let mine = &server.get("/api/workspaces")["workspaces"][0];
    assert_eq!((&mine["off"], &mine["columns"]), (&json!(true), &json!([])));

    assert_eq!(bench.git("flab", &["rev-parse", "HEAD"]), head);
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), status);
    // It stays off after a restart, and comes back.
    server.stop();
    let server = bench.serve_with(&["--ui", &ui]);
    assert_eq!(tool(&server, "local/notes")["off"], true);
    let screen = enter(&bench, &server);
    let fields = [("kind", "tool"), ("name", "notes")];
    press(&server, &form_of(&screen, "on", &fields), &[]);
    wait_until("the tool again", || {
        !tool(&server, "local/notes")["version"].is_null()
    });

    // Only Flab's own.
    server.stop();
    let server = bench.serve_with(&["--ui", &ui, "--safe"]);
    let tools = server.get("/api/tools");
    assert_eq!(
        (&tools["safe"], &tools["tools"]),
        (&json!(true), &json!([]))
    );
    assert_eq!(server.get("/api/workspaces")["workspaces"], json!([]));
    let screen = enter(&bench, &server);
    assert!(
        screen.contains("Flab runs with <code>--safe</code>"),
        "{screen}"
    );
    assert!(
        screen.contains("notes"),
        "it can still be turned off:\n{screen}"
    );
}

#[test]
fn the_command_to_go_back_works() {
    let bench = Bench::simple();
    bench.write("flab/tools/it's $(here)/extension.yaml", "x");
    bench.write(
        "flab/tools/notes/extension.yaml",
        "kind: tool\ntitle: One\n",
    );
    bench.commit("flab");
    bench.write(
        "flab/tools/notes/extension.yaml",
        "kind: tool\ntitle: Two\n",
    );
    bench.write("flab/tools/notes/more.ts", "// added\n");
    bench.commit("flab");
    bench.write("flab/tools/notes/extension.yaml", "kind: tool\ntitle: [\n");
    let server = bench.serve();
    let screen = enter(&bench, &server);
    let fields = [("kind", "tool"), ("name", "notes")];
    let about = press(&server, &form_of(&screen, "extension", &fields), &[]).body;
    for part in [
        "Someone",
        "tools/notes/more.ts",
        "tools/notes/extension.yaml",
        "Not committed",
    ] {
        assert!(about.contains(part), "{part} in:\n{about}");
    }
    let commands: Vec<String> = about
        .split("<pre>\n")
        .skip(1)
        .map(|block| block.split("</pre>").next().unwrap())
        .filter(|block| block.starts_with("git "))
        .map(|block| block.replace("&#39;", "'").replace("&amp;", "&"))
        .collect();
    assert_eq!(commands.len(), 2, "{about}");
    for command in commands {
        let mut shell = bench.command("sh");
        let output = shell.args(["-c", &command]).output().unwrap();
        assert!(output.status.success(), "{command}: {output:?}");
    }
    let tool = bench.path("flab/tools/notes");
    assert_eq!(
        fs::read_to_string(tool.join("extension.yaml")).unwrap(),
        "kind: tool\ntitle: One\n"
    );
    assert!(!tool.join("more.ts").exists());
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
}

/// Asks the screen again until it has this text.
fn wait_for_screen(server: &Server, key: &str, part: &str) -> String {
    let mut screen = String::new();
    wait_until(part, || {
        screen = post(server, &[("key", key)]).body;
        screen.contains(part)
    });
    screen
}

fn with(fields: &[(String, String)], name: &str, to: &str) -> Vec<(String, String)> {
    let changed = fields.iter().map(|(field, value)| {
        let value = if field == name { to } else { value };
        (field.clone(), value.to_owned())
    });
    changed.collect()
}

/// A button answers the question that it stood under, also when the next one is open by then. What
/// this screen doesn't offer, it says, and a form that somebody writes doesn't get it either.
#[test]
fn an_answer_is_for_the_question_that_was_shown() {
    let call = |command: &str| {
        json!({
            "toolCallId": command, "name": "shell", "kind": "execute",
            "rawInput": {"command": command},
        })
    };
    let only_always = json!([call("make third"), ["allow_always", "reject_once"]]);
    let bench = Bench::talking(&json!([[
        {"request": call("make first")}, "answered",
        {"request": call("rm -rf second")}, "answered",
        {"request_with": only_always}, "answered",
        {"form": {"a": {"type": "string"}}}, "answered",
    ],
    // What is said with the first "No" is the next message.
    [{"say": "understood"}]]));
    let server = bench.serve();
    let conversation = id(&bench.flab_json(&["talk", "Do it", "--no-wait"]));
    let path = format!("/api/conversations/{conversation}");
    wait_until("the question", || server.get(&path)["state"] == "asking");
    let screen = enter(&bench, &server);
    let key = key_in(&screen);
    assert!(
        screen.contains("or to answer an agent that runs elsewhere, use Flab’s page"),
        "{screen}"
    );
    let of = [("conversation", conversation.as_str())];
    let first = form_of(&screen, "allow", &of);
    let no = form_of(&screen, "deny", &of);
    assert_eq!(press(&server, &no, &[("message", "not that")]).status, 200);

    // The next one is open. The button of the first one allows nothing, with its own name or with
    // the name of the next.
    let screen = wait_for_screen(&server, &key, "rm -rf second");
    let second = form_of(&screen, "allow", &of);
    let request = |fields: &[(String, String)]| {
        let found = fields.iter().find(|(name, _)| name == "request");
        found.unwrap().1.clone()
    };
    assert_ne!(request(&first), request(&second));
    for old in [first.clone(), with(&first, "request", &request(&second))] {
        let refused = press(&server, &old, &[]);
        assert_eq!(refused.status, 409, "{}", refused.body);
        assert!(refused.body.contains("Nothing was done"));
        assert!(refused.body.contains("rm -rf second"), "what is asked now");
        assert!(!refused.body.contains("make first"), "{}", refused.body);
    }
    let open = server.get(&path);
    assert_eq!(open["state"], "asking", "{open}");
    assert_eq!(press(&server, &second, &[]).status, 200);

    // The engine offers no "once", so there is only "No".
    let screen = wait_for_screen(&server, &key, "make third");
    assert!(
        screen.contains("The engine offers no way to allow only this, so you can only say no."),
        "{screen}"
    );
    assert!(!screen.contains(">Allow once<"), "{screen}");
    let no = form_of(&screen, "deny", &of);
    let refused = press(&server, &with(&no, "do", "allow"), &[]);
    assert_eq!(refused.status, 409, "{}", refused.body);
    assert_eq!(server.get(&path)["state"], "asking");
    assert_eq!(press(&server, &no, &[]).status, 200);

    // A form is answered on Flab's page. Here it can only be skipped.
    let screen = wait_for_screen(&server, &key, "asks you to fill in a form");
    assert!(
        screen.contains("Answer this form on Flab’s page, in its conversation."),
        "{screen}"
    );
    let skip = form_of(&screen, "skip", &of);
    for action in ["allow", "deny"] {
        let refused = press(&server, &with(&skip, "do", action), &[]);
        assert_eq!(refused.status, 409, "{action}: {}", refused.body);
    }
    let skipped = press(&server, &skip, &[]);
    assert_eq!(skipped.status, 200, "{}", skipped.body);
    assert!(skipped.body.contains("You skipped the form."));
    wait_until("the end", || {
        let now = server.get(&path);
        now["state"] == "ready" && now["turns"] == 2
    });
    assert_eq!(press(&server, &skip, &[]).status, 409);
}

/// Names of folders and files, and what a commit says, come from whoever shares the Flab repository.
#[test]
fn names_and_commits_of_others_stay_text() {
    const NAME: &str = "<img src=x onerror=alert(1)> \"'&";
    const SHOWN: &str = "&lt;img src=x onerror=alert(1)&gt; &quot;&#39;&amp;";
    let bench = Bench::simple();
    bench.write(&format!("flab/tools/{NAME}/extension.yaml"), "kind: tool\n");
    bench.write(&format!("flab/connectors/{NAME}/extension.yaml"), "x: [");
    bench.write(&format!("flab/workspaces/{NAME}.yaml"), "title: [");
    bench.git("flab", &["add", "."]);
    let by = "--author=Mallory \"'&\u{202e} <m@example.com>";
    let says = format!("--message={HOSTILE}");
    bench.git("flab", &["commit", "--quiet", by, &says]);
    let head = bench.git("flab", &["rev-parse", "HEAD"]);
    let server = bench.serve();
    let screen = enter(&bench, &server);
    let key = key_in(&screen);
    let all = [
        ("key", key.as_str()),
        ("do", "list"),
        ("what", "extensions"),
    ];
    let screen = post(&server, &all).body;
    let harmless = |html: &str| {
        for raw in ["<img", "<script", "onerror=alert(1)>", "\u{202e}"] {
            assert!(!html.contains(raw), "{raw} in:\n{html}");
        }
    };
    harmless(&screen);
    assert!(screen.matches(SHOWN).count() >= 3, "{screen}");

    let fields = [("kind", "tool"), ("name", NAME)];
    let about = press(&server, &form_of(&screen, "extension", &fields), &[]).body;
    harmless(&about);
    for part in [
        format!("<h2>{SHOWN}</h2>"),
        ESCAPED.to_owned(),
        "Mallory &quot;&#39;&amp;⟨202E⟩".to_owned(),
    ] {
        assert!(about.contains(&part), "{part} in:\n{about}");
    }
    let off = press(&server, &form_of(&screen, "off", &fields), &[]);
    assert_eq!(off.status, 200, "{}", off.body);
    harmless(&off.body);
    assert!(
        off.body.contains(&format!("{SHOWN} is off")),
        "{}",
        off.body
    );
    assert_eq!(bench.git("flab", &["rev-parse", "HEAD"]), head);
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), "");
    // A name that could be a path is none.
    for name in ["../notes", "a/b", ""] {
        let fields = [("key", key.as_str()), ("do", "off"), ("kind", "tool")];
        let refused = press(
            &server,
            &[],
            &[fields.as_slice(), &[("name", name)]].concat(),
        );
        assert_eq!(refused.status, 409, "{name}: {}", refused.body);
    }
}

/// A folder with `*` in its name is one folder, in the command that the screen shows as well.
#[test]
fn going_back_touches_only_the_one_that_was_shown() {
    let bench = Bench::simple();
    bench.write("flab/tools/*/extension.yaml", "kind: tool\ntitle: One\n");
    bench.write(
        "flab/tools/notes/extension.yaml",
        "kind: tool\ntitle: One\n",
    );
    bench.commit("flab");
    bench.write("flab/tools/*/extension.yaml", "kind: tool\ntitle: Two\n");
    bench.commit("flab");
    let mine = "kind: tool\ntitle: Mine, not committed\n";
    bench.write("flab/tools/notes/extension.yaml", mine);
    let server = bench.serve();
    let screen = enter(&bench, &server);
    let fields = [("kind", "tool"), ("name", "*")];
    let about = press(&server, &form_of(&screen, "extension", &fields), &[]).body;
    assert!(!about.contains("Not committed"), "{about}");
    let commands: Vec<String> = about
        .split("<pre>\n")
        .skip(1)
        .map(|block| block.split("</pre>").next().unwrap())
        .filter(|block| block.starts_with("git "))
        .map(|block| block.replace("&#39;", "'").replace("&amp;", "&"))
        .collect();
    assert_eq!(commands.len(), 1, "{about}");
    let mut shell = bench.command("sh");
    let output = shell.args(["-c", &commands[0]]).output().unwrap();
    assert!(output.status.success(), "{commands:?}: {output:?}");
    let read = |name: &str| fs::read_to_string(bench.path(name)).unwrap();
    assert_eq!(
        read("flab/tools/*/extension.yaml"),
        "kind: tool\ntitle: One\n"
    );
    assert_eq!(read("flab/tools/notes/extension.yaml"), mine);
}

/// A connector that is off runs nothing, also one that was allowed, and both screens say that it is
/// off.
#[test]
fn a_connector_that_is_off_runs_nothing() {
    let bench = Bench::simple();
    let about = "kind: connector\ntitle: Work\nprovides:\n  flab/ticket: { run: [bash, tickets.sh], megabytes: 1 }\n";
    bench.write("flab/connectors/work/extension.yaml", about);
    let script = r#"touch "$HOME/ran"
echo '{"ticket":{"id":"1","title":"One","url":"https://example.com/1","state":"open"}}'
"#;
    bench.write("flab/connectors/work/tickets.sh", script);
    bench.write("flab/connections/work.yaml", "uses: work\ntitle: My work\n");
    bench.commit("flab");
    let status = bench.git("flab", &["status", "--porcelain"]);
    let server = bench.serve();
    let look = || {
        let all = server.post("/api/connections/look", &json!({"again": true}));
        all["connections"][0].clone()
    };
    let ran = bench.path("home/ran");
    let runs = || {
        look();
        wait_until("the connector to run", || ran.exists());
        wait_until("the end of the look", || {
            let now = server.post("/api/connections/look", &json!({}));
            let one = &now["connections"][0];
            one["state"] == "ready" && one["asking"] == false
        });
        fs::remove_file(&ran).unwrap();
    };
    let page = Page::open(&bench, &server);
    let question = server.get("/api/connections/work/question");
    let content = json!({"content": question["content"]});
    let (code, allowed) = page.post("/api/connections/work/allow", None, &content);
    assert_eq!(code, 200, "{allowed}");
    runs();

    let screen = enter(&bench, &server);
    let fields = [("kind", "connector"), ("name", "work")];
    let off = press(&server, &form_of(&screen, "off", &fields), &[]);
    assert_eq!(off.status, 200, "{}", off.body);
    assert!(
        off.body
            .contains("A connector. On this computer it is off."),
        "{}",
        off.body
    );
    let one = look();
    assert_eq!(one["title"], "My work", "{one}");
    assert_eq!(one["problem"], "It's turned off on this computer.", "{one}");
    assert_eq!(one["asking"], false, "{one}");
    let (code, answer) = server.request("GET", "/api/connections/work/question", None);
    assert_ne!(code, 200, "{answer}");
    // As long as a look that runs it takes, and more.
    std::thread::sleep(Duration::from_secs(1));
    assert!(!ran.exists());
    assert_eq!(bench.git("flab", &["status", "--porcelain"]), status);

    let screen = post(&server, &[("key", &key_in(&screen))]).body;
    let on = press(&server, &form_of(&screen, "on", &fields), &[]);
    assert_eq!(on.status, 200, "{}", on.body);
    runs();
}

/// Every file under a folder.
fn files_in(folder: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            files_in(&entry.path(), found);
        } else if kind.is_file() {
            found.push(entry.path());
        }
    }
}

/// The key is only in the forms: no address brings it, and Flab writes it nowhere.
#[test]
fn the_key_is_in_no_address_and_in_no_file() {
    let bench = Bench::simple();
    let server = bench.serve();
    let run = bench.start();
    bench.wait_for(&run, "waiting");

    // A link with a code in it doesn't use the code up.
    let code = bench.code();
    let host = host(&server);
    let path = format!("/recovery?code={code}");
    let asked = send(&server, "GET", &path, &[("Host", &host)], "");
    assert_eq!(asked.status, 200);
    assert!(!asked.body.contains(&code), "{}", asked.body);
    let screen = post(&server, &[("code", &code)]);
    assert_eq!(screen.status, 200, "{}", screen.body);
    let key = key_in(&screen.body);

    // The right key in the address of a form counts for nothing.
    let origin = format!("http://{host}");
    let headers = [
        ("Host", host.as_str()),
        ("Origin", &origin),
        ("Sec-Fetch-Site", "same-origin"),
        ("Sec-Fetch-Dest", "document"),
    ];
    let path = format!("/recovery?key={key}&do=cancel&run={run}");
    let refused = send(&server, "POST", &path, &headers, "");
    assert_eq!(refused.status, 401, "{}", refused.body);
    assert!(!refused.body.contains(&key));
    // A field that this screen doesn't have, or the same one twice.
    for body in [
        format!("key={key}&more=1"),
        format!("key={key}&key={key}&do=cancel&run={run}"),
    ] {
        let refused = send(&server, "POST", "/recovery", &headers, &body);
        assert_eq!(refused.status, 400, "{body}: {}", refused.body);
        assert!(!refused.body.contains(&key));
    }
    for method in ["PUT", "DELETE", "PATCH"] {
        let refused = send(
            &server,
            method,
            "/recovery",
            &headers,
            &format!("key={key}"),
        );
        assert_eq!(refused.status, 405, "{method}");
    }
    assert_eq!(bench.flab_json(&["show", &run])["state"], "waiting");

    // Used for a while, it is in no file that Flab or anything else wrote.
    let screen = press(
        &server,
        &form_of(&screen.body, "run", &[("run", &run)]),
        &[],
    );
    let sure = form_of(&screen.body, "ask-cancel", &[("run", &run)]);
    let sure = press(&server, &sure, &[]);
    let cancel = form_of(&sure.body, "cancel", &[("run", &run)]);
    assert_eq!(press(&server, &cancel, &[]).status, 200);
    bench.wait_for(&run, "cancelled");
    let mut files = Vec::new();
    files_in(&bench.path(""), &mut files);
    assert!(files.len() > 10, "{files:?}");
    for file in files {
        let Ok(bytes) = fs::read(&file) else { continue };
        let has = bytes.windows(key.len()).any(|part| part == key.as_bytes());
        assert!(!has, "{}", file.display());
    }
}

/// Whoever shares the Flab repository can put a link to a pipe or to a file without an end in it.
/// The screen has to come all the same.
#[test]
fn a_pipe_and_a_file_without_an_end_hold_nothing_up() {
    let bench = Bench::simple();
    let run = bench.start();
    bench.wait_for(&run, "waiting");
    let pipe = bench.path("pipe");
    let made = bench.command("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    for folder in ["connectors/pipe", "tools/pipe", "workspaces"] {
        fs::create_dir_all(bench.path("flab").join(folder)).unwrap();
    }
    let link = |to: &str, name: &str| {
        std::os::unix::fs::symlink(to, bench.path("flab").join(name)).unwrap();
    };
    let to = pipe.to_str().unwrap();
    link(to, "connectors/pipe/extension.yaml");
    link(to, "tools/pipe/extension.yaml");
    link(to, "workspaces/pipe.yaml");
    let server = bench.serve();

    // Whoever reads from it gets the end of it after a while, so that a failure is one and doesn't
    // hang.
    let done = std::sync::atomic::AtomicBool::new(false);
    let (screen, waited) = std::thread::scope(|scope| {
        let release = scope.spawn(|| {
            let mut waited = false;
            let from = std::time::Instant::now();
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(50));
                if from.elapsed() > Duration::from_secs(10) {
                    let mut shell = bench.command("timeout");
                    let opened = shell.args(["1", "sh", "-c", ": > \"$0\"", to]).status();
                    waited |= opened.unwrap().success();
                }
            }
            waited
        });
        let screen = enter(&bench, &server);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        (screen, release.join().unwrap())
    });
    assert!(!waited, "the screen waited for the pipe");
    assert!(screen.contains("Accept this change?"), "{screen}");
    assert!(screen.contains("This isn&#39;t a file."), "{screen}");

    // One that is far too large is not read either.
    bench.write(
        "flab/connectors/large/extension.yaml",
        &"# more\n".repeat(200_000),
    );
    // Many mistakes don't make a long page.
    let wrong = (0..10_000).map(|at| format!("k{at}:\n"));
    bench.write("flab/workspaces/wrong.yaml", &wrong.collect::<String>());
    let all = [("key", key_in(&screen)), ("do", "list".to_owned())];
    let all: Vec<_> = all.iter().map(|(a, b)| (*a, b.as_str())).collect();
    let screen = post(
        &server,
        &[all.as_slice(), &[("what", "extensions")]].concat(),
    )
    .body;
    assert!(screen.contains("larger than 1 MB"), "{screen}");
    assert!(screen.matches("What is wrong").count() < 20, "{screen}");
    assert!(screen.contains("more.</p>"), "{screen}");
}

/// The commands are for pasting into any shell, and names come from whoever shares the repository.
#[test]
fn a_command_to_paste_is_the_same_in_every_shell() {
    let bench = Bench::simple();
    // In fish, a `\` before a quote keeps the text open, and what follows would be commands.
    let odd = ["x;touch ran;\\", "zero\u{200b}width", "plain"];
    for title in ["One", "Two"] {
        for name in odd {
            let file = format!("flab/tools/{name}/extension.yaml");
            bench.write(&file, &format!("kind: tool\ntitle: {title}\n"));
        }
        bench.commit("flab");
    }
    let server = bench.serve();
    let screen = enter(&bench, &server);
    let key = key_in(&screen);
    let about = |name: &str| {
        let fields = [("key", key.as_str()), ("do", "extension"), ("kind", "tool")];
        post(&server, &[fields.as_slice(), &[("name", name)]].concat()).body
    };
    for name in &odd[..2] {
        let about = about(name);
        assert!(about.contains("Last commit"), "{about}");
        assert!(!about.contains("<pre>\ngit "), "{about}");
        assert!(about.contains("shows no command"), "{about}");
    }
    let about = about("plain");
    let hash = bench.git("flab", &["rev-parse", "HEAD"]);
    // Without quotes, `^` is a pattern for zsh.
    assert!(
        about.contains(&format!("restore --source=&#39;{hash}^&#39; ")),
        "{about}"
    );
}

/// An agent can ask for as much and as often as it likes. The screen stays one that can be used, and
/// what it doesn't show can't be allowed.
#[test]
fn a_question_that_is_too_large_is_not_shown_and_not_allowed() {
    let call = |command: &str| {
        json!({"request": {
            "toolCallId": command, "name": "shell", "kind": "execute",
            "rawInput": {"command": command},
        }})
    };
    let mut steps = vec![call(&format!("make huge #{}", "x".repeat(3_000_000)))];
    steps.extend((0..40).map(|at| call(&format!("make n{at} #{}", "y".repeat(50_000)))));
    steps.push(json!("until_cancelled"));
    let bench = Bench::talking(&json!([]));
    fs::write(bench.path("script.json"), json!([steps]).to_string()).unwrap();
    bench.change_settings(|settings| {
        let script = format!("@{}", bench.path("script.json").display());
        settings["engines"]["opencode"][2] = script.into();
    });
    let server = bench.serve();
    let conversation = id(&bench.flab_json(&["talk", "Do it", "--no-wait"]));
    let path = format!("/api/conversations/{conversation}");
    wait_until("the questions", || {
        let open = server.get(&path)["open"].as_array().map(Vec::len);
        open == Some(41)
    });
    let screen = enter(&bench, &server);
    assert!(screen.len() < 8_000_000, "{}", screen.len());
    assert!(!screen.contains("make huge"));
    assert!(screen.contains("make n0 "));
    assert!(screen.contains("too long for this screen"));
    assert!(screen.contains("more questions"));
    let first = form_of(&screen, "deny", &[("request", "r1")]);
    let refused = press(&server, &with(&first, "do", "allow"), &[]);
    assert_eq!(refused.status, 409);
    assert!(refused.body.contains("offer that answer"));
    assert_eq!(press(&server, &first, &[]).status, 200);
}

/// Spaces and line breaks in a path, and what a form asks, are there to see.
#[test]
fn a_path_and_a_form_are_shown_as_they_are() {
    let ask = json!({"request": {
        "toolCallId": "1", "name": "edit", "kind": "edit",
        "content": [{"type": "diff", "path": "a  b\nc.txt", "oldText": "one\n", "newText": "two\n"}],
    }});
    let form = json!({"form": {"a": {"type": "string", "title": "Which colour?"}}});
    let bench = Bench::talking(&json!([[ask, "answered", form, "answered"]]));
    let server = bench.serve();
    let conversation = id(&bench.flab_json(&["talk", "Do it", "--no-wait"]));
    let path = format!("/api/conversations/{conversation}");
    wait_until("the question", || server.get(&path)["state"] == "asking");
    let screen = enter(&bench, &server);
    assert!(screen.contains("<pre>\na  b⟨000A⟩c.txt\n"), "{screen}");
    let of = [("conversation", conversation.as_str())];
    let allow = form_of(&screen, "allow", &of);
    assert_eq!(press(&server, &allow, &[]).status, 200);
    let screen = wait_for_screen(&server, &key_in(&screen), "Skip the form");
    assert!(screen.contains("Which colour?"), "{screen}");
}

/// With `--safe`, Flab's own connector doesn't get the connection of the one that took its place.
#[test]
fn safe_hands_no_connection_to_another_connector() {
    let bench = Bench::simple();
    let about = "kind: connector\ntitle: Work\nprovides:\n  flab/ticket: { run: [bash, tickets.sh], megabytes: 1 }\n";
    bench.write("flab/connectors/github/extension.yaml", about);
    bench.write("flab/connectors/github/tickets.sh", "touch \"$HOME/ran\"\n");
    bench.write(
        "flab/connections/work.yaml",
        "uses: github\ntitle: My work\n",
    );
    bench.commit("flab");
    let server = bench.serve_with(&["--safe"]);
    let all = server.post("/api/connections/look", &json!({"again": true}));
    let one = &all["connections"][0];
    assert_eq!(one["title"], "My work", "{one}");
    assert_eq!(one["asking"], false, "{one}");
    assert_eq!(
        one["problem"], "Flab runs with --safe, so it doesn't use this connector.",
        "{one}"
    );
}
