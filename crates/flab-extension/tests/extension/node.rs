//! The parts of Node and of browsers that an extension can use. Each gives what Node 26 gives, also
//! for wrong input, and what isn't there is an error that names it.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde_json::Value;

use crate::fake::{Try, ok, serve};

/// The cases, and what Node gives for them. See `node/expect.mjs`.
const EXPECTED: &str = include_str!("node/expected.json");
const KEYS: &str = include_str!("node/published-keys.json");

/// What a case can use besides what an extension has anyway.
fn prelude() -> String {
    format!(
        "const KEYS = {KEYS}
         const createJwk = () => KEYS.jwk
         const bad = async (run) => {{
           try {{ await run(); return 'no error' }} catch (error) {{ return error.name }}
         }}
         const coded = async (run) => {{
           try {{ await run(); return 'no error' }} catch (error) {{
             return error.name + (typeof error.code === 'string' ? ` ${{error.code}}` : '')
           }}
         }}
"
    )
}

async fn as_in_node(group: &str) {
    let all: BTreeMap<String, Vec<(String, String)>> = serde_json::from_str(EXPECTED).unwrap();
    let cases = &all[group];
    let mut code = prelude() + "export default async function* () {\n";
    for (case, _) in cases {
        writeln!(code, "yield {{ note: JSON.stringify({case}) }}").unwrap();
    }
    code += "}\n";
    let it = Try::whole(&code).run().await;
    assert_eq!(it.end, Ok(()), "{:?}", it.lines.len());
    assert_eq!(it.lines.len(), cases.len());
    for (line, (case, expected)) in it.lines.iter().zip(cases) {
        let line: Value = serde_json::from_str(line).unwrap();
        assert_eq!(line["note"].as_str(), Some(expected.as_str()), "{case}");
    }
}

macro_rules! like_node {
    ($($group:ident),*) => {$(
        #[tokio::test]
        async fn $group() {
            as_in_node(stringify!($group)).await;
        }
    )*};
}
like_node!(
    buffer,
    events,
    util,
    stream,
    web_streams,
    fetch,
    blob,
    url,
    querystring,
    path,
    os,
    process,
    assert,
    crypto,
    webcrypto
);

