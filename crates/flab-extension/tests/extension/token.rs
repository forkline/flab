//! The token goes to its own server and to nobody else, and nobody sees it.

use flab_extension::{Host, Why};
use serde_json::{Value, json};

use crate::components::raw;
use crate::fake::{Reply, TOKEN, Try, ok, serve, to};
use crate::getting_out::good;

fn sent() -> String {
    format!("token {TOKEN}")
}

#[tokio::test]
async fn it_is_sent_and_hidden_when_it_comes_back() {
    let server = serve(|asked| {
        let token = asked.header("authorization").unwrap_or("none").to_owned();
        let all = format!("{token} {} {}", token.replace('-', "%2D"), "x".repeat(10));
        Reply::Say(200, vec![("x-back", token)], all.into())
    })
    .await;
    let body = "const it = await fetch(settings.server); console.log(it.headers.get('x-back')); \
                yield { note: [signedIn, it.headers.get('x-back'), await it.text()].join() }";
    let it = Try::of(body).server(&server.url).signed_in().run().await;
    assert_eq!(server.asked()[0].header("authorization"), Some(&*sent()));
    assert!(it.hides_the_token(), "{it:?}");
    let note = it.note();
    assert!(note.starts_with("true,token •••,token •••"), "{note}");

    // Without a token, the extension knows that too.
    let it = Try::of(body).server(&server.url).run().await;
    assert!(it.note().starts_with("false,none,none"));
}

