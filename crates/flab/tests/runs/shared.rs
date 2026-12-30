//! What tools do together: two of them, by different authors, that don't know each other.

use std::fs;

use serde_json::{Value, json};

use crate::bench::{Bench, Server, wait_until};

/// One author keeps notes.
const WRITER: &str = "kind: tool
title: Writer
reads: [acme/note]
writes: [acme/note]
requests: [acme/note.send]
events: [acme/note.finished]
kinds:
  acme/note: { title: Note, row: [text, author] }
actions:
  acme/note.send: { title: Send, run: send }
commands:
  send: bash send.sh {id} {text}
";
/// Says what it got, where a test can read it.
const SEND: &str = "printf '[%s][%s]\\n' \"$1\" \"$2\" >> \"$HOME/sent\"\n";
/// Another one does something with notes, wherever they come from.
const COUNTER: &str = "kind: tool
title: Counter
reads: [acme/note]
listens: [acme/note.finished]
";

fn two_tools() -> Bench {
    let bench = Bench::simple();
    for (name, yaml) in [("writer", WRITER), ("counter", COUNTER)] {
        bench.write(&format!("flab/tools/{name}/extension.yaml"), yaml);
        bench.write(
            &format!("flab/tools/{name}/main.ts"),
            "document.title = 'x'\n",
        );
    }
    bench.write("flab/tools/writer/send.sh", SEND);
    bench
}

fn serve(bench: &Bench) -> Server {
    let ui = bench.ui();
    bench.serve_with(&["--ui", &ui])
}

/// Flab's page, which asks for its tools.
struct Page<'a> {
    server: &'a Server,
    key: String,
}

impl<'a> Page<'a> {
    fn open(bench: &Bench, server: &'a Server) -> Self {
        let (status, key) = server.sign_in(&bench.code());
        assert_eq!(status, 200);
        let key = format!("Bearer {}", key["key"].as_str().unwrap());
        Self { server, key }
    }

    fn ask(&self, tool: &str, method: &str, path: &str, body: Value) -> (u16, Value) {
        let host = format!("localhost:{}", self.server.port());
        let mut headers = vec![("Host", host.as_str()), ("Authorization", &self.key)];
        if !tool.is_empty() {
            headers.push(("Flab-Claimed-Tool", tool));
        }
        self.server.send(method, path, &headers, Some(&body))
    }
}

fn built(server: &Server, count: usize) -> Value {
    let mut list = Value::Null;
    wait_until("every tool is built", || {
        list = server.get("/api/tools");
        let tools = list["tools"].as_array().unwrap();
        tools.len() == count && tools.iter().all(|tool| tool["version"].is_string())
    });
    list
}

