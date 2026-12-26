//! What each side does with lines that the other shouldn't have sent. The extensions are Bash here:
//! they speak the contract themselves, as a program would.

use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use flab_extension::{Code, Host, Program, Settings, Why};
use serde_json::{Value, json};

use crate::components::{hears, raw, says};
use crate::fake::{Reply, Try, ok, sandbox, serve};

/// The answer is the same for a program and for a component.
async fn asks(question: Value) -> Value {
    let program = asks_with(Try::raw, question.clone()).await;
    assert_eq!(asks_with(raw, question).await, program);
    program
}

async fn asks_with(try_with: fn(&Value) -> Try, question: Value) -> Value {
    let server = serve(|asked| ok(asked.path.clone())).await;
    let question = question.to_string().replace("SERVER", &server.url);
    let question = serde_json::from_str(&question).unwrap();
    let it = try_with(&question).server(&server.url).changes();
    let note = it.run().await.note();
    let mut answer: Value = serde_json::from_str(&note).unwrap();
    // Its port is another one each time.
    if let Some(message) = answer
        .get_mut("failed")
        .and_then(|it| it.get_mut("message"))
    {
        *message = message
            .as_str()
            .unwrap()
            .replace(&server.url, "SERVER")
            .into();
    }
    if let Some(url) = answer.get_mut("fetch").and_then(|it| it.get_mut("url")) {
        *url = url.as_str().unwrap().replace(&server.url, "SERVER").into();
    }
    answer
}

#[tokio::test]
async fn a_question_and_its_answer() {
    let answer = asks(json!({"ask": 7, "fetch": {"url": "SERVER/a?b#c"}})).await;
    let expected = json!({"answer": 7, "fetch":
        {"status": 200, "url": "SERVER/a?b", "headers": [], "text": "/a?b"}});
    assert_eq!(answer, expected);
}

#[tokio::test]
async fn questions_that_flab_does_not_know() {
    for (question, message) in [
        (json!({"ask": 1}), "Nothing is asked"),
        (json!({"ask": 1, "run": ["id"]}), "`run`"),
        (
            json!({"ask": 1, "fetch": {"url": "SERVER", "proxy": "x"}}),
            "`proxy`",
        ),
        (json!({"ask": 1, "fetch": {}}), "`url`"),
        (json!({"ask": 1, "fetch": "SERVER"}), "invalid type"),
        (
            json!({"ask": 1, "fetch": {"url": "SERVER", "redirect": "maybe"}}),
            "`maybe`",
        ),
        (
            json!({"ask": 1, "fetch": {"url": "SERVER", "headers": {"a": "b"}}}),
            "invalid type",
        ),
        (
            json!({"ask": 1, "fetch": {"url": "SERVER", "method": "POST", "text": "a", "base64": "YQ=="}}),
            "not both",
        ),
        (
            json!({"ask": 1, "fetch": {"url": "SERVER", "method": "POST", "base64": "%"}}),
            "`base64` is wrong",
        ),
    ] {
        let answer = asks(question.clone()).await;
        assert_eq!(answer["answer"], 1);
        assert_eq!(answer["failed"]["why"], "unknown", "{question}: {answer}");
        let said = answer["failed"]["message"].as_str().unwrap();
        assert!(said.contains(message), "{question}: {said}");
    }
}

