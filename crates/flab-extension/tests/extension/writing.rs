//! A run for one press of a person: only the one request that Flab made goes out, once, whatever the
//! code does. See "Talking" in `docs/decisions/0084-forkline-on-the-map.md`.

use std::time::Duration;

use flab_extension::{Sent, Why};
use serde_json::{Value, json};

use crate::fake::{Reply, Said, TOKEN, Try, ok, serve, to};

/// The body of a function that is handed `send` and `change` too.
fn code(body: &str) -> Try {
    Try::whole(&format!(
        "export default async function* ({{ settings, fetch, send, change }}) {{\n{body}\n}}\n"
    ))
}

/// What it says about each thing that it tried.
fn tried(said: &Said) -> Value {
    assert_eq!(said.end, Ok(()), "{said:?}");
    let line: Value = serde_json::from_str(&said.lines[0]).unwrap();
    line["changed"].clone()
}

#[tokio::test]
async fn flab_makes_the_request_and_the_code_only_says_when() {
    let server = serve(|_| Reply::Say(409, Vec::new(), b"{\"code\":\"x\"}".to_vec())).await;
    let it = code(
        "const answer = await send({ url: 'https://a.example', method: 'DELETE', body: 'x' });
         yield { changed: [change, answer.status, await answer.json(), answer.headers.get('x')] }",
    );
    let it = it.server(&server.url).signed_in();
    let it = it.press(&server.url, "/runs/a%2Fb/reply").run().await;
    assert_eq!(
        tried(&it),
        json!([{"what": "reply", "id": "a", "text": "Go on"}, 409, {"code": "x"}, null])
    );
    assert_eq!(it.sent, Sent::Answered(409));
    let asked = server.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (&*asked[0].method, &*asked[0].path),
        ("POST", "/runs/a%2Fb/reply")
    );
    let body: Value = serde_json::from_slice(&asked[0].body).unwrap();
    assert_eq!(body, json!({"text": "Go on", "key": "k1"}));
    let token = format!("token {TOKEN}");
    assert_eq!(asked[0].header("authorization"), Some(&*token));
    assert_eq!(asked[0].header("content-type"), Some("application/json"));
}

#[tokio::test]
async fn without_a_press_nothing_is_sent() {
    let server = serve(|_| ok("{}")).await;
    for changes in [false, true] {
        let mut it = code(
            "const why = await send().catch((error) => `${error.why}: ${error.message}`);
             yield { note: [change, why] }",
        );
        it.job.changes = changes;
        let it = it.server(&server.url).signed_in().run().await;
        let note = it.note();
        assert!(note.starts_with("[null,\"refused: Nobody asked"), "{note}");
        assert_eq!(it.sent, Sent::No);
    }
    // Also not with the contract itself, which is what a hostile connector would use.
    let it = Try::raw(&json!({"ask": 1, "send": {}}));
    let it = it.server(&server.url).signed_in().run().await;
    assert!(it.note().contains("Nobody asked"), "{it:?}");
    assert!(server.asked().is_empty());
}

#[tokio::test]
async fn the_code_can_send_nothing_else_and_nothing_twice() {
    let other = serve(|_| ok("{}")).await;
    let server = serve(|_| ok("{}")).await;
    let body = "
        const said = [];
        const attempt = (what) => what().then(() => 'sent', (error) => error.why);
        const post = { method: 'POST', body: '{}' };
        for (const method of ['POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS']) {
          said.push(await attempt(() => fetch(`${settings.server}/runs/a/reply`, { method })));
        }
        said.push(await attempt(() => fetch(`${settings.server}/runs/b/cancel`, post)));
        said.push(await attempt(() => fetch('OTHER/runs/a/reply', post)));
        said.push(await attempt(() => fetch('OTHER/')));
        const [one, two] = await Promise.all([attempt(send), attempt(send)]);
        said.push([one, two].sort().join());
        said.push(await attempt(send));
        yield { changed: said }";
    let mut it = code(&body.replace("OTHER", &other.url));
    // What the file says of itself doesn't matter in such a run.
    it.job.changes = true;
    let it = it.server(&server.url).signed_in();
    let it = it.press(&server.url, "/runs/a/reply").run().await;
    let refused = ["refused"; 8].join(",");
    let all = format!("{refused},refused,sent,refused");
    let said = tried(&it);
    let said: Vec<_> = said
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one.as_str().unwrap())
        .collect();
    assert_eq!(said.join(","), all);
    let asked = server.asked();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(other.asked().is_empty());
}

