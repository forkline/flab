//! Flab's connector for Forgejo, asked as Flab asks it, with a small server on this computer that
//! answers as Forgejo does. The token is made up, and no test reaches another computer.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flab_build::Builder;
use flab_extension::{Code, Host, How, Job, Limits, Programs, Reach, Secret, Settings};
use flab_factory::{By, Connection, Connector};
use serde_json::{Value, json};

const TOKEN: &str = "made-up-0123456789abcdef";

#[derive(Clone, Debug)]
struct Asked {
    path: String,
    query: BTreeMap<String, String>,
    authorization: Option<String>,
}

/// What the server answers: the status, more headers, and the body.
type Said = (u16, Vec<(&'static str, String)>, String);

struct Server {
    url: String,
    asked: Arc<Mutex<Vec<Asked>>>,
}

impl Server {
    fn new(answer: impl Fn(&Asked) -> Said + Send + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let kept = asked.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut lines = BufReader::new(stream.try_clone().unwrap()).lines();
                let first = lines.next().unwrap().unwrap();
                let address = first.split(' ').nth(1).unwrap();
                let address = url::Url::parse(&format!("http://here{address}")).unwrap();
                let mut authorization = None;
                for line in lines.map_while(Result::ok).take_while(|it| !it.is_empty()) {
                    if let Some(value) = line.strip_prefix("authorization: ") {
                        authorization = Some(value.to_owned());
                    }
                }
                let one = Asked {
                    path: address.path().to_owned(),
                    query: address.query_pairs().into_owned().collect(),
                    authorization,
                };
                let (status, headers, body) = answer(&one);
                kept.lock().unwrap().push(one);
                let headers: String = headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {value}\r\n"))
                    .collect();
                let length = body.len();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: \
                     {length}\r\n{headers}\r\n{body}"
                );
            }
        });
        Self { url, asked }
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
}

fn ok(body: &Value) -> Said {
    (200, Vec::new(), body.to_string())
}

