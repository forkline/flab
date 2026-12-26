# Node and browser functions in extensions

An [extension without a page](decisions/0072-what-an-extension-is-made-of.md) runs in a small JavaScript engine, in a process of its own. It isn't Node, and not a browser. This page lists which parts of both are there, so that packages from npm can use them. [Experiment 52](experiments/0052-parts-of-node-in-the-engine.md) says how much of npm works with them.

**A function or a module of Node that isn't there is an error that names it,** and often says what to use instead. A value that isn't there can just be `undefined`, as in every bundle for a browser. None of it lets an extension do more: no files, no connections and no programs.

**It isn't all like Node.** Where we found another answer than Node's without an error, we fixed it or made it an error. We compared chosen calls, not all of them, so expect that there is more.

**Nothing loads before you use it,** so an extension that needs none of it starts as fast as without it.

## Globals

| What | Notes |
| --- | --- |
| `fetch`, `Headers`, `Request`, `Response` | Flab makes the request. See [below](#requests). |
| `URL`, `URLSearchParams` | |
| `TextEncoder`, `TextDecoder` | UTF-8 only |
| `ReadableStream`, `WritableStream`, `TransformStream` and what belongs to them | |
| `Blob`, `File`, `FormData` | |
| `Buffer`, `atob`, `btoa` | |
| `Event`, `EventTarget`, `CustomEvent`, `AbortController`, `AbortSignal` | |
| `crypto` | `randomUUID`, `getRandomValues`, `subtle`. See [below](#crypto). |
| `process` | A harmless one: `env` and `argv` are empty, `version` is `''`, `platform` is `linux`. It can't end the extension. |
| `global`, `self`, `navigator` | `navigator.userAgent` is `Flab` |
| `setTimeout`, `setInterval`, `setImmediate`, `structuredClone`, `console` | |

## Modules

Import them with or without `node:`.

| Module | What there is |
| --- | --- |
| `assert`, `assert/strict` | All of the usual checks |
| `buffer` | `Buffer`, `Blob`, `File`, `atob`, `btoa`, `isUtf8`, `isAscii` |
| `events` | `EventEmitter`, `once`, `errorMonitor`. Not `events.on`. |
| `os` | `EOL`, `platform`, `type`, `arch`, `endianness`, `availableParallelism`, `release` (empty) |
| `path`, `path/posix` | Paths of Linux |
| `process` | As the global |
| `querystring` | |
| `stream`, `stream/promises` | |
| `stream/web` | |
| `string_decoder` | |
| `url` | `URL`, `URLSearchParams`, `parse`, `format`, `resolve`, `pathToFileURL`, `fileURLToPath`, `domainToASCII` |
| `util`, `util/types` | `inspect`, `format`, `promisify`, `callbackify`, `inherits`, `deprecate`, `types`, `isDeepStrictEqual` and a few more |
| `crypto` | See below |
| `async_hooks` | Only `AsyncResource.bind` and `runInAsyncScope`. There is no `AsyncLocalStorage`: its value would be lost after `await`. |

**Every other module of Node,** such as `fs`, `net`, `http` or `child_process`, can be imported, because many packages import what they never use. Using something of it is an error.

| Instead of | Use |
| --- | --- |
| `fs` | Keep what you need in what you give, or ask a server |
| `http`, `https`, `axios`, `node-fetch`, `undici` | `fetch` |
| `net`, `tls`, database drivers | The server's HTTP interface, or a command in `runs` |
| `child_process` | A command in `runs` |
| `zlib` | A package such as `fflate` or `pako` |

## Crypto

| What | Node's `crypto` | `crypto.subtle` |
| --- | --- | --- |
| SHA-1, SHA-256, SHA-384, SHA-512 | Yes, and MD5 | Yes |
| HMAC | Yes | Yes |
| PBKDF2, at most 4,096 bytes and 10 million rounds for each block | Yes | Yes |
| AES-GCM with 128 or 256 bits and 12 bytes of `iv` | No | Yes |
| Signing with RSA (PKCS #1 and PSS), ECDSA (P-256, P-384) and Ed25519 | Yes | Yes |
| New keys | No. `createSecretKey(randomBytes(32))` makes one for HMAC. | HMAC, AES-GCM, ECDSA, Ed25519. **No RSA keys.** |
| Random numbers | Yes | Yes |

Keys can be PEM, DER or JWK, without a password. Ciphers such as `createCipheriv`, `scrypt` and Diffie-Hellman are missing.

## Requests

- **Flab sets some headers itself,** such as `host`, `content-length`, `connection`, `cookie` and `accept-encoding`, and refuses them from an extension. `host`, `content-length` and `connection` are left out instead if they say what Flab says ([0075](decisions/0075-where-typescript-runs.md#which-servers)).
- **`fetch` leaves alone names that it doesn't know,** as Node does. What would change the request and Flab can't do, such as `agent` or `dispatcher`, is an error.
- **`formData()` reads only forms of the kind `application/x-www-form-urlencoded`.**

## Where it differs from Node

- **No events of the process:** what `process.on` is told is never called. `process.version` is `''`.
- **Errors can lack the `code` or the kind that Node's have.** `assert.throws` hands on an error that doesn't match, instead of one of its own.
- **`isDeepStrictEqual` and `deepStrictEqual` refuse to compare** two requests, answers, streams or keys.
- **`util.inspect` shows some things differently:** long lines, proxies, a `DataView`, and what became of a promise.
- **Streams hold back after 16 KB,** and Node after 64 KB.
- **`process.nextTick` runs before the callbacks of promises.**
- **`captureRejections` of an `EventEmitter` does nothing.** A rejection is then reported by Flab.
- **`TextDecoder` can't decode in parts,** and `structuredClone` can't copy a `Blob`.
- There is no `Intl`, `DOMParser`, `XMLHttpRequest`, `WeakRef`, `Atomics` or `SharedArrayBuffer`.
- **Without `Intl`, everything with `toLocale…String` fails,** and so does `localeCompare` for more than plain letters.
- **A promise that fails while nobody listens is a mistake,** like any other. Else a list with a hole would look complete.
- **A mistake names the line in the author's file,** through the map of the builder.

## Licences

The code from npm that is part of this is listed in [vendor/README.md](../vendor/README.md#npm-parts-of-node-and-of-browsers-for-extensions).
