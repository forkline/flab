# 52. How much of npm works with the parts of Node in the engine?

24 December 2026 · For [0072](../decisions/0072-what-an-extension-is-made-of.md)

## Question

[Experiment 51](0051-npm-packages-in-extensions.md) found that 41 of 70 packages work in QuickJS, and 59 with help. The help was JavaScript in front of each bundle. Lab now has most of it in its engine. How many work now, and what does it cost an extension that uses none of it?

## The mark of experiment 51

**Experiment 51 wrote down when we would advise against QuickJS as the only engine:** fewer than 20 of the 30 clients work with help, and Deno runs at least 6 more. With Lab's engine, **20 work, and Deno ran all 30.** That is the least that the mark allows: one client less would miss it. The first run of this experiment had 18, and missed it. Two more work since Lab leaves out a header that says what Lab says itself ([0075](../decisions/0075-where-typescript-runs.md#which-servers)). Deno's 30 needed it to read the environment, the system and its own folder. Allowed only the server, it ran 13.

The owner decided for TypeScript in QuickJS before experiment 51 was finished, and that decision stands. What doesn't work there has other ways: an extension compiled to WebAssembly, or a program in `runs` ([0072](../decisions/0072-what-an-extension-is-made-of.md)).

**What would bring more clients,** as far as their first error says: `DOMParser` (`client-s3`), `XMLHttpRequest` (`asana`), `WeakRef`, `FinalizationRegistry` and `Atomics`, which Lab left out for safety (`discordjs`), a larger limit for code (`datadog`), and sockets or Node's `http`, which would change what an extension can do.

## Setup

The same 70 packages in the same versions, the same small programs, the same fake servers and the same rule: **a package works if what it gives, and what arrived at the server, are the same as in Node 26.**

- **The real engine:** `lab-extension` with its locked process, its requests and its own limits, with more time, because the computer was busy (load 40 to 100).
- **Bundled as Lab's builder has to do it:** rolldown 1.6.0 for the browser, with the conditions `worker` and `browser`, `process.env.NODE_ENV` set to `production`, and the modules of Node left as imports. No layer in front, and no stand-in for a missing package.
- Node gave the same results as in experiment 51.

## Result

| Works | QuickJS before (51) | With help (51) | Lab's engine now | Node |
| --- | --- | --- | --- | --- |
| 40 libraries | 29 | 35 | 35 | 40 |
| 30 clients | 12 | 24 | 20 | 30 |
| Wrong without a word | 0 | 0 | 0 | – |

The 35 libraries are the same as with help. **The four clients less than with help are not about Node,** but about what the engine is or doesn't have: parts left out, the limit for code, the headers that Lab sets, and `DOMParser` and `XMLHttpRequest`.

## What doesn't work

| Why | Packages |
| --- | --- |
| Sockets or Node's own `http` | `undici`, `node-fetch`, `@sentry/node`, `@kubernetes/client-node`, `pg`, `redis`, `googleapis` |
| No `DOMParser`, which experiment 51 advised to add later | `@aws-sdk/client-s3` |
| Code larger than 16 MB | `@datadog/datadog-api-client` (26 MB, and 13 MB minified, which then sets `accept-encoding`, a header that Lab sets), `googleapis` (29 MB) |
| Parts of the engine that Lab left out ([0075](../decisions/0075-where-typescript-runs.md)) | `@discordjs/rest` reads `WeakRef`, `FinalizationRegistry` and `Atomics` while it loads |
| **The engine refuses the bundle** with a `SyntaxError`, on a line that Node accepts | `jsdom`, `dompurify` (with `jsdom`). Not reduced to a small example. |
| No RSA keys can be made | `jose` (its small program makes one) |
| What experiment 51 advised to add later | `asana` (`XMLHttpRequest`) |
| Its build for browsers has no `StorageSharedKeyCredential` | `@azure/storage-blob` |

## Found while doing it

- **Packages put their own names into a request,** such as `apiUrl`, `errorPolicy` or `requestTimer`. Lab refused every name that it didn't know, and 4 clients failed. It now does what Node does, and refuses only what would change the request.
- **`process.getBuiltinModule` has to give `undefined`** for what Lab doesn't have. `graphql` asks for `diagnostics_channel` this way, and goes on without it.
- **AWS and Twilio packages set `host`, `content-length` or `connection`** to what Lab sends anyway. Lab now leaves those out.
- **Some things gave another answer than Node without a word,** though none of the 70 packages ran into them: a `Request` handed on as options lost its body, two errors with different causes counted as equal, `path.format` lost a dot, and a few more. Comparing chosen calls of each module with Node found them. They are fixed or are errors now, and there are tests for them. Comparing further would probably find more.
- **The builder has to set the `worker` condition** (`micromark`), and to leave `require` of a module of Node as it is.

## Start and memory

Measured before the fixes of the last point above. One question to an extension, from the start of its process to its end, with a release build. Medians of 600 starts, load about 95. The memory is the most of the process, median of 40.

| The extension uses | Before | Now | Memory before | Now |
| --- | --- | --- | --- | --- |
| Nothing of this | 4.8 ms | 4.7 ms | 4.3 MB | 4.6 MB |
| `URL`, `TextDecoder` | 5.8 ms | 5.9 ms | 4.4 MB | 4.6 MB |
| `fetch` | 5.7 ms | 6.5 ms | 4.4 MB | 4.6 MB |
| `Buffer` | – | 11.2 ms | | 5.4 MB |
| `node:crypto` | – | 14.2 ms | | 5.6 MB |
| `node:stream` | – | 27.4 ms | | 6.0 MB |
| Web streams | – | 17.5 ms | | 6.2 MB |

- **An extension that uses nothing of it starts as before.** `fetch` is now read when the first request is made, which adds under a millisecond to it.
- The program grew from 2.5 to 3.9 MB, with the JavaScript and `ring`.
- **What is read from text costs time each time.** Lab forbids `unsafe` code, which loading QuickJS's bytecode needs.

## What was taken

| What | From | Why |
| --- | --- | --- |
| `Buffer`, `events`, `stream`, web streams, `Blob`, `FormData`, `url`, `path`, `assert`, `string_decoder` | [Packages from npm](../../vendor/README.md), about 650 KB of JavaScript | Used by many for years |
| `util`, `querystring`, `os`, `process`, `Request`, `Response` | Lab's own | `util` of npm shows a `Map` as `{}`, and `querystring-es3` is old. The rest is small, or has to say only what is true. |
| Hashes, HMAC, PBKDF2, AES-GCM, signatures | [`ring`](https://crates.io/crates/ring) 0.17, which Lab already had for TLS | Maintained, and made to take the same time whatever the key is |
| MD5 | [`md-5`](https://crates.io/crates/md-5) 0.11 | Old protocols ask for it |

**Not LLRT's `llrt_crypto`:** its versions on crates.io need an older `rquickjs`, it needs the async runtime, and its RSA comes from the `rsa` crate, which has an [open advisory about timing](https://rustsec.org/advisories/RUSTSEC-2023-0071.html). The price of `ring` is that it can't make RSA keys.

## Not tested

- One small use of each package, as in experiment 51.
- The start and the memory after the last fixes.
- The tests of the modules compare chosen calls with Node 26, not all of them.
- macOS and other processors.

## Repeat it

As [experiment 51](0051-npm-packages-in-extensions.md#repeat-it). A small program that asks `lab-extension` one question took the place of the experiment's engine. The scripts are not in this repository. The comparisons of the single functions are: `crates/lab-extension/tests/extension/node/`.
