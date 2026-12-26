//! Changing something through a connection over HTTP: what the page sends and gets, and who else gets
//! nothing. What goes out is in `tests/changes.rs`.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{fs, thread};

use serde_json::{Value, json};

use crate::asked::Page;
use crate::bench::Bench;

const ABOUT: &str = r#"kind: connector
title: It
provides: { flab/agent: main.ts }
talks-to: ["{server}"]
writes:
  reply: { send: "POST /runs/{id}/reply", with: { text: "{text}", key: "{key}" } }
  cancel: { send: "POST /runs/{id}/cancel", with: { open: "{open}" } }
settings: { server: { title: Server } }
"#;
const CODE: &str = "import { connector } from '@forkline/flab-connector'
export default connector(async function* ({ change, send }) {
  if (!change) return
  const answer = await send()
  yield { changed: await answer.json() }
})
";
const CHANGE: &str = "/api/connections/work/change";

/// Counts what arrives. It says yes to a message, and that the workers are others to a cancel.
fn service() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let count = Arc::new(AtomicUsize::new(0));
    let counted = count.clone();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            counted.fetch_add(1, Ordering::SeqCst);
            let mut asked = [0; 4096];
            let length = stream.read(&mut asked).unwrap_or(0);
            let (status, body) = if String::from_utf8_lossy(&asked[..length]).contains("/cancel") {
                let now = json!({"open": [{"id": "w1"}]});
                (
                    409,
                    json!({"result": "refused", "reason": "Others", "now": now}),
                )
            } else {
                (200, json!({"result": "done", "when": "now"}))
            };
            let body = body.to_string();
            let length = body.len();
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {length}\r\n\r\n{body}"
            );
        }
    });
    (address, count)
}

fn reply(key: &str, text: &str) -> Value {
    json!({"key": format!("0123456789-{key}-abc"), "change": "reply", "id": "a/b", "text": text})
}

#[test]
fn a_press_on_flabs_page_and_nothing_else() {
    let bench = Bench::simple();
    let (service, count) = service();
    bench.write("flab/connectors/it/extension.yaml", ABOUT);
    bench.write("flab/connectors/it/main.ts", CODE);
    let connection = format!("uses: it\ntitle: Work\nsettings: {{ server: \"{service}\" }}\n");
    bench.write("flab/connections/work.yaml", &connection);
    let server = bench.serve();
    let mut events = server.events(None);
    events.next();

    // With Flab's token, which every program of the person can read, and as a tool on the page.
    let one = reply("1", "Go on");
    let (status, said) = server.request("POST", CHANGE, Some(&one));
    assert_eq!(status, 403, "{said}");
    let page = Page::open(&bench, &server);
    for tool in ["local/board", "flab/foreman", ""] {
        let (status, said) = page.post(CHANGE, Some(tool), &one);
        assert_ne!(status, 200, "{tool}: {said}");
    }
    let changes = "/api/connections/work/changes?id=a%2Fb";
    assert_eq!(page.get(changes, Some("local/board")).0, 403);

    // Nobody allowed the connection yet.
    let (status, asks) = page.post(CHANGE, None, &one);
    assert_eq!((status, &asks["result"]), (200, &json!("asks")));
    let content = json!({"content": asks["question"]["content"]});
    assert_eq!(page.get(changes, None), (200, json!({"changes": []})));
    assert_eq!(count.load(Ordering::SeqCst), 0);
    let allow = "/api/connections/work/allow";
    assert_eq!(page.post(allow, None, &content).0, 200);

    let done = json!({"result": "done", "when": "now"});
    assert_eq!(page.post(CHANGE, None, &one), (200, done.clone()));
    assert_eq!(events.next_of("change.changed").about, "a/b");
    // The same press again sends nothing.
    assert_eq!(page.post(CHANGE, None, &one), (200, done));
    assert_eq!(count.load(Ordering::SeqCst), 1);
    let (status, said) = page.post(CHANGE, None, &reply("1", "Stop"));
    assert_eq!(status, 409, "{said}");

    let cancel = json!({"key": "0123456789-2-abcd", "change": "cancel", "id": "a/b", "open": []});
    let refused = json!({"result": "refused", "reason": "Others", "now": {"open": [{"id": "w1"}]}});
    assert_eq!(page.post(CHANGE, None, &cancel), (200, refused));

    let (_, all) = page.get(changes, None);
    let all = all["changes"].as_array().unwrap();
    assert_eq!(all.len(), 2);
    let mut first = all[0].clone();
    assert!(first.as_object_mut().unwrap().remove("at").is_some());
    let mut expected = one.clone();
    for (name, value) in [
        ("times", json!(1)),
        ("result", json!("done")),
        ("when", json!("now")),
        ("can_repeat", json!(false)),
    ] {
        expected[name] = value;
    }
    expected.as_object_mut().unwrap().remove("id");
    assert_eq!(first, expected);
    assert_eq!(
        (&all[1]["open"], &all[1]["result"]),
        (&json!([]), &json!("refused"))
    );

    for (wrong, expected) in [
        (
            json!({"key": "0123456789-3-abcd", "change": "wake", "id": "a"}),
            404,
        ),
        (reply("3", " "), 400),
        (
            json!({"key": "0123456789-3-abcd", "change": "remove", "id": "a"}),
            400,
        ),
        (
            json!({"key": "0123456789-3-abcd", "change": "reply", "id": "a", "text": "x", "url": "x"}),
            400,
        ),
    ] {
        let (status, said) = page.post(CHANGE, None, &wrong);
        assert_eq!(status, expected, "{wrong}: {said}");
    }
    let nowhere = "/api/connections/none/change";
    assert_eq!(page.post(nowhere, None, &reply("4", "x")).0, 404);
    assert_eq!(count.load(Ordering::SeqCst), 2);
    // Others can't read what was written to an agent.
    let journal = fs::read_dir(bench.data().join("journal"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let folder = fs::metadata(bench.data()).unwrap().permissions().mode();
    assert_eq!(folder & 0o077, 0);
    assert!(
        fs::read_to_string(journal.path())
            .unwrap()
            .contains("Go on")
    );
}
