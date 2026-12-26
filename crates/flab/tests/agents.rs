//! Agents from connections, as Flab's core asks for them: with a connector made for these tests,
//! which asks a small server on this computer. See `docs/decisions/0084-forkline-on-the-map.md`.

mod elsewhere;

use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use elsewhere::{Flab, Said, Server, agent, ok, path, person, said};
use flab_runner::asker::{Asker, Who};
use serde_json::json;

const TOKEN: &str = "made-up-write-0123456789";
const READ: &str = "made-up-read-0123456789";

/// Says one agent in the state that the server names, and then what the server asks it to try.
const CODE: &str = r#"
import { connector, note, Problem } from '@forkline/flab-connector'
export default connector<{ server: string; token: string }>(async function* ({ settings, fetch }) {
  const answer = await fetch(`${settings.server}/state`)
  if (!answer.ok) throw new Problem(`It said ${answer.status}.`)
  const { state, post } = await answer.json()
  yield { agent: { id: 'a', state } }
  yield note(`It got ${Object.keys(settings).join(', ')}`)
  if (post) {
    await fetch(`${settings.server}/change`, { method: 'POST' }).catch((error) => {
      throw new Problem(error.message)
    })
  }
})
"#;

fn connector(changes: &str) -> String {
    format!(
        "kind: connector\ntitle: It\nprovides: {{ flab/agent: main.ts }}\n{changes}\
         talks-to: [\"{{server}}\"]\nsettings:\n  server: {{ title: Server }}\n  \
         token: {{ title: Token, secret: {{ server: \"{{server}}\" }} }}\n  \
         read_token: {{ title: Read, optional: true, secret: {{ server: \"{{server}}\", for: looking }} }}\n"
    )
}

fn flab(changes: &str) -> Flab {
    let flab = Flab::new();
    flab.write("connectors/it/extension.yaml", &connector(changes));
    flab.write("connectors/it/main.ts", CODE);
    flab
}

fn state(state: &'static str) -> Server {
    Server::new(move |_| ok(&json!({ "state": state })))
}

