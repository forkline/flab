# 50. Can Lab run connectors in TypeScript itself?

24 December 2026 · `rquickjs` 0.15.0 with QuickJS-NG, `boa_engine` 0.22.0, `ureq` 3.6.0 with rustls, `wasmtime` 52.0.1, Rust 1.100, Linux 6.18 on x86-64, 32 threads · For [0072](../decisions/0072-what-an-extension-is-made-of.md)

## Question

The two connectors of Lab are Bash, and need `jq`, and `curl` or `gh`. [0072](../decisions/0072-what-an-extension-is-made-of.md) proposes TypeScript that Lab runs in a small JavaScript engine of its own, so that nobody has to install anything. Is there an engine that is small, fast and safe enough? Can the real connectors be written for it? And does it keep them away from what they shouldn't reach? And how does WebAssembly compare, for compiled extensions and perhaps for everything?

## Limits

Written down before the first measurement:

| | Limit |
| --- | --- |
| Engine | Open licence, a release in the last 3 months, a repaired hole reaches its Rust library within 30 days |
| Size | 3 MB for the engine, 5 MB for HTTP with TLS |
| Build | 30 s longer, 60 more libraries |
| Writing | The same lines as Bash in every case, with not more lines of code |
| Speed | First ticket after 100 ms, and 500 tickets not slower than Bash |
| Memory | 64 MB for the engine's process |
| A limit is reached | It ends within 1 s, and says which limit |
| Getting out | No request arrives at a server that the connector doesn't name |
| Token | Never in the engine's process, in the output or at another server |
| Packages | 3 of 4 small ones run unchanged |

## Setup

A program outside of this repository, with two processes:

```
 Lab's side                                        the engine's process
 has the token and the network     ◀── asks ────   runs main.ts
 checks each address, sends        ─── answers ─▶  no files, no network, no token
 ends the other one at a limit     ◀── lines ───   memory and time are limited
```

- **They talk over input and output.** `fetch` in the connector is a question to Lab's side. Timers and programs such as `gh` are questions too.
- **The engine's process locks itself** before it gets to see any code of the connector: with seccomp it can only calculate, read and write what is open already, and get memory. It has no environment, and starts in `/`.
- **The library** `@lab/connector` has 60 lines: types, `Problem`, and `each`, which does four things at a time. The functions of the web that connectors expect are 420 lines of TypeScript that Lab adds.
- **rolldown** 1.6.0 removed the types, as Lab does for tools. It came from npm here, and not through `lab-build`, which doesn't know `@lab/connector` yet.
- Servers were fakes on this computer, and `gh` a script. Names such as `api.example` got their address from the test. The computer was busy with other work.

## Which engine

| | QuickJS-NG, with `rquickjs` | Boa |
| --- | --- | --- |
| Licence | MIT | MIT or Unlicense |
| Written in | C | Rust |
| Last releases | 0.15 on 27 November, 0.14 and 0.13 in September | 0.22 in August, 0.21 in October 2025 |
| The program grows by | **1.6 MB** | 11.4 MB, without `Intl` and `Temporal` |
| New libraries for Lab | 3 | 40 |
| 500 tickets read, changed and written, only in the engine | **85 ms** | 945 ms |
| Limit for memory | Yes | None |
| Limit for time | Can be stopped at any moment | Counts the rounds of a loop |

**QuickJS-NG, clearly.** We looked at others and didn't build them: V8 with Deno is far too large, LLRT is QuickJS-NG with much more around it and in beta, and Nova is hardly used.

**But it isn't a wall by itself.** This is the most important result:

