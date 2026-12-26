//! A connector in TypeScript, from its code to its tickets, in the process of the real `flab`.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::thread;

use flab_core::tickets::Printed;
use flab_extension::{Code, Host, Job, Limits, Programs, Reach, Settings};
use serde_json::json;

/// The one of `docs/decisions/0072-what-an-extension-is-made-of.md`. It has no types, so it is
/// JavaScript too, and needs no builder.
const TASKS: &str = r"
import { connector } from '@forkline/flab-connector'

export default connector(async function* ({ settings, fetch }) {
  const answer = await fetch(`${settings.server}/api/issues?project=${settings.project}`)
  for (const issue of await answer.json()) {
    yield { ticket: { id: issue.key, title: issue.title, url: issue.link, state: issue.done ? 'closed' : 'open' } }
  }
})
";

#[tokio::test]
async fn tasks() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    let asked = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let lines = BufReader::new(stream.try_clone().unwrap()).lines();
        let head: Vec<_> = lines
            .map_while(Result::ok)
            .take_while(|line| !line.is_empty())
            .collect();
        let issue = |key: &str, done: bool| {
            let link = format!("https://tasks.example/{key}");
            json!({"key": key, "title": "Größe wählen", "link": link, "done": done})
        };
        let body = json!([issue("SHOP-1", false), issue("SHOP-2", true)]).to_string();
        let length = body.len();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        head[0].clone()
    });

    let settings = [("server", server.as_str()), ("project", "shop")];
    let settings: BTreeMap<_, _> = settings
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into();
    let settings = Settings {
        by_person: settings,
        by_author: BTreeMap::new(),
    };
    let job = Job {
        code: Code::TypeScript {
            code: TASKS.to_owned(),
            map: None,
        },
        give: "flab/ticket".to_owned(),
        reach: Reach::new(&["{server}".to_owned()], &settings).unwrap(),
        settings,
        secrets: Vec::new(),
        changes: false,
        programs: Programs::default(),
        limits: Limits::default(),
        kept: None,
        about: None,
        find: Vec::new(),
        change: None,
    };
    let host = Host::new(vec![env!("CARGO_BIN_EXE_flab").into(), "sandbox".into()]);
    let mut printed = Printed::default();
    let finished = host.ask(&job, |line| printed.line(line)).await;

    assert_eq!(finished.end, Ok(()), "{}", finished.log);
    assert_eq!(
        asked.join().unwrap(),
        "GET /api/issues?project=shop HTTP/1.1"
    );
    let tickets: Vec<_> = printed
        .tickets
        .iter()
        .map(|ticket| ticket.id.as_str())
        .collect();
    assert_eq!(tickets, ["SHOP-1", "SHOP-2"]);
    assert_eq!(printed.tickets[1].data["title"], "Größe wählen");
    assert_eq!(printed.tickets[1].data["state"], "closed");
    assert!(printed.wrong.is_empty() && printed.unknown.is_empty());
}

/// Somebody who starts it by hand gets nothing that Flab could do.
#[test]
fn without_flab_it_does_nothing() {
    let mut command = Command::new(env!("CARGO_BIN_EXE_flab"));
    let done = command
        .arg("sandbox")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(done.status.code(), Some(1));
    assert_eq!(done.stdout, b"{\"flab/locked\":true}\n");
}