#[tokio::test(flavor = "multi_thread")]
async fn one_that_works_is_asked_again_sooner_and_nothing_runs_without_a_look() {
    let flab = flab("");
    let token = path(&flab.token("token", TOKEN));
    let (busy, idle) = (state("working"), state("waiting"));
    for (name, server) in [("busy", &busy), ("idle", &idle)] {
        let settings = json!({"server": server.url, "token": token});
        flab.connect(name, "it", name, &settings).await;
    }
    assert_eq!((busy.asked().len(), idle.asked().len()), (0, 0));
    let look = flab.look(false).await;
    assert_eq!(look.agents.len(), 2, "{:?}", look.connections);
    assert_eq!((busy.asked().len(), idle.asked().len()), (1, 1));
    flab.look(false).await;
    assert_eq!(busy.asked().len(), 1);

    // Nobody looks, so it is time and still nothing happens.
    tokio::time::sleep(Duration::from_millis(5_500)).await;
    assert_eq!((busy.asked().len(), idle.asked().len()), (1, 1));
    flab.look(false).await;
    assert_eq!((busy.asked().len(), idle.asked().len()), (2, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_connection_changes_no_state_and_a_busy_server_is_left_alone() {
    let flab = flab("");
    let token = path(&flab.token("token", TOKEN));
    let status = Arc::new(AtomicU16::new(200));
    let now = status.clone();
    let server = Server::new(move |_| match now.load(Ordering::Relaxed) {
        200 => ok(&json!({"state": "asking"})),
        429 => Said {
            headers: vec![("retry-after", "120".to_owned())],
            ..said(429, "{}")
        },
        other => said(other, "{}"),
    });
    let settings = json!({"server": server.url, "token": token});
    flab.connect("work", "it", "Work", &settings).await;
    let first = flab.look(false).await;
    let before = agent(&first, "a").clone();
    assert_eq!(before["ref"]["connection"], "work");
    assert_eq!(before["place"], "Work");
    assert_eq!(before["can"], json!([]));

    status.store(500, Ordering::Relaxed);
    let lost = flab.look(true).await;
    assert_eq!(agent(&lost, "a"), &before, "the state and when it was seen");
    let connection = serde_json::to_value(&lost.connections[0]).unwrap();
    assert_eq!(connection["state"], "failed");
    assert_eq!(connection["problem"], "It said 500.");

    status.store(429, Ordering::Relaxed);
    flab.look(true).await;
    let so_far = server.asked().len();
    status.store(200, Ordering::Relaxed);
    let waits = flab.look(true).await;
    assert_eq!(
        server.asked().len(),
        so_far,
        "asked for again, and too soon"
    );
    assert_eq!(agent(&waits, "a"), &before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_look_uses_the_token_that_only_reads_if_there_is_one() {
    let flab = flab("");
    let token = path(&flab.token("token", TOKEN));
    let read = path(&flab.token("read", READ));
    let (with, without) = (state("done"), state("done"));
    let settings = json!({"server": with.url, "token": token, "read_token": read});
    let asked = flab.connect("with", "it", "With", &settings).await;
    let says = asked["says"].to_string();
    for part in [&token, &read, "only looks", "GET and HEAD"] {
        assert!(says.contains(part), "{says}");
    }
    let settings = json!({"server": without.url, "token": token});
    flab.connect("without", "it", "Without", &settings).await;
    let look = flab.look(false).await;
    let sent = |server: &Server| server.asked()[0].authorization.clone();
    assert_eq!(sent(&with), Some(format!("Bearer {READ}")));
    assert_eq!(sent(&without), Some(format!("Bearer {TOKEN}")));
    // Where the files are is not for the connector, also not for the one that was left alone.
    for connection in &look.connections {
        assert_eq!(connection.notes, ["It got server"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_look_sends_no_post_also_when_the_connector_says_that_it_changes_things() {
    for changes in ["", "changes: true\n"] {
        let flab = flab(changes);
        let token = path(&flab.token("token", TOKEN));
        let server = Server::new(|_| ok(&json!({"state": "done", "post": true})));
        let settings = json!({"server": server.url, "token": token});
        let asked = flab.connect("work", "it", "Work", &settings).await;
        assert!(!asked["says"].to_string().contains("changes things"));
        let look = flab.look(false).await;
        let problem = serde_json::to_value(&look.connections[0]).unwrap();
        let problem = problem["problem"].as_str().unwrap();
        assert!(problem.contains("can only read"), "{problem}");
        let asked = server.asked();
        let asked: Vec<_> = asked
            .iter()
            .map(|one| (one.method.as_str(), one.path.as_str(), one.query.len()))
            .collect();
        assert_eq!(asked, [("GET", "/state", 0)]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_and_an_agent_get_no_connections_and_a_connection_of_agents_gives_no_tickets() {
    let flab = flab("");
    let token = path(&flab.token("token", TOKEN));
    let server = state("done");
    let settings = json!({"server": server.url, "token": token});
    flab.connect("work", "it", "Work", &settings).await;
    let tool = Asker {
        who: Who::Tool {
            claimed_name: "map".to_owned(),
        },
        through: None,
    };
    assert!(
        flab.tools
            .look_at_agents(None, false, None, &tool)
            .await
            .is_err()
    );
    let tickets = flab.tools.look_at_connections(None, false, &person()).await;
    assert!(tickets.unwrap().connections.is_empty());
    assert!(server.asked().is_empty());
    assert_eq!(flab.look(false).await.agents.len(), 1);
}

/// A connection is a file that somebody else can write. So what the question names as the server
/// is where the token goes, and a text that is read as another server is none. See
/// `docs/decisions/0075-where-typescript-runs.md#what-needs-a-yes`.
#[tokio::test(flavor = "multi_thread")]
async fn a_token_goes_only_to_the_server_that_the_question_names() {
    let flab = flab("");
    let token = path(&flab.token("token", TOKEN));
    let server = state("done");
    let port = server.url.rsplit_once(':').unwrap().1;
    let read_as_another = [
        // The parser takes what is before the backslash, and a person what is after the `@`.
        format!("{}\\@codeberg.org", server.url),
        format!("http://2130706433:{port}"),
        format!("http://0x7f.0.0.1:{port}"),
        format!("http://127.1:{port}"),
        format!("HTTP://LOCALHOST:{port}"),
    ];
    for (number, written) in read_as_another.iter().enumerate() {
        let name = format!("other{number}");
        let settings = json!({"server": written, "token": token});
        let connection = json!({"uses": "it", "title": "It", "settings": settings});
        flab.write(&format!("connections/{name}.yaml"), &connection.to_string());
        // Whatever is asked, the person says yes to it.
        let question = flab.tools.connection_asks(&name, &person()).await;
        let said = match question {
            Ok(Some(question)) => {
                let question = serde_json::to_value(question).unwrap();
                let content = question["content"].as_str().unwrap();
                let by = person();
                let allow = flab.tools.allow_connection(&name, content, &by);
                allow.await.unwrap();
                question["says"].to_string()
            }
            Ok(None) => panic!("{written} needs no yes"),
            Err(refused) => refused.to_string(),
        };
        flab.look(true).await;
        let got = server.asked();
        assert!(
            got.is_empty() || said.contains(&format!("to {},", server.url)),
            "the token went to {}, and the person was told: {said}",
            server.url
        );
        assert!(got.is_empty(), "{written} is asked");
        assert!(said.contains("can’t be used as a server"), "{said}");
    }
    let look = flab.look(false).await;
    for connection in &look.connections {
        let about = serde_json::to_value(connection).unwrap();
        assert_eq!(about["state"], "broken", "{about}");
    }

    // One that reads as itself is named as it is asked, without its path.
    let settings = json!({"server": format!("{}/@codeberg.org", server.url), "token": token});
    let asked = flab.connect("plain", "it", "Plain", &settings).await;
    let says = asked["says"].to_string();
    assert!(
        says.contains(&format!("requests to {},", server.url)),
        "{says}"
    );
    assert!(!says.contains("codeberg"), "{says}");
    flab.look(true).await;
    let got = server.asked();
    assert_eq!(got[0].authorization, Some(format!("Bearer {TOKEN}")));

    // The yes was for that server. Another one in the file asks again, and gets nothing before.
    let other = state("done");
    let settings = json!({"server": other.url, "token": token});
    let connection = json!({"uses": "it", "title": "Plain", "settings": settings});
    flab.write("connections/plain.yaml", &connection.to_string());
    flab.look(true).await;
    assert!(other.asked().is_empty());
    let question = flab.tools.connection_asks("plain", &person()).await;
    let question = serde_json::to_value(question.unwrap().unwrap()).unwrap();
    let says = question["says"].to_string();
    assert!(
        says.contains(&format!("requests to {},", other.url)),
        "{says}"
    );
}