- **It is C, and mistakes in its memory are found all the time.** Ten warnings were published between May and July, one of them critical: code in a connector could run anything as you.
- **In December, somebody was broken into like that:** [a service that ran code of its users in QuickJS-NG, in its own process](https://github.com/quickjs-ng/quickjs/issues/2051). Which hole it was, nobody knows. Six had been repaired in the source for five weeks, and no release had them.
- **`rquickjs` 0.15 has these six.** Its copy of the engine is from 23 November, between two releases, although it says 0.18.0. For older versions there is [a warning](https://rustsec.org/advisories/RUSTSEC-2026-0709). It doesn't have what 0.19.0 repaired on 23 December.
- **The project takes no secret reports any more and gives its holes no numbers.** So no tool warns us, and [a long list of open ones](https://github.com/quickjs-ng/quickjs/issues/1917) is public. We didn't check that list.

So a hole in the engine has to be expected. That is why the engine has a process without network, files and token. What an attacker gets there is what the connector had anyway.

## Result

| | Measured | Limit |
| --- | --- | --- |
| The engine | 1.6 MB | 3 MB |
| HTTP with TLS (`ring`) | 2.5 MB | 5 MB |
| The same with `aws-lc-rs` | 4.7 MB | 5 MB |
| Everything together, with the lock | 4.0 MB | 8 MB |
| New libraries for Lab | 17 | 60 |
| A clean build takes longer | 26 s, [see below](#what-lab-grows-by) | 30 s |
| The same lines as Bash | 53 of 53 cases | All |
| First ticket | 5 ms, Bash 32 ms | 100 ms |
| 500 tickets with 310 requests | 0.13 to 0.17 s, Bash 1.1 s | 1.1 s |
| Memory of the engine's process with 500 tickets | 9 MB | 64 MB |
| Tries to get out that arrived somewhere | 0 of 39 | 0 |
| Packages that run | 6 of 6 | 3 of 4 |

With a real server nearly all of the time is waiting for it, so nobody will notice that part of the speed.

### Writing it

**Both connectors exist, whole:** Forgejo with its pages, histories, reviews, checks, notes and problems, and GitHub through `gh`. The 53 cases are those of the tests here and more: broken answers, names that try to break out, 620 tickets, files with a token that others can read. Every line has the same content, and every request to Forgejo and every call of `gh` is the same.

| Lines of code, without comments and empty lines | Bash and jq | TypeScript | Its types |
| --- | --- | --- | --- |
| Forgejo | 199 | 217 | 37 |
| GitHub | 112 | 132 | 40 |

So the limit "not more lines" is missed, although about 35 lines about the token and the server moved from the connector to Lab. In characters, Forgejo is 10% shorter and GitHub 30% longer with its types.

**What is better:**

- One language, and not Bash that starts `jq` that makes addresses for `curl`. No files in between.
- What isn't known is `undefined`, and simply isn't in the line.
- A mistake has a place: ``TypeError: cannot read property 'key' of undefined (main.js:2:41)``.
- The example of 0072 runs as it is written there.

**What was awkward:**

- **"None" and "not known" are easy to mix up.** `answer ?? []` made "no pull requests" out of a history that couldn't be read. The types didn't see it, the comparison with Bash did. It is what an agent will do too.
- The texts have limits in characters, and JavaScript counts differently. Lab cuts them anyway, so a connector shouldn't have to.
- Four requests at a time need a helper, or an author asks a server 100 things at once. Lab lets only four through at a time.
- The place of a mistake is in the built file, and not in `main.ts`. That needs the source map.

### Limits

| What the connector does | Ends after | What Lab says |
| --- | --- | --- |
| A loop that never ends, also one that catches everything, one of promises, and a slow regular expression | 1.0 s, with a limit of 1 s | The connector calculated for too long without a pause, so Lab stopped it. |
| Memory without end: lists, bytes, answers that nobody reads | 0.1 to 0.3 s, at 68 MB | The connector needed more memory than it may have. |
| A promise that never comes | At once | The connector waits for something that never comes. |
| A server that never answers | 3.0 s, with a limit of 3 s | The connector wasn’t ready after 3 seconds, so Lab stopped it. |
| A million lines | 0.05 s | The connector gave more than 10000 lines, so Lab stopped it. |
| An answer of 24 MB | 0.03 s | The answer is larger than 16 MB. |
| A million questions | 0.06 s | The connector asks too much. |

Lab's side needed 5 MB, and up to 24 MB with the last two.

**What went wrong first:**

- Bytes that Lab hands to the engine didn't count for the engine's limit. The process ended without a word. Now they are copied, and count.
- A thread for each question cost Lab 245 MB. Now at most 1,000 can wait.
- A mistake in a timer was lost, and the connector said "done" with no tickets. Now a promise that fails without a listener is a mistake.

A limit of 64 MB is too low for an answer of 10 MB with very many small parts. 128 MB would be better.

### Getting out

| | Who prevents it |
| --- | --- |
| Files, programs, sockets, other processes | The engine has no functions for them, and the lock of the process refuses them. |
| `import` of a file, an address, `node:fs` or `qjs:os` | The engine, because nothing loads modules |
| Another host, port or scheme, `file:`, a number instead of an address, a user in front of the host | Only our code on Lab's side |
| A redirect, also over two steps | Only our code: each step is looked at like a new request |
| A name that means this computer | Only our code: it looks up the name, checks the address, and connects to exactly that one |

**All of the checks are in 120 lines,** and they have to be right. The rules that worked:

- **A server that a person writes into the connection** can be anywhere, also at home or on `localhost`. `http://` works only inside of the person's own network. A name that means this computer without saying so needs `https`.
- **A server that the author fixed in the file** has to be on the internet and `https`. Otherwise an extension could name a host of its author that leads to your router.
- **Addresses that no server has** are always refused, such as 169.254.169.254, where cloud machines keep secrets.
- **A setting that is only a part of an address,** as in `https://{team}.example.com`, can only have letters, digits, dots and dashes. `evil.example/` would become the server otherwise.

This is what stays possible: a connector that names two servers can carry what it reads from one to the other.

### The token

Lab's side reads the file, adds the header, and tells the connector only that there is a token.

- It arrived at its own server, and at no other: not at a second server of the same connector, and not after redirects with 301, 302, 303, 307 and 308.
- A connector can't replace the header, or set `Host` or `Cookie`.
- If the server hangs up, the request isn't repeated.
- If the server sends the token back, Lab replaces it with `•••`. That works only if it is sent back as it is.

**The connector doesn't see the token, but it uses it.** With a token that can write, it could close your tickets. A token that can only read, or a rule that a connector only asks, would prevent that.

### What authors miss

Of 50 small things that we compared with Node 26, 45 were the same: regular expressions with names and `\p{L}`, `Object.groupBy`, `using`, sets, iterators, dates with a zone. We added `URL`, `URLSearchParams`, `Headers`, `Response`, `TextEncoder`, `TextDecoder`, timers, `AbortSignal`, `crypto.randomUUID` and `structuredClone`.

- **`Intl` isn't there, and some functions are wrong without a word.** `toLocaleString('de-DE')` ignores its language and time zone, and `'ä'.localeCompare('z')` is wrong. They should be a mistake. A connector hands over plain dates, so it rarely needs them.
- **Not there:** `Request`, `FormData`, `Blob`, streams, WebSockets, `Buffer`, and everything of Node.
- **Packages:** `zod`, `date-fns`, `yaml`, `marked`, `fast-xml-parser` and `p-limit` were bundled by rolldown and did the same as in Node, after 2 to 11 ms.

## WebAssembly

The same question for compiled extensions, and perhaps for everything. All three have the same Lab's side, so requests, the token and what Lab checks are the same:

- **A** is TypeScript in the engine above.
- **B** is a connector in Rust as a WebAssembly component in Wasmtime 52.0.1. It was the small Tasks connector of 0072.
- **C** is the same QuickJS as in A, built as a component (1.26 MB) and run in the same Wasmtime.

A **compiled copy** is the machine code that Wasmtime made from a `.wasm` earlier, kept on the disk. Without it, Lab compiles first. **Pulley** is Wasmtime's interpreter. It runs a form of its own, which the same compiler makes.

Sizes don't depend on the load. Times were taken while other work ran, at a load of 10 to 30 on 32 threads. So compare them within a table, and not as exact numbers. MB are millions of bytes.

### One call

Two tickets from a server on this computer. The time until the last line, with the ways taking turns: the median of 11 calls, in three runs.

| | A | B | C |
| --- | --- | --- | --- |
| **With a compiled copy:** tickets there after | 5 to 6 ms | 6 to 7 ms | 9 to 10 ms |
| Memory of the process | 7 MB | 9 MB | 11 MB |
| Size of the copy | – | 0.5 MB | 4.3 MB |
| **With Pulley:** tickets there after | – | 4 to 5 ms | 49 to 54 ms |
| **Without a copy,** compiled on one thread | – | 178 to 189 ms | 1.35 to 1.5 s |
| Memory of the process | – | 19 MB | 51 to 53 MB |
| **Without a copy,** compiled on 32 threads | – | 36 to 44 ms | 169 to 194 ms |
| Memory of the process | – | 51 MB | 146 to 150 MB |

Lab's side needed 6 MB in all of them. Compiling alone took 0.17 s for B and 1.4 s for C on one thread, and 0.04 and 0.17 s on 32 (medians of 3). So a copy is made once, and C's once for all TypeScript.

**500 tickets** of the Forgejo connector, with 500 issues and the histories of 100. Medians of 9 calls, in three runs. B has no Forgejo connector.

| | A | C | C with Pulley |
| --- | --- | --- | --- |
| First ticket | 32 ms | 61 to 66 ms | 0.9 s |
| All of them | 145 to 154 ms | 300 to 320 ms | 5.1 to 5.4 s |
| Memory of the process | 9 MB | 14 MB | 12 MB |

**C takes twice as long as A,** which is 0.16 s for 500 tickets, and still far below the 1.1 s of Bash. **With Pulley, C is out of the question.**

### What Lab grows by

Against the same program without any of them, 1.6 MB. Stripped release, no LTO, as Lab is built. All include HTTP, TLS and the lock of the process.

| | Lab grows by | New libraries |
| --- | --- | --- |
| **A** | 4.0 MB | 17 |
| **B,** with the compiler | 17.1 MB | 68 |
| B, with the compiler, without WASI | 14.3 MB | – |
| B, with Pulley and the compiler | 19.2 MB | – |
| B, without a compiler | 6.5 MB | – |
| B, with Pulley, without a compiler | 6.6 MB | – |
| **C** (B's program, plus the 1.26 MB of the engine as `.wasm`, added up) | 18.3 MB | 68 |
| **A and B** | 18.8 MB | 71 |

- **Without a compiler,** a `.wasm` can't run. Files would have to arrive compiled, for each system and each version of Wasmtime. That gives up "one file for all systems". Pulley's form is the same for all 64-bit systems, but still only for one version of Wasmtime.
- **WASI,** the part that gives a component a clock and the like, costs 2.8 MB. A component built by Rust's `wasm32-wasip2` target asks for it. We didn't try to build one without.
- **Pulley built without trouble:** one feature and one line.
- Compiling on all threads, which the numbers above use where they say so, adds 0.1 MB.

**Clean release builds,** without a cache. The median of 3 rounds and the range, with the variants taking turns. Nothing else of ours ran beside the rounds with 32 jobs.

| | 32 jobs, load 13 to 108 | Longer than without, in the same round | 8 jobs, load 10 to 20 | CPU time, 8 jobs |
| --- | --- | --- | --- | --- |
| Without any | 13 s (11 to 19) | – | 10 s (10 to 11) | 51 s |
| A | 46 s (35 to 60) | 26 s (24 to 47) | 34 s (30 to 35) | 134 s |
| B or C | 100 s (69 to 169) | 81 s (58 to 156) | 76 s (75 to 85) | 411 s |
| A and B | 103 s (91 to 163) | 83 s (80 to 150) | 82 s (78 to 98) | 442 s |

The load rose a lot during the rounds with 32 jobs, so their ranges are wide. During the rounds with 8 jobs, some of our own tests ran beside them. Both say the same: **B and C add about a minute.**

### From saving a file to the new answer

For the author of the Tasks connector, after one change to one line. Medians of 7, taking turns.

| | TypeScript (A or C) | Rust (B), as it would be shared | Rust (B), debug |
| --- | --- | --- | --- |
| Built | 4 ms (3 to 10) | 1.3 s (1.2 to 2.0) | 0.32 s (0.26 to 0.41) |
| **Answer there** | **11 ms** (9 to 25) | **1.4 s** (1.2 to 2.1) | **0.43 s** (0.32 to 0.59) |
| What was built | – | 0.13 MB | 5.6 MB |

The first build of the Rust project took 10 to 19 s. TypeScript was only bundled, and its types weren't checked. Rust's build checks them.

### Limits

C ran the same tries as A. B ran its own, in Rust.

- **The same sentences as A, after the same time,** for loops, memory, promises that never come, slow servers, too many lines and too much output.
- **Wasmtime stops any instruction,** so there is no work inside of the engine that escapes the limit.
- **Deep calls in C** end with `wasm trap: call stack exhausted`, and not with the place in the connector. A larger stack for the component may fix it. Not tried.
- **A million questions:** Lab's side had 27 to 81 MB in C in six runs, and 22 to 43 MB in A. The limit was 64 MB more, so one run of C missed it. The prototype starts a thread for each question, so this says more about it than about C.
- **B:** a loop, memory, deep calls, sleeping, a million lines, a slow server and a huge answer all ended, with a sentence. **A panic** says `unreachable`, and its message is lost.

### Getting out

- **C passed all 66 checks** of the test, the same as A: addresses, redirects, names, imports, the token and TLS.
- **B:** 22 addresses and redirects were refused, nobody else was asked, and the token came back hidden. From WASI, as we set it up, it got no file, no folder, no connection, no environment and no program.
- **The same lines:** C wrote the same as Bash in 53 of 53 cases, and B the same tickets as A.

### What is different in C

- **It only knows UTC.** The component has no file with the time zone, so `new Date(2026, 6, 1)` and a date without a zone are off by the difference. 42 of the 50 small things were as in Node, against 45 in A. Lab could hand the zone over, which is more work.
- **Its errors are worse** where Wasmtime stops it, as above.

### The lock of the process, around Wasmtime

We added A's lock to the processes of B and C as a second wall. **At first, a panic ended the process without a word:** `wasmtime-wasi` starts a runtime with threads when it is first needed, and the lock refused it. Starting it before the lock fixed that, and the tries above ran that way. But only the thread that runs the code is locked. The runtime's threads and the clock's aren't. A real version should lock all of them, or give the component its few functions itself, without `wasmtime-wasi`. The Pulley numbers are without the lock.

**Which of A's locks does C make unnecessary?** On paper two. A component has no files, network or environment, so the **seccomp lock** has nothing to add as long as Wasmtime holds. And Wasmtime limits memory and time itself, so Lab could **run it without a process of its own**. We wouldn't do either: a mistake in Wasmtime would then be in Lab, which has the token. All that Lab's side checks stays, in every way.

### A hundred extensions that nobody opens

Lab reads their `extension.yaml` and starts nothing: 14 to 21 ms for 100, and 80 ms the first time. No engine or runtime is loaded, so it is the same for A, B and C. On the disk, B would add 0.13 MB and a copy of 0.5 MB for each, about 64 MB for 100. C needs one copy of 4.3 MB for all of TypeScript.

### How safe is Wasmtime?

It has holes too. [RustSec lists](https://rustsec.org/packages/wasmtime.html) about 70 warnings in 2026, seven of them critical, some of which let code out. Many are in parts that Lab wouldn't use. We didn't check which. The difference to QuickJS-NG is how they are handled: secret reports, numbers that tools warn about, repairs for all supported versions on the same day, and [a new version each month, with every twelfth supported for two years](https://docs.wasmtime.dev/stability-release.html).

## Against the limits

The limits were written for A, before B and C were built. B and C are held to the same ones.

| | Limit | A | B | C |
| --- | --- | --- | --- | --- |
| Engine or runtime | 3 MB | 1.6 MB | **about 15 MB** | **about 16 MB** |
| With HTTP and TLS | 8 MB | 4.0 MB | **17.1 MB** | **18.3 MB** |
| Build takes longer | 30 s | 26 s | **81 s** | **81 s** |
| New libraries | 60 | 17 | **68** | **68** |
| Lines as Bash | All | 53 of 53 | not written | 53 of 53 |
| First ticket | 100 ms | 5 ms | 5 ms, or 0.18 s without a copy | 9 ms, or **1.4 s** without a copy |
| 500 tickets | 1.1 s | 0.15 s | not written | 0.31 s |
| Memory of the process | 64 MB | 9 MB | 9 MB | 14 MB |
| A limit is reached | 1 s, and says which | Yes | Yes | Yes, but deep calls say less |
| Lab's side at a limit | 64 MB more | Yes | Yes | **Once 75 MB more** |
| Getting out | 0 | 0 | 0 | 0 |
| Token | Nowhere | Yes | Yes | Yes |

## What follows: a proposal

**This is a proposal, to be discussed. Nothing is decided.**

**We propose A and B, and not C:** TypeScript runs in Lab's own engine in a locked process, and compiled extensions are WebAssembly components in Wasmtime. **A comes first, and B when the first extension needs it,** with both formats in [0072](../decisions/0072-what-an-extension-is-made-of.md) from the start. **The measurements support WebAssembly for compiled extensions at run time** (start, memory, containment, one file for all systems), **but not for Lab's size:** it misses the limits for size, build time and libraries by far.

| | For | Against |
| --- | --- | --- |
| **A only** | Meets the limits. Least to keep up to date. | No compiled extension without the right to do everything. One wall of our own, on Linux only. |
| **A and B** | Compiled extensions are contained, and one file runs everywhere. TypeScript stays fast, with its own time zone and places of mistakes. A hole in one doesn't concern the other's extensions. | 18.8 MB, almost half of Lab again. Two sandboxes and an interface that can never break. |
| **C with B** | One sandbox. A hole in QuickJS stays inside of Wasmtime, on every system. 0.5 MB less than A and B. | 500 tickets take twice as long. UTC only, worse errors, 1.4 s for the first call without a copy. Every TypeScript connector now needs Wasmtime. |

**What Lab would have to keep up:**

- **A:** the engine, the 420 lines of web functions, and the list of system calls for each processor.
- **B:** Wasmtime, which changes monthly, or its version with long support. The interface, because every compiled extension depends on it. A library for authors. Compiled copies, made again after each update, in a folder that nobody else can write to, because Wasmtime trusts them.
- **C:** all of B, the engine built for WebAssembly, and the time zone.

**What an author and a user need:** a user needs nothing in any of the three. An author needs nothing for TypeScript, and Rust with one more target for B.

**What would change our mind:**

- **Lab for macOS or Windows** without a lock as good as this one: then C, because Wasmtime would be the second wall there.
- **A hole in QuickJS-NG that a server's answer can reach,** or repairs that take more than 30 days to get into `rquickjs`: then C.
- **15 MB more is too much,** or nobody wants to write a compiled extension: then A only, and programs stay the exception.
- **A trimmed Wasmtime** that is much smaller than here. We only chose its features, and didn't try harder.

## Not tested

- macOS, and other processors than x86-64. The lock of the process is only for Linux on x86-64 here.
- Real servers, a real token and a real `gh`. A proxy, which a company may need: Lab ignores it here.
- WebAssembly: a Forgejo connector in Rust, a component without WASI, Wasmtime's version with long support, its other compiler (Winch), and a lock that covers all of its threads.
- Writing a connector in Go or another language than Rust.
- The published holes themselves. Tests that crash a program don't run on somebody's machine.
- That the token isn't in the memory of the engine's process. It follows from the code, which never sends it there.

## Repeat it

The prototype isn't in this repository. It has about 1,500 lines of Rust and 1,800 of TypeScript and JavaScript, much of it tests, and this record says what each part does. Parts A, B and C are features of one program, so that sizes and times compare.