/// An answer can break off, or not be HTTP at all, and then an error could repeat it.
#[tokio::test]
async fn it_is_in_no_error() {
    for answer in [
        "{} no HTTP\r\n\r\n",
        "HTTP/1.1 302 {}\r\nlocation: http://{}.example/{}\r\n\r\n",
        "HTTP/1.1 200 {}\r\ncontent-encoding: {}\r\ncontent-length: 1\r\n\r\nx",
        "HTTP/1.1 200 Fine\r\ncontent-length: 100\r\n\r\n{}",
    ] {
        let answer = answer.replace("{}", TOKEN);
        let server = serve(move |_| Reply::Raw(answer.clone().into())).await;
        let it = Try::get("settings.server", "{}");
        let it = it.server(&server.url).signed_in().run().await;
        assert!(it.end.is_err() && it.hides_the_token(), "{it:?}");
    }
    // Also not in what an extension puts together again.
    let half = TOKEN.split_at(10);
    let it = Try::of(&format!(
        "const all = '{}' + '{}'; console.log(all); yield {{ note: all }}; throw new Error(all)",
        half.0, half.1
    ));
    let it = it.server("http://127.0.0.1:9").signed_in().run().await;
    assert_eq!(it.lines, [r#"{"note":"•••"}"#]);
    assert!(it.log.contains("•••") && it.hides_the_token(), "{it:?}");
}

#[tokio::test]
async fn the_code_can_not_find_it() {
    let server = serve(good).await;
    let body = format!(
        "await fetch(settings.server);
         const seen = new Set()
         const look = (it) => {{
           if (Object(it) !== it) return String(it)
           if (seen.has(it)) return ''
           seen.add(it)
           return Reflect.ownKeys(it).map((name) => {{
             // Some getters give a promise that fails, such as those of streams.
            try {{ const value = it[name]; value?.catch?.(() => {{}}); return look(value) }} catch {{ return '' }}
           }}).join()
         }}
         const all = look([globalThis, settings, signedIn, fetch])
         yield {{ note: [all.includes('{}'), seen.size > 500].join() }}",
        &TOKEN[8..]
    );
    let it = Try::of(&body).server(&server.url).signed_in().run().await;
    assert_eq!(it.note(), "false,true");
    assert_eq!(server.asked()[0].header("authorization"), Some(&*sent()));
}

/// Everything that Flab hands to its own process, kept by another program in its place.
#[tokio::test]
async fn its_process_gets_only_the_name() {
    let folder = tempfile::tempdir().unwrap();
    let kept = folder.path().join("kept");
    let script = format!(
        "echo '{{\"flab/locked\": true}}'; exec > {}; printf '%s\\n' \"$@\"; env; head -n 2",
        kept.display()
    );
    let words = ["/usr/bin/env", "bash", "-c", &script, "flab", "a word"];
    let host = Host::new(words.iter().map(Into::into).collect());
    let job = Try::of("").server("http://127.0.0.1:9").signed_in().job;
    let finished = host.ask(&job, |_| ()).await;
    assert_eq!(finished.end, Ok(()));

    let kept = std::fs::read_to_string(kept).unwrap();
    assert!(!kept.contains(TOKEN) && !kept.contains(&TOKEN[8..]));
    let lines: Vec<_> = kept.lines().collect();
    let [words, variables @ .., _, first] = &lines[..] else {
        panic!("{kept}");
    };
    assert_eq!(*words, "a word");
    // These are of the shell itself.
    let known = ["TZ", "PWD", "SHLVL", "_", "OLDPWD"];
    for variable in variables {
        assert!(
            known.contains(&variable.split('=').next().unwrap()),
            "{variable}"
        );
    }
    let first: Value = serde_json::from_str(first).unwrap();
    let expected = json!({
        "flab": 1,
        "give": "flab/ticket",
        "settings": {"server": "http://127.0.0.1:9"},
        "secrets": ["token"],
        "limits": {"seconds": 20, "megabytes": 16, "lines": 10_000, "line": 1_000_000, "at_once": 4},
    });
    assert_eq!(first, expected);
}

#[tokio::test]
async fn an_extension_can_not_set_what_is_flabs() {
    let server = serve(good).await;
    let run = |headers: &str| {
        let it = Try::get("settings.server", &format!("{{ headers: {headers} }}"));
        it.server(&server.url).signed_in().run()
    };
    for headers in [
        "{ Authorization: 'Bearer mine' }",
        "{ Host: 'other.example' }",
        "{ cookie: 'a=b' }",
        "{ 'Content-Length': '1' }",
        "{ 'Transfer-Encoding': 'chunked' }",
        "{ Connection: 'authorization' }",
        "{ 'X-HTTP-Method-Override': 'DELETE' }",
        // Some servers make the same of these.
        "{ X_HTTP_METHOD_OVERRIDE: 'DELETE' }",
        "{ 'X-HTTP_Method-Override': 'DELETE' }",
        "{ content_length: '0' }",
        "{ Proxy_Authorization: 'x' }",
        // A part of an answer could have a part of the token.
        "{ Range: 'bytes=7-' }",
        "{ 'If-Range': 'x' }",
        "{ 'Proxy-Authorization': 'x' }",
        "{ 'X-A': 'a\\r\\nX-B: b' }",
        "{ 'X-A\\r\\nX-B': 'b' }",
        "{ 'X A': 'b' }",
    ] {
        let it = run(headers).await;
        let trouble = it.trouble();
        assert!(trouble.problem.contains("header"), "{headers}: {trouble}");
    }
    assert!(server.asked().is_empty());

    assert_eq!(
        run("{ 'X-Mine': 'yes', 'User-Agent': 'Mine' }")
            .await
            .note(),
        "GOT fine"
    );
    let asked = &server.asked()[0];
    assert_eq!(asked.header("authorization"), Some(&*sent()));
    assert_eq!(asked.header("x-mine"), Some("yes"));
    assert_eq!(asked.header("user-agent"), Some("Mine"));
    assert_eq!(asked.header("host"), server.url.strip_prefix("http://"));
}

#[tokio::test]
async fn another_server_does_not_get_it() {
    let (good, other) = (serve(good).await, serve(|_| ok("other")).await);
    let two = |it: Try| {
        let it = it.server(&good.url).setting("other", &other.url);
        it.talks_to("{other}").signed_in().changes().run()
    };
    assert_eq!(
        two(Try::get("settings.other", "{}")).await.note(),
        "GOT other"
    );
    assert_eq!(other.asked()[0].header("authorization"), None);

    for (status, method) in [
        (301, "GET"),
        (302, "GET"),
        (303, "GET"),
        (307, "POST"),
        (308, "POST"),
    ] {
        let address = format!("settings.server + '/?as={status}&to=' + settings.other");
        let it = Try::get(&address, "{ method: 'POST', body: 'x' }");
        assert_eq!(two(it).await.note(), "GOT other");
        let asked = other.asked().pop().unwrap();
        assert_eq!(asked.method, method);
        assert!(!format!("{asked:?}").contains(TOKEN), "{asked:?}");
    }
}

/// The same for what an extension without a token signs in with by itself.
#[tokio::test]
async fn its_own_sign_in_stays_at_its_server() {
    let (good, other) = (serve(good).await, serve(|_| ok("other")).await);
    let address = "settings.server + '/?to=' + settings.other";
    let it = Try::get(address, "{ headers: { authorization: 'Bearer mine' } }");
    let it = it.server(&good.url).setting("other", &other.url);
    assert_eq!(it.talks_to("{other}").run().await.note(), "GOT other");
    assert_eq!(good.asked()[0].header("authorization"), Some("Bearer mine"));
    assert_eq!(other.asked()[0].header("authorization"), None);
}

#[tokio::test]
async fn an_extension_only_reads() {
    let server = serve(good).await;
    for method in ["POST", "PUT", "PATCH", "DELETE", "OPTIONS", "MKCOL", "post"] {
        let init = format!("{{ method: '{method}' }}");
        let it = Try::get("settings.server", &init).server(&server.url);
        let it = it.signed_in().run().await;
        it.failed(Why::Mistake, "can only read");
    }
    // The same for a component, which asks itself.
    for method in ["POST", "PUT", "PATCH", "DELETE", "OPTIONS", "MKCOL", "post"] {
        let question = json!({"ask": 1, "fetch": {"url": server.url, "method": method}});
        let it = raw(&question).server(&server.url).signed_in();
        let note = it.run().await.note();
        assert!(note.contains("can only read"), "{method}: {note}");
    }
    assert!(server.asked().is_empty());

    // A component gets the token back as little as any other.
    let question = json!({"ask": 1, "fetch": {"url": format!("{}/echo", server.url)}});
    let it = raw(&question).server(&server.url).signed_in().run().await;
    assert!(it.note().contains("token •••"), "{it:?}");
    assert!(it.hides_the_token(), "{it:?}");
    server.forget();

    // Without a token too: what it could change at home needs none.
    let post = "{ method: 'POST', body: 'x' }";
    let it = Try::get("settings.server", post).server(&server.url);
    let refused = it.clone().run().await;
    refused.failed(Why::Mistake, "can only read");
    assert_eq!(it.signed_in().changes().run().await.note(), "GOT fine");
    let head = Try::get("settings.server", "{ method: 'HEAD' }");
    let head = head.server(&server.url).signed_in().run().await;
    assert_eq!(head.note(), "GOT ");
    for method in ["CONNECT", "TRACE", "GET / HTTP/1.1\\r\\nX: y"] {
        let init = format!("{{ method: '{method}' }}");
        let it = Try::get("settings.server", &init).server(&server.url);
        it.run().await.failed(Why::Mistake, "can’t send a");
    }
    let methods: Vec<_> = server
        .asked()
        .into_iter()
        .map(|asked| asked.method)
        .collect();
    assert_eq!(methods, ["POST", "HEAD"]);
}

/// Sending it again could do the same thing twice.
#[tokio::test]
async fn a_server_that_hangs_up_is_not_asked_again() {
    let server = serve(good).await;
    let body = "await (await fetch(settings.server)).text(); \
                await fetch(settings.server + '/cut', { method: 'POST', body: 'x' })";
    let it = Try::of(body).server(&server.url).signed_in().changes();
    it.run().await.failed(Why::Mistake, "didn’t answer");
    let asked = server.asked();
    assert_eq!(
        asked.iter().filter(|asked| asked.method == "POST").count(),
        1
    );
}

/// Its own server is honest, but sends on to wherever an address says, with all that it was asked.
#[tokio::test]
async fn a_redirect_does_not_carry_it() {
    let other = serve(|_| ok("other")).await;
    let address = other.url.clone();
    let server = serve(move |asked| {
        let token = asked.header("authorization").unwrap().replace("token ", "");
        let sent = match asked.path.as_str() {
            "/encoded" => token.replace('-', "%2d"),
            "/again" => token.replace('-', "%252D"),
            _ => token,
        };
        let name = address.replace("http://", "");
        match asked.path.as_str() {
            "/name" => to(302, &format!("http://{sent}@{name}/")),
            "/part" => to(302, &format!("{address}/#{sent}")),
            "/path" => to(307, &format!("{address}/{sent}/x")),
            _ => to(302, &format!("{address}/?t={sent}")),
        }
    })
    .await;
    for path in ["/", "/encoded", "/again", "/name", "/part", "/path"] {
        let it = Try::get(&format!("settings.server + '{path}'"), "{}");
        let it = it.server(&server.url).setting("other", &other.url);
        let it = it.talks_to("{other}").signed_in().run().await;
        it.failed(
            Why::Mistake,
            "The server sends on to an address with the token in it",
        );
        assert!(it.hides_the_token(), "{it:?}");
    }
    assert_eq!((server.asked().len(), other.asked().len()), (6, 0));
}

/// A part of an answer can have a part of it.
#[tokio::test]
async fn with_it_no_part_of_an_answer_can_be_asked() {
    let server = serve(good).await;
    for name in ["range", "If-Range", "request-range", "Request_Range"] {
        let init = format!("{{ headers: {{ '{name}': 'bytes=7-' }} }}");
        let it = Try::get("settings.server", &init).server(&server.url);
        let it = it.signed_in().run().await;
        it.failed(
            Why::Mistake,
            "With a token, an extension can’t set the header",
        );
    }
    assert!(server.asked().is_empty());
}

/// A part of an answer is fine if there is nothing that has to be found in it.
#[tokio::test]
async fn without_it_a_part_of_an_answer_can_be_asked() {
    let server = serve(good).await;
    let it = Try::get("settings.server", "{ headers: { range: 'bytes=7-' } }");
    assert_eq!(it.server(&server.url).run().await.note(), "GOT fine");
    assert_eq!(server.asked()[0].header("range"), Some("bytes=7-"));
}

/// Flab couldn't look for the token in it.
#[tokio::test]
async fn answers_that_flab_can_not_unpack() {
    let server = serve(|_| {
        let packed = vec![("content-encoding", "br".to_owned())];
        Reply::Say(200, packed, b"x".to_vec())
    })
    .await;
    let it = Try::get("settings.server", "{}").server(&server.url);
    it.run()
        .await
        .failed(Why::Mistake, "packed in a way that Flab doesn’t know");
}

#[tokio::test]
async fn answers_have_no_cookies() {
    let server = serve(|_| {
        let headers = [("set-cookie", "a=b"), ("Set-Cookie", "c=d"), ("x-a", "1")];
        let headers = headers.map(|(name, value)| (name, value.to_owned()));
        Reply::Say(200, headers.into(), Vec::new())
    })
    .await;
    let body = "yield { note: [...(await fetch(settings.server)).headers].join() }";
    let it = Try::of(body).server(&server.url).run().await;
    assert_eq!(
        it.note(),
        "content-length,0,x-a,1".trim_start_matches("content-length,0,")
    );
}

/// Some packages say what Flab says anyway, such as to sign a request. It is left out, and Flab says it.
#[tokio::test]
async fn what_flab_would_say_itself_is_left_out() {
    let other = serve(|_| ok("there")).await;
    let to = other.url.clone();
    let server = serve(move |asked| match asked.path.as_str() {
        "/on" => crate::fake::to(307, &format!("{to}/there")),
        _ => ok("here"),
    })
    .await;
    let host = server.url.strip_prefix("http://").unwrap().to_owned();
    let run = |path: &str, headers: String| {
        let options = format!("{{ method: 'POST', body: 'é', headers: {headers} }}");
        let it = Try::get(&format!("settings.server + '{path}'"), &options);
        let it = it
            .server(&server.url)
            .setting("other", &other.url)
            .talks_to("{other}");
        it.changes().run()
    };

    for headers in [
        format!("{{ Host: '{host}', 'Content-Length': '2', Connection: 'keep-alive' }}"),
        format!("{{ host: '{}', connection: 'close' }}", host.to_uppercase()),
    ] {
        assert_eq!(
            run("/", headers.clone()).await.note(),
            "GOT here",
            "{headers}"
        );
    }
    for asked in server.asked() {
        assert_eq!(asked.header("host"), Some(&*host));
        assert_eq!(asked.header("content-length"), Some("2"));
        assert_eq!(asked.header("connection"), None);
    }

    // At the next server, Flab says where that one is.
    let it = run("/on", format!("{{ host: '{host}' }}")).await;
    assert_eq!(it.note(), "GOT there");
    assert_eq!(
        other.asked()[0].header("host"),
        other.url.strip_prefix("http://")
    );

    let before = server.asked().len();
    for headers in [
        "{ host: 'other.example' }".to_owned(),
        format!("{{ host: '{host}, {host}' }}"),
        format!("[['host', '{host}'], ['Host', '{host}']]"),
        "{ 'content-length': '1' }".to_owned(),
        "{ 'content-length': '02' }".to_owned(),
        "{ 'content-length': '+2' }".to_owned(),
        "{ content_length: '2' }".to_owned(),
        "{ connection: 'Keep-Alive' }".to_owned(),
        "{ connection: 'keep-alive, close' }".to_owned(),
        "{ connection: 'upgrade' }".to_owned(),
        "{ 'keep-alive': 'timeout=5' }".to_owned(),
    ] {
        let it = run("/", headers.clone()).await;
        assert!(it.trouble().problem.contains("header"), "{headers}");
    }
    assert_eq!(server.asked().len(), before);
}
