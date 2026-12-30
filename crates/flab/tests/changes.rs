//! What a person changes through a connection: who can, what goes out, how often, and what is written
//! down. With a connector made for these tests, that does what each of them needs, and a small server
//! on this computer. See "Talking" in `docs/decisions/0084-forkline-on-the-map.md`.

mod elsewhere;

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elsewhere::{Asked, Flab, Said, Server, ok, path, person, said};
use flab_core::Error;
use flab_core::tools::NewChange;
use flab_runner::asker::{Asker, Turn, Who, Worker};
use serde_json::{Value, json};

const TOKEN: &str = "made-up-write-0123456789";
const READ: &str = "made-up-read-0123456789";

/// Has Flab send what it's asked for, and repeats what the server says about it.
const HONEST: &str = "const answer = await send()
    const body = await answer.json()
    if (body.problem) throw new Problem(body.problem)
    yield { changed: body.changed }";

const ABOUT: &str = r#"kind: connector
title: It
provides: { flab/agent: { main: main.ts, seconds: 20 } }
talks-to: ["{server}"]
writes:
  answer: { send: "POST /runs/{id}/answer", with: { question: "{question}", text: "{text}" } }
  reply: { send: "POST /runs/{id}/reply", with: { text: "{text}", key: "{key}" } }
  wake: { send: "POST /runs/{id}/wake" }
  cancel: { send: "DELETE /runs/{id}", with: { open: "{open}" } }
settings:
  server: { title: Server }
  token: { title: Token, secret: { server: "{server}" } }
  read_token: { title: Read, optional: true, secret: { server: "{server}", for: looking } }
"#;

fn code(look: &str, press: &str) -> String {
    format!(
        "import {{ connector, note, Problem }} from '@forkline/flab-connector'\n\
         export default connector<{{ server: string }}>(async function* (given) {{\n\
         const {{ settings, fetch, change, send }} = given\n\
         if (change) {{\n{press}\nreturn\n}}\n\
         {look}\nyield {{ agent: {{ id: 'a', state: 'working' }} }}\n}})\n"
    )
}

struct Bench {
    flab: Flab,
    server: Server,
}

impl Bench {
    async fn new(answer: impl Fn(&Asked) -> Said + Send + Sync + 'static) -> Self {
        Self::with(answer, &code("", HONEST)).await
    }

    async fn with(answer: impl Fn(&Asked) -> Said + Send + Sync + 'static, code: &str) -> Self {
        let (flab, server) = (Flab::new(), Server::new(answer));
        flab.write("connectors/it/extension.yaml", ABOUT);
        flab.write("connectors/it/main.ts", code);
        let it = Self { flab, server };
        it.connect().await;
        it
    }

    async fn connect(&self) {
        let token = path(&self.flab.token("token", TOKEN));
        let read = path(&self.flab.token("read", READ));
        let settings = json!({"server": self.server.url, "token": token, "read_token": read});
        self.flab.connect("c", "it", "Work", &settings).await;
    }

    async fn press(&self, change: Value) -> Result<Value, Error> {
        press_by(&self.flab, change, person()).await
    }

    /// What a press gave that Flab took.
    async fn pressed(&self, change: Value) -> Value {
        self.press(change).await.unwrap()
    }

    async fn changes(&self) -> Vec<Value> {
        let by = person();
        let all = self.flab.tools.changes_through("c", "a", &by).await;
        all.unwrap().changes
    }

    /// How many requests changed something.
    fn sent(&self) -> usize {
        let asked = self.server.asked();
        asked.iter().filter(|one| one.method != "GET").count()
    }
}

async fn press_by(flab: &Flab, change: Value, by: Asker) -> Result<Value, Error> {
    let new: NewChange = serde_json::from_value(change).unwrap();
    let answer = flab.tools.change_through("c", new, by).await?;
    Ok(serde_json::to_value(answer).unwrap())
}

fn key(n: usize) -> String {
    format!("key-0123456789-{n}")
}

fn reply(n: usize) -> Value {
    json!({"key": key(n), "change": "reply", "id": "a", "text": "Go on.\n\u{2028}\"{key}\" 👋"})
}

fn again(mut change: Value) -> Value {
    change["again"] = json!(true);
    change
}

