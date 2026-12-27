# 86. What does the oldest WebKitGTK of the app lack?

27 December 2026 · WebKitGTK 2.42 to 2.54 by their sources, Playwright 1.66.1 with its WebKit 2413 · For [0108](../decisions/0108-the-desktop-app.md)

## Question

[Experiment 85](0085-a-tool-that-takes-all-the-memory.md) found that the conversation tool calls `requestIdleCallback`, which WebKit doesn't have. The app runs with WebKitGTK 2.42 or later. What else does Flab call that Chromium has and one of these doesn't? And why did no test notice?

**Short answer:** `requestIdleCallback` is in none of them, and 2.42 lacks four more things that Flab called. Playwright's WebKit is far newer than any release and has all of them. The tests in WebKit now take them away, and every test fails if a tool of Flab's own shows an error.

## Setup

- The page, the tool library and the tools searched by name, and with the [compatibility data of MDN](https://github.com/mdn/browser-compat-data) 8.1.14, which says for Safari since when something is there. It says nothing about WebKitGTK.
- For WebKitGTK, the source of the tags `webkitgtk-2.42.0` to `webkitgtk-2.54.0`: what is on by default in [`UnifiedWebPreferences.yaml`](https://github.com/WebKit/WebKit/blob/webkitgtk-2.42.0/Source/WTF/Scripts/Preferences/UnifiedWebPreferences.yaml) and `OptionsList.h`, and what `Element+CSSOMView.idl`, `AbortSignal.idl` and `DOMURL.idl` declare. Read on 27 December 2026.
- Playwright's WebKit, asked what it has.

## Result

| What Flab used | WebKitGTK has it | Without it | Now |
| --- | --- | --- | --- |
| `requestIdleCallback` | In no version up to 2.54 | An error in each conversation with a change, and no short change opened by itself | The conversation waits 20 ms |
| `AbortSignal.any` | From 2.44 | Flab hears no news, and tools run no command | The library fills it in |
| `Element.checkVisibility` | From 2.44 | Errors where tools and the page ask what can be seen | The library fills it in |
| `Map.groupBy` | From 2.44 | Work items, what came in since you looked and the end of the day fail | The library fills it in |
| `URL.parse` | From 2.46 | An answer with a link isn't drawn | The library fills it in |
| `user-select` without `-webkit-` | Not up to 2.54 | A copy from a change takes the line numbers along | Both are written |

Flab can do without the rest, and nothing was changed for them:

| What | WebKitGTK has it | Without it |
| --- | --- | --- |
| `content-visibility` | From 2.46 | The browser skips nothing, so a long conversation is slower |
| `scrollbar-width`, `scrollbar-gutter` | From 2.46 and 2.48 | A scrollbar looks different |
| Animations by scrolling | From 2.48 | A list of commands doesn't fade at its end. The style asks first. |
| `field-sizing` | From 2.52 | A field keeps its height while you write |
| CSS scroll anchoring | From 2.54 | What arrives above what you read moves it |
| `closedby` on a dialog | Not up to 2.54 | A press beside a dialog doesn't close it. Esc and its buttons do. |
| `moveBefore` | Not by default in any | The library already moves in another way |

**No test noticed** for two reasons. Playwright's WebKit says that it is version 27.2, newer than any WebKitGTK release, and has all of the first table but the prefix. And nothing looked at the errors that a tool shows: a test passed with the error on the page.

**Looking at them found one more.** While a panel was arranged, the run viewer said "Error in this tool: Script error.", in the app as in the tests. It was the browser's complaint about a `ResizeObserver`, which the library leaves out by its name. A tool's page has no origin, so WebKit gives it no name: the event says `Script error.`, without an error, a file or a line. A throw that nothing caught looks the same there. The library now leaves such an event out. What a timer, a frame, an event or an observer throws is still told, because the library catches it itself ([experiment 84](0084-what-the-tests-found-in-webkit.md)).

## What follows

- [`ui/tool/src/engine.ts`](../../ui/tool/src/engine.ts) fills in what 2.42 lacks, for the page and for every tool. A browser that has something keeps its own. When the app needs 2.46, the file can go.
- [`ui/tests/oldest.ts`](../../ui/tests/oldest.ts) takes the same away, for all tests in WebKit and for one test in Chromium. What a newer browser gets has to be added to it. `content-visibility` and the CSS can't be taken away like that.
- A test fails if a tool of Flab's own shows an error.

**Not tested:** WebKitGTK 2.42 itself, or any release for the second table.

## Repeat it

`pnpm test` in `ui/` has `tests/core/oldest.spec.ts`, and `pnpm test:webkit` runs the `core` tests without these.
