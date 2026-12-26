# Changed libraries

Code from others that Flab can't use as it is. Everything here is a copy with as few changes as possible.

| Library | From | Changed |
| --- | --- | --- |
| [`rolldown_common`](https://crates.io/crates/rolldown_common/1.6.0) 1.6.0, MIT | crates.io | One line and one feature, below |

## `rolldown_common`

It asks for the feature `arbitrary_precision` of `serde_json`. Cargo gives every part of a program the same features, so Flab's own code gets it too. With it, serde can't read a number with decimals inside a type that has a `tag`. Then Flab loses the cost that an engine reports, without an error. [Experiment 17](../docs/experiments/0017-building-typescript-in-rust.md) has the details.

rolldown needs the feature only to read numbers in JSON files that don't fit into 64 bits. Here such a number is a mistake with a line, and the feature is gone.

- `Cargo.toml`: `features = ["arbitrary_precision"]` is removed from `serde_json`.
- `src/ecmascript/json_to_program.rs`: `n.as_str().parse::<f64>()` became `n.as_f64()`.
- `LICENSE` was added from rolldown's repository, because the package doesn't have it.

**With a new version of rolldown:** copy the package again, and make the same two changes if they are still needed. If rolldown doesn't ask for the feature any more, remove this folder and the lines in the main `Cargo.toml`. The test `a_known_cost_is_kept` fails if the feature comes back.

## `npm/`: parts of Node and of browsers, for extensions

JavaScript that `flab-extension` carries in the program, so that extensions can use more of npm ([experiment 52](../docs/experiments/0052-parts-of-node-in-the-engine.md)). Each file is the one of the package on npm, and a change has a comment or is listed here. It runs inside of the locked process, as the extension's own code does, so it can't do more than that. Cargo doesn't need npm or a network for it.

| Package | Version and date | Licence | What is taken | Changed |
| --- | --- | --- | --- | --- |
| [`assert`](https://www.npmjs.com/package/assert) | 2.1.0, 2023 | MIT | `build/` | `isDeepStrictEqual` and `deepStrictEqual`, to say what Node says: `cause` and `errors` of an error, `lastIndex`, an invalid date, `URL`, `Blob`, `WeakMap` and `Promise`. Where that can't be seen, as with a `Request`, it throws. |
| [`base64-js`](https://www.npmjs.com/package/base64-js) | 1.5.1, 2020 | MIT | `index.js` | No |
| [`buffer`](https://www.npmjs.com/package/buffer) | 6.0.3, 2020 | MIT | `index.js` | Knows `base64url`. Flab decodes UTF-8, as Node does for broken bytes. |
| [`events`](https://www.npmjs.com/package/events) | 3.3.0, 2021 | MIT | `events.js` | `errorMonitor`, and a `signal` for `once` |
| [`fetch-blob`](https://www.npmjs.com/package/fetch-blob) | 3.2.0, 2022 | MIT | `index.js`, `file.js` | `require` instead of `import`, no `streams.cjs`, `text()` decodes at once, a type is in lower case. Not 4.0: it waits for Node's own streams at the top of the module, which `require` can't, and adds files on disk. |
| [`formdata-polyfill`](https://www.npmjs.com/package/formdata-polyfill) | 4.0.10, 2021 | MIT | `esm.min.js` | `require` instead of `import`, the boundary is from `crypto` and not from `Math.random`, and ends with a new line |
| [`ieee754`](https://www.npmjs.com/package/ieee754) | 1.2.1, 2020 | BSD-3-Clause | `index.js` | No |
| [`path-browserify`](https://www.npmjs.com/package/path-browserify) | 1.0.1, 2020 | MIT | `index.js` | `format` puts the dot before `ext`, as Node does |
| [`punycode`](https://www.npmjs.com/package/punycode) | 1.4.1, 2016 | MIT | `punycode.js` | No. There is a 2.3.1, but `url` asks for 1. |
| [`readable-stream`](https://www.npmjs.com/package/readable-stream) | 4.8.0, 2026 | MIT | `lib/`, without what only runs in Node | No |
| [`string_decoder`](https://www.npmjs.com/package/string_decoder) | 1.4.0, 2026 | MIT | `lib/string_decoder.js` | An unknown encoding is a `TypeError`. As Node, it takes any view of bytes, refuses the rest, and starts anew after `end`. |
| [`url`](https://www.npmjs.com/package/url) | 0.11.4, 2024 | MIT | `url.js` | No |
| [`web-streams-polyfill`](https://www.npmjs.com/package/web-streams-polyfill) | 3.3.3, 2024 | MIT | `dist/ponyfill.es2018.js` | No. There is a 4.5.1, which comes only minified, in a form that can't be read. |

**With a new version:** download it with `npm pack --ignore-scripts`, read what changed, copy the same files, and make the same changes. The tests of `flab-extension` compare with Node.