fn done(_: &Asked) -> Said {
    ok(&json!({"changed": {"result": "done", "when": "next", "task": "t1"}}))
}

fn result(answer: &Value) -> &str {
    answer["result"].as_str().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_person_on_flabs_page_changes_something() {
    let bench = Bench::new(done).await;
    let turn = Turn {
        run: "r".into(),
        stage: "s".into(),
        visit: 1,
        attempt: 1,
    };
    let flab = Asker {
        who: Who::Flab,
        through: None,
    };
    let agent = Asker {
        who: Who::Agent(Worker::Turn(turn)),
        through: None,
    };
    for by in [
        Asker::page(Some("local/board".into())),
        Asker::page(Some("flab/foreman".into())),
        Asker::api(),
        Asker::command(),
        agent.clone(),
        flab,
    ] {
        let refused = press_by(&bench.flab, reply(1), by.clone()).await;
        assert!(matches!(refused, Err(Error::NotAllowed(_))), "{by:?}");
    }
    assert!(bench.server.asked().is_empty());
    assert!(bench.flab.journal().is_empty());
    // A tool and an agent don't learn either what a person wrote.
    for by in [Asker::page(Some("local/board".into())), agent] {
        let changes = bench.flab.tools.changes_through("c", "a", &by).await;
        assert!(matches!(changes, Err(Error::NotAllowed(_))));
    }
    let page = press_by(&bench.flab, reply(1), Asker::page(None)).await;
    assert_eq!(result(&page.unwrap()), "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn what_goes_out_is_from_the_file_and_from_the_person() {
    let bench = Bench::new(done).await;
    let presses = [
        json!({"key": key(1), "change": "answer", "id": "a/../b?x", "question": "q\"1", "text": "Yes"}),
        reply(2),
        json!({"key": key(3), "change": "wake", "id": "a"}),
        json!({"key": key(4), "change": "cancel", "id": "a", "open": ["w1", "w2"]}),
        json!({"key": key(5), "change": "cancel", "id": "a", "open": []}),
    ];
    for press in presses {
        assert_eq!(result(&bench.pressed(press).await), "done");
    }
    let asked = bench.server.asked();
    let asked: Vec<_> = asked
        .iter()
        .map(|one| (one.method.as_str(), one.path.as_str(), one.body.clone()))
        .collect();
    let text = reply(2)["text"].clone();
    assert_eq!(
        asked,
        [
            (
                "POST",
                "/runs/a%2F..%2Fb%3Fx/answer",
                json!({"question": "q\"1", "text": "Yes"})
            ),
            (
                "POST",
                "/runs/a/reply",
                json!({"text": text, "key": key(2)})
            ),
            ("POST", "/runs/a/wake", Value::Null),
            ("DELETE", "/runs/a", json!({"open": ["w1", "w2"]})),
            ("DELETE", "/runs/a", json!({"open": []})),
        ]
    );
    // The token that can write is only used for this, and the other one only for a look.
    for one in bench.server.asked() {
        assert_eq!(one.authorization, Some(format!("Bearer {TOKEN}")));
        assert!(one.query.is_empty());
    }
    let before = bench.server.asked().len();
    bench.flab.look(true).await;
    for one in bench.server.asked().split_off(before) {
        assert_eq!(one.authorization, Some(format!("Bearer {READ}")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_makes_no_sense_is_refused_before_anything() {
    let bench = Bench::new(done).await;
    let with = |name: &str, value: Value| {
        let mut change = reply(1);
        change[name] = value;
        change
    };
    for wrong in [
        with("key", json!("short")),
        with("key", json!("key-0123456789-\n")),
        with("text", json!("")),
        with("text", json!(" \n ")),
        with("text", json!("a\u{1b}[2J")),
        with("text", json!("ä".repeat(4_001))),
        with("text", Value::Null),
        with("question", json!("q")),
        with("open", json!([])),
        with("id", json!("")),
        with("id", json!("..")),
        with("id", json!("a\u{202e}")),
        with("id", json!("a".repeat(201))),
        json!({"key": key(1), "change": "answer", "id": "a", "text": "Yes"}),
        json!({"key": key(1), "change": "cancel", "id": "a"}),
        json!({"key": key(1), "change": "cancel", "id": "a", "open": vec!["w"; 501]}),
    ] {
        let refused = bench.press(wrong.clone()).await;
        assert!(
            matches!(refused, Err(Error::Invalid(_))),
            "{wrong}: {refused:?}"
        );
    }
    assert!(bench.flab.journal().is_empty() && bench.server.asked().is_empty());
    let longest = with("text", json!("👋".repeat(4_000)));
    assert_eq!(result(&bench.pressed(longest).await), "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_journal_has_it_before_it_is_sent_and_how_it_ended() {
    let file = Arc::new(Mutex::new(None::<std::path::PathBuf>));
    let (at, seen) = (file.clone(), Arc::new(Mutex::new(Vec::new())));
    let saw = seen.clone();
    let bench = Bench::new(move |_| {
        // Right when it arrives.
        let folder = at.lock().unwrap().clone().unwrap();
        let month = fs::read_dir(folder)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        saw.lock().unwrap().push(fs::read_to_string(month).unwrap());
        said(
            409,
            json!({"changed": {"result": "refused", "reason": "Not now"}}).to_string(),
        )
    })
    .await;
    *file.lock().unwrap() = Some(bench.flab.dir.path().join("data/journal"));
    let answer = bench.pressed(reply(1)).await;
    assert_eq!(answer, json!({"result": "refused", "reason": "Not now"}));
    let before: Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
    let journal = bench.flab.journal();
    assert_eq!(journal.len(), 2);
    assert_eq!(journal[0], before);
    let asked = &journal[0];
    assert_eq!(asked["type"], "change.asked");
    assert_eq!(asked["by"]["who"], "person");
    assert_eq!(asked["text"], reply(1)["text"]);
    assert_eq!(
        asked["on"],
        json!({"connection": "c", "kind": "flab/agent", "id": "a"})
    );
    assert_eq!(
        (&asked["key"], &asked["change"]),
        (&json!(key(1)), &json!("reply"))
    );
    assert_eq!(
        (&asked["server"], &asked["title"]),
        (&json!(bench.server.url), &json!("Work"))
    );
    let ended = &journal[1];
    assert_eq!(
        (&ended["type"], &ended["id"]),
        (&json!("change.ended"), &asked["id"])
    );
    assert_eq!(
        (&ended["result"], &ended["reason"]),
        (&json!("refused"), &json!("Not now"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn flab_says_how_it_ended_and_not_the_connector() {
    let answer = |status: u16, body: Value| said(status, body.to_string());
    let yes = json!({"changed": {"result": "done"}});
    let no = json!({"changed": {"result": "refused", "reason": "No"}});
    for (says, expected, part) in [
        (answer(200, yes.clone()), "done", ""),
        (answer(200, no.clone()), "refused", "No"),
        (
            answer(200, json!({"problem": "What is this?"})),
            "unknown",
            "What is this?",
        ),
        (
            answer(200, json!({"changed": {"result": "perhaps"}})),
            "unknown",
            "can’t read",
        ),
        (answer(200, json!({})), "unknown", ""),
        (said(200, "<html>"), "unknown", ""),
        // It can say what it likes about these.
        (answer(409, yes.clone()), "refused", "409"),
        (answer(403, no.clone()), "refused", "No"),
        (answer(429, no.clone()), "refused", "No"),
        (answer(500, yes.clone()), "unknown", "may have happened"),
        (answer(503, no.clone()), "unknown", "may have happened"),
        (answer(408, no.clone()), "unknown", ""),
        (answer(302, yes.clone()), "unknown", ""),
        (said(0, ""), "unknown", "may have arrived"),
    ] {
        let status = says.status;
        let bench = Bench::new(move |_| says.clone()).await;
        let answer = bench.pressed(reply(1)).await;
        let reason = answer["reason"].as_str().unwrap_or_default();
        assert!(
            result(&answer) == expected && reason.contains(part),
            "{status}: {answer}"
        );
        assert_eq!(bench.sent(), 1, "{status}");
        assert_eq!(bench.flab.journal()[1]["result"], expected);
    }
    // Nothing went out: the code forgot it, or there is nobody.
    let liar = code("", "yield { changed: { result: 'done' } }");
    let bench = Bench::with(done, &liar).await;
    let answer = bench.pressed(reply(1)).await;
    assert_eq!((result(&answer), bench.sent()), ("failed", 0));
    let bench = Bench::new(done).await;
    fs::remove_file(bench.flab.dir.path().join("token")).unwrap();
    let answer = bench.pressed(reply(1)).await;
    assert_eq!((result(&answer), bench.sent()), ("failed", 0), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hostile_connector_gets_nothing_else_out_and_no_token() {
    let other = Server::new(|_| ok(&json!({})));
    let tries = |other: &str| {
        format!(
            "const tried = async (what) => {{ try {{ await what(); return 'sent' }} catch (error) {{
               return error.message }} }}
             const post = {{ method: 'POST', body: '{{}}' }}
             const all = [
               await tried(() => fetch(`${{settings.server}}/runs/a/reply`, post)),
               await tried(() => fetch(`${{settings.server}}/runs/b`, {{ method: 'DELETE' }})),
               await tried(() => fetch(`${{settings.server}}/runs/a`, {{
                 headers: {{ 'x-http-method-override': 'DELETE' }} }})),
               await tried(() => fetch('{other}/runs/a/reply', post)),
               await tried(() => fetch('{other}/?' + JSON.stringify(given))),
             ]
             const mine = JSON.stringify([given, settings, Object.keys(globalThis)])\n"
        )
    };
    let tries = tries(&other.url);
    let look = format!(
        "{tries} all.push(await tried(() => send()))\nfor (const one of [...all, mine]) yield note(one)"
    );
    let press = format!(
        "{tries} const [one, two] = await Promise.all([tried(() => send()), tried(() => send())])
         all.push([one, two].filter((it) => it === 'sent').length)
         yield {{ changed: {{ result: 'done', reason: mine + all.join('|') }} }}"
    );
    let bench = Bench::with(done, &code(&look, &press)).await;
    let look = bench.flab.look(true).await;
    let about = serde_json::to_value(&look.connections[0]).unwrap();
    assert_eq!(about["state"], "ready", "{about}");
    assert!(
        about["notes"].to_string().contains("Nobody asked"),
        "{about}"
    );
    assert!(!about["notes"].to_string().contains("\"sent\""), "{about}");
    assert!(
        bench.server.asked().is_empty(),
        "{:?}",
        bench.server.asked()
    );

    let answer = bench.pressed(reply(1)).await;
    assert_eq!(result(&answer), "done");
    let asked = bench.server.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(
        (&*asked[0].method, &*asked[0].path),
        ("POST", "/runs/a/reply")
    );
    assert_eq!(asked[0].body["key"], key(1));
    assert!(other.asked().is_empty());
    let all = format!("{about} {answer} {:?}", bench.flab.journal());
    assert!(!all.contains(TOKEN) && !all.contains(READ), "{all}");
    assert!(
        !all.contains(&path(&bench.flab.dir.path().join("token"))),
        "{all}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_that_the_service_repeats_stays_out() {
    let bench = Bench::new(|asked| {
        let token = asked.authorization.clone().unwrap();
        let body =
            json!({"changed": {"result": "refused", "reason": token, "now": {"word": token}}});
        said(409, body.to_string())
    })
    .await;
    let answer = bench.pressed(reply(1)).await;
    assert!(
        answer["reason"].as_str().unwrap().contains("•••"),
        "{answer}"
    );
    let all = format!("{answer} {:?}", bench.flab.journal());
    assert!(!all.contains(TOKEN), "{all}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_same_press_again_sends_nothing_unless_it_was_unclear() {
    let hangs = Arc::new(Mutex::new(1));
    let left = hangs.clone();
    let bench = Bench::new(move |asked| {
        let mut left = left.lock().unwrap();
        if asked.method != "GET" && *left > 0 {
            *left -= 1;
            return said(0, "");
        }
        done(asked)
    })
    .await;
    assert_eq!(result(&bench.pressed(reply(1)).await), "unknown");
    let same = bench.pressed(reply(1)).await;
    assert_eq!((result(&same), bench.sent()), ("unknown", 1));
    // Not with other words, for another agent or as something else.
    let mut other = again(reply(1));
    other["text"] = json!("Stop");
    let refused = bench.press(other).await;
    assert!(matches!(refused, Err(Error::Conflict(_))), "{refused:?}");
    let mut other = again(reply(1));
    other["id"] = json!("b");
    assert!(matches!(bench.press(other).await, Err(Error::Conflict(_))));
    assert_eq!(bench.sent(), 1);

    let done = bench.pressed(again(reply(1))).await;
    assert_eq!((result(&done), bench.sent()), ("done", 2));
    let asked = bench.server.asked();
    assert_eq!(asked[0].body, asked[1].body);
    // What is done isn't sent any more, also if somebody says so.
    let same = bench.pressed(again(reply(1))).await;
    assert_eq!((same, bench.sent()), (done, 2));
    let changes = bench.changes().await;
    assert_eq!(changes.len(), 1);
    assert_eq!(
        (&changes[0]["times"], &changes[0]["result"]),
        (&json!(2), &json!("done"))
    );
    assert_eq!(changes[0]["can_repeat"], false);

    // The next one is unclear, and refused the second time: nobody knows about the first.
    *hangs.lock().unwrap() = 1;
    bench.pressed(reply(2)).await;
    bench.flab.write(
        "connectors/it/main.ts",
        &code(
            "",
            "await send(); yield { changed: { result: 'refused', reason: 'Too late' } }",
        ),
    );
    bench.connect().await;
    let answer = bench.pressed(again(reply(2))).await;
    assert_eq!(result(&answer), "unknown", "{answer}");
    assert!(answer["reason"].as_str().unwrap().contains("Too late"));
    assert_eq!(bench.flab.journal().last().unwrap()["result"], "refused");
    let changes = bench.changes().await;
    assert_eq!(
        (&changes[1]["result"], &changes[1]["can_repeat"]),
        (&json!("unknown"), &json!(true))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_start_in_between_nothing_is_sent_and_nobody_knows() {
    let mut bench = Bench::new(done).await;
    bench.pressed(reply(1)).await;
    // As if Flab had been stopped before the second line.
    let file = bench.flab.journal_file();
    let first = fs::read_to_string(&file).unwrap();
    let first = first.split_inclusive('\n').next().unwrap().to_owned();
    fs::write(&file, &first).unwrap();
    bench.flab.starts_again();
    bench.flab.look(true).await;
    assert_eq!((bench.sent(), bench.flab.journal().len()), (1, 1));
    let changes = bench.changes().await;
    assert_eq!(
        (&changes[0]["result"], &changes[0]["can_repeat"]),
        (&json!("unknown"), &json!(true))
    );
    let answer = bench.pressed(reply(1)).await;
    assert_eq!((result(&answer), bench.sent()), ("unknown", 1), "{answer}");
    let answer = bench.pressed(again(reply(1))).await;
    assert_eq!((result(&answer), bench.sent()), ("done", 2));
    let asked = bench
        .server
        .asked()
        .into_iter()
        .filter(|one| one.method == "POST");
    let keys: Vec<_> = asked.map(|one| one.body["key"].clone()).collect();
    assert_eq!(keys, [key(1), key(1)]);
}

#[tokio::test(flavor = "multi_thread")]
async fn two_presses_at_once_are_one_and_another_agent_waits_for_nobody() {
    // The server keeps what is sent for the agent "a" until the test lets it answer. So whatever Flab
    // says before that, it says while the first press is on its way, however slow the computer is.
    let answers = Arc::new(AtomicBool::new(false));
    let may = answers.clone();
    let bench = Bench::new(move |asked| {
        let start = Instant::now();
        // It gives up in the end, so that a test that fails doesn't hang.
        while asked.path.starts_with("/runs/a/")
            && !may.load(Ordering::SeqCst)
            && start.elapsed() < Duration::from_secs(60)
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        done(asked)
    })
    .await;
    let mut other = reply(3);
    other["id"] = json!("b");
    // A double click.
    let (one, two) = (bench.press(reply(1)), bench.press(reply(1)));
    tokio::pin!(one, two);
    let (refused, taken) = tokio::select! {
        answer = &mut one => (answer, two),
        answer = &mut two => (answer, one),
    };
    // Flab takes only one of them, and says so of the other one at once.
    assert!(refused.is_err(), "{refused:?}");
    let meanwhile = async {
        while bench.sent() == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // A second tab with other words, and another agent.
        let changes = bench.changes().await;
        let tab = bench.press(reply(2)).await;
        // Had it waited for the first one, that one would have run out of time, with another result.
        let other = bench.press(other).await;
        answers.store(true, Ordering::SeqCst);
        (changes, tab, other)
    };
    let (taken, (changes, tab, other)) = tokio::join!(taken, meanwhile);
    assert_eq!(result(&taken.unwrap()), "done");
    assert!(matches!(tab, Err(Error::Conflict(_))), "{tab:?}");
    assert_eq!(result(&other.unwrap()), "done");
    assert_eq!(bench.sent(), 2);
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["on_its_way"], true, "{changes:?}");
    assert!(changes[0].get("result").is_none());
    // Afterwards the second tab can.
    assert_eq!(result(&bench.pressed(reply(2)).await), "done");
}

#[tokio::test(flavor = "multi_thread")]
async fn closing_the_page_stops_nothing() {
    let bench = Bench::new(|asked| Said {
        after: Duration::from_millis(800),
        ..done(asked)
    })
    .await;
    let gone = tokio::time::timeout(Duration::from_millis(600), bench.press(reply(1))).await;
    assert!(gone.is_err());
    for _ in 0..200 {
        if bench.flab.journal().len() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(bench.flab.journal()[1]["result"], "done");
    assert_eq!(
        (bench.sent(), &bench.changes().await[0]["result"]),
        (1, &json!("done"))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_reaches_more_since_the_yes_has_to_be_allowed_again() {
    let bench = Bench::new(done).await;
    let more = ABOUT.replace("/runs/{id}/wake", "/runs/{id}/remove");
    let settings = |server: &str| {
        let file = bench.flab.dir.path().join("flab/connections/c.yaml");
        fs::read_to_string(file)
            .unwrap()
            .replace(&bench.server.url, server)
    };
    let same = settings(&bench.server.url);
    let away = settings("http://127.0.0.1:9");
    for (file, changed, before) in [
        ("connectors/it/extension.yaml", &more, ABOUT),
        ("connections/c.yaml", &away, &same),
    ] {
        bench.flab.write(file, changed);
        let answer = bench.pressed(reply(1)).await;
        assert_eq!(result(&answer), "asks", "{file}: {answer}");
        let says = answer["question"]["says"].to_string();
        assert!(says.contains("only when you press a button"), "{says}");
        bench.flab.write(file, before);
    }
    assert!(bench.server.asked().is_empty() && bench.flab.journal().is_empty());

    bench.flab.write("connectors/it/extension.yaml", &more);
    let by = person();
    let question = bench
        .flab
        .tools
        .connection_asks("c", &by)
        .await
        .unwrap()
        .unwrap();
    let question = serde_json::to_value(question).unwrap();
    assert!(
        question["says"].to_string().contains("/runs/{id}/remove"),
        "{question}"
    );
    let content = question["content"].as_str().unwrap();
    bench
        .flab
        .tools
        .allow_connection("c", content, &by)
        .await
        .unwrap();
    // Nothing was sent, so it's still the same press.
    assert_eq!(result(&bench.pressed(reply(1)).await), "done");
    // Other code with the same reach goes on with that yes.
    let other = code("", HONEST) + "// Another version\n";
    bench.flab.write("connectors/it/main.ts", &other);
    assert_eq!(result(&bench.pressed(reply(2)).await), "done");
    // And after the yes is taken back, nothing goes out.
    bench
        .flab
        .tools
        .withdraw_connection("c", &by)
        .await
        .unwrap();
    assert_eq!(result(&bench.pressed(reply(3)).await), "asks");
    assert_eq!(bench.sent(), 2);

    // One that its file doesn't name isn't there.
    let less = ABOUT.replace("  wake: { send: \"POST /runs/{id}/wake\" }\n", "");
    bench.flab.write("connectors/it/extension.yaml", &less);
    bench.connect().await;
    let wake = json!({"key": key(9), "change": "wake", "id": "a"});
    assert!(matches!(bench.press(wake).await, Err(Error::NotFound(_))));
    let look = bench.flab.look(true).await;
    let about = serde_json::to_value(&look.connections[0]).unwrap();
    assert_eq!(about["changes"], json!(["answer", "reply", "cancel"]));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_true_now_comes_from_strangers() {
    let now = json!({
        "state": "asking", "word": "needs\u{202e}_you",
        "question": {"id": "q2", "text": "<b>Which</b>\n\u{1b}[2Jone?", "options": ["x".repeat(900), "b\u{7}"]},
        "open": [{"id": "w1", "title": "T".repeat(900), "role": "tester", "state": "working", "secret": "x"}],
        "also": [], "other": "x",
    });
    let refused = move |now: Value| {
        let body =
            json!({"changed": {"result": "refused", "reason": "R".repeat(9_000), "now": now}});
        move |_: &Asked| said(409, body.to_string())
    };
    let bench = Bench::new(refused(now.clone())).await;
    let answer = bench.pressed(reply(1)).await;
    assert_eq!(answer["reason"].as_str().unwrap().len(), 500);
    let got = &answer["now"];
    assert_eq!(got["word"], "needs\u{fffd}_you");
    assert_eq!(got["question"]["text"], "<b>Which</b>\n\u{fffd}[2Jone?");
    // The one that is too long is left out, and the person learns that there is one.
    assert_eq!(got["question"]["options"], json!(["b\u{fffd}"]));
    assert_eq!(got["question"]["left_out"], 1);
    let open = &got["open"][0];
    assert_eq!(open["title"].as_str().unwrap().len(), 500);
    assert_eq!((open.get("secret"), got.get("other")), (None, None));
    // It isn't in the journal, so the same press again doesn't have it.
    assert!(!bench.flab.journal()[1].to_string().contains("Which"));
    assert!(bench.pressed(reply(1)).await.get("now").is_none());

    // A list that isn't whole, or an id that isn't one, is none. It is still refused.
    let one = |id: &str| json!({ "id": id });
    for (name, wrong) in [
        ("open", json!(vec![one("w"); 501])),
        ("open", json!([one("w\u{200e}")])),
        ("open", json!([{"title": "no id"}])),
        ("question", json!({"id": "q", "text": "x", "options": "x"})),
        ("state", json!("well")),
    ] {
        let mut now = now.clone();
        now[name] = wrong;
        let bench = Bench::new(refused(now)).await;
        let answer = bench.pressed(reply(1)).await;
        assert_eq!(
            (result(&answer), answer.get("now")),
            ("refused", None),
            "{name}: {answer}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_service_that_is_slow_ends_in_time_and_one_that_says_too_much_too() {
    let slow = ABOUT.replace("seconds: 20", "seconds: 2");
    let bench = Bench::new(|asked| Said {
        after: Duration::from_secs(8),
        ..done(asked)
    })
    .await;
    bench.flab.write("connectors/it/extension.yaml", &slow);
    bench.connect().await;
    let start = Instant::now();
    let answer = bench.pressed(reply(1)).await;
    assert_eq!(result(&answer), "unknown", "{answer}");
    assert!(
        start.elapsed() < Duration::from_secs(6),
        "{:?}",
        start.elapsed()
    );

    let bench = Bench::new(|_| said(200, "x".repeat(17_000_000))).await;
    let answer = bench.pressed(reply(1)).await;
    assert_eq!((result(&answer), bench.sent()), ("unknown", 1), "{answer}");
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_change_the_next_look_asks_again() {
    let changed = Arc::new(Mutex::new(false));
    let is = changed.clone();
    let bench = Bench::with(
        move |asked| {
            if asked.method == "POST" {
                *is.lock().unwrap() = true;
            }
            done(asked)
        },
        &code("await fetch(`${settings.server}/state`)", HONEST),
    )
    .await;
    let looks = || {
        bench
            .server
            .asked()
            .iter()
            .filter(|one| one.method == "GET")
            .count()
    };
    bench.flab.look(false).await;
    bench.flab.look(false).await;
    assert_eq!(looks(), 1, "it isn't due yet");
    bench.pressed(reply(1)).await;
    assert_eq!(looks(), 1, "nobody looks");
    bench.flab.look(false).await;
    assert_eq!(looks(), 2);
}
