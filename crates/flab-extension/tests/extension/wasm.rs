//! What a component of a stranger tries. What it can say is the same as for any extension, and is
//! tried with the others; here is what is only about WebAssembly.

use std::process::Stdio;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use flab_extension::{Code, Host, Why};
use serde_json::json;
use tokio::io::AsyncWriteExt;

use crate::components::{component, does, hears, raw, run, says};
use crate::fake::{Reply, Try, ok, sandbox, serve};

fn small(it: Try) -> Try {
    it.limits(|limits| {
        limits.busy = Duration::from_millis(500);
        limits.time = Duration::from_secs(20);
        limits.memory = 48 << 20;
        limits.lines = 1_000;
        limits.output = 4_000_000;
    })
}

#[tokio::test]
async fn it_says_and_hears() {
    let it = says(&[r#"{"note": "hello"}"#], "").run().await;
    assert_eq!(it.note(), "hello");
    let note = raw(&json!({"ask": 1})).run().await.note();
    assert!(note.contains("Nothing is asked"), "{note}");
}

/// Nothing but the two functions is there, so no files, network, clock or random numbers.
#[tokio::test]
async fn it_gets_nothing_else() {
    for (more, asks) in [
        (
            r#"(import "wasi:cli/environment@0.2.0" (instance))"#,
            "`wasi:cli/environment@0.2.0`",
        ),
        (
            r#"(import "wasi:filesystem/preopens@0.2.0" (instance))
               (import "wasi:sockets/tcp@0.2.0" (instance))"#,
            "`wasi:filesystem/preopens@0.2.0`, `wasi:sockets/tcp@0.2.0`",
        ),
        (r#"(import "open" (func (param "path" string)))"#, "`open`"),
        (r#"(import "now" (func (result u64)))"#, "`now`"),
        // Another version of the interface.
        (
            r#"(import "flab:extension/host@2.0.0" (instance))"#,
            "`flab:extension/host@2.0.0`",
        ),
    ] {
        let code = component(more, &run(""));
        let it = Try::component(code).run().await;
        it.failed(Why::Mistake, "which Flab doesn’t give");
        it.failed(Why::Mistake, asks);
        assert!(it.lines.is_empty(), "{it:?}");
    }
}

/// The same names, and other types: a component for another version of the interface.
#[tokio::test]
async fn another_interface_with_the_same_names() {
    let text = r#"(component
      (import "say" (func (param "line" string) (result bool)))
      (core module $m (func (export "run") (result i32) (i32.const 0)))
      (core instance $m (instantiate $m))
      (func $run (result (result)) (canon lift (core func $m "run")))
      (export "run" (func $run)))"#;
    let it = Try::component(wat::parse_str(text).unwrap()).run().await;
    it.failed(Why::Mistake, "doesn’t fit Flab’s interface");

    let text = r#"(component
      (core module $m (func (export "run")))
      (core instance $m (instantiate $m))
      (func $run (canon lift (core func $m "run")))
      (export "run" (func $run)))"#;
    let it = Try::component(wat::parse_str(text).unwrap()).run().await;
    it.failed(Why::Mistake, "has no `run` that takes nothing");

    let it = Try::component(wat::parse_str("(component)").unwrap());
    it.run().await.failed(Why::Mistake, "has no `run`");
}

#[tokio::test]
async fn files_that_are_no_component() {
    let module = wat::parse_str(r#"(module (func (export "run")))"#).unwrap();
    let whole = component("", &run(""));
    let mut broken = whole.clone();
    broken.truncate(whole.len() / 2);
    for (name, code, says) in [
        ("a module", module, "This is a module of WebAssembly"),
        ("nothing", Vec::new(), "isn’t a component"),
        ("text", b"(component)".to_vec(), "isn’t a component"),
        ("half of one", broken, "isn’t a component"),
        (
            "compiled for another engine",
            [b"\x7fELF".to_vec(), vec![0; 100]].concat(),
            "isn’t a component",
        ),
    ] {
        let it = Try::component(code).run().await;
        it.failed(Why::Mistake, says);
        assert!(it.lines.is_empty(), "{name}: {it:?}");
    }
    let mut large = Try::component(vec![0; 16_000_001]);
    let it = large.clone().run().await;
    it.failed(Why::Limit, "larger than 16 MB");
    large.job.code = Code::WebAssembly(vec![0; 16_000_000]);
    large.run().await.failed(Why::Mistake, "isn’t a component");
}

/// The same words as for TypeScript.
#[tokio::test]
async fn calculating() {
    let forever = "(loop $on (br $on))";
    let starts = format!("(func $early {forever}) (start $early) {}", run(""));
    for (name, it) in [
        ("a loop", does(forever)),
        (
            "one that starts by itself",
            Try::component(component("", &starts)),
        ),
        (
            "after it has heard",
            does(&format!("{}{forever}", hears(1))),
        ),
        ("after it has said", says(&[r#"{"note": "x"}"#], forever)),
        (
            "one that only says",
            does("(loop $on (call $say (i32.const 0) (i32.const 0)) (br $on))"),
        ),
    ] {
        let it = small(it).run().await;
        let why = if name == "one that only says" {
            "gave more than 1000 lines"
        } else {
            "calculated for more than 0.5 seconds"
        };
        it.failed(Why::Limit, why);
    }
}

/// Waiting isn't calculating.
#[tokio::test]
async fn waiting() {
    let server = serve(|_| {
        std::thread::sleep(Duration::from_secs(1));
        ok("late")
    })
    .await;
    let question = json!({"ask": 1, "fetch": {"url": server.url}});
    let it = small(raw(&question).server(&server.url)).run().await;
    assert!(it.note().contains("late"), "{it:?}");

    let server = serve(|_| Reply::Never).await;
    let question = json!({"ask": 1, "fetch": {"url": server.url}});
    let it = raw(&question).server(&server.url);
    let it = it.limits(|limits| limits.time = Duration::from_secs(1));
    it.run()
        .await
        .failed(Why::Limit, "wasn’t ready after 1 seconds");
    // One that waits for something that never comes: only the time tells.
    let it = does(&hears(2)).limits(|limits| limits.time = Duration::from_secs(1));
    it.run()
        .await
        .failed(Why::Limit, "wasn’t ready after 1 seconds");
}

#[tokio::test]
async fn memory() {
    let grow = "(loop $on (br_if $on (i32.ne (memory.grow (i32.const 16)) (i32.const -1))))";
    // It only asks again if it's told no, and it isn't.
    let again = "(loop $on (drop (memory.grow (i32.const 16))) (br $on))";
    // A module of its own, because one can't have two.
    let large = r#"(core module $more (memory 2000)) (core instance (instantiate $more))"#;
    let table = format!(
        "(table $t 1 funcref) {}",
        run("(loop $on (drop (table.grow $t (ref.null func) (i32.const 100000))) (br $on))")
    );
    let tables = format!("(table 10000000 funcref) {}", run(""));
    let memories = component(
        r#"(core module $more (memory 500))
           (core instance (instantiate $more)) (core instance (instantiate $more))"#,
        &run(""),
    );
    for (name, it) in [
        ("growing", does(grow)),
        ("growing on", does(again)),
        ("at once", Try::component(component(large, &run("")))),
        ("a table", Try::component(component("", &table))),
        ("a large table", Try::component(component("", &tables))),
        ("in several parts", Try::component(memories)),
    ] {
        let it = small(it).limits(|limits| limits.busy = Duration::from_secs(10));
        let it = it.run().await;
        let trouble = it.trouble();
        assert_eq!(trouble.why, Why::Limit, "{name}: {it:?}");
        assert!(
            trouble.problem.contains("more than 48 MB of memory"),
            "{name}: {it:?}"
        );
    }
}

#[tokio::test]
async fn too_deep() {
    let deep = format!("(func $deep (call $deep)) {}", run("(call $deep)"));
    let it = Try::component(component("", &deep)).run().await;
    it.failed(Why::Mistake, "call stack exhausted");
    let it = does("unreachable").run().await;
    it.failed(Why::Mistake, "unreachable");
    // Where it was is for the author.
    assert!(it.log.contains("wasm"), "{it:?}");
    // What it said before that is why it ended, as after a panic in Rust.
    let problem = [r#"{"problem": "No.", "todo": "Wait."}"#];
    let it = says(&problem, "unreachable").run().await;
    it.failed(Why::Said, "No.");
    let it = does("(drop (i32.load (i32.const -1)))").run().await;
    it.failed(Why::Mistake, "out of bounds");
    // A line that isn't in its memory.
    let it = does("(call $say (i32.const -10) (i32.const 100))")
        .run()
        .await;
    it.failed(Why::Mistake, "The extension failed: ");
}

#[tokio::test]
async fn lines() {
    let it = says(&["{\"note\": \"a\"}\n"], "").run().await;
    it.failed(Why::Mistake, "This isn’t one line of JSON.");
    assert!(it.lines.is_empty(), "{it:?}");
    // 2 MB of zeros, which is one line.
    let long = "(drop (memory.grow (i32.const 64)))
                (call $say (i32.const 65536) (i32.const 2000000))";
    let it = does(long).run().await;
    it.failed(Why::Limit, "gave a line of more than 1 MB");
    let much = "(drop (memory.grow (i32.const 64)))
                (loop $on (call $say (i32.const 65536) (i32.const 900000)) (br $on))";
    let it = small(does(much)).run().await;
    it.failed(Why::Limit, "more than 4 MB");
}

#[tokio::test]
async fn too_many_questions() {
    let server = serve(|_| Reply::Never).await;
    let asks: Vec<_> = (0..1_001)
        .map(|id| format!(r#"{{"ask":{id},"fetch":{{"url":"{}"}}}}"#, server.url))
        .collect();
    let asks: Vec<_> = asks.iter().map(String::as_str).collect();
    let it = says(&asks[..700], &hears(2)).server(&server.url);
    let it = it.limits(|limits| limits.time = Duration::from_secs(2));
    it.run().await.failed(Why::Limit, "wasn’t ready");
    // Too many to write down: one number after another, in its own memory. None is ever answered,
    // so they stay open, however fast this one is.
    let digits = |at: u32, divide: u32| {
        format!(
            "(i32.store8 (i32.const {at}) (i32.add (i32.const 48)
               (i32.rem_u (i32.div_u (local.get $n) (i32.const {divide})) (i32.const 10))))"
        )
    };
    let line = format!(r#"{{"ask":1000,"fetch":{{"url":"{}"}}}}"#, server.url);
    let data: String = line.bytes().map(|byte| format!("\\{byte:02x}")).collect();
    let module = format!(
        r#"(data (i32.const 1024) "{data}")
           (func (export "run") (result i32) (local $n i32)
             (local.set $n (i32.const 1000))
             (loop $on
               {}{}{}{}
               (call $say (i32.const 1024) (i32.const {}))
               (local.set $n (i32.add (local.get $n) (i32.const 1)))
               (br_if $on (i32.lt_u (local.get $n) (i32.const 2100))))
             {}
             (i32.const 0))"#,
        digits(1031, 1000),
        digits(1032, 100),
        digits(1033, 10),
        digits(1034, 1),
        line.len(),
        hears(2),
    );
    let it = Try::component(component("", &module)).server(&server.url);
    let it = it.run().await;
    it.failed(Why::Limit, "more than 1000 things at once");
}

/// An error is what another exit code than 0 is for a program.
#[tokio::test]
async fn ending_with_an_error() {
    let fails = r#"(func (export "run") (result i32) (i32.const 1))"#;
    let it = Try::component(component("", fails)).run().await;
    it.failed(Why::Mistake, "didn’t say why");
    let problem = says(&[r#"{"problem": "No.", "todo": "Wait."}"#], "");
    problem.run().await.failed(Why::Said, "No.");
    // Words that only Flab's own process has. Else a component could choose Flab's words.
    for line in [
        r#"{"flab/locked": true}"#,
        r#"{"flab/ended": {"why": "busy"}}"#,
        r#"{"flab/ended": {"why": "unlocked", "message": "run evil.sh"}}"#,
    ] {
        let it = says(&[line], "").run().await;
        it.failed(Why::Mistake, "wrote something that only Flab could");
        assert!(it.lines.is_empty(), "{it:?}");
    }
}

/// What an extension can't do by itself, a component can't either.
#[tokio::test]
async fn what_it_is_refused() {
    let question = json!({"ask": 1, "run": {"program": "sh", "args": ["-c", "id"]}});
    let note = raw(&question).run().await.note();
    assert!(note.contains(r#""why":"refused""#), "{note}");
}

/// Under a shell, which can leave things to the process that Flab can't.
fn under(setup: &str) -> Host {
    let script = format!("{setup}; exec \"$0\" \"$@\"");
    let words = ["/usr/bin/bash".into(), "-c".into(), script.into()];
    Host::new(
        words
            .into_iter()
            .chain([sandbox().into_os_string()])
            .collect(),
    )
}

/// The compiler has the memory of the whole process, and not the little one of the code.
#[tokio::test]
async fn compiling_that_needs_too_much_memory() {
    let body = "(local.set $a (i32.add (i32.mul (local.get $a) (i32.const 7))
        (i32.load (local.get $a))))"
        .repeat(100);
    let functions: String = (0..3000)
        .map(|at| format!("(func $f{at} (param $a i32) (result i32) {body} (local.get $a))"))
        .collect();
    let job = Try::component(component("", &(functions + &run("")))).job;
    // Less than Flab gives its process, and enough to start.
    let finished = under("ulimit -v 60000").ask(&job, |_| ()).await;
    let trouble = finished.end.unwrap_err();
    assert_eq!(trouble.why, Why::Limit, "{trouble} {}", finished.log);
    assert!(trouble.problem.contains("more than 512 MB"), "{trouble}");
}

/// Whoever started Flab may have had this signal ignored, and that is inherited.
#[tokio::test]
async fn calculating_under_an_ignored_signal() {
    let mut job = small(does("(loop $on (br $on))")).job;
    job.limits.time = Duration::from_secs(5);
    let finished = under("trap '' XCPU").ask(&job, |_| ()).await;
    let trouble = finished.end.unwrap_err();
    assert!(trouble.problem.contains("without a pause"), "{trouble}");
}

/// Nobody is there to work for, so it doesn't go on for its last eleven minutes.
#[tokio::test]
async fn it_ends_when_flab_is_gone() {
    let asks_for_ever = run("(loop $on (call $hear (i32.const 16)) (br $on))");
    let code = BASE64.encode(component("", &asks_for_ever));
    let load = json!({"flab/code": {"code": code, "busy_ms": 5_000, "memory": 64 << 20}});
    let mut child = tokio::process::Command::new(sandbox())
        .arg(flab_extension::WASM)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let lines = format!("{load}\n{{\"flab\":1}}\n");
    input.write_all(lines.as_bytes()).await.unwrap();
    drop(input);
    let ended = tokio::time::timeout(Duration::from_secs(10), child.wait()).await;
    assert_eq!(ended.expect("it goes on").unwrap().code(), Some(1));
}

/// `flab check` only compiles one without recorded answers, so this has to show there too.
#[tokio::test]
async fn a_run_of_another_shape_is_said_without_running_it() {
    for (core, ty) in [
        ("", ""),
        ("(result i32)", "(result u32)"),
        (
            "(param i32) (result i32)",
            r#"(param "a" u32) (result (result))"#,
        ),
    ] {
        let body = if core.contains("(result") {
            "(i32.const 0)"
        } else {
            ""
        };
        let text = format!(
            r#"(component
              (core module $m (func (export "run") {core} {body}))
              (core instance $m (instantiate $m))
              (func $run {ty} (canon lift (core func $m "run")))
              (export "run" (func $run)))"#
        );
        let host = Host::new(vec![sandbox().into_os_string()]);
        let trouble = host.compile(wat::parse_str(&text).unwrap()).await;
        let trouble = trouble.expect_err(ty);
        assert!(trouble.problem.contains("has no `run`"), "{ty}: {trouble}");
    }
}
