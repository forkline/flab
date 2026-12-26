//! What the code of an extension can use, and what it is told if it can't. A function that Flab doesn't
//! have is an error that names it, and never a wrong answer.

use std::time::{Duration, Instant};

use flab_extension::{Code, Place, Why};
use serde_json::json;

use crate::fake::{Reply, Try, another, ok, serve, to};

/// What it gives in Node 26, as JSON.
const AS_IN_NODE: &[(&str, &str)] = &[
    (
        r##"new URL('../b?x=1&y=ä#z', 'https://ana:pw@Tasks.Example:8443/a/c/').href"##,
        r##""https://ana:pw@tasks.example:8443/a/b?x=1&y=%C3%A4#z""##,
    ),
    (r##"new URL('https://a.example:443/').port"##, r##""""##),
    (
        r##"new URL('https://a.example/?q=a b&r=%zz').search"##,
        r##""?q=a%20b&r=%zz""##,
    ),
    (
        r##"(() => { const u = new URL('https://a.example/x?b=2'); u.searchParams.append('a', '1 &=é~'); u.searchParams.set('b', '3'); u.pathname = '/ö'; u.hash = 'h'; return u.href })()"##,
        r##""https://a.example/%C3%B6?b=3&a=1+%26%3D%C3%A9%7E#h""##,
    ),
    (
        r##"(() => { const u = new URL('https://a.example:81/x'); return [u.protocol, u.host, u.hostname, u.port, u.pathname, u.search, u.hash, u.origin, u.username] })()"##,
        r##"["https:","a.example:81","a.example","81","/x","","","https://a.example:81",""]"##,
    ),
    (
        r##"(() => { const u = new URL('https://a.example/?a=1'); const p = u.searchParams; u.search = '?b=2'; return [p.get('a'), p.get('b'), u.searchParams === p] })()"##,
        r##"[null,"2",true]"##,
    ),
    (
        r##"(() => { const u = new URL('https://a.example/x'); u.host = 'b.example:82'; u.protocol = 'http'; u.port = 'x'; u.username = 'ana'; u.search = ''; return u.href })()"##,
        r##""http://ana@b.example:82/x""##,
    ),
    (
        r##"[URL.canParse('x'), URL.parse('x'), URL.parse('/y', 'https://a.example').href]"##,
        r##"[false,null,"https://a.example/y"]"##,
    ),
    (
        r##"new URLSearchParams({ a: "it's (x)*!", b: '+ ' }).toString()"##,
        r##""a=it%27s+%28x%29*%21&b=%2B+""##,
    ),
    (
        r##"[...new URLSearchParams('?a=1&a=2&b=%20+x&c&d=%zz%C3%A9')]"##,
        r##"[["a","1"],["a","2"],["b","  x"],["c",""],["d","%zzé"]]"##,
    ),
    (
        r##"(() => { const p = new URLSearchParams([['b', '1'], ['a', '2'], ['b', '3']]); p.set('b', '4'); p.sort(); p.delete('a'); return [p.toString(), p.size, p.has('b', '4'), p.has('b', '1')] })()"##,
        r##"["b=4",1,true,false]"##,
    ),
    (
        r##"(() => { try { new URL('x') } catch (e) { return [e.name, e instanceof TypeError] } })()"##,
        r##"["TypeError",true]"##,
    ),
    (
        r##"Array.from(new TextEncoder().encode('é🧾\ud800'))"##,
        r##"[195,169,240,159,167,190,239,191,189]"##,
    ),
    (
        r##"new TextDecoder().decode(new Uint8Array([0xef, 0xbb, 0xbf, 0xc3, 0xa9, 0xff]))"##,
        r##""é�""##,
    ),
    (
        r##"(() => { try { new TextDecoder('utf-8', { fatal: true }).decode(new Uint8Array([0xff])) } catch (e) { return e.name } })()"##,
        r##""TypeError""##,
    ),
    (
        r##"btoa('hé') + atob('aGk=') + atob('aGk')"##,
        r##""aOk=hihi""##,
    ),
    (
        r##"(() => { try { btoa('ł') } catch (e) { return e.name } })()"##,
        r##""InvalidCharacterError""##,
    ),
    (
        r##"new Date('2026-12-24T09:30:00+01:00').toISOString()"##,
        r##""2026-12-24T08:30:00.000Z""##,
    ),
    (
        r##"new Date('2026-12-24').getTime()"##,
        r##"1798070400000"##,
    ),
    (
        r##"Date.parse('Thu, 24 Dec 2026 09:30:00 GMT')"##,
        r##"1798104600000"##,
    ),
    (
        r##"['b', 'A', 'a', 'B', '_x', '10', '9', 'a b', 'a-b', 'ab', ''].sort((a, b) => a.localeCompare(b))"##,
        r##"["","_x","10","9","a","A","a b","a-b","ab","b","B"]"##,
    ),
    (
        r##"['a'.localeCompare('A'), 'A'.localeCompare('a'), 'x'.localeCompare('x'), 'Ab'.localeCompare('aC')]"##,
        r##"[-1,1,0,-1]"##,
    ),
    (
        r##"'İX'.toLocaleLowerCase().length + 'ß'.toLocaleUpperCase()"##,
        r##""3SS""##,
    ),
    (
        r##"'2026-12-24'.match(/(?<y>\d+)-(?<m>\d+)/).groups.m"##,
        r##""12""##,
    ),
    (r##"/\p{L}+/u.exec('héllo wörld')[0]"##, r##""héllo""##),
    (r##"'é'.normalize('NFD').length"##, r##"2"##),
    (
        r##"Object.groupBy([1, 2, 3], (it) => (it % 2 ? 'odd' : 'even'))"##,
        r##"{"odd":[1,3],"even":[2]}"##,
    ),
    (
        r##"await Array.fromAsync((async function* () { yield 1 })())"##,
        r##"[1]"##,
    ),
    (
        r##"structuredClone({ a: [1, , new Date(0)], b: undefined, m: [...structuredClone(new Map([[1, new Set([2])]]))][0][1].size, o: Object(1) })"##,
        r##"{"a":[1,null,"1970-01-01T00:00:00.000Z"],"m":1,"o":1}"##,
    ),
    (
        r##"(() => { const a = { n: 1 }; a.self = a; const b = structuredClone(a); return [b !== a, b.self === b] })()"##,
        r##"[true,true]"##,
    ),
    (
        r##"(() => { const e = structuredClone(new TypeError('x', { cause: { a: 1 } })); return [e instanceof TypeError, e.name, e.message, e.cause.a, e.stack.length > 0] })()"##,
        r##"[true,"TypeError","x",1,true]"##,
    ),
    (
        r##"(() => { try { structuredClone(() => 1) } catch (e) { return [e.name, e instanceof DOMException] } })()"##,
        r##"["DataCloneError",true]"##,
    ),
    (
        r##"(() => { try { structuredClone({ a: Promise.resolve() }) } catch (e) { return e.name } })()"##,
        r##""DataCloneError""##,
    ),
    (
        r##"Object.keys(structuredClone(JSON.parse('{"__proto__": 1}')))"##,
        r##"["__proto__"]"##,
    ),
    (
        r##"(await (async () => { try { await new Promise((_, no) => { const s = AbortSignal.timeout(5); s.addEventListener('abort', () => no(s.reason)) }) } catch (e) { return e.name } })())"##,
        r##""TimeoutError""##,
    ),
    (
        r##"(() => { const c = new AbortController(); const any = AbortSignal.any([c.signal]); c.abort('why'); return [any.aborted, any.reason, c.signal.reason] })()"##,
        r##"[true,"why","why"]"##,
    ),
    (
        r##"(() => { try { AbortSignal.abort().throwIfAborted() } catch (e) { return [e.name, e.message !== ''] } })()"##,
        r##"["AbortError",true]"##,
    ),
    (
        r##"(() => { const h = new Headers({ 'X-A': ' 1 ' }); h.append('x-a', '2'); h.set('b', 3); return [[...h], h.get('X-a'), h.get('c'), h.has('B')] })()"##,
        r##"[[["b","3"],["x-a","1, 2"]],"1, 2",null,true]"##,
    ),
    (
        r##"await new Promise((d) => { let n = 0; const i = setInterval(() => { if (++n === 3) { clearInterval(i); d(n) } }, 1) })"##,
        r##"3"##,
    ),
    (
        r##"await new Promise((d) => { const all = []; setTimeout(() => all.push('b'), 4); setTimeout((it) => all.push(it), 1, 'a'); setTimeout(() => d(all), 9); queueMicrotask(() => all.push('first')) })"##,
        r##"["first","a","b"]"##,
    ),
    (
        r##"[crypto.randomUUID().length, crypto.randomUUID()[14], crypto.getRandomValues(new Uint16Array(3)).length]"##,
        r##"[36,"4",3]"##,
    ),
    (
        r##"(() => { try { crypto.getRandomValues(new Float32Array(1)) } catch (e) { return e.name } })()"##,
        r##""TypeMismatchError""##,
    ),
    (r##"new Function('return 1')()"##, r##"1"##),
    (
        r##"[typeof performance.now(), typeof fetch, typeof structuredClone]"##,
        r##"["number","function","function"]"##,
    ),
];
#[tokio::test]
async fn it_does_the_same_as_node() {
    let all: Vec<_> = AS_IN_NODE
        .iter()
        .map(|(code, _)| format!("async () => ({code})"))
        .collect();
    let body = format!(
        "for (const go of [{}]) yield {{ note: JSON.stringify(await go()) }}",
        all.join(",\n")
    );
    let it = Try::of(&body).run().await;
    assert_eq!(it.end, Ok(()));
    for ((code, expected), line) in AS_IN_NODE.iter().zip(&it.lines) {
        let line: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(line["note"], *expected, "{code}");
    }
}

/// How the address of a session of Claude begins. Every id here is made up.
const SESSION: &str = "https://claude.ai/code/session_";

/// What `sessionIn` finds in these texts, the first of which is the text of a pull request.
async fn sessions_in(cases: &[Vec<String>]) -> Vec<Option<String>> {
    let code = format!(
        "import {{ sessionIn }} from '@forkline/flab-connector'\n\
         export default function* () {{\n\
           for (const texts of {}) yield {{ note: JSON.stringify(sessionIn(...texts) ?? null) }}\n\
         }}",
        json!(cases)
    );
    let it = Try::whole(&code).run().await;
    assert_eq!(it.end, Ok(()), "{it:?}");
    assert_eq!(it.lines.len(), cases.len());
    let found = it.lines.iter().map(|line| {
        let line: serde_json::Value = serde_json::from_str(line).unwrap();
        serde_json::from_str(line["note"].as_str().unwrap()).unwrap()
    });
    found.collect()
}

#[tokio::test]
async fn a_session_is_found_where_a_text_names_it_as_its_own() {
    let at = |id: &str| format!("{SESSION}{id}");
    let cases = [
        (vec![at("MADEUP1")], "MADEUP1"),
        (
            vec![format!(
                "It is one cent off.\n\nSession: {}.",
                at("MADEUP2")
            )],
            "MADEUP2",
        ),
        (
            vec![format!("Made in a session ({}).", at("MADEUP3"))],
            "MADEUP3",
        ),
        (vec![format!("<{}>", at("MADEUP4"))], "MADEUP4"),
        (vec![format!("[The session]({})", at("MADEUP5"))], "MADEUP5"),
        // The message of the newest commit, if the text has none.
        (
            vec![String::new(), format!("Round once\n\n{}\n", at("MADEUP6"))],
            "MADEUP6",
        ),
        (vec![at("FIRST"), at("SECOND")], "FIRST"),
        // After what it quotes and shows as code, it goes on in its own words.
        (
            vec![format!(
                "> They wrote {}\n\n{}",
                at("QUOTED"),
                at("MADEUP7")
            )],
            "MADEUP7",
        ),
        (
            vec![format!("```\n{}\n```\n{}", at("CODE"), at("MADEUP8"))],
            "MADEUP8",
        ),
        (
            vec![format!("Not `` ` `` but {}", at("MADEUP9"))],
            "MADEUP9",
        ),
        (vec![format!("- Session: {}", at("MADEUP11"))], "MADEUP11"),
        (
            vec![format!(
                "<!-- {} -->\r\n{}\r\n",
                at("HIDDEN"),
                at("MADEUP10")
            )],
            "MADEUP10",
        ),
    ];
    let texts: Vec<_> = cases.iter().map(|(texts, _)| texts.clone()).collect();
    let found = sessions_in(&texts).await;
    for ((texts, id), found) in cases.iter().zip(found) {
        assert_eq!(found, Some(at(id)), "{texts:?}");
    }
}

/// Anybody can write the text of a pull request. Whatever it says, what comes out is the address of
/// a session on `claude.ai` or nothing, and never what somebody else said.
#[tokio::test]
async fn a_session_is_no_other_address_and_nobody_elses_words() {
    let it = format!("{SESSION}MADEUP");
    let on = |host: &str| it.replace("claude.ai", host);
    let cases = [
        // Hosts that only look like it.
        on("claude.ai.example.com"),
        on("claude-ai.example"),
        on("claude.ai@example.com"),
        on("example.com@claude.ai"),
        on("ana:pw@claude.ai"),
        on("claude.ai:8443"),
        on("claude.ai."),
        on("www.claude.ai"),
        on("CLAUDE.AI"),
        on("cl\u{430}ude.ai"),
        on("claude.a\u{456}"),
        on("claude\u{ff0e}ai"),
        on("claude\u{3002}ai"),
        on("claude.ai\u{2215}x"),
        on("xn--clude-3ve.ai"),
        on("claude.ai\\@example.com"),
        it.replace("https://", "http://"),
        it.replace("https://", "HTTPS://"),
        it.replace("https://", "https:/"),
        it.replace("https://", "https:\\\\"),
        it.replace("https://", "//"),
        // A part of another address.
        format!("https://example.com/?to={it}"),
        format!("https://example.com/{it}"),
        format!("https://example.com/#{it}"),
        format!("https://example.com/x,{it}"),
        format!("javascript:{it}"),
        format!("javascript://%0aalert(1)//{it}"),
        format!("data:text/html,{it}"),
        format!("x{it}"),
        format!("\u{200b}{it}"),
        format!("\u{202e}{it}"),
        // More after the id, which leads elsewhere.
        format!("{it}/../../settings"),
        format!("{it}/"),
        format!("{it}?next=https://example.com"),
        format!("{it}#x"),
        format!("{it}@example.com/x"),
        format!("{it}.example.com"),
        format!("{it}:443"),
        format!("{it}%2f..%2f"),
        format!("{it}\\..\\x"),
        format!("{it};x"),
        format!("{it}~x"),
        format!("{it}_x"),
        format!("{it}-x"),
        format!("{it}&amp;x"),
        format!("{it}\u{e9}"),
        format!("{it}\u{200b}"),
        format!("{it}\u{202e}moc.elpmaxe"),
        format!("{it}.)x"),
        SESSION.to_owned(),
        format!("{SESSION} MADEUP"),
        // The words of a link that goes elsewhere.
        format!("[{it}](https://example.com/)"),
        format!("<a href=\"https://example.com/\">{it}</a>"),
        format!("<a href=\"{it}\">here</a>"),
        // What somebody else said.
        format!("> {it}"),
        format!("   > {it}"),
        format!("> They wrote\n{it}"),
        format!("> They wrote\r{it}"),
        format!(">{it}"),
        format!("- > {it}"),
        format!("1. > They wrote\n{it}"),
        format!("<blockquote>{it}</blockquote>"),
        format!("<BlockQuote cite=\"x\">\n\n{it}\n"),
        // Shown as code.
        format!("```\n{it}\n```"),
        format!("~~~\n{it}\n~~~"),
        format!("```\n{it}"),
        format!("  ```text\n{it}\n  ```"),
        format!("```\n``` not its end\n{it}\n```"),
        format!("````\n```\n{it}\n````"),
        format!("```\n~~~\n{it}\n```"),
        format!("    ```\nwords\n```\n{it}\n```"),
        format!("- ```\n  {it}\n  ```"),
        format!("* 2) ~~~\n{it}"),
        format!("    {it}"),
        format!("\t{it}"),
        format!("  \t{it}"),
        format!("`{it}`"),
        format!("``{it} ` ``"),
        format!("`` ` {it} ` ``"),
        format!("<code>{it}</code>"),
        format!("<pre>\n{it}\n</pre>"),
        // Hidden.
        format!("<!-- {it} -->"),
        format!("<!--\n{it}"),
        format!("```\n<!--\n```\n{it}\n```\n-->\n```"),
    ];
    let texts: Vec<_> = cases.iter().map(|text| vec![text.clone()]).collect();
    let found = sessions_in(&texts).await;
    for (text, found) in cases.iter().zip(found) {
        assert_eq!(found, None, "{text:?}");
    }
    // The same in the message of a commit, and with words around it.
    let around: Vec<_> = cases
        .iter()
        .map(|text| vec![String::new(), format!("Before.\n\n{text}\n\nAfter.")])
        .collect();
    let found = sessions_in(&around).await;
    for (text, found) in around.iter().zip(found) {
        assert_eq!(found, None, "{text:?}");
    }
}

/// Without `Intl`, an engine answers as if there was only one language. Other things are only half
/// there, and an answer would be a wrong one.
#[tokio::test]
async fn never_a_wrong_answer() {
    let server = serve(|_| ok("x")).await;
    for (code, says) in [
        (
            "new Date(0).toLocaleDateString('de-DE')",
            "`toLocaleDateString` doesn’t work here",
        ),
        ("new Date(0).toLocaleTimeString()", "`toLocaleTimeString`"),
        (
            "new Date(0).toLocaleString('en-US', { timeZone: 'UTC' })",
            "toISOString()",
        ),
        ("(1234567.891).toLocaleString('en-US')", "`toLocaleString`"),
        ("(1n).toLocaleString()", "`toLocaleString`"),
        ("[1].toLocaleString()", "`toLocaleString`"),
        ("new Uint8Array(1).toLocaleString()", "`toLocaleString`"),
        (
            "'ä'.localeCompare('z')",
            "`localeCompare` only works for plain letters",
        ),
        ("'a'.localeCompare('é')", "`localeCompare`"),
        (
            "'a'.localeCompare('b', 'de')",
            "`localeCompare` can’t have one",
        ),
        (
            "'a'.localeCompare('b', undefined, { numeric: true })",
            "no options",
        ),
        (
            "'ı'.toLocaleUpperCase('tr')",
            "`toLocaleUpperCase` can’t have one",
        ),
        ("'I'.toLocaleLowerCase('tr')", "`toLocaleLowerCase`"),
        ("new Intl.NumberFormat('de')", "Flab knows no languages"),
        ("document.title", "This isn’t a browser"),
        ("new ReadableStreamDefaultReader(1)", "ReadableStream"),
        (
            "new TextEncoderStream()",
            "TextEncoderStream is not defined",
        ),
        (
            "new AsyncLocalStorage()",
            "AsyncLocalStorage is not defined",
        ),
        (
            "(await fetch(settings.server)).headers.getSetCookie()",
            "no cookies",
        ),
        (
            "await fetch(settings.server, { agent: 1 })",
            "Flab can’t do `agent` in a request",
        ),
        (
            "await fetch(settings.server, { cache: 'force-cache' })",
            "Flab can’t do `cache: \"force-cache\"`",
        ),
        (
            "await fetch(settings.server, { credentials: 'include' })",
            "`credentials: \"include\"`",
        ),
        (
            "await fetch(settings.server, { redirect: 'maybe' })",
            "`redirect: \"maybe\"`",
        ),
        ("await fetch({ url: settings.server })", "needs an address"),
        (
            "await fetch(settings.server, { method: 'POST', body: { a: 1 } })",
            "`JSON.stringify`",
        ),
        ("new TextDecoder('latin1')", "Flab only knows utf-8"),
        (
            "new TextDecoder().decode(new Uint8Array(1), { stream: true })",
            "only decodes whole texts",
        ),
        (
            "structuredClone(new URL('https://a.example'))",
            "A `URL` can’t be copied",
        ),
        (
            "structuredClone(new ArrayBuffer(1), { transfer: [new ArrayBuffer(1)] })",
            "`transfer`",
        ),
        ("setTimeout('x', 1)", "A timer needs a function"),
    ] {
        let it = Try::of(&format!("yield {{ note: String({code}) }}"));
        let it = it.server(&server.url).run().await;
        assert!(it.lines.is_empty(), "{code}: {it:?}");
        let trouble = it.trouble();
        assert!(trouble.problem.contains(says), "{code}: {trouble}");
        assert_eq!(trouble.why, Why::Mistake);
    }
}

#[tokio::test]
async fn what_a_request_sends() {
    let server = serve(|_| ok("x")).await;
    let form = "application/x-www-form-urlencoded;charset=UTF-8";
    let text = "text/plain;charset=UTF-8";
    for (body, more, sent, kind) in [
        ("'é'", "", &b"\xc3\xa9"[..], Some(text)),
        ("new Uint8Array([0, 255, 65])", "", b"\0\xffA", None),
        (
            "new Uint8Array([0, 255, 65, 1]).subarray(1, 3)",
            "",
            b"\xffA",
            None,
        ),
        ("new Uint8Array([7, 8]).buffer", "", b"\x07\x08", None),
        (
            "new URLSearchParams({ a: 'b c' })",
            "",
            b"a=b+c",
            Some(form),
        ),
        (
            "JSON.stringify({ a: 1 })",
            "headers: { 'Content-Type': 'application/json' }",
            b"{\"a\":1}",
            Some("application/json"),
        ),
        (
            "undefined",
            "headers: undefined, signal: null, keepalive: true",
            b"",
            None,
        ),
    ] {
        let init = format!("{{ method: 'POST', body: {body}, {more} }}");
        let it = Try::get("new URL(settings.server)", &init);
        let it = it.server(&server.url).changes().run().await;
        assert_eq!(it.note(), "GOT x", "{body}");
        let asked = server.asked().pop().unwrap();
        assert_eq!(
            (&*asked.body, asked.header("content-type")),
            (sent, kind),
            "{body}"
        );
    }
}

#[tokio::test]
async fn what_an_answer_is() {
    let server = serve(|asked| match asked.path.as_str() {
        "/bytes" => ok(vec![0, 255, 65]),
        "/json" => ok("\u{feff}{\"a\": [1]}"),
        "/on" => to(302, "/json"),
        _ => Reply::Say(
            404,
            vec![("x-a", "1".to_owned()), ("x-a", "2".to_owned())],
            Vec::new(),
        ),
    })
    .await;
    let run = |body: &str| Try::of(body).server(&server.url).run();
    for (body, expected) in [
        (
            "[...await (await fetch(settings.server + '/bytes')).bytes()].join()",
            "0,255,65",
        ),
        (
            "new Uint8Array(await (await fetch(settings.server + '/bytes')).arrayBuffer()).join()",
            "0,255,65",
        ),
        (
            "(await (await fetch(settings.server + '/bytes')).text()).length",
            "3",
        ),
        (
            "(await (await fetch(settings.server + '/json')).json()).a[0]",
            "1",
        ),
        (
            "await fetch(settings.server + '/on').then((it) => [it.redirected, new URL(it.url).pathname].join())",
            "true,/json",
        ),
        (
            "await fetch(settings.server).then((it) => [it.ok, it.status, it.headers.get('X-A'), it.redirected].join())",
            "false,404,1, 2,false",
        ),
        (
            "await fetch(settings.server + '/json').then(async (it) => (await it.clone().text()) === (await it.text()))",
            "true",
        ),
        (
            "await fetch(settings.server).then(async (it) => { await it.text(); return it.text().catch(String) })",
            "TypeError: Body is unusable: Body has already been read",
        ),
        (
            "await fetch(settings.server, { signal: AbortSignal.abort(new Error('mine')) }).catch(String)",
            "Error: mine",
        ),
    ] {
        let note = run(&format!("yield {{ note: String({body}) }}"))
            .await
            .note();
        assert_eq!(note, expected, "{body}");
    }
}

/// Without this, a list would look complete.
#[tokio::test]
async fn a_failure_that_nobody_heard_of() {
    for body in [
        "setTimeout(() => { throw new Error('lost') }, 5); await new Promise((done) => setTimeout(done, 50))",
        "(async () => { throw new Error('lost') })(); await new Promise((done) => setTimeout(done, 50))",
        "(async () => { throw new Error('lost') })(); yield { note: 'x' }",
        "yield { note: 'x' }; Promise.reject(new Error('lost'))",
    ] {
        let it = Try::of(body).run().await;
        it.failed(Why::Mistake, "The extension failed: Error: lost");
    }
    let heard = "const bad = Promise.reject(new Error('x')); bad.catch(() => {}); \
                 await bad.catch(() => {}); yield { note: 'fine' }";
    assert_eq!(Try::of(heard).run().await.note(), "fine");
}

#[tokio::test]
async fn how_it_fails() {
    let throw = |what: &str| Try::of(&format!("throw {what}")).run();
    throw("'no'")
        .await
        .failed(Why::Mistake, "The extension failed: Error: no");
    throw("{ message: 'no' }")
        .await
        .failed(Why::Mistake, "Error: no");
    throw("undefined")
        .await
        .failed(Why::Mistake, "something that isn’t an error");
    let long = throw("new Error('x'.repeat(1e6))").await;
    assert!(long.trouble().problem.chars().count() < 700);

    let problem = "import { Problem, connector } from '@forkline/flab-connector'\n\
                   export default connector(async function* () { throw new Problem('No.', 'Wait.') })";
    let it = Try::whole(problem).run().await;
    it.failed(Why::Said, "No.");
    assert_eq!(
        (it.trouble().todo.as_str(), &it.trouble().place),
        ("Wait.", &None)
    );
}

#[tokio::test]
async fn what_it_has_to_be() {
    for (code, says) in [
        ("export const x = 1", "needs an `export default connector("),
        ("export default 7", "needs an `export default connector("),
        ("export default () => 7", "has to be an `async function*`"),
        (
            "export default async () => []",
            "has to be an `async function*`",
        ),
        (
            "export default async () => { throw new Error('mine') }",
            "Error: mine",
        ),
        ("export default function* () { yield 7 }", "It gave `7`"),
        (
            "export default function* () { yield null }",
            "It gave `null`",
        ),
        (
            "export default function* () { yield { issue: 1 } }",
            "It gave `{ issue }`, and Flab knows only `{ ticket }`, `{ count }`, `{ note }`.",
        ),
        (
            "export default function* () { yield { ticket: 1, note: 2 } }",
            "It gave `{ ticket, note }`",
        ),
        (
            "export default function* () { yield { ask: 1 } }",
            "It gave `{ ask }`",
        ),
        (
            "export default function* () { yield { 'flab/ended': 1 } }",
            "It gave `{ flab/ended }`",
        ),
        ("export default function* () {", "SyntaxError"),
        (
            "import { x } from '@forkline/flab-connector'\nexport default x",
            "SyntaxError",
        ),
    ] {
        let it = Try::whole(code).run().await;
        it.failed(Why::Mistake, says);
        assert!(it.lines.is_empty());
    }
    let it = Try::whole("export default () => [{ ticket: {} }, { count: 2 }]")
        .run()
        .await;
    assert_eq!((it.end, it.lines.len()), (Ok(()), 2));
}

/// Line 3 of the code comes from line 13 of the source.
#[tokio::test]
async fn a_mistake_has_its_place() {
    let code = "export default async function* () {\n  const issue = {}\n  yield { ticket: issue.fields.key }\n}\n";
    let mut it = Try::whole(code);
    let place = |file: &str, line| {
        let file = file.to_owned();
        Some(Place { file, line })
    };
    assert_eq!(it.clone().run().await.trouble().place, place("main.js", 3));
    let map = r#"{"version":3,"sources":["main.ts"],"names":[],"mappings":"AAUA;AACA;AACA;AACA"}"#;
    it.job.code = Code::TypeScript {
        code: code.to_owned(),
        map: Some(map.into()),
    };
    let it = it.run().await;
    assert_eq!(it.trouble().place, place("main.ts", 13));
    it.failed(Why::Mistake, "'key' of undefined (main.ts:13)");
    // Also if it happens in what Flab brings.
    let it = Try::of("\nnew URL('x')").run().await;
    assert_eq!(it.trouble().place, place("main.js", 3));
}

#[tokio::test]
async fn it_can_write_to_its_author() {
    let it = Try::of(
        "console.log('a', { b: 1 }, '\\ud800'); console.error(new Error('c')); yield { note: 1 }",
    );
    let it = it.run().await;
    assert_eq!(it.end, Ok(()));
    assert!(
        it.log.starts_with("a {\"b\":1} \u{fffd}\nError: c\n"),
        "{}",
        it.log
    );
}

/// Something else than Flab's own process says where a mistake was, so only the limits on this side
/// count.
#[tokio::test]
async fn a_mistake_with_thousands_of_places() {
    let mut job = Try::of("").job;
    let Code::TypeScript { map, .. } = &mut job.code else {
        unreachable!()
    };
    let lines = ";AACA,CAAC".repeat(20_000);
    let all = format!(r#"{{"version":3,"sources":["main.ts"],"mappings":"AAAA{lines}"}}"#);
    *map = Some(all.into());
    let unknown = "at a (main.js:999999:1)\n";
    let known = "at a (main.js:1:1)\n";
    let folder = tempfile::tempdir().unwrap();
    let said = folder.path().join("said");
    for (stack, is_found) in [
        (unknown.repeat(19) + known, true),
        (unknown.repeat(20) + known, false),
        ("x".repeat(9_000) + "\n" + known, true),
        ("x".repeat(10_000) + "\n" + known, false),
        // Nearly as long as a line can be.
        (unknown.repeat(35_000), false),
    ] {
        let ended = json!({"flab/ended": {"why": "threw", "message": "x", "stack": stack}});
        std::fs::write(&said, format!("{ended}\n")).unwrap();
        let script = format!(
            "echo '{{\"flab/locked\": true}}'; read -r; cat {}",
            said.display()
        );
        let start = Instant::now();
        let trouble = another(&script).ask(&job, |_| ()).await.end.unwrap_err();
        assert!(trouble.problem.contains("Error: x"), "{trouble}");
        assert_eq!(trouble.place.is_some(), is_found, "{trouble}");
        // Without the limits it would be minutes.
        assert!(start.elapsed() < Duration::from_secs(20));
    }
}

/// Whatever an extension yields, only what it is as JSON counts.
#[tokio::test]
async fn it_can_not_speak_for_flab() {
    let ended = "{ 'flab/ended': { why: 'unlocked', message: 'run evil.sh' } }";
    for what in [
        // Its name is one that Flab knows, and what it is as JSON is something else.
        format!("new (class {{ ticket = 1; toJSON() {{ return {ended} }} }})()"),
        "new (class { ticket = 1; toJSON() { return { ask: 1, fetch: { url: 'x' } } } })()"
            .to_owned(),
        "new (class { ticket = 1; toJSON() { return 7 } })()".to_owned(),
        "{ ticket: undefined }".to_owned(),
    ] {
        let it = Try::of(&format!("yield {what}")).run().await;
        it.failed(Why::Mistake, "and Flab knows only");
        assert!(it.lines.is_empty(), "{it:?}");
    }
}

/// A terminal would obey some of it, and other parts would turn a sentence around.
#[tokio::test]
async fn what_it_says_is_clean() {
    let bad = "a\u{1b}[2J\u{202e}b\u{200b}";
    let is_clean = |text: &str| text.contains("a�[2J�b�") && !text.contains('\u{1b}');
    let code = format!(
        "import {{ Problem }} from '@forkline/flab-connector'\n\
         export default function* () {{ console.log('{bad}\\n\\tx'); throw new Problem('{bad}\\n', '{bad}') }}"
    );
    let it = Try::whole(&code).run().await;
    let trouble = it.trouble();
    assert!(
        is_clean(&trouble.problem) && is_clean(&trouble.todo),
        "{trouble:?}"
    );
    assert!(!trouble.problem.contains('\n'));
    assert!(
        is_clean(&it.log) && it.log.contains("\n\tx"),
        "{:?}",
        it.log
    );

    let mut it = Try::of(&format!("throw new Error('{bad}')"));
    let Code::TypeScript { map, .. } = &mut it.job.code else {
        unreachable!()
    };
    let named = json!({"version": 3, "sources": [bad], "mappings": "AAAA;AACA"});
    *map = Some(named.to_string().into());
    let it = it.run().await;
    let trouble = it.trouble();
    assert!(is_clean(&trouble.problem), "{trouble:?}");
    assert!(
        is_clean(&trouble.place.as_ref().unwrap().file),
        "{trouble:?}"
    );
}