#[tokio::test]
async fn questions_that_nobody_could_answer() {
    let server = serve(|_| Reply::Never).await;
    let same = format!(r#"{{"ask": 1, "fetch": {{"url": "{}"}}}}"#, server.url);
    for (lines, message) in [
        (
            r#"{"ask": "1", "fetch": {"url": "x"}}"#,
            "isn’t a whole number",
        ),
        (r#"{"ask": -1}"#, "isn’t a whole number"),
        (
            r#"{"ask": 1, "fetch": {"url": "x"}, "ask": 2}"#,
            "`ask` is there twice",
        ),
        (&format!("{same}\n{same}"), "The question 1 is still open"),
    ] {
        let program = Try::bash(&format!("printf '%s\\n' '{lines}'; read -r; read -r"));
        let one_by_one: Vec<_> = lines.lines().collect();
        for it in [program, says(&one_by_one, &hears(2))] {
            let it = it.server(&server.url).run().await;
            it.failed(Why::Mistake, message);
            assert!(it.took < Duration::from_secs(5));
        }
    }
    let many = "for ((i = 0; i < 1001; i++)); do \
                printf '{\"ask\": %d, \"fetch\": {\"url\": \"%s\"}}\\n' $i \"$SERVER\"; done; read -r; read -r";
    let many = many.replace("$SERVER", &server.url);
    let it = Try::bash(&many).server(&server.url).run().await;
    it.failed(Why::Limit, "more than 1000 things at once");
}

/// A number can be used again after its answer.
#[tokio::test]
async fn one_number_for_all_questions() {
    let server = serve(|_| ok("fine")).await;
    let script = format!(
        "read -r; for i in 1 2 3 4 5; do printf '%s\\n' '{{\"ask\": 0, \"fetch\": {{\"url\": \"{}\"}}}}'; \
         read -r; done; echo '{{\"note\": \"done\"}}'",
        server.url
    );
    let it = Try::bash(&script).server(&server.url).run().await;
    assert_eq!(it.note(), "done");
    assert_eq!(server.asked().len(), 5);
}

/// Whoever reads the lines decides about these. They are only handed on.
#[tokio::test]
async fn lines_that_are_no_questions() {
    let lines = r#"hello
{"ticket": 7}
{"flab/ended": {"why": "busy"}}
{"unknown": true}

[[[["#;
    // A component can't write the private lines of Flab's own process: see `wasm.rs`.
    let each: Vec<_> = lines.lines().filter(|it| !it.contains("flab/")).collect();
    let it = says(&each, "").run().await;
    assert_eq!(
        (it.end, it.lines),
        (Ok(()), each.into_iter().map(str::to_owned).collect())
    );
    let it = Try::bash(&format!(
        "printf '%s' '{lines}'; printf '\\n\\377\\376\\0x'"
    ));
    let it = it.run().await;
    assert_eq!(it.end, Ok(()));
    assert_eq!(it.lines[..6], lines.lines().collect::<Vec<_>>());
    assert_eq!(it.lines[6], "\u{fffd}\u{fffd}\0x");
}

#[tokio::test]
async fn how_a_program_ends() {
    let it = Try::bash(r#"echo '{"problem": "No.", "todo": "Wait."}'"#)
        .run()
        .await;
    it.failed(Why::Said, "No.");
    assert_eq!(it.trouble().todo, "Wait.");
    let it = Try::bash("echo first >&2; echo last >&2; exit 3")
        .run()
        .await;
    it.failed(Why::Mistake, "exit status: 3");
    assert!(it.trouble().problem.ends_with("It last said: last"));
    assert_eq!(it.log, "first\nlast\n");
}

#[tokio::test]
async fn programs_that_do_not_stop() {
    let short = |script: &str| {
        Try::bash(script).limits(|limits| {
            limits.time = Duration::from_millis(500);
            limits.output = 1_000_000;
        })
    };
    let it = short("while :; do echo x >&2; done").run().await;
    it.failed(Why::Limit, "wasn’t ready after 0.5 seconds");
    let it = short("while :; do printf xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx; done")
        .limits(|limits| limits.time = Duration::from_secs(20))
        .run()
        .await;
    it.failed(Why::Limit, "more than 1 MB");
    // It is done, and what it left behind has the output still open.
    let it = short("sleep 2 & echo '{\"note\": \"done\"}'").run().await;
    assert_eq!(it.note(), "done");
    assert!(it.took < Duration::from_secs(2));
}

/// Nobody reads the answers, and Flab doesn't wait for it.
#[tokio::test]
async fn a_program_that_does_not_read() {
    let server = serve(|_| ok("x".repeat(1_000_000))).await;
    let script = format!(
        "for i in 1 2 3 4 5 6 7 8; do printf '{{\"ask\": %d, \"fetch\": {{\"url\": \"{}\"}}}}\\n' $i; \
         done; sleep 0.5",
        server.url
    );
    let it = Try::bash(&script).server(&server.url).run().await;
    assert_eq!((it.end, it.lines.len()), (Ok(()), 0));
}

/// Two readers could understand it differently, so nobody gets to read it.
#[tokio::test]
async fn lines_with_a_name_twice() {
    let lines = [
        r#"{"ticket": {"id": "1"}, "ticket": {"id": "2"}}"#,
        r#"{"note": "a", "n\u006fte": "b"}"#,
        r#"{"problem": "No.", "todo": "a", "todo": "b"}"#,
        r#"{"note": "fine"}"#,
    ];
    let script = format!("printf '%s\\n' '{}'", lines.join("' '"));
    for it in [Try::bash(&script), says(&lines, "")] {
        let it = it.run().await;
        // The problem didn't count either.
        assert_eq!((&it.end, it.lines.len()), (&Ok(()), 4), "{it:?}");
        for line in &it.lines[..3] {
            assert!(serde_json::from_str::<Value>(line).is_err(), "{line}");
        }
        assert_eq!(it.lines[3], lines[3]);
    }

    // A program that only prints is read as it always was.
    let mut it = Try::bash(&script);
    let Code::Program(program) = &mut it.job.code else {
        unreachable!()
    };
    program.contract = None;
    let it = it.run().await;
    assert_eq!(it.lines, lines);
    it.failed(Why::Said, "No.");
}

/// Also not a setting that both the person and the author gave.
#[tokio::test]
async fn flab_writes_no_name_twice() {
    let mut it = Try::bash(r#"read -r line; echo "$line""#);
    let setting = |value: &str| BTreeMap::from([("team".to_owned(), value.to_owned())]);
    it.job.settings = Settings {
        by_person: setting("mine"),
        by_author: setting("theirs"),
    };
    let it = it.run().await;
    assert_eq!(it.lines[0].matches("\"team\":").count(), 1, "{it:?}");
    assert!(it.lines[0].contains(r#""team":"mine""#), "{it:?}");
}

/// The connectors of 0070: they never ask, and what they print means what it always meant.
#[tokio::test]
async fn a_program_that_only_prints() {
    let mut it =
        Try::bash(r#"cat; echo '{"ask": 1, "fetch": {"url": "x"}}'; echo '{"note": "done"}'"#);
    let Code::Program(program) = &mut it.job.code else {
        unreachable!()
    };
    program.contract = None;
    let it = it.run().await;
    assert_eq!(it.end, Ok(()));
    assert_eq!(it.lines.len(), 2);
}

#[tokio::test]
async fn what_flab_does_not_start() {
    let mut it = Try::bash("echo x");
    let Code::Program(program) = &mut it.job.code else {
        unreachable!()
    };
    let old = program.clone();
    program.contract = Some(2);
    let newer = it.clone().run().await;
    newer.failed(Why::Refused, "speaks version 2 of Flab’s contract");
    assert!(newer.lines.is_empty() && newer.trouble().todo.contains("Update Flab"));

    let words = vec!["no-such-program-anywhere".to_owned()];
    it.job.code = Code::Program(Program { words, ..old });
    it.clone().run().await.failed(Why::Flab, "can’t be started");
    for kind in ["flab/note", "flab/ask", "problem"] {
        it.job.give = kind.to_owned();
        it.clone()
            .run()
            .await
            .failed(Why::Refused, "No extension can give");
    }
}

/// Whoever doesn't want the answer any more drops it, and then nothing goes on.
#[tokio::test]
async fn dropping_it_ends_its_process() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("id");
    let it = Try::bash(&format!("echo $$ > {}; exec sleep 30", file.display()));
    let host = Host::new(vec![sandbox().into_os_string()]);
    let running = host.ask(&it.job, |_| ());
    let stopped = tokio::time::timeout(Duration::from_millis(500), running).await;
    assert!(stopped.is_err());
    let id = std::fs::read_to_string(file).unwrap();
    let place = format!("/proc/{}/stat", id.trim());
    for _ in 0..100 {
        match std::fs::read_to_string(&place) {
            Ok(stat) if !stat.contains(") Z ") => {}
            _ => return,
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("it still runs");
}

/// Starts the process of the engine as Flab does, and writes these lines to it.
fn by_hand(lines: &[u8], zone: &str) -> Output {
    let mut child = Command::new(sandbox())
        .env_clear()
        .env("TZ", zone)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It may end before it has read all of it.
    let _ = child.stdin.take().unwrap().write_all(lines);
    child.wait_with_output().unwrap()
}

fn code(body: &str, more: &str) -> Vec<u8> {
    let code = format!("export default async function* ({{ fetch }}) {{ {body} }}");
    let load = json!({"flab/code": {"code": code, "busy_ms": 1000, "memory": 50_000_000}});
    let first = json!({"flab": 1, "give": "flab/ticket", "settings": {}, "secrets": []});
    format!("{load}\n{first}\n{more}").into_bytes()
}

/// Flab wouldn't send these. Still, nothing hangs, and nothing crashes.
#[test]
fn the_engine_gets_something_else() {
    let ask = "const it = await fetch('https://a.example'); yield { note: await it.text() }";
    let fine = r#"{"answer":1,"fetch":{"status":200,"url":"","headers":[],"text":"fine"}}"#;
    for (name, lines, status, says) in [
        ("nothing", Vec::new(), 1, ""),
        ("half a line", b"{\"flab/code\"".to_vec(), 1, ""),
        (
            "no JSON",
            b"\xff\xfe\n\n".to_vec(),
            1,
            "something that this process",
        ),
        (
            "no code",
            b"{\"x\": 1}\n{}\n".to_vec(),
            1,
            "something that this process",
        ),
        ("no answer", code(ask, ""), 1, r#"{"ask":1,"#),
        ("an answer without JSON", code(ask, "x\n"), 1, "SyntaxError"),
        ("null", code(ask, "null\n"), 1, "TypeError"),
        (
            "an empty answer",
            code(ask, "{\"answer\":1}\n"),
            1,
            "TypeError",
        ),
        (
            "deep JSON",
            code(ask, &format!("{}\n", "[".repeat(1_000_000))),
            1,
            "flab/ended",
        ),
        (
            "answers to other questions",
            code(
                ask,
                &format!("{{\"answer\":7}}\n{{\"answer\":\"1\"}}\n{fine}\n{fine}\n"),
            ),
            0,
            r#"{"note":"fine"}"#,
        ),
    ] {
        let done = by_hand(&lines, "UTC");
        assert_eq!(done.status.code(), Some(status), "{name}: {done:?}");
        let said = String::from_utf8(done.stdout).unwrap();
        assert!(said.contains(says), "{name}: {said}");
    }
}

/// The file with the zones can't be read any more when the code runs.
#[test]
fn the_time_zone_is_that_of_flab() {
    let body =
        "yield { note: [0, 6].map((month) => new Date(2026, month, 1).getTimezoneOffset()) }";
    // A zone with summer time, without needing a file for it.
    for (zone, expected) in [
        ("UTC", "[0,0]"),
        ("CET-1CEST,M3.5.0,M10.5.0/3", "[-60,-120]"),
        ("Europe/Madrid", "[-60,-120]"),
    ] {
        if zone.contains('/')
            && !zone.contains(',')
            && !std::fs::exists("/usr/share/zoneinfo/Europe/Madrid").unwrap()
        {
            continue;
        }
        let done = by_hand(&code(body, ""), zone);
        let said = String::from_utf8(done.stdout).unwrap();
        let note = said.lines().last().unwrap();
        assert_eq!(note, format!("{{\"note\":{expected}}}"), "{zone}");
    }
}