/// Importing works, and using it says what is missing.
#[tokio::test]
async fn what_is_not_there_is_named() {
    let mut code = String::from(
        "import fs, { readFileSync, promises, constants } from 'node:fs'
         import net from 'net'
         import { request, Agent, METHODS } from 'node:http'
         import { spawn } from 'child_process'
         import { Worker } from 'node:worker_threads'
         import { AsyncLocalStorage } from 'node:async_hooks'
         import { gzipSync } from 'node:zlib'
         import { createCipheriv, generateKeyPairSync, scryptSync } from 'node:crypto'
         import os from 'node:os'
         export default async function* () {
",
    );
    let cases = [
        (
            "readFileSync('/etc/hostname')",
            "`fs.readFileSync`. An extension has no files",
        ),
        ("fs.writeFileSync('x', 'y')", "`fs.writeFileSync`"),
        ("new fs.ReadStream('x')", "`fs.ReadStream`"),
        ("promises.readFile('x')", "`fs/promises.readFile`"),
        ("require('fs').promises.stat('x')", "`fs/promises.stat`"),
        ("constants.F_OK", "`fs.constants.F_OK`"),
        ("(await import('fs/promises')).rm('x')", "`fs/promises.rm`"),
        (
            "new net.Socket()",
            "`net.Socket`. An extension opens no connections",
        ),
        ("net.connect(80)", "Use `fetch`"),
        (
            "request('http://a.example')",
            "`http.request`. An extension has no HTTP of Node. Use `fetch`",
        ),
        ("METHODS.length", "`http.METHODS.length`"),
        (
            "(await import('node:https')).get('https://a.example')",
            "`https.get`",
        ),
        ("(await import('tls')).connect(1)", "`tls.connect`"),
        ("(await import('dns')).lookup('a')", "`dns.lookup`"),
        (
            "spawn('ls')",
            "`child_process.spawn`. An extension starts no programs",
        ),
        (
            "new Worker('x')",
            "`worker_threads.Worker`. An extension has one thread",
        ),
        (
            "new AsyncLocalStorage().run(1, () => 1)",
            "`async_hooks.AsyncLocalStorage.run`. Flab can’t carry",
        ),
        (
            "new AsyncLocalStorage().getStore()",
            "`async_hooks.AsyncLocalStorage.getStore`",
        ),
        ("gzipSync('x')", "`zlib.gzipSync`. Use a package"),
        (
            "createCipheriv('aes-256-cbc', 'k', 'i')",
            "`crypto.createCipheriv`. Flab has hashes",
        ),
        ("generateKeyPairSync('rsa')", "`crypto.generateKeyPairSync`"),
        ("scryptSync('a', 'b', 8)", "`crypto.scryptSync`"),
        ("os.hostname()", "`os.hostname`"),
        ("os.homedir()", "`os.homedir`"),
        (
            "process.exit(0)",
            "`process.exit`. An extension can’t end itself",
        ),
        ("process.kill(1)", "`process.kill`"),
        ("process.memoryUsage()", "`process.memoryUsage`"),
        (
            "(await import('node:util')).parseArgs()",
            "`util.parseArgs`",
        ),
        ("(await import('node:events')).on()", "`events.on`"),
        (
            "(await import('node:path')).win32.join('a')",
            "`path.win32.join`",
        ),
        (
            "new (await import('node:stream/web')).CompressionStream('gzip')",
            "`stream/web.CompressionStream`",
        ),
        ("require('nope')", "Flab has no module `nope`"),
        (
            "require('node:vm').runInNewContext('1')",
            "`vm.runInNewContext`",
        ),
        (
            "new TextDecoderStream()",
            "TextDecoderStream is not defined",
        ),
        ("new XMLHttpRequest()", "XMLHttpRequest is not defined"),
        ("new DOMParser()", "DOMParser is not defined"),
        (
            "await crypto.subtle.generateKey({ name: 'RSA-PSS', modulusLength: 2048, hash: 'SHA-256' }, true, ['sign'])",
            "Flab can’t make RSA keys",
        ),
        (
            "await crypto.subtle.importKey('raw', new Uint8Array(32), 'X25519', true, [])",
            "Flab doesn’t have `X25519`",
        ),
        // Native code that the engine couldn't stop.
        (
            "(await import('node:crypto')).pbkdf2Sync('p', 's', 2_000_000_000, 32, 'sha256')",
            "at most 10 million rounds",
        ),
        (
            "(await import('node:crypto')).pbkdf2Sync('p', 's', 100_000, 4096, 'sha256')",
            "at most 10 million rounds",
        ),
        // What Node compares of these can't be seen here.
        (
            "(await import('node:util')).isDeepStrictEqual(new Request('http://a/'), new Request('http://b/'))",
            "can’t compare two `Request`s",
        ),
        (
            "(await import('node:assert')).deepStrictEqual(new Response('a'), new Response('b'))",
            "can’t compare two `Response`s",
        ),
        (
            "await (async () => { const make = () => crypto.subtle.importKey('raw', new Uint8Array(1), 'PBKDF2', false, ['deriveBits']); \
               return (await import('node:util')).isDeepStrictEqual(await make(), await make()) })()",
            "can’t compare two `CryptoKey`s",
        ),
    ];
    for (case, _) in cases {
        writeln!(
            code,
            "try {{ {case}; yield {{ note: 'it did' }} }} catch (error) {{ yield {{ note: error.message }} }}"
        )
        .unwrap();
    }
    code += "}\n";
    let it = Try::whole(&code).run().await;
    assert_eq!(it.end, Ok(()), "{it:?}");
    assert_eq!(it.lines.len(), cases.len(), "{it:?}");
    for (line, (case, says)) in it.lines.iter().zip(cases) {
        assert!(line.contains(says), "{case}: {line}");
    }
}

/// A global is there from the start, and can be replaced before anybody asks for it.
#[tokio::test]
async fn globals() {
    let it = Try::of(
        "const before = Object.getOwnPropertyDescriptor(globalThis, 'Buffer')
         const late = typeof before.get
         Buffer.from('a')
         const after = typeof Object.getOwnPropertyDescriptor(globalThis, 'Buffer').get
         process = 'mine'
         const names = ['Blob', 'File', 'FormData', 'Request', 'Response', 'Headers', 'ReadableStream',
           'WritableStream', 'TransformStream', 'Event', 'CustomEvent', 'EventTarget']
         yield { note: [late, after, process, ...names.map((name) => typeof globalThis[name])].join() }",
    )
    .run()
    .await;
    let functions = ["function"; 12].join(",");
    assert_eq!(it.note(), format!("function,undefined,mine,{functions}"));
}

#[tokio::test]
async fn bodies_of_a_request() {
    let server = serve(|_| ok("fine")).await;
    let send = |body: &str| {
        let code = format!(
            "await fetch(settings.server, {{ method: 'POST', body: {body} }}); yield {{ note: 'sent' }}"
        );
        Try::of(&code).server(&server.url).changes().run()
    };
    for body in [
        "Buffer.from([0, 255, 65])",
        "new Blob([new Uint8Array([0, 255, 65])], { type: 'a/b' })",
        "new ReadableStream({ start(c) { c.enqueue(new Uint8Array([0, 255])); c.enqueue(new Uint8Array([65])); c.close() } })",
    ] {
        assert_eq!(send(body).await.note(), "sent", "{body}");
    }
    let form = "(() => { const f = new FormData(); f.append('a', 'é'); return f })()";
    assert_eq!(send(form).await.note(), "sent");
    let request = "const r = new Request(settings.server + '/r', { method: 'PUT', body: 'x', headers: { 'x-a': '1' } })
                   const answer = await fetch(r)
                   await fetch(settings.server + '/s', new Request(r.url, { method: 'PUT', body: 'y' }))
                   yield { note: [await answer.text(), answer.url.endsWith('/r')].join() }";
    let it = Try::of(request).server(&server.url).changes().run().await;
    assert_eq!(it.note(), "fine,true");

    let asked = server.asked();
    let bytes: &[u8] = &[0, 255, 65];
    assert_eq!(asked[0].body, bytes);
    assert_eq!(asked[0].header("content-type"), None);
    assert_eq!(asked[1].body, bytes);
    assert_eq!(asked[1].header("content-type"), Some("a/b"));
    assert_eq!(asked[2].body, bytes);
    let type_ = asked[3].header("content-type").unwrap();
    let mark = type_
        .strip_prefix("multipart/form-data; boundary=")
        .unwrap();
    let expected = format!(
        "--{mark}\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\né\r\n--{mark}--\r\n"
    );
    assert_eq!(String::from_utf8_lossy(&asked[3].body), expected);
    assert_eq!(
        (asked[4].method.as_str(), asked[4].body.as_slice()),
        ("PUT", &b"x"[..])
    );
    assert_eq!(asked[4].header("x-a"), Some("1"));
    assert_eq!(
        (asked[5].method.as_str(), asked[5].body.as_slice()),
        ("PUT", &b"y"[..])
    );
    assert_eq!(
        asked[4].header("content-type"),
        Some("text/plain;charset=UTF-8")
    );
}

#[tokio::test]
async fn what_packages_ask_about() {
    let server = serve(|_| ok("fine")).await;
    let code = "
        const hooks = await import('node:async_hooks')
        const bound = hooks.AsyncResource.bind(function () { return this }, null, 7)
        // Names that `fetch` doesn't know, and values that say nothing.
        await fetch(settings.server, { apiUrl: 'x', referrer: 'about:client', integrity: '' })
        yield { note: [
          typeof process.getBuiltinModule('node:diagnostics_channel'),
          typeof process.getBuiltinModule('buffer'),
          navigator.userAgent,
          (await import('node:os')).release() === '',
          Number(new hooks.AsyncResource().runInAsyncScope(bound)),
        ].join() }";
    let it = Try::of(code).server(&server.url).run().await;
    assert_eq!(it.note(), "undefined,object,Flab,true,7");
}
