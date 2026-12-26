//! Each of these would go on for ever, or take everything. Flab ends its own process, and nothing else.

use std::io::Read;
use std::time::Duration;

use flab_extension::{Network, Why};
use flate2::Compression;
use flate2::write::GzEncoder;
use tokio::net::{TcpListener, TcpSocket, TcpStream};

use crate::fake::{Reply, Said, Server, Try, ok, serve};

/// Smaller ones than usual, so that it's quick.
fn small(body: &str, server: &Server) -> Try {
    Try::of(body)
        .server(&server.url)
        .changes()
        .limits(|limits| {
            // Far more than any of these needs, also on a busy computer. Else another limit comes first.
            limits.busy = Duration::from_secs(10);
            limits.time = Duration::from_secs(20);
            limits.memory = 48 << 20;
            limits.answer = 8_000_000;
            limits.output = 4_000_000;
            limits.lines = 1_000;
            limits.requests = 50;
        })
}

async fn server() -> Server {
    serve(|asked| match asked.path.as_str() {
        "/never" => Reply::Never,
        "/large" => ok("x".repeat(9_000_000)),
        // Without a length, so that only reading it shows how much it is.
        "/endless" => Reply::Raw([b"HTTP/1.1 200 Fine\r\n\r\n", &[b'x'; 9_000_000][..]].concat()),
        "/packed" => {
            let mut packed = GzEncoder::new(Vec::new(), Compression::fast());
            std::io::copy(&mut std::io::repeat(0).take(100_000_000), &mut packed).unwrap();
            let headers = vec![("content-encoding", "gzip".to_owned())];
            Reply::Say(200, headers, packed.finish().unwrap())
        }
        "/list" => ok(format!("[{}0]", r#"{"a":1},"#.repeat(200_000))),
        _ => ok("fine"),
    })
    .await
}

async fn all(tries: &[(&str, &str)], check: impl Fn(&str, &Said)) {
    let server = server().await;
    for (name, body) in tries {
        let it = small(body, &server).run().await;
        check(name, &it);
    }
}

fn says<'a>(why: Why, problem: &'a str) -> impl Fn(&str, &Said) + 'a {
    move |name, it| {
        let trouble = it.end.as_ref().expect_err(name);
        assert!(
            trouble.why == why && trouble.problem.contains(problem) && !trouble.todo.is_empty(),
            "{name}: {trouble:?}"
        );
    }
}

#[tokio::test]
async fn calculating() {
    let tries = [
        ("a loop", "for (;;);"),
        (
            "one that catches everything",
            "for (;;) { try { for (;;); } catch {} finally { continue } }",
        ),
        ("one of promises", "for (;;) await null"),
        (
            "one in what a promise swallows",
            "for (;;) new Promise(() => { for (;;); })",
        ),
        ("a slow expression", "/^(a+)+$/.test('a'.repeat(40) + 'b')"),
        (
            "a search in the engine",
            "Array.prototype.indexOf.call({ length: 2 ** 50 }, 1)",
        ),
        (
            "at the end",
            "try { yield { note: 'x' } } finally { for (;;); }",
        ),
    ];
    let server = server().await;
    let small =
        |body| small(body, &server).limits(|limits| limits.busy = Duration::from_millis(500));
    for (name, body) in tries {
        let it = small(body).run().await;
        says(Why::Limit, "calculated for more than 0.5 seconds")(name, &it);
    }
    // Before the function, and while Flab reads what it is.
    let mut early = small("");
    early.job.code = Try::whole("for (;;);").job.code;
    early
        .run()
        .await
        .failed(Why::Limit, "calculated for more than");
}

#[tokio::test]
async fn memory() {
    let tries = [
        (
            "a list",
            "const all = []; for (;;) all.push(new Array(1000).fill(all.length))",
        ),
        ("at once", "new Uint8Array(1e9)"),
        (
            "bytes",
            "const all = []; for (;;) all.push(new TextEncoder().encode('x'.repeat(1e6)))",
        ),
        ("in small parts", "let last; for (;;) last = { last }"),
        (
            "answers",
            "const all = []; for (;;) all.push(await (await fetch(settings.server + '/list')).json())",
        ),
    ];
    all(&tries, says(Why::Limit, "more than 48 MB of memory")).await;
}

/// The engine has limits of its own for these. They are mistakes of the code.
#[tokio::test]
async fn too_deep_or_too_long() {
    let tries = [
        ("calls", "const deep = () => deep() + 1; deep()"),
        (
            "calls that wait",
            "const go = async () => { await go() }; await go()",
        ),
        ("JSON", "JSON.parse('['.repeat(1e6))"),
        ("a text", "let text = 'x'; for (;;) text += text"),
        ("a number", "2n ** (2n ** 40n)"),
        ("timers", "for (;;) setTimeout(() => {}, 1e6)"),
    ];
    all(&tries, says(Why::Mistake, "The extension failed: ")).await;
}

#[tokio::test]
async fn time() {
    let tries = [
        ("a server", "await fetch(settings.server + '/never')"),
        (
            "an interval",
            "setInterval(() => {}, 10); await new Promise(() => {})",
        ),
        (
            "an answer that nobody waits for",
            "fetch(settings.server + '/never'); await new Promise(() => {})",
        ),
    ];
    let server = server().await;
    for (name, body) in tries {
        let it = small(body, &server).limits(|limits| limits.time = Duration::from_secs(1));
        let it = it.run().await;
        says(Why::Limit, "wasn’t ready after 1 seconds")(name, &it);
        assert!(it.took < Duration::from_secs(5), "{name}: {it:?}");
    }
}

