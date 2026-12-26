# 51. Which help lets an extension use more of npm?

24 December 2026 · For [0072](../decisions/0072-what-an-extension-is-made-of.md)

## Question

If Lab runs the TypeScript of an extension in QuickJS, how much of npm can its author use? What would more help for the engine bring, and what would a full engine, V8 as in Deno, give in addition?

**The purpose changed while the experiment ran.** After the first results, it was decided that extensions are TypeScript in QuickJS, and compiled ones WebAssembly. So the question is no longer whether, but which help Lab should give. The rule below, the packages and the groups of failures stayed as written, and the numbers are [held against the rule](#against-the-rule) anyway.

## Written before the first test

### Which packages

**40 libraries.** Twenty needs of a connector. For each need we wrote down candidates, asked npm how often each was downloaded in the last week, and took the two with the most. The candidates and the numbers are [below](#the-candidates). Downloads count packages that other packages bring along, so a few winners are parts more than choices. We keep them.

**30 clients of services.** The services of the question, plus Twilio, HubSpot, Airtable and Cloudflare to make 30. For each service the package of its maker, else the most downloaded one:

`octokit`, `@octokit/rest`, `@octokit/graphql`, `@gitbeaker/rest`, `@linear/sdk`, `jira.js`, `@slack/web-api`, `@notionhq/client`, `@sentry/node`, `stripe`, `googleapis`, `@aws-sdk/client-s3`, `@aws-sdk/client-dynamodb`, `@azure/storage-blob`, `@discordjs/rest`, `trello.js`, `asana`, `@pagerduty/pdjs`, `@datadog/datadog-api-client`, `@grafana/openapi`¹, `@kubernetes/client-node`, `pg`, `redis`, `openai`, `@anthropic-ai/sdk`, `@modelcontextprotocol/sdk`, `twilio`, `@hubspot/api-client`, `airtable`, `cloudflare`

¹ Before the first test it turned out that `@grafana/openapi` has only descriptions of the API, and no client. Grafana publishes no client for others, so `@grafana-openapi-client/fetch-client` took its place.

No package is dropped because it fails. If one can't be made to work in Node against a fake server, it stays in the table as "not measured".

### What "works" means

The same small program runs everywhere. For a library it uses one or a few normal functions. For a client it asks a fake server on this computer for one page of results, through `fetch`. **It works if what it gives, and what arrived at the server, are the same as in Node 26.** Random values are only checked for their form.

- **It doesn't bundle:** the bundler fails, or leaves an import that nobody can answer.
- **It doesn't load, or fails:** there is an error.
- **Wrong without a word:** it ends well, and gives or sends something else. These are counted apart.

### The ways

1. QuickJS with what Lab adds today, bundled for the browser.
2. QuickJS with more help: one layer for all packages, built from what is on npm already, and never fitted to one package.
3. Deno, with no right but to reach the fake server.
4. Node 26, which is the reference.

### What would speak against QuickJS

We advise against QuickJS as the only engine if any of these is true with the cheap help of way 2:

- **Fewer than 32 of the 40 libraries** work.
- **Fewer than 20 of the 30 clients** work, and Deno runs at least 6 more.
- **3 or more packages are wrong without a word,** and Lab can't turn that into an error.

### The candidates

Millions of downloads in the last week, from `api.npmjs.org`. The first two of each line were tested.

| Need | Candidates |
| --- | --- |
| dates | `date-fns` 126.5, `dayjs` 120.6, `luxon` 63.7, `moment` 52.2 |
| yaml | `js-yaml` 429.0, `yaml` 339.0, `yamljs` 2.0 |
| xml | `sax` 147.0, `fast-xml-parser` 114.6, `@xmldom/xmldom` 104.0, `xml2js` 69.0, `xmlbuilder2` 20.2 |
| csv | `fast-csv` 33.5, `csv-parse` 30.9, `papaparse` 27.6, `csv-stringify` 12.8, `csv-parser` 4.4 |
| markdown | `marked` 149.2, `micromark` 110.1, `markdown-it` 42.4, `remark` 11.4, `showdown` 1.5 |
| html | `parse5` 272.2, `jsdom` 178.5, `htmlparser2` 152.1, `cheerio` 37.5, `node-html-parser` 16.5, `linkedom` 10.1 |
| validation | `ajv` 573.5, `zod` 492.5, `valibot` 39.9, `joi` 34.8, `yup` 16.7 |
| graphql | `graphql` 75.5, `graphql-request` 11.9, `@apollo/client` 8.4, `@urql/core` 8.4 |
| retries | `retry` 177.0, `p-retry` 82.6, `exponential-backoff` 60.8, `async-retry` 51.2 |
| queues | `p-limit` 484.8, `async` 156.7, `p-queue` 60.8, `bottleneck` 16.1 |
| templates | `ejs` 65.6, `handlebars` 59.1, `mustache` 26.0, `liquidjs` 4.7, `nunjucks` 4.7 |
| diff | `diff` 208.9, `fast-diff` 43.9, `diff-match-patch` 14.5, `deep-diff` 4.4, `jsondiffpatch` 3.2 |
| crypto | `@noble/hashes` 172.3, `node-forge` 58.8, `tweetnacl` 54.9, `crypto-js` 27.0, `bcryptjs` 20.8 |
| jwt | `jose` 262.5, `jws` 144.1, `jsonwebtoken` 88.8, `jwt-decode` 27.1 |
| compression | `pako` 213.5, `fflate` 191.0, `tar-stream` 166.3, `jszip` 79.6, `adm-zip` 34.1 |
| ids | `nanoid` 435.8, `uuid` 381.7, `@paralleldrive/cuid2` 32.3, `ulid` 18.7 |
| collections | `lodash` 212.6, `lodash-es` 74.0, `immutable` 61.8, `remeda` 19.0, `ramda` 17.0 |
| http | `undici` 395.9, `node-fetch` 318.6, `axios` 149.9, `got` 52.8, `superagent` 35.3, `ky` 10.5 |
| querystrings | `path-to-regexp` 350.7, `qs` 293.1, `form-data` 257.9, `query-string` 27.0 |
| htmltext | `entities` 550.3, `dompurify` 112.4, `html-to-text` 36.2, `sanitize-html` 20.5, `turndown` 18.9 |

## Setup

`rquickjs` 0.15.0 with QuickJS-NG, the program of [experiment 50](0050-connectors-in-typescript.md) with its locked process, rolldown 1.6.0, Deno 2.9.9, Node 26.15.0, Linux 6.18 on x86-64, 32 threads. Other work ran on the computer, at a load of 15 to 35.

- Each package was installed into an empty folder of its own, with `--ignore-scripts`.
- Packages ran in QuickJS's locked process, or in Deno or Node, all inside of a `bwrap` sandbox with no network but this computer, no environment and an empty home.
- Every server was a fake on this computer. Postgres and Redis were a few lines that speak enough of their protocols. No account and no real token was used.
- **Way 2 is not built into Lab.** It is JavaScript that the bundler puts in front of the package: about 190 lines of our own, and packages from npm, such as `buffer`, `web-streams-polyfill` and `@xmldom/xmldom`. In Lab, much of it would be Rust. It was improved several times after looking at failures, always for all packages alike.
- Node gave the same results in two runs.

## Result

| Works | QuickJS today | QuickJS with help | Deno, strict | Deno, may read | Node |
| --- | --- | --- | --- | --- | --- |
| 40 libraries | 29 | 35 | 35 | 40 | 40 |
| 30 clients | 12 | 24 | 13 | 30 | 30 |
| Wrong without a word | 0 | 0 | 0 | 0 | – |

- **The help repairs 18 packages:** 6 libraries and 12 clients.
- **Deno, strict,** may only reach the fake server. 22 packages then fail while they load, because they read a variable of the environment or ask about the system. **May read** also has `--allow-env`, `--allow-sys` and `--allow-read` for its own folder. The environment was empty, so there was nothing to learn. A runtime inside of Lab would have to answer such questions with nothing, and not refuse.
- **All times are far below what a person notices,** with the exceptions under [size and time](#size-and-time).

### Why they fail

By the first thing that stopped them.

| | Today: libraries | Today: clients | With help: libraries | With help: clients |
| --- | --- | --- | --- | --- |
| Needs Node modules | 6 | 9 | 3 | 4 |
| Needs sockets | 1 | 2 | 1 | 2 |
| Missing web function | 4 | 7 | 1 | 0 |
| Native code, `Intl`, dynamic import or eval, engine bug | 0 | 0 | 0 | 0 |
| Too slow or too much memory | 0 | 0 | 0 | 0 |
| **All** | **11** | **18** | **5** | **6** |

The 11 that still fail with help:

- `jsdom`, `dompurify` (with `jsdom`, as its README says for Node), `node-fetch`: Node's own `http` and more. `undici`: sockets.
- `jose`: signs with RSA, and the help only has HMAC and hashes. With the modules of LLRT it works, see [below](#llrts-modules).
- `googleapis`, `@kubernetes/client-node`, `@sentry/node`: Node's `http`, `http2` and others.
- `@azure/storage-blob`: its build for browsers has no `StorageSharedKeyCredential`.
- `pg`, `redis`: sockets.

## What Lab should add

For each of the 18 repaired packages we took one thing after the other out of the help, and kept what broke it. So each package has a smallest set of things that it needs, and most need several. **"Needed by"** counts in how many of those sets a thing is. It isn't what adding it alone would repair.

| Thing | Needed by | Size, minified | Ready to take | Advice |
| --- | --- | --- | --- | --- |
| `Buffer`, global and module | 12 | 28 KB | `buffer` 6.0.3 (MIT). LLRT has one in Rust, but `csv-parse` failed with it. | Add |
| `window`, `self`, `global`, `setImmediate` | 7 | 4 lines | Own | Add, [see the risk](#wrong-without-a-word) |
| Node's `crypto`: hashes, HMAC, random | 6 | 17 lines and 11 KB of `@noble/hashes` (MIT) | LLRT `llrt_crypto` (Apache-2.0), with WebCrypto | Add, in Rust |
| `process` with an empty `env` | 5 | 2 lines | Own | Add |
| `events` | 5 | 7 KB | `events` (MIT), LLRT `llrt_events` | Add |
| `util` | 5 | 33 KB | `util` (MIT), LLRT `llrt_util` | Add |
| `Request` and `Response`, and a `fetch` that takes them | 4 | 74 lines | Own, on Lab's `fetch`. LLRT's is tied to its own network. | Add |
| `stream` | 4 | 74 KB | `stream-browserify` (MIT). LLRT has none. | Add |
| Empty `fs`, `net`, `tls` and others, so that a bundle links | 3 | 2 lines | Own | Add, each use has to throw |
| `querystring` | 3 | 2 KB | `querystring-es3` (MIT) | Add |
| Web streams | 2 | 68 KB | `web-streams-polyfill` (MIT), LLRT `llrt_stream_web` | Add |
| `FormData` | 2 | 93 KB with `Blob` | `formdata-polyfill` (MIT) | With `Request` |
| `url`, with `URL` in it | 2 | 67 KB | `url` (MIT), LLRT `llrt_url` | Add |
| `os`, `assert` | 2 each | 1 and 65 KB | `os-browserify`, `assert` (MIT), LLRT | Add `os` |
| `http` and `https` over `fetch` | 2 | 150 KB | `stream-http` (MIT) | Later. Both need about ten other things too. |
| The `worker` condition of the bundler | 1 (`micromark`) | 1 line | rolldown | Add |
| `Event`, `CustomEvent` | 1 | 7 lines | LLRT `llrt_events` | Add |
| `Blob`, `File` | 1 | 3 KB | `fetch-blob` (MIT), LLRT `llrt_buffer` | With `Request` |
| `path`, `string_decoder` | 1 each | 5 and 32 KB | `path-browserify`, `string_decoder` (MIT), LLRT | Add |
| `AsyncLocalStorage` | 1 (`@gitbeaker/rest`) | – | LLRT `llrt_async_hooks`, with the engine's hooks for promises | Only the real one |
| `DOMParser` | 1 (`@aws-sdk/client-s3`) | 81 KB | `@xmldom/xmldom` (MIT) | Later |
| `XMLHttpRequest` | 1 (`asana`) | 25 lines | Own | Later |
| `zlib` | 1 (`@slack/web-api`) | 144 KB | `browserify-zlib` (MIT), LLRT `llrt_zlib` | Later |

Sizes are each alone, with what it brings along, so they don't add up. No repaired package needed `crypto.subtle` with HMAC, `TextDecoder` with other encodings, `diagnostics_channel` or `timers`.

**In this order,** the number of repaired packages grows like this:

| Added | Repaired, of 18 |
| --- | --- |
| Global names, `process`, `Event`, the `worker` condition | 3 |
| Web streams | 5 |
| `Buffer` | 6 |
| `Request` and `Response` | 8 |
| Node's `crypto` | 10 |
| `events`, `util`, `stream` | 11 |
| `Blob`, `FormData`, `url`, `querystring`, `path`, `os`, `assert`, `string_decoder`, empty modules | 12 |
| `DOMParser`, `XMLHttpRequest`, `zlib`, `AsyncLocalStorage`, `http` | 18 |

**Modules of Node should cost nothing until a package imports them,** so they are modules that the bundler resolves. **Globals are different:** as JavaScript in front of every bundle, the help added 0.6 MB (0.27 MB minified), about 31 ms to each start and 4.4 MB of memory, also to a connector that uses none of it. So globals belong into the engine, in Rust, or compiled once to its bytecode.

### LLRT's modules

[LLRT](https://github.com/awslabs/llrt) is AWS's runtime on QuickJS, under Apache-2.0, and calls itself experimental. We built a small program with `llrt_modules` from its repository (commit `b46af92` of 22 December), which uses `rquickjs` 0.15 as Lab would. The versions on crates.io (0.8.1-beta, from July) ask for `rquickjs` 0.11.

- **It can be used outside of LLRT.** It gave `Buffer`, `Blob`, web streams, `Event`, `URL`, `TextDecoder` with `utf-16be` and `windows-1252`, and `crypto.subtle` with RSA.
- **The libraries in it:** 31 of the 37 that need no server, also `jose`. Of the six others, four need Node's `stream` (`fast-csv`, `jws`, `jsdom`, `dompurify`), `micromark` a document, and `csv-parse` fails in its `Buffer`.
- **We added the global names and `navigator`,** and stood in for `console` and `structuredClone`, which Lab has already.
- **It needs `rquickjs`'s async runtime.** Signing with a plain runtime ends in a panic.
- **It is large:** the program grows from 1.7 MB (`rquickjs` alone) to 6.0 MB without `crypto`, and to 8.4 MB with it. A clean build took 43 s, against 30 s.
- **It isn't complete:** no Node `stream`, `querystring`, `XMLHttpRequest` or `DOMParser`, its `Buffer` failed `csv-parse`, and `Request` and `Response` come with its own network.

**Take `llrt_crypto`,** where JavaScript is large or slow, and perhaps `llrt_stream_web` and `llrt_async_hooks`. Take the small things from npm, or write them. We didn't try any of it inside of Lab's locked process.

## Wrong without a word

None of the 70 packages ended well with another result. But small tries and one more package did:

| What | Lab today gives | Node | How Lab can turn it into an error, or fix it |
| --- | --- | --- | --- |
| `fetch` with bytes as the body | Sends the text `0,255,65` | The 3 bytes | Send bytes: Lab's side gets them as they are. Until then, throw a `TypeError` for anything that isn't text. |
| `fetch` with text as the body | No `content-type` | `text/plain` | Set it. This is what differed for `@sentry/browser`. |
| `fetch` with `redirect: 'error'` | The answer, 302 | Throws | Throw. Refuse every option that Lab doesn't know the meaning of. |
| `response.body` | `undefined`, so `if (answer.body)` sees no content | A stream | Give the stream, or a getter that throws. |
| `toLocaleString`, `toLocaleDateString`, `toLocaleTimeString` | Ignore language and time zone, also without any | Format | Replace them on `Number`, `BigInt`, `Date` and `Array` with functions that throw and name `toISOString`. |
| `localeCompare` | `'ä'` comes after `'z'` | Before | Throw. A connector sorts with `<`, and says so. |
| `toLocaleUpperCase('tr')`, `toLocaleLowerCase` | Ignores the language | `İ` | Throw if there is an argument. |
| `structuredClone` of an `Error` | `{}` | The error | Copy errors, or throw `DataCloneError`. The same for every object of a class that the copy doesn't know. |
| `AsyncLocalStorage` as a few lines of JavaScript | Lost after `await` | Kept | Don't offer it until it uses the engine's hooks. |

**The help brings risks of its own.** With `window` defined, a package may take its path for browsers. An empty `process.env` or `os` answers instead of failing. An empty `fs` has to throw on use, with a sentence, and not be an empty object. `Intl` itself isn't there, which is already an error.

A test for each line of this table should come with the engine.

## What an author should be told

**Works today:**

- Libraries that only compute: dates (`date-fns`, `dayjs`), YAML, XML (`fast-xml-parser`), Markdown (`marked`), HTML (`parse5`, `cheerio`, `node-html-parser`), `zod` and `ajv`, `graphql`, retries and queues, templates, diff, `@noble/hashes`, compression (`pako`, `fflate`), ids, `lodash`, `qs`.
- Clients that only use `fetch`: `octokit`, `jira.js`, `@notionhq/client`, `@discordjs/rest`, `trello.js`, `@pagerduty/pdjs`, `openai`, `@anthropic-ai/sdk`, `cloudflare`, a generated Grafana client.

**Doesn't work, also with help:** what opens a socket (databases), runs native code, or is built on Node's `http`.

**Instead of:**

| Fails | Use | Tried |
| --- | --- | --- |
| `jsdom` | `cheerio` or `node-html-parser` | Works today. `linkedom` doesn't bundle: it asks for `canvas`. |
| `dompurify` | `sanitize-html` or `xss` | Works today |
| `csv-parse`, `fast-csv` | `papaparse` | Works today |
| `jose`, `jsonwebtoken`, `jws` | `jsrsasign`, until Lab has `crypto` | Works today with HMAC. RSA not tried. |
| `micromark` | `marked` | Works today |
| `sax` | `fast-xml-parser` | Works today |
| `node-forge` | `@noble/hashes` for hashes and HMAC | Works today |
| `@sentry/node` | `@sentry/browser` | Runs today, without the `content-type` |
| `node-fetch`, `undici`, `axios` | The `fetch` that is there | – (`axios` wasn't tested) |
| `googleapis`, `@googleapis/drive`, `@kubernetes/client-node`, `@azure/storage-blob`, `twilio`, `@hubspot/api-client` | `fetch` and the service's REST API | – |
| `pg`, `redis` | A command in `runs`, such as `psql` | – |

## Size and time

Bundles of the small programs, and how long QuickJS takes until a bundle is loaded, more than an empty one (4 to 5 ms for the whole process). The median of 7 starts, on a loaded computer.

| | Median | 90th percentile | Largest |
| --- | --- | --- | --- |
| Today, 41 bundles that work: KB | 115 | 509 | 2,415 (`cloudflare`) |
| The same minified: KB | 51 | 237 | 722 |
| Load, ms | 6 | 34 | 156 (`jira.js`) |
| With help, 59 bundles: KB | 780 | 2,049 | 26,991 (`@datadog/datadog-api-client`) |
| The same minified: KB | 349 | 761 | 13,356 |
| Load, ms | 37 | 114 | 1,394 (the same) |

For comparison, Lab's two connectors are 4.7 and 8.8 KB as bundles, and its tools 20 to 190 KB. The whole process of a bundle that works today had a median of 6 MB, and at most 24 MB.

**Memory:** `@datadog/datadog-api-client` needs more than the engine's limit of 64 MB, and runs with 128 MB.

## A full engine

This was measured before the decision, and is here so that it isn't measured again. A program that does nothing but run one small module:

| | `rquickjs` | `deno_core` 0.415.0 (V8) | `deno` |
| --- | --- | --- | --- |
| Size, stripped | 1.7 MB | 54 MB | 116 MB |
| Clean build, 32 jobs, median of 3 | 30 s | 30 s, with V8 as a downloaded library | – |
| Start to end | 1 to 2 ms | 15 to 17 ms, 14 to 16 ms without its compiler | 22 ms |
| Memory | 4 MB | 29 MB, 23 MB without its compiler | 36 MB |

`deno_core` alone has no `fetch`, `URL`, Node module or npm package: those are other parts of Deno (`deno_web`, `deno_fetch`, `deno_node` and more), which weren't built. A sandbox around V8 would have to let its compiler make memory executable, which the lock of experiment 50 forbids, unless V8 runs without it. V8 is attacked often: [its authors write](https://v8.dev/blog/sandbox) that of the exploits of Chrome found in use from 2021 to 2023, those that began with broken memory were 60% in V8. [Cloudflare](https://developers.cloudflare.com/workers/reference/security-model/) puts further walls around it.

## Who else uses QuickJS

- **Figma** runs plugins in QuickJS compiled to WebAssembly: ["somewhat slower for certain plugins, but intrinsically more secure"](https://www.figma.com/blog/an-update-on-plugin-security/) (2019). Its [current documents](https://developers.figma.com/docs/plugins/how-plugins-run/) describe "a minimal JavaScript environment" without browser functions such as `fetch`, and tell authors to [bundle](https://developers.figma.com/docs/plugins/libraries-and-bundling/). They don't name the engine, so we couldn't confirm that it is still QuickJS. We found nothing about how much of npm works there.
- **Shopify Functions** compile JavaScript with [Javy](https://github.com/bytecodealliance/javy), which [depends on `rquickjs`](https://github.com/bytecodealliance/javy/blob/main/crates/javy/Cargo.toml). [Shopify's page](https://shopify.dev/docs/apps/build/functions/programming-languages/javascript-for-functions) warns of instruction limits.
- **AWS LLRT** is ["experimental"](https://github.com/awslabs/llrt), advises to bundle, and says that it is slower than engines with a compiler at large data and long loops.
- **nginx njs** [has QuickJS](https://nginx.org/en/docs/njs/engine.html), and calls its own older engine deprecated.
- [QuickJS-NG's list](https://quickjs-ng.github.io/quickjs/projects) names more, such as `txiki.js` and `radare2`. It doesn't say which of them are in production.

## Against the rule

| Would speak against QuickJS | Today | With help |
| --- | --- | --- |
| Fewer than 32 of 40 libraries | 29: **yes** | 35: no |
| Fewer than 20 of 30 clients, and Deno at least 6 more | 12, Deno 30: **yes** | 24, Deno 30: no |
| 3 or more packages wrong without a word | 0: no | 0: no |

**The numbers support the decision only if Lab gives the help.** As it is today, QuickJS fails the rule we wrote. With the help it passes, though 6 clients still don't work that Deno runs.

## What follows

- **Build the help in the order above,** and stop before the last line: `http`, `DOMParser`, `XMLHttpRequest` and `zlib` are large for what they bring.
- **Fix the wrong results first.** They are cheaper than any module.
- **Tell authors what doesn't work** before they try it, with the replacements.
- **Change [0072](../decisions/0072-what-an-extension-is-made-of.md):** "It isn't Node, and not a browser" should say which parts of both are there, that what is missing is an error, and point here. "Packages that use files, processes or Node's own modules don't work" is too strong: some of Node's modules can be there.

**The strongest argument against this:** the help is a part of Node and of browsers that Lab then has to keep right, for ever. It repairs what was tried here with one call each, and the next call of the same package may find what is missing. Deno runs all 70 without any of this.

## Not tested

- **One small use of each package.** A package that works here may fail in another function. No errors, pages after the first, retries, uploads or streams of the clients.
- **The help inside of Lab:** it was JavaScript in front of the bundle. In Rust it behaves and costs differently. LLRT's modules didn't run Lab's `fetch` or the lock.
- **Deno and Node ran the packages as they are,** not bundled.
- **The choice of packages** follows downloads, which also count packages that others bring along.
- **The sizes of the things to add** were taken one by one, and not together with a connector. No sizes for those of LLRT one by one.
- QuickJS's bytecode, which could make loading quicker. macOS and other processors.

## Repeat it

The scripts and raw results are not in this repository. `install.sh` puts each package into a folder of its own, `run.mjs` runs all of them in one way (`node`, `deno`, `deno-read`, `lab`, `help`), `compare.mjs` holds the results against Node's, `attribute.mjs` finds what each repaired package needs, and `load.mjs` measures sizes and load times. All run inside of `sandbox.sh`. `help.mjs` is the list of things of way 2.

## Every package

"Needs" is the smallest set of things that repaired it. "–" means that the help didn't repair it.

| Package | Version | Today | With help | Needs | Deno, strict |
| --- | --- | --- | --- | --- | --- |
| `date-fns` | 4.4.0 | yes | yes |  | yes |
| `dayjs` | 1.11.23 | yes | yes |  | yes |
| `js-yaml` | 5.6.1 | yes | yes |  | yes |
| `yaml` | 2.9.1 | yes | yes |  | fails |
| `sax` | 2.0.0 | fails | yes | web streams | yes |
| `fast-xml-parser` | 5.12.2 | yes | yes |  | yes |
| `fast-csv` | 6.2.3 | no bundle | yes | global names, process, Buffer, events, util, stream, string_decoder, empty stubs | yes |
| `csv-parse` | 7.0.3 | fails | yes | Buffer | yes |
| `marked` | 18.4.4 | yes | yes |  | yes |
| `micromark` | 4.0.3 | fails | yes | the "worker" export condition | yes |
| `parse5` | 8.1.1 | yes | yes |  | yes |
| `jsdom` | 31.3.0 | no bundle | fails | – | fails |
| `ajv` | 8.20.0 | yes | yes |  | yes |
| `zod` | 4.6.7 | yes | yes |  | yes |
| `graphql` | 17.1.0 | yes | yes |  | yes |
| `graphql-request` | 7.4.0 | yes | yes |  | fails |
| `retry` | 0.13.1 | yes | yes |  | yes |
| `p-retry` | 9.0.0 | yes | yes |  | yes |
| `p-limit` | 7.3.3 | yes | yes |  | yes |
| `async` | 3.2.6 | yes | yes |  | yes |
| `ejs` | 7.0.2 | yes | yes |  | yes |
| `handlebars` | 4.7.10 | yes | yes |  | yes |
| `diff` | 10.0.1 | yes | yes |  | yes |
| `fast-diff` | 1.3.0 | yes | yes |  | yes |
| `@noble/hashes` | 2.5.1 | yes | yes |  | yes |
| `node-forge` | 1.4.5 | fails | yes | global names, Buffer, node:crypto | yes |
| `jose` | 6.3.1 | fails | fails | – | yes |
| `jws` | 4.0.1 | no bundle | yes | process, Buffer, events, util, stream, node:crypto | yes |
| `pako` | 3.0.3 | yes | yes |  | yes |
| `fflate` | 0.8.4 | yes | yes |  | yes |
| `nanoid` | 6.0.2 | yes | yes |  | yes |
| `uuid` | 14.0.3 | yes | yes |  | yes |
| `lodash` | 4.18.1 | yes | yes |  | yes |
| `lodash-es` | 4.18.1 | yes | yes |  | yes |
| `undici` | 8.14.1 | no bundle | fails | – | fails |
| `node-fetch` | 3.3.2 | no bundle | fails | – | yes |
| `path-to-regexp` | 9.0.1 | yes | yes |  | yes |
| `qs` | 6.17.2 | yes | yes |  | yes |
| `entities` | 9.0.0 | yes | yes |  | yes |
| `dompurify` | 3.5.2 | no bundle | fails | – | fails |
| `octokit` | 5.0.7 | yes | yes |  | yes |
| `@octokit/rest` | 22.0.1 | yes | yes |  | yes |
| `@octokit/graphql` | 9.0.6 | yes | yes |  | yes |
| `@gitbeaker/rest` | 44.1.10 | fails | yes | Blob, File, FormData, Request, Response, Buffer, node:crypto, async_hooks | yes |
| `@linear/sdk` | 104.3.0 | no bundle | yes | Buffer, node:crypto | yes |
| `jira.js` | 6.6.0 | yes | yes |  | fails |
| `@slack/web-api` | 8.10.0 | no bundle | yes | process, Buffer, events, util, stream, path, querystring, os, assert, zlib, empty stubs | fails |
| `@notionhq/client` | 5.35.2 | yes | yes |  | yes |
| `@sentry/node` | 11.29.0 | no bundle | fails | – | fails |
| `stripe` | 23.4.0 | fails | yes | Event, CustomEvent | yes |
| `googleapis` | 191.0.0 | no bundle | fails | – | fails |
| `@aws-sdk/client-s3` | 3.1197.0 | fails | yes | Request, Response, DOMParser, Buffer | fails |
| `@aws-sdk/client-dynamodb` | 3.1197.0 | fails | yes | Request, Response, Buffer | fails |
| `@azure/storage-blob` | 12.34.0 | no bundle | no bundle | – | fails |
| `@discordjs/rest` | 2.6.3 | yes | yes |  | fails |
| `trello.js` | 2.4.0 | yes | yes |  | fails |
| `asana` | 3.4.0 | fails | yes | global names, XMLHttpRequest | fails |
| `@pagerduty/pdjs` | 2.2.4 | yes | yes |  | yes |
| `@datadog/datadog-api-client` | 1.66.0 | fails | yes | global names | fails |
| `@grafana-openapi-client/fetch-client` | 11.4.0-alpha.5 | yes | yes |  | yes |
| `@kubernetes/client-node` | 2.0.3 | no bundle | fails | – | fails |
| `pg` | 8.23.1 | no bundle | fails | – | fails |
| `redis` | 6.4.0 | no bundle | fails | – | yes |
| `openai` | 7.82.1 | yes | yes |  | yes |
| `@anthropic-ai/sdk` | 1.25.0 | yes | yes |  | fails |
| `@modelcontextprotocol/sdk` | 1.32.3 | fails | yes | web streams | yes |
| `twilio` | 6.4.1 | no bundle | yes | global names, process, Buffer, events, util, stream, node:crypto, url, querystring, os, assert, http, empty stubs | fails |
| `@hubspot/api-client` | 14.1.3 | no bundle | yes | global names, process, FormData, Buffer, events, util, node:crypto, url, querystring, http | yes |
| `airtable` | 0.12.2 | fails | yes | global names, Request, Response, Buffer | fails |
| `cloudflare` | 7.5.0 | yes | yes |  | fails |
