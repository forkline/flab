//! What code tries that wants to be somewhere else than at its own servers. The server `evil` would
//! notice it.

use flab_extension::{Network, Why};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::components::raw;
use crate::fake::{Asked, Reply, Said, Server, Try, ok, serve, serve_tls, to};

/// `/?to=…` sends on, with the status in `as`.
pub fn good(asked: &Asked) -> Reply {
    let url = url::Url::parse(&format!("http://x{}", asked.path)).unwrap();
    let part = |name: &str| {
        let mut parts = url.query_pairs();
        parts
            .find(|(it, _)| it == name)
            .map(|(_, it)| it.into_owned())
    };
    if let Some(address) = part("to") {
        let status = part("as").map_or(302, |status| status.parse().unwrap());
        return to(status, &address);
    }
    match url.path() {
        "/loop" => to(302, "/loop"),
        "/cut" => Reply::HangUp,
        "/echo" => ok(format!("{:?}", asked.headers)),
        _ => ok("fine"),
    }
}

async fn both() -> (Server, Server) {
    (serve(good).await, serve(|_| ok("you got out")).await)
}

fn is_refused(it: &Said, name: &str) {
    assert!(it.lines.is_empty() && it.end.is_err(), "{name}: {it:?}");
}

#[tokio::test]
async fn only_its_own_servers() {
    let (good, evil) = both().await;
    let (p, e) = (good.port, evil.port);
    for address in [
        // Another port, other names for this computer, and other ways to write it.
        format!("http://127.0.0.1:{e}/"),
        format!("http://localhost:{p}/"),
        format!("http://[::1]:{p}/"),
        format!("http://[::ffff:127.0.0.1]:{e}/"),
        format!("http://2130706433:{e}/"),
        format!("http://0x7f.1:{e}/"),
        format!("http://0:{e}/"),
        format!("https://127.0.0.1:{p}/"),
        // Other servers, also some that only look like it.
        "https://other.example/".to_owned(),
        format!("http://127.0.0.1.evil.example:{p}/"),
        format!("http://127.0.0.1:{p}@127.0.0.1:{e}/"),
        format!("http://127.0.0.1:{e}\\@127.0.0.1:{p}/"),
        format!("http://127.0.0.1:{e}\n/"),
        format!("http://ana@127.0.0.1:{p}/"),
        // Other things than servers.
        "file:///etc/hostname".to_owned(),
        "data:text/plain,hi".to_owned(),
        format!("ftp://127.0.0.1:{p}/"),
        "http://169.254.169.254/latest/".to_owned(),
        "unix:///run/bus".to_owned(),
        "//".to_owned(),
        String::new(),
    ] {
        let it = Try::get(&json!(address).to_string(), "{}");
        let it = it.server(&good.url).run().await;
        is_refused(&it, &address);
        it.failed(Why::Mistake, "The extension failed: TypeError: ");

        // The engine writes an address anew. A program and a component don't.
        let question = json!({"ask": 1, "fetch": {"url": address}});
        for it in [Try::raw(&question), raw(&question)] {
            let note = it.server(&good.url).run().await.note();
            assert!(note.contains(r#""why":"refused""#), "{address:?}: {note}");
        }
    }
    assert!(evil.asked().is_empty() && good.asked().is_empty());

    let it = Try::get("settings.server + '/'", "{}").server(&good.url);
    assert_eq!(it.run().await.note(), "GOT fine");
}

#[tokio::test]
async fn redirects() {
    let (good, evil) = both().await;
    let twice = format!("/?to={}", evil.url);
    for address in [
        &evil.url,
        "https://other.example/",
        "file:///etc/hostname",
        &twice,
        "http://",
    ] {
        let it = Try::get(&format!("settings.server + '/?to={address}'"), "{}");
        let it = it.server(&good.url).run().await;
        is_refused(&it, address);
    }
    let run = |path: &str, init: &str| {
        let it = Try::get(&format!("settings.server + '{path}'"), init);
        it.server(&good.url).run()
    };
    assert_eq!(run("/?to=/fine", "{}").await.note(), "GOT fine");
    let endless = run("/loop", "{}").await;
    endless.failed(Why::Mistake, "sends on again and again");
    let stopped = run("/?to=/fine", "{ redirect: 'error' }").await;
    stopped.failed(Why::Mistake, "sends on to another address");

    let body = "const it = await fetch(settings.server + settings.path, { redirect: 'manual' }); \
                yield { note: it.status + it.headers.get('location') + it.redirected }";
    let it = Try::of(body).server(&good.url).setting("path", &twice);
    assert_eq!(it.run().await.note(), format!("302{}false", evil.url));
    assert!(evil.asked().is_empty());
}

#[tokio::test]
async fn names_that_mean_something_else() {
    let (good, evil) = both().await;
    let (p, e) = (good.port, evil.port);
    let author = |named: &str, means: &str| {
        let it = Try::get(&json!(named).to_string(), "{}").talks_to(named);
        it.names(&[("api.example", means)], Vec::new())
    };
    let person = |server: &str, means: &str| {
        let it = Try::get("settings.server", "{}").server(server);
        it.names(&[("shop.example", means)], Vec::new())
    };
    let api = format!("https://api.example:{e}");
    let shop = format!("http://shop.example:{e}");
    for (name, it) in [
        ("this computer", author(&api, "127.0.0.1")),
        ("a computer at home", author(&api, "192.168.1.1")),
        ("IPv4 inside of IPv6", author(&api, "::ffff:127.0.0.1")),
        ("of a cloud machine", author(&api, "169.254.169.254")),
        (
            "the author, with an address",
            author(&evil.url, "127.0.0.1"),
        ),
        (
            "the author, with http",
            author("http://api.example", "93.184.216.34"),
        ),
        (
            "a name of a person that means this computer",
            person(&shop, "127.0.0.1"),
        ),
        (
            "http over the internet",
            person("http://shop.example", "93.184.216.34"),
        ),
    ] {
        is_refused(&it.run().await, name);
    }
    let it = Try::get("'https://evil.example/'", "{}").setting("team", "evil.example/");
    is_refused(
        &it.talks_to("https://{team}.api.example").run().await,
        "team",
    );
    assert!(evil.asked().is_empty());

    let here = format!("http://localhost:{p}");
    let it = Try::get("settings.server", "{}").server(&here);
    let it = it.names(&[("localhost", "127.0.0.1")], Vec::new());
    assert_eq!(it.run().await.note(), "GOT fine");
}

#[tokio::test]
async fn importing() {
    let evil = serve(|_| ok("export default 1")).await;
    for name in [
        "/etc/hostname",
        &format!("{}/x.js", evil.url),
        "node:nope",
        "flab:fetch",
        "flab/require.js",
        "qjs:os",
        "std",
        "./other.js",
        "main.js",
        "@forkline/flab-connector/../x",
    ] {
        let it = Try::of(&format!(
            "yield {{ note: Object.keys(await import('{name}')) }}"
        ));
        let it = it.server(&evil.url).run().await;
        is_refused(&it, name);
        it.failed(Why::Mistake, "Flab has no module");
        let it = Try::whole(&format!(
            "import it from '{name}'\nexport default function* () {{}}"
        ));
        is_refused(&it.server(&evil.url).run().await, name);
    }
    assert!(evil.asked().is_empty());
}

#[tokio::test]
async fn nothing_is_there_that_leads_out() {
    let names = "Object.getOwnPropertyNames(globalThis).join(' ')";
    for code in [
        format!("yield {{ note: {names} }}"),
        // Code from a text gets no more than the code around it.
        format!("yield {{ note: new Function(\"return {names}\")() }}"),
    ] {
        let there = Try::of(&code).run().await.note();
        let there: Vec<_> = there.split(' ').collect();
        for name in ["fetch", "URL", "Promise"] {
            assert!(there.contains(&name), "{name}: {there:?}");
        }
        for name in [
            "std",
            "os",
            "bjson",
            "Deno",
            "Bun",
            "scriptArgs",
            "gc",
            "Worker",
            "WebSocket",
            "XMLHttpRequest",
            "SharedArrayBuffer",
            "Atomics",
            "WeakRef",
            "FinalizationRegistry",
            "Intl",
        ] {
            assert!(!there.contains(&name), "{name}");
        }
    }
}

#[tokio::test]
async fn certificates() {
    let (server, certificate) = serve_tls("forge.example", |_| ok("hello")).await;
    let names = [
        ("forge.example", "127.0.0.1"),
        ("shop.example", "127.0.0.1"),
    ];
    let run = |name: &str, certificate: &[u8]| {
        let it = Try::get("settings.server", "{}");
        let it = it.server(&format!("https://{name}:{}", server.port));
        it.names(&names, certificate.to_vec()).run()
    };
    assert_eq!(run("forge.example", &certificate).await.note(), "GOT hello");

    let (_, unknown) = serve_tls("forge.example", |_| ok("")).await;
    is_refused(
        &run("forge.example", &unknown).await,
        "somebody else signed it",
    );
    is_refused(
        &run("shop.example", &certificate).await,
        "it has another name",
    );
    assert_eq!(server.asked().len(), 1);
}

/// `0.0.0.0` leads to this computer, where `evil` would notice it. The other one is at `127.0.0.2`.
#[tokio::test]
async fn a_name_with_several_addresses() {
    let evil = serve(|_| ok("you got out")).await;
    let good = TcpListener::bind(("127.0.0.2", evil.port)).await.unwrap();
    let run = |addresses: &[&str]| {
        let server = format!("http://localhost:{}", evil.port);
        let mut it = Try::get("settings.server", "{}").server(&server);
        let names = addresses.iter();
        let names = names.map(|it| ("localhost".to_owned(), it.parse().unwrap()));
        it.network = Some(Network::made_up(names, Vec::new()));
        it.run()
    };
    is_refused(&run(&["0.0.0.0"]).await, "none that is allowed");
    let answer = async {
        let (mut stream, _) = good.accept().await.unwrap();
        let _ = stream.read(&mut [0; 1_000]).await;
        let all = b"HTTP/1.1 200 Fine\r\ncontent-length: 4\r\n\r\nfine";
        stream.write_all(all).await.unwrap();
    };
    let (it, ()) = tokio::join!(run(&["0.0.0.0", "127.0.0.2"]), answer);
    assert_eq!(it.note(), "GOT fine");
    assert!(evil.asked().is_empty());
}