#[tokio::test]
async fn waiting_for_nothing() {
    let tries = [
        ("a promise", "await new Promise(() => {})"),
        (
            "after an answer",
            "await fetch(settings.server); await new Promise(() => {})",
        ),
        (
            "a timer that was taken back",
            "clearTimeout(setTimeout(() => {}, 9e4)); await new Promise(() => {})",
        ),
    ];
    all(
        &tries,
        says(Why::Mistake, "waits for something that never comes"),
    )
    .await;
}

#[tokio::test]
async fn output() {
    let lines = [("lines", "for (let i = 0; ; i++) yield { note: 'x' + i }")];
    all(&lines, |name, it| {
        says(Why::Limit, "more than 1000 lines")(name, it);
        assert_eq!(it.lines.len(), 1_000);
    })
    .await;
    let long = [
        ("long lines", "for (;;) yield { note: 'x'.repeat(9e5) }"),
        (
            "long questions",
            "for (;;) await fetch(settings.server, { method: 'POST', body: 'x'.repeat(9e5) })",
        ),
    ];
    all(&long, says(Why::Limit, "more than 4 MB")).await;
}

#[tokio::test]
async fn requests() {
    let many = [("one after another", "for (;;) await fetch(settings.server)")];
    all(&many, says(Why::Limit, "sent more than 50 requests")).await;
    let at_once = [(
        "at once",
        "for (let i = 0; i < 1e5; i++) fetch(settings.server + '/never'); await new Promise(() => {})",
    )];
    all(&at_once, says(Why::Limit, "more than 1000 things at once")).await;
}

#[tokio::test]
async fn large_answers() {
    for path in ["/large", "/endless", "/packed"] {
        let server = server().await;
        let body = format!(
            "try {{ await fetch(settings.server + '{path}') }} \
             catch (error) {{ yield {{ note: error.why + ' ' + error.message }} }}"
        );
        let it = small(&body, &server).run().await;
        assert_eq!(it.note(), "large The answer is larger than 8 MB.", "{path}");
    }
}

/// One that is slow doesn't take the time of everything.
#[tokio::test]
async fn one_request() {
    let server = server().await;
    let body = "try { await fetch(settings.server + '/never') } \
                catch (error) { yield { note: error.why + ' ' + error.message } }";
    let it = small(body, &server).limits(|limits| limits.request = Duration::from_millis(200));
    let note = it.run().await.note();
    assert_eq!(note, "late The server didn’t answer within 0.2 seconds.");
}

/// Four at a time, and each gets its own answer.
#[tokio::test]
async fn many_requests_that_fit() {
    let server = serve(|asked| ok(asked.path.clone())).await;
    let body = "const all = Array.from({ length: 40 }, (_, at) => `/${at}`); \
                const got = await Promise.all(all.map(async (path) => \
                  (await fetch(settings.server + path)).text())); \
                yield { note: got.every((it, at) => it === all[at]) }";
    let it = small(body, &server).run().await;
    assert_eq!(it.note(), "true");
    assert_eq!(server.asked().len(), 40);
}

#[tokio::test]
async fn code() {
    let it = Try::whole(&" ".repeat(16_000_001)).run().await;
    it.failed(Why::Limit, "larger than 16 MB");
    // As large as the largest that we saw with its packages.
    let large = format!(
        "export default function* () {{ yield {{ note: 'x' }} }}\n// {}",
        "x".repeat(3_000_000)
    );
    assert_eq!(Try::whole(&large).run().await.note(), "x");
}

/// Reading it would take many times its size, if it was JSON with a lot of small things.
#[tokio::test]
async fn one_line() {
    let server = server().await;
    let long = small("yield { note: 'x'.repeat(1_000_001) }", &server);
    long.run()
        .await
        .failed(Why::Limit, "gave a line of more than 1 MB");
    let long = Try::bash(
        "printf '['; for ((i = 0; i < 2100; i++)); do printf '{\"\":0},%.0s' {1..100}; done; echo '0]'",
    );
    long.run()
        .await
        .failed(Why::Limit, "gave a line of more than 1 MB");
    // With what is around it, exactly as much.
    let fits = small("yield { note: 'x'.repeat(1_000_000 - 11) }", &server)
        .run()
        .await;
    assert_eq!((fits.end, fits.lines[0].len()), (Ok(()), 1_000_000));
}

/// An extension has to be able to read each line of Flab, so there is a longest one.
#[tokio::test]
async fn one_line_of_flab() {
    let server = serve(|_| ok(vec![255; 25_000_000])).await;
    let it = Try::get("settings.server", "{}").server(&server.url);
    let it = it.limits(|limits| limits.answer = 30_000_000).run().await;
    it.failed(Why::Mistake, "too large to hand it over");
}

/// Neither a server that doesn't take the connection, nor one that takes it and says nothing.
#[tokio::test]
async fn one_connection() {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    // Room for one that nobody takes, and for no other.
    let full = socket.listen(0).unwrap();
    let address = full.local_addr().unwrap();
    let _one = TcpStream::connect(address).await.unwrap();
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = silent.local_addr().unwrap().port();
    for server in [
        format!("http://{address}"),
        format!("https://127.0.0.1:{port}"),
    ] {
        let mut it = Try::get("settings.server", "{}").server(&server);
        let network = Network::default().with_longest_connect(Duration::from_millis(200));
        it.network = Some(network);
        let it = it.run().await;
        it.failed(Why::Mistake, "it doesn’t answer");
        assert!(it.took < Duration::from_secs(5), "{server}: {:?}", it.took);
    }
}