#[tokio::test]
async fn no_redirect_is_followed_and_reading_works_beside_it() {
    let other = serve(|_| ok("{}")).await;
    let away = other.url.clone();
    let server = serve(move |asked| match &*asked.path {
        "/read" => ok("read"),
        "/away" => to(307, "/taken"),
        _ => to(307, &format!("{away}/taken")),
    })
    .await;
    let it = code(
        "const answer = await send(); const again = await fetch(`${settings.server}/away`);
         const read = await fetch(`${settings.server}/read`);
         yield { changed: [answer.status, again.status, await read.text()] }",
    );
    let it = it.server(&server.url).signed_in();
    // Also to one that it names itself.
    let it = it.setting("other", &other.url).talks_to("{other}");
    let it = it.press(&server.url, "/runs/a/reply").run().await;
    assert_eq!(tried(&it), json!([307, 307, "read"]));
    assert_eq!(it.sent, Sent::Answered(307));
    assert!(other.asked().is_empty());
    let asked: Vec<_> = server.asked().into_iter().map(|one| one.path).collect();
    assert_eq!(asked, ["/runs/a/reply", "/away", "/read"]);
}

#[tokio::test]
async fn flab_knows_whether_it_can_have_arrived() {
    let body = "await send().catch(() => 0); yield { changed: { result: 'done' } }";
    let half = "HTTP/1.1 200 Fine\r\ncontent-length: 100\r\n\r\n{}";
    for (reply, sent) in [
        ("hang up", Sent::Unclear),
        ("half", Sent::Unclear),
        ("never", Sent::Unclear),
        ("no", Sent::Answered(500)),
    ] {
        let server = serve(move |_| match reply {
            "hang up" => Reply::HangUp,
            "half" => Reply::Raw(half.into()),
            "never" => Reply::Never,
            _ => Reply::Say(500, Vec::new(), Vec::new()),
        })
        .await;
        let it = code(body).limits(|limits| limits.request = Duration::from_secs(1));
        let it = it.server(&server.url).press(&server.url, "/a").run().await;
        assert_eq!(it.sent, sent, "{reply}: {it:?}");
        assert_eq!(server.asked().len(), 1, "{reply}");
    }
    // Nobody is there, so nothing left this computer. And code that forgets to send, sends nothing.
    let nobody = "http://127.0.0.1:9";
    let it = code(body).server(nobody).press(nobody, "/a").run().await;
    assert_eq!(it.sent, Sent::No, "{it:?}");
    let it = code("yield { changed: { result: 'done' } }").server(nobody);
    assert_eq!(it.press(nobody, "/a").run().await.sent, Sent::No);
}

#[tokio::test]
async fn a_request_to_another_place_than_the_one_shown_is_not_even_begun() {
    let server = serve(|_| ok("{}")).await;
    for (at, path) in [
        ("http://127.0.0.1:9", "/a"),
        (&*server.url, "/a/../b"),
        (&*server.url, "/a/%2e%2e/b"),
        (&*server.url, "a"),
    ] {
        let it = code("await send(); yield { changed: 1 }");
        let it = it.server(&server.url).press(at, path).run().await;
        it.failed(Why::Refused, "can’t be sent");
        assert_eq!(it.sent, Sent::No);
    }
    // A question mark is a part of the path, and begins nothing.
    let it = code("await send(); yield { changed: 1 }").server(&server.url);
    it.press(&server.url, "/a%3Fb=c").run().await;
    let asked = server.asked();
    assert_eq!((asked.len(), &*asked[0].path), (1, "/a%3Fb=c"));
}

#[tokio::test]
async fn the_code_never_sees_the_token() {
    let server = serve(|asked| {
        let token = asked.header("authorization").unwrap_or("none").to_owned();
        Reply::Say(200, vec![("x-back", token.clone())], token.into())
    })
    .await;
    let it = code(
        "const answer = await send(); const all = [answer.headers.get('x-back'),
         await answer.text(), JSON.stringify(settings), JSON.stringify(change)];
         console.log(all.join()); yield { changed: all }",
    );
    let it = it.server(&server.url).signed_in();
    let it = it.press(&server.url, "/a").run().await;
    assert_eq!(server.asked().len(), 1);
    assert!(tried(&it).to_string().contains("token •••"), "{it:?}");
    assert!(it.hides_the_token(), "{it:?}");
}