fn status(code: u16) -> Said {
    (code, Vec::new(), r#"{"message":"<b>no</b>"}"#.to_owned())
}

/// Answers as Forgejo does, from these issues, histories, reviews and checks. The last three are
/// found by the number of the issue or pull request.
#[derive(Clone, Default)]
struct Forgejo {
    issues: Vec<Value>,
    history: Value,
    reviews: Value,
    checks: Value,
    pulls: Vec<Value>,
    /// What `/pulls` of the repository says.
    heads: Vec<Value>,
    comments: Value,
}

impl Forgejo {
    fn answer(&self, asked: &Asked) -> Said {
        let path = &asked.path;
        let number = path
            .rsplit('/')
            .nth(1)
            .unwrap_or_default()
            .trim_start_matches("refs%2Fpull%2F");
        let number = if path.ends_with("/status") {
            path.split("%2F").nth(2).unwrap_or_default()
        } else {
            number
        };
        let of = |all: &Value, otherwise: Value| ok(all.get(number).unwrap_or(&otherwise));
        if path.ends_with("/user") {
            ok(&json!({ "login": "ana" }))
        } else if path.ends_with("/timeline") {
            of(&self.history, Value::Null)
        } else if path.ends_with("/reviews") {
            of(&self.reviews, json!([]))
        } else if path.ends_with("/status") {
            of(&self.checks, json!({ "total_count": 0 }))
        } else if path.ends_with("/comments") {
            of(&self.comments, json!([]))
        } else if path.ends_with("/pulls") {
            let first = asked.query["page"] == "1";
            ok(&json!(if first { &self.heads[..] } else { &[] }))
        } else {
            let page: usize = asked.query["page"].parse().unwrap();
            let all = match asked.query.get("type").map(String::as_str) {
                Some("pulls") => &self.pulls,
                _ => &self.issues,
            };
            let some: Vec<_> = all.iter().skip((page - 1) * 50).take(50).collect();
            let count = ("x-total-count", all.len().to_string());
            (200, vec![count], json!(some).to_string())
        }
    }

    fn serve(self) -> Server {
        Server::new(move |asked| self.answer(asked))
    }
}

fn issue(number: u64, more: Value) -> Value {
    let mut issue = json!({
        "id": number * 100, "number": number, "title": format!("Issue {number}"),
        "body": "It is one cent off.",
        "html_url": format!("https://code.example/acme/shop/issues/{number}"), "state": "open",
        "updated_at": "2026-12-23T10:12:00+01:00", "assignees": null, "labels": [],
        "milestone": null, "repository": { "id": 1, "full_name": "acme/shop" },
    });
    for (name, value) in more.as_object().unwrap() {
        issue[name] = value.clone();
    }
    issue
}

fn pull(number: u64, merged: bool, draft: bool) -> Value {
    json!({
        "id": number * 100, "number": number, "state": if merged { "closed" } else { "open" },
        "html_url": format!("https://code.example/acme/shop/pulls/{number}"),
        "user": { "login": "ana" }, "pull_request": { "merged": merged, "draft": draft },
        "repository": { "id": 1, "full_name": "acme/shop" },
    })
}

fn link(id: u64, pull: &Value, action: &str) -> Value {
    json!({ "id": id, "type": "pull_ref", "ref_action": action, "ref_issue": pull })
}

fn word(id: u64, login: Option<&str>, state: &str) -> Value {
    json!({
        "id": id, "state": state, "dismissed": false,
        "user": login.map(|login| json!({ "id": login.len(), "login": login })),
        "team": login.is_none().then(|| json!({ "id": 9 })),
    })
}

#[derive(Debug, Default)]
struct Given {
    tickets: Vec<Value>,
    notes: Vec<String>,
    count: Option<u64>,
    problem: String,
    todo: String,
    /// Everything that came out of it.
    all: String,
}

/// Asks the connector as Flab does.
async fn ask(settings: &[(&str, &str)]) -> Given {
    let flab = env!("CARGO_BIN_EXE_flab");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors/forgejo");
    let connector = Connector::load(&folder).unwrap();
    let mut all = BTreeMap::from([("from".to_owned(), "acme/shop".to_owned())]);
    all.extend(
        settings
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    let text = Connection {
        lacks: Vec::new(),
        uses: "forgejo".to_owned(),
        title: "Forge".to_owned(),
        settings: all.clone(),
        usual: BTreeSet::new(),
    };
    let known = |_: &str| Some(connector.clone());
    let connection = Connection::parse(
        &text.write(None),
        Path::new("forge.yaml"),
        &["forgejo"],
        known,
    )
    .unwrap();
    let (by_author, mut by_person): (BTreeMap<_, _>, BTreeMap<_, _>) = connection
        .settings
        .into_iter()
        .filter(|(name, value)| name != "token" || !value.is_empty())
        .partition(|(name, _)| connection.usual.contains(name));
    // As typed, also what the form would refuse.
    for name in ["server", "from"] {
        if let Some(value) = all.get(name) {
            by_person.insert(name.to_owned(), value.clone());
        }
    }
    let has_token = by_person.contains_key("token");
    let settings = Settings {
        by_person,
        by_author,
    };

    let By::Code { main, .. } = &connector.provides["flab/ticket"].by else {
        panic!("it is code");
    };
    let out = tempfile::tempdir().unwrap();
    Builder::new(vec![flab.into(), "build-tool".into()])
        .build_connector(&folder, main, Some(out.path()))
        .await
        .unwrap();
    let refused = |it: flab_extension::Trouble| Given {
        all: format!("{it:?}"),
        problem: it.problem,
        todo: it.todo,
        ..Given::default()
    };
    let reach = match Reach::new(&connector.talks_to, &settings) {
        Ok(reach) => reach,
        Err(it) => return refused(it),
    };
    let secrets = match has_token {
        false => Vec::new(),
        true => {
            let how = connector.settings.iter().find(|(name, _)| name == "token");
            let how = how.unwrap().1.secret.clone().unwrap();
            let how = How {
                server: how.server,
                header: how.header,
                form: how.form,
            };
            match Secret::from_file("token", &how, &settings) {
                Ok(secret) => vec![secret],
                Err(it) => return refused(it),
            }
        }
    };
    let job = Job {
        code: Code::TypeScript {
            code: fs::read_to_string(out.path().join("main.js")).unwrap(),
            map: None,
        },
        give: "flab/ticket".to_owned(),
        settings,
        reach,
        secrets,
        changes: false,
        programs: Programs::default(),
        limits: Limits {
            time: Duration::from_secs(120),
            output: 16_000_000,
            ..Limits::default()
        },
        kept: None,
        about: None,
        find: Vec::new(),
        change: None,
    };
    let host = Host::new(vec![flab.into(), "sandbox".into()]);
    let mut given = Given::default();
    let finished = host
        .ask(&job, |line| {
            let line = String::from_utf8_lossy(line);
            given.all += &line;
            let value: Value = serde_json::from_str(&line).unwrap();
            if let Some(ticket) = value.get("ticket") {
                given.tickets.push(ticket.clone());
            }
            if let Some(note) = value["note"].as_str() {
                given.notes.push(note.to_owned());
            }
            given.count = value["count"].as_u64().or(given.count);
            if let Some(problem) = value["problem"].as_str() {
                problem.clone_into(&mut given.problem);
                value["todo"]
                    .as_str()
                    .unwrap_or_default()
                    .clone_into(&mut given.todo);
            }
        })
        .await;
    given.all += &finished.log;
    if let Err(it) = finished.end {
        given.all += &format!("{it:?}");
        if given.problem.is_empty() {
            (given.problem, given.todo) = (it.problem, it.todo);
        }
    }
    given
}

fn write_token(folder: &Path, text: &str, mode: u32) -> PathBuf {
    let file = folder.join("token");
    fs::write(&file, text).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
    file
}

#[tokio::test]
async fn an_issue_becomes_a_ticket_and_what_forgejo_does_not_say_is_left_out() {
    let server = Forgejo {
        issues: vec![
            issue(
                1,
                json!({ "assignees": [{ "login": "ana" }], "labels": [{ "name": "bug" }],
                        "milestone": { "title": "v1" } }),
            ),
            issue(2, json!({})),
            issue(3, json!({})),
            issue(4, json!({})),
        ],
        history: json!({
            // One that was replaced, one that is merged, and one that only talks about it.
            "1": [
                link(1, &pull(11, false, false), "closes"),
                link(2, &pull(12, true, false), "closes"),
                link(3, &pull(13, false, false), "none"),
                link(4, &pull(14, false, true), "closes"),
            ],
            // It stopped closing the issue.
            "2": [
                link(5, &pull(15, false, false), "closes"),
                link(6, &pull(15, false, false), "neutered"),
            ],
            // It is in a repository that nobody may see.
            "3": [link(7, &Value::Null, "closes")],
        }),
        reviews: json!({
            "11": [
                word(1, Some("bo"), "REQUEST_CHANGES"),
                word(2, Some("bo"), "APPROVED"),
                word(3, Some("cleo"), "COMMENT"),
            ],
            "14": [word(4, None, "REQUEST_REVIEW")],
        }),
        checks: json!({
            "11": { "total_count": 2, "state": "success" },
            "14": { "total_count": 1, "state": "warning" },
        }),
        ..Default::default()
    }
    .serve();
    let given = ask(&[("server", &server.url)]).await;
    assert_eq!(given.problem, "", "{}", given.all);
    // Without a token and a team, only that nobody knows who is who.
    assert_eq!((given.count, given.notes.len()), (Some(4), 1));
    assert!(given.notes[0].contains("Put your name into “Your team”"));
    let change = |number: u64, more: Value| {
        let mut change = json!({
            "id": format!("acme/shop#{number}"),
            "url": format!("https://code.example/acme/shop/pulls/{number}"),
        });
        for (name, value) in more.as_object().unwrap() {
            change[name] = value.clone();
        }
        change
    };
    assert_eq!(
        given.tickets[0],
        json!({
            "id": "acme/shop#1", "title": "Issue 1", "type": "issue",
            "url": "https://code.example/acme/shop/issues/1", "state": "open",
            "container": "acme/shop", "people": ["ana"], "labels": ["bug"], "milestone": "v1",
            "changed": "2026-12-23T10:12:00+01:00", "text": "It is one cent off.",
            "changes": [
                change(11, json!({ "state": "open", "draft": false, "review": "approved",
                                   "checks": "passed" })),
                change(12, json!({ "state": "merged", "draft": false })),
                // "warning" isn't a word of Flab. Without a sign-in, nobody is asked.
                change(14, json!({ "state": "open", "draft": true, "review": "waiting" })),
            ],
        })
    );
    assert_eq!(given.tickets[1]["changes"], json!([]));
    assert_eq!(given.tickets[2].get("changes"), None);
    assert_eq!(given.tickets[3]["changes"], json!([]));
    // One for the list, one for each issue, and two for each open pull request.
    let asked = server.asked();
    assert_eq!(asked.len(), 1 + 4 + 2 * 2);
    assert!(asked.iter().all(|one| one.authorization.is_none()));
}

#[tokio::test]
async fn the_token_goes_only_to_its_server_and_into_no_output() {
    let folder = tempfile::tempdir().unwrap();
    let file = write_token(folder.path(), &format!("{TOKEN}\n"), 0o600);
    let file = file.to_str().unwrap();
    let server = Forgejo {
        issues: vec![issue(1, json!({}))],
        history: json!({ "1": [
            link(1, &pull(11, false, false), "closes"),
            link(2, &pull(12, false, false), "closes"),
        ] }),
        reviews: json!({
            "11": [word(1, Some("ana"), "REQUEST_REVIEW")],
            "12": [word(2, None, "REQUEST_REVIEW")],
        }),
        ..Forgejo::default()
    }
    .serve();
    let given = ask(&[("server", &server.url), ("token", file)]).await;
    assert_eq!(given.problem, "", "{}", given.all);
    let changes = &given.tickets[0]["changes"];
    assert_eq!(changes[0]["mine"], true);
    assert_eq!(changes[0]["asks_me"], true);
    // Forgejo doesn't say whether you are in the team that is asked.
    assert_eq!(changes[1].get("asks_me"), None);
    let asked = server.asked();
    assert!(asked.len() > 5);
    let token = format!("token {TOKEN}");
    assert!(
        asked
            .iter()
            .all(|one| one.authorization.as_ref() == Some(&token))
    );
    assert!(!given.all.contains(TOKEN));

    // Wherever a redirect leads, nobody is asked there.
    let other = Server::new(|_| ok(&json!({ "login": "eve" })));
    let location = format!("{}/api/v1/user", other.url);
    let sending = Server::new(move |_| (302, vec![("location", location.clone())], String::new()));
    let sent = ask(&[("server", &sending.url), ("token", file)]).await;
    assert_eq!(sent.problem, "The server sends on to another address.");
    assert_eq!(sending.asked().len(), 1);
    assert!(other.asked().is_empty());
}

#[tokio::test]
async fn a_file_that_others_can_read_is_refused_and_nothing_is_asked() {
    let folder = tempfile::tempdir().unwrap();
    let server = Forgejo {
        issues: vec![issue(1, json!({}))],
        ..Forgejo::default()
    }
    .serve();
    let file = folder.path().join("token").to_str().unwrap().to_owned();
    let settings = [("server", server.url.as_str()), ("token", &file)];
    for mode in [0o644, 0o640, 0o604, 0o620, 0o601] {
        write_token(folder.path(), &format!("{TOKEN}\n"), mode);
        let given = ask(&settings).await;
        assert!(given.problem.contains("Other users"), "{}", given.problem);
        assert!(given.todo.contains("chmod 600"), "{}", given.todo);
        assert!(!given.all.contains(TOKEN));
    }
    // Only what can be a token is sent. A second line in a header would be a header of its own.
    for text in [
        "".to_owned(),
        "\n".to_owned(),
        format!("{TOKEN} x\n"),
        format!("token: {TOKEN}\n"),
    ] {
        write_token(folder.path(), &text, 0o600);
        let given = ask(&settings).await;
        assert!(!given.problem.is_empty(), "{text:?}");
        assert!(!given.all.contains(TOKEN));
    }
    let missing = ask(&[("server", &server.url), ("token", "~/no-such-file")]).await;
    assert!(!missing.problem.is_empty());
    let relative = ask(&[("server", &server.url), ("token", "secret/token")]).await;
    assert!(!relative.problem.is_empty());
    assert!(server.asked().is_empty());

    write_token(folder.path(), &format!("{TOKEN}\n"), 0o600);
    assert_eq!(ask(&settings).await.tickets.len(), 1);
}

#[tokio::test]
async fn addresses_and_names_are_looked_at_and_what_is_typed_stays_a_value() {
    for server in [
        "http://127.0.0.1@code.example",
        "https://ana@code.example",
        "https://code.example/?x=",
        "https://code.example/#",
        "https://code.example -o x",
        "file:///etc/hostname",
        "-K/etc/hostname",
    ] {
        let given = ask(&[("server", server)]).await;
        assert!(
            given.problem.contains("can’t be used as a server"),
            "{server}: {}",
            given.problem
        );
    }
    for from in [
        "..",
        "../admin",
        "acme/shop/issues",
        "acme/..",
        "a?b",
        "a b",
        ".x",
    ] {
        let given = ask(&[("server", "https://code.example"), ("from", from)]).await;
        assert_eq!(
            given.problem, "The repository or owner can’t be used.",
            "{from}"
        );
    }

    let server = Forgejo {
        issues: vec![issue(1, json!({ "labels": [{ "name": "a&state=all" }] }))],
        ..Forgejo::default()
    }
    .serve();
    let labels = "a&state=all,@/etc/hostname";
    ask(&[
        ("server", &server.url),
        ("labels", labels),
        ("person", "ana&q=x"),
    ])
    .await;
    let expected: BTreeMap<_, _> = [
        ("state", "open"),
        ("type", "issues"),
        ("limit", "50"),
        ("page", "1"),
        ("labels", labels),
        ("assigned_by", "ana&q=x"),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .into();
    assert_eq!(server.asked()[0].query, expected);
}

#[tokio::test]
async fn many_tickets_an_owner_and_a_label_that_forgejo_does_not_know() {
    let server = Forgejo {
        issues: (1..=620).map(|number| issue(number, json!({}))).collect(),
        ..Forgejo::default()
    }
    .serve();
    let slash = format!("{}/", server.url);
    let all = ask(&[("server", &slash), ("from", "acme")]).await;
    assert_eq!((all.tickets.len(), all.count), (500, Some(620)));
    assert!(all.notes[0].contains("Only the first 100 tickets"));
    let known = all.tickets.iter().filter(|it| it.get("changes").is_some());
    assert_eq!(known.count(), 100);
    let asked = server.asked();
    assert_eq!(asked.len(), 10 + 100);
    assert_eq!(asked[0].path, "/api/v1/repos/issues/search");
    assert_eq!(asked[0].query["owner"], "acme");

    let wrong = ask(&[("server", &server.url), ("labels", "bgu")]).await;
    assert_eq!((wrong.tickets.len(), wrong.count), (0, None));
    assert!(wrong.notes.join(" ").contains("“bgu”"));

    let person = ask(&[("server", &server.url), ("from", "acme"), ("person", "ana")]).await;
    assert!(person.problem.contains("only in one repository"));
}

#[tokio::test]
async fn each_way_that_the_server_can_fail_says_what_to_do() {
    for (code, said) in [
        (401, "doesn’t accept the token"),
        (403, "doesn’t allow this"),
        (404, "There is no “acme/shop”"),
        (429, "asked too often"),
        (500, "the mistake 500"),
        (200, "something else than issues"),
    ] {
        let server = Server::new(move |_| status(code));
        let given = ask(&[("server", &server.url)]).await;
        assert!(given.problem.contains(said), "{code}: {}", given.problem);
        assert!(!given.todo.is_empty());
    }
    // A port on which nothing listens.
    let gone = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", gone.local_addr().unwrap());
    drop(gone);
    let given = ask(&[("server", &url)]).await;
    assert_eq!(given.problem, "The server didn’t answer.");

    // One history and one review that fail are only not known.
    let forgejo = Forgejo {
        issues: vec![issue(1, json!({})), issue(2, json!({}))],
        history: json!({ "2": [link(1, &pull(11, false, false), "closes")] }),
        checks: json!({ "11": { "total_count": 1, "state": "failure" } }),
        ..Forgejo::default()
    };
    let half = Server::new(move |asked| {
        if asked.path.ends_with("/1/timeline") || asked.path.ends_with("/reviews") {
            status(500)
        } else {
            forgejo.answer(asked)
        }
    });
    let given = ask(&[("server", &half.url)]).await;
    assert_eq!(given.problem, "", "{}", given.all);
    assert_eq!(given.tickets[0].get("changes"), None);
    let change = &given.tickets[1]["changes"][0];
    assert_eq!(change["checks"], "failed");
    assert_eq!(change.get("review"), None);
}

/// A comment as the history of an issue has it.
fn comment(id: u64, user: (i64, &str)) -> Value {
    json!({
        "id": id, "type": "comment", "user": { "id": user.0, "login": user.1 },
        "created_at": format!("2026-12-{id:02}T10:00:00+01:00"),
    })
}

const FACTS: [&str; 9] = [
    "type",
    "author",
    "opened",
    "from",
    "last_from",
    "last_by",
    "last_at",
    "answered",
    "unanswered_since",
];

/// Those of the facts that are said.
fn facts(ticket: &Value) -> Value {
    let said = FACTS.iter().filter_map(|name| {
        let value = ticket.get(*name)?.clone();
        Some(((*name).to_owned(), value))
    });
    Value::Object(said.collect())
}

#[tokio::test]
async fn an_issue_says_who_wrote_and_only_what_was_seen() {
    let by = |number: u64, id: i64, login: &str, comments: usize| {
        issue(
            number,
            json!({
                "user": { "id": id, "login": login }, "created_at": "2026-12-01T10:00:00+01:00",
                "comments": comments,
            }),
        )
    };
    let (ana, kim, out, ghost, bot) = (
        (1, "ana"),
        (2, "Kim"),
        (3, "<b>out"),
        (-1, "Ghost"),
        (-2, "forgejo-actions"),
    );
    let many: Vec<_> = (2..=12).map(|id| comment(id, out)).collect();
    let server = Forgejo {
        issues: vec![
            by(1, 3, "<b>out", 0),
            by(2, 3, "<b>out", 3),
            // Eleven comments are one more than are looked at.
            by(3, 3, "<b>out", 11),
            // A page of the history that has the oldest only.
            by(4, 3, "<b>out", 60),
            by(5, -1, "Ghost", 1),
            by(6, 1, "ana", 0),
        ],
        history: json!({
            "2": [comment(2, kim), comment(3, out), comment(4, bot)],
            "3": many,
            "4": [comment(2, ana)],
            "5": [comment(2, ghost)],
        }),
        ..Forgejo::default()
    }
    .serve();
    let folder = tempfile::tempdir().unwrap();
    let file = write_token(folder.path(), TOKEN, 0o600);
    let token = file.to_str().unwrap();
    let given = ask(&[
        ("server", &server.url),
        ("token", token),
        ("team", " @kim, noor"),
    ])
    .await;
    assert_eq!(given.problem, "", "{}", given.all);
    let of: Vec<_> = given.tickets.iter().map(facts).collect();
    let opened = "2026-12-01T10:00:00+01:00";
    let at = |day: u64| format!("2026-12-{day:02}T10:00:00+01:00");
    let outside = json!({"type": "issue", "author": "<b>out", "opened": opened, "from": "outside"});
    let and = |more: Value| {
        let mut all = outside.clone();
        for (name, value) in more.as_object().unwrap() {
            all[name] = value.clone();
        }
        all
    };
    assert_eq!(
        of[0],
        and(json!({"answered": "no", "unanswered_since": opened}))
    );
    // A bot wrote last, and the team by name before the one from outside.
    assert_eq!(
        of[1],
        and(json!({
            "answered": "yes", "last_from": "outside", "last_by": "<b>out", "last_at": at(3),
            "unanswered_since": at(3),
        }))
    );
    // Not all were looked at, so nobody knows that no one of the team wrote.
    assert_eq!(
        of[2],
        and(json!({
            "last_from": "outside", "last_by": "<b>out", "last_at": at(12),
            "unanswered_since": at(3),
        }))
    );
    // What was seen of the team is true, and the last ones weren't seen.
    assert_eq!(of[3], and(json!({"answered": "yes"})));
    // Nobody knows who an account that was deleted was.
    assert_eq!(of[4], json!({"type": "issue", "opened": opened}));
    assert_eq!(
        of[5],
        json!({
            "type": "issue", "author": "ana", "opened": opened, "from": "you", "answered": "no",
        })
    );
    assert!(given.notes.is_empty(), "{:?}", given.notes);
    // The comments are in what was asked for the pull requests anyway.
    let timelines = server.asked().into_iter();
    let timelines: Vec<_> = timelines
        .filter(|it| it.path.ends_with("/timeline"))
        .collect();
    assert_eq!(timelines.len(), 6);
    assert_eq!(server.asked().len(), 2 + 6);

    // With neither a token nor a team, anybody could be you.
    let anyone = ask(&[("server", &server.url)]).await;
    assert_eq!(anyone.notes.len(), 1, "{:?}", anyone.notes);
    assert!(anyone.notes[0].contains("Put your name into “Your team”"));
    let of: Vec<_> = anyone.tickets.iter().map(facts).collect();
    let bare = json!({"type": "issue", "author": "<b>out", "opened": opened});
    assert_eq!(of[0], bare);
    // Who wrote last and when is still what was seen.
    let mut said = bare.clone();
    said["last_by"] = "<b>out".into();
    said["last_at"] = at(3).into();
    assert_eq!(of[1], said);

    // A team by name is enough to say who is outside.
    let team = ask(&[("server", &server.url), ("team", "kim")]).await;
    assert!(team.notes.is_empty(), "{:?}", team.notes);
    assert_eq!(facts(&team.tickets[0])["answered"], "no");
    assert_eq!(facts(&team.tickets[0])["from"], "outside");
}

/// How the address of a session of Claude begins. Every id here is made up.
const SESSION: &str = "https://claude.ai/code/session_";

#[tokio::test]
async fn a_pull_request_says_its_commit_its_fork_and_the_session_that_it_names() {
    let own = |number: u64, body: String| {
        issue(
            number,
            json!({
                "body": body, "created_at": "2026-12-01T10:00:00Z",
                "html_url": format!("https://code.example/acme/shop/pulls/{number}"),
                "pull_request": { "merged": false, "draft": false },
            }),
        )
    };
    let head = |number: u64, of: &str, base: Value| {
        json!({
            "number": number, "base": base,
            "head": { "ref": "fix", "sha": "0a1b2c3d", "repo": { "full_name": of } },
        })
    };
    let here = json!({ "repo": { "full_name": "acme/shop" } });
    let server = Forgejo {
        pulls: vec![
            own(1, format!("One cent off.\n\nSession: {SESSION}MADEUP1")),
            own(2, format!("> {SESSION}QUOTED\n\n`{SESSION}CODE`")),
            own(3, format!("{SESSION}MADEUP3/../../settings")),
        ],
        heads: vec![
            head(1, "out/shop", here.clone()),
            head(2, "acme/shop", here),
            head(3, "out/shop", Value::Null),
        ],
        ..Default::default()
    }
    .serve();
    let given = ask(&[("server", &server.url), ("give", "both")]).await;
    let of = |name: &str| -> Vec<Option<Value>> {
        let tickets = given.tickets.iter();
        tickets.map(|one| one.get(name).cloned()).collect()
    };
    assert_eq!(of("commit"), vec![Some(json!("0a1b2c3d")); 3], "{given:?}");
    // Without the repository that it is for, nobody knows whether it is a fork.
    assert_eq!(of("fork"), [Some(json!(true)), Some(json!(false)), None]);
    let session = json!(format!("{SESSION}MADEUP1"));
    assert_eq!(of("session"), [Some(session), None, None]);
}

#[tokio::test]
async fn pull_requests_are_tickets_and_only_the_open_ones_cost_requests() {
    let person = |login: &str| json!({ "id": login.len(), "login": login });
    let own = |number: u64, state: &str, merged: bool| {
        issue(
            number,
            json!({
                "state": state, "user": person("out"), "created_at": "2026-12-01T10:00:00Z",
                "html_url": format!("https://code.example/acme/shop/pulls/{number}"),
                "comments": 1, "pull_request": { "merged": merged, "draft": false },
            }),
        )
    };
    let head = |number: u64| json!({ "number": number, "head": { "ref": "fix/cent", "repo": { "full_name": "out/shop" } } });
    let server = Forgejo {
        issues: vec![issue(1, json!({}))],
        history: json!({ "1": [link(1, &pull(7, false, false), "closes")] }),
        pulls: vec![own(7, "open", false), own(8, "closed", true)],
        heads: vec![head(7), head(8)],
        comments: json!({ "7": [{ "id": 1, "user": person("kim"), "created_at": "2026-12-02T10:00:00Z" }] }),
        reviews: json!({ "7": [{
            "id": 2, "state": "COMMENT", "dismissed": false, "user": person("out"),
            "submitted_at": "2026-12-03T10:00:00Z",
        }] }),
        ..Default::default()
    }
    .serve();
    let given = ask(&[
        ("server", &server.url),
        ("give", "both"),
        ("team", "kim"),
        ("state", "all"),
    ])
    .await;
    assert_eq!(given.tickets.len(), 3, "{given:?}");
    let [_, open, merged] = &given.tickets[..] else {
        unreachable!()
    };
    assert_eq!(open["type"], "change");
    assert_eq!(open["branch"], "fix/cent");
    assert_eq!(open["branch_repository"], "out/shop");
    assert_eq!(open["closes"], json!(["acme/shop#1"]));
    assert_eq!(open["answered"], "yes");
    assert_eq!(open["last_from"], "outside");
    assert_eq!(open["unanswered_since"], "2026-12-03T10:00:00Z");
    assert_eq!(merged["state"], "closed");
    assert_eq!(merged["reason"], "done");
    assert_eq!(merged["branch"], "fix/cent");
    // Nothing was asked about the closed one, so nothing is said of who wrote.
    assert_eq!(merged.get("last_from"), None);
    assert_eq!(merged.get("answered"), None);
    assert_eq!(merged.get("closes"), None);
}