#[test]
fn two_tools_share_a_thing_without_naming_each_other() {
    let bench = two_tools();
    let server = serve(&bench);
    let list = built(&server, 2);
    assert_eq!(list["problems"], json!([]));
    assert_eq!(
        list["kinds"],
        json!([{"name": "acme/note", "title": "Note", "row": ["text", "author"], "page": null, "from": "local/writer"}])
    );
    assert_eq!(list["actions"][0]["name"], "acme/note.send");
    let page = Page::open(&bench, &server);
    let cursor = server.events(None).next().cursor;
    let mut events = server.events(Some(&cursor));

    let new = json!({"id": "shop/1", "data": {"text": "Hi", "score": 0.30000000000000004}});
    let (status, note) = page.ask("local/writer", "POST", "/api/records/acme/note", new);
    assert_eq!((status, &note["revision"]), (200, &json!(1)), "{note}");
    assert_eq!(note["created_by"]["claimed_name"], "local/writer");
    let made = events.next();
    assert_eq!(
        (made.kind.as_str(), made.about.as_str()),
        ("record.created", "shop/1")
    );
    let path = "/api/records/acme/note/shop%2F1";
    let (_, read) = page.ask("local/counter", "GET", path, Value::Null);
    assert_eq!(read, note);
    assert_eq!(read["data"]["score"], 0.300_000_000_000_000_04);

    // The other tool only reads, and an old revision loses.
    let change = |revision: u64, text: &str| json!({"revision": revision, "data": {"text": text}});
    let changes = format!("{path}/change");
    let (status, refused) = page.ask("local/counter", "POST", &changes, change(1, "Mine"));
    assert_eq!(status, 403, "{refused}");
    let (status, _) = page.ask("local/writer", "POST", &changes, change(1, "Two"));
    assert_eq!(status, 200);
    let (status, refused) = page.ask("local/writer", "POST", &changes, change(1, "Lost?"));
    assert_eq!(status, 409, "{refused}");
    assert_eq!(server.get(path)["data"]["text"], "Two");

    // One tells, and whoever listens hears where it left.
    let about = json!({"connection": "local", "kind": "acme/note", "id": "shop/1"});
    let event = json!({"event": "acme/note.finished", "about": about, "data": {"n": 1}});
    let publish = "/api/events/publish";
    assert_eq!(
        page.ask("local/counter", "POST", publish, event.clone()).0,
        403
    );
    assert_eq!(page.ask("local/writer", "POST", publish, event).0, 200);
    assert_eq!(events.next().kind, "record.changed");
    assert_eq!(events.next().kind, "event.published");
    let heard = server.get("/api/events/published?name=acme/note.finished");
    assert_eq!(heard["events"][0]["about"], about);
    assert_eq!(heard["last"], heard["events"][0]["id"]);

    // An action runs the command of the tool that brings it, after a person allowed that command.
    let send = json!({"action": "acme/note.send", "on": about});
    let actions = "/api/actions";
    assert_eq!(
        page.ask("local/counter", "POST", actions, send.clone()).0,
        403
    );
    let (status, asks) = page.ask("local/writer", "POST", actions, send.clone());
    assert_eq!((status, &asks["result"]), (200, &json!("asks")), "{asks}");
    assert_eq!(asks["values"], json!({"id": "shop/1", "text": "Two"}));
    assert_eq!(asks["question"]["files"], json!({"send.sh": SEND}));
    let sent = bench.path("home/sent");
    let about_note = "/api/actions?kind=acme/note&id=shop/1";
    assert!(!sent.exists());
    assert_eq!(server.get(about_note)["actions"], json!([]));

    let allow = "/api/tools/writer/commands/send/allow";
    let content = json!({"content": asks["question"]["content"]});
    assert_eq!(page.ask("", "POST", allow, content).0, 200);
    let (status, acted) = page.ask("local/writer", "POST", actions, send.clone());
    assert_eq!((status, &acted["result"]), (200, &json!("done")), "{acted}");
    assert_eq!(fs::read_to_string(&sent).unwrap(), "[shop/1][Two]\n");
    let asked = server.get(about_note);
    assert_eq!(asked["actions"].as_array().unwrap().len(), 1);
    assert_eq!(asked["actions"][0]["ended"]["result"], "done");

    // The yes was for the tool, so it goes on with another script.
    let other = SEND.replace("sent", "sent-too");
    bench.write("flab/tools/writer/send.sh", &other);
    wait_until("the new script runs", || {
        let (_, acted) = page.ask("local/writer", "POST", actions, send.clone());
        assert_eq!(acted["result"], "done", "{acted}");
        bench.path("home/sent-too").exists()
    });

    // Without the tool that made it, everything is still there.
    fs::remove_dir_all(bench.path("flab/tools/writer")).unwrap();
    let list = built(&server, 1);
    assert_eq!(list["kinds"], json!([]));
    assert_eq!(
        server.get("/api/records")["kinds"],
        json!([{"kind": "acme/note", "count": 1}])
    );
    assert_eq!(server.get(path)["data"]["text"], "Two");
    assert_eq!(
        page.ask("local/writer", "POST", &changes, change(2, "Ghost"))
            .0,
        403
    );
    // A person can still do it.
    let remove = format!("{path}/remove");
    assert_eq!(page.ask("", "POST", &remove, json!({"revision": 2})).0, 200);
    assert_eq!(
        server.get(&format!("{path}/history"))["history"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn a_tool_only_reaches_its_own_store() {
    let bench = two_tools();
    let server = serve(&bench);
    built(&server, 2);
    let page = Page::open(&bench, &server);
    let own = "/api/stored/local/writer";
    let sort = |value: &str| json!({"key": "sort", "value": value});
    assert_eq!(
        page.ask(
            "local/writer",
            "GET",
            &format!("{own}?key=sort"),
            Value::Null
        ),
        (200, json!({}))
    );
    assert_eq!(page.ask("local/writer", "POST", own, sort("cost")).0, 200);
    let other = page.ask(
        "local/counter",
        "GET",
        &format!("{own}?key=sort"),
        Value::Null,
    );
    assert_eq!(other.0, 403, "{}", other.1);
    let other = page.ask("local/counter", "POST", own, sort("x"));
    assert_eq!(other.0, 403, "{}", other.1);
    let (_, stored) = page.ask(
        "local/writer",
        "GET",
        &format!("{own}?key=sort"),
        Value::Null,
    );
    assert_eq!(stored, json!({"value": "cost"}));

    // It is still there when Flab starts again.
    server.stop();
    let server = serve(&bench);
    assert_eq!(
        server.get(&format!("{own}?key=sort")),
        json!({"value": "cost"})
    );
}
