# 84. What did the browser tests find in WebKit?

27 December 2026 · Playwright 1.66.1 with its WebKit 2413, WebKitGTK 2.54.5, Linux x64 · For [0001](../decisions/0001-flab-runs-factories.md), [0014](../decisions/0014-isolated-tools.md), [0027](../decisions/0027-signing-in-a-page.md) and [0057](../decisions/0057-the-field-is-flabs.md)

## Question

[Experiment 81](0081-can-flab-be-a-desktop-app-with-tauri.md) left faults of the page in WebKit, the engine of the app's window, and failing browser tests that nobody had traced. Where do they come from?

**Short answer:** most failures came from the notice "This browser can't keep a tool completely offline", which takes room above everything and which the app doesn't have. Behind others were faults of the page, now fixed. Two things a page can't solve: WebKit can send a pass to a stranger, and a tool in a loop can take all the memory of the computer. The app now stops both.

## Setup

The `core` tests in Playwright's WebKit, with a user agent that says it is the app (`ui/playwright.config.ts`). For the window: the prototype of experiment 81, driven with WebKitWebDriver and `xdotool`, and for closing and opening it again the app itself, `flab-app`, driven with `xdotool`, each on an X server of its own and in a namespace of its own.

## Result

| What was seen | Why | Now |
| --- | --- | --- |
| A change shows after 15 seconds | WebKit holds back the end of a burst of chunks | The core sends a comment 20 ms after each burst. In the window, a run that began to wait then showed within 0.2 s |
| Closing the window drops what you hadn't sent | Not for a message: in the window of the app, it was there again, also when the window was closed 50 ms after the last key. What was typed for a new work item, a run or an agent was lost, in every browser | Those are kept too |
| A press on a conversation does nothing while the keyboard is in a field of Flab | Not the page. The measurement had first switched WebDriver into the frame of the tool, after which WebKit takes the tool to have the keyboard although the page says that the field has. With presses alone, the conversation opens | Nothing to fix |
| A press in a tool right after writing does nothing | The line "Press Enter to use the keys here" came as soon as the press began, and made the tool lower before it ended. Also in Chromium | The line takes its room a second later |
| A press on a button that was just scrolled to does nothing, although it looks ready | The wait of a button began again only at the press. Also in Chromium | It begins again while you scroll |
| A long conversation jumps away from its end | WebKit doesn't keep the place when an entry that it skipped (`content-visibility`) gets its real height | The last two entries are laid out at once |
| "Open it" for an outside link does nothing | `window.open` after the dialog closed | It opens from the press |
| A link to a heading stops the tool | WebKit says that the frame loaded | The page asks the tool whether it is still there |
| The keyboard doesn't go back to the tool after a question of Flab | When the dialog closes, the keyboard is still on its button | It goes back once the dialog is gone |
| An error in a tool is only "Script error." | WebKit hides file and line of what a timer or an event throws in a page without an origin | The library runs those in a `try` |
| Many tests about keys, presses and what is in view | The notice about the browser takes their room. With the same notice in Chromium, most of them fail there too | The tests say that they are the app |
| The clipboard, touch, the words of a failed `fetch`, scrolling to what is skipped, smooth scrolling, the colour behind a dark button | The test expects what only Chromium does | Changed, or left out with the reason in [Flab UI](../../ui/README.md#tests-in-webkit) |

### A tool in a loop can take all the memory

WebKit runs a page and all its tools in one process. A tool that only loops freezes the window. A tool that also sends messages in the loop fills memory, because the page never gets to take them: a test with `for (;;) window.port.postMessage(…)` grew the process from 66 MB to 3.5 GB in 8 seconds, about 540 MB each second, until a limit of 4 GB ended it. Without a limit, it took about 39 GB and the computer ran out of memory. In Chromium the tool has a process of its own, and closing it ends it.

Nothing in the page can stop this, because the page doesn't run. The app does: it watches the process from outside and ends it at a limit ([experiment 85](0085-a-tool-that-takes-all-the-memory.md)).

### A stranger gets a pass

A program takes Flab's port while Flab is down, answers the page's question for a proof with something else, and keeps the connection. Flab gets its port back, and the page has it prove itself over a new connection. WebKit then sent `GET /api/events` with the pass over the connection that the program had kept. The real Flab accepted that pass. The question goes without credentials, and [experiment 70](0070-a-stranger-on-labs-port.md) found that Chromium and Firefox use the connection of such a request for no others. WebKit does. **Open** in Safari, in [0027](../decisions/0027-signing-in-a-page.md#consequences).

**In the window of the app** the same happened: with a page that asks as Flab's does, the stranger got five requests with a pass over the connection that it had kept. With Flab's own page we saw it in none of 7 tries, because the connections had ended by then. Now the app ends all connections of its windows when Flab ends, and lets none begin until Flab is back. Then the stranger hears nothing at all, not even the page's questions.

## What follows

- A test with a tool in a loop never runs in WebKit. `pnpm test:webkit` leaves those out.
- The app has a limit for the memory of a page, and a stranger gets no pass in it. We know no way to do either in the page.

**Not tested:** the window of the app for the line about the keys and for scrolling; Safari on a Mac; a finger in WebKit; a screen reader.

## Repeat it

`pnpm test:webkit` in `ui/`. The memory only in a disposable container with a limit of memory: the flood in `ui/tests/stuck.spec.ts`, which is left out in WebKit. The pass: `ui/tests/core/stranger.spec.ts`, the test that is marked to be fixed in WebKit, run as if it weren't.
