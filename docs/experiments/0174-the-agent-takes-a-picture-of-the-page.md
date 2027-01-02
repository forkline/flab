# What can take a picture of a local page for an agent, and go nowhere else?

2 January 2027 · Chromium and Chrome 159, Firefox 162, Linux, Claude Code 2.1.358, OpenCode 2.6.6 · For [the agent looks too](../decisions/0111-the-page-of-a-server-on-this-computer.md#the-agent-looks-at-it-too)

## Question

An agent should open the page that you have in the preview, take a picture of it and check its own work. What takes the picture, with nothing downloaded? Can it be kept away from Flab and from other addresses? Does it always end? And does the picture reach the model?

## Setup

- The installed browsers without a window, each as a child of the trial, with an empty profile in a temporary folder.
- **Chromium and Chrome** were told what to do in the DevTools protocol over two pipes (`--remote-debugging-pipe`), so no port was open. **Firefox** with `--screenshot`, because it speaks its protocol only over a port.
- Plain servers of Node.js: one for the page, one in place of Flab, one for another address.
- Then Flab itself: with the real OpenCode and a fake model, and with the real Claude Code (Haiku) in a temporary folder.

## Result

| Tried in Chromium and Chrome | What came |
| --- | --- |
| Start, load, picture, end | 0.9 to 1.3 s together. After the pipe was closed, it was gone within 0.1 s, also with a page in an endless loop, and its profile could be removed. |
| 1280 × 800, 390 × 844 as a phone, and a part of a page of 5,122 pixels | The right sizes, 12 to 64 KB |
| A redirect, or `location = …` at once or later, to Flab or another address | Stopped before it asked, with `Fetch.enable` for documents. No picture. |
| A frame, a `fetch` and a WebSocket to Flab | With that alone, the WebSocket still reached Flab. With `--host-resolver-rules=MAP *:<port> ~NOTFOUND` nothing did. |
| An image that never ends | A picture after the limit |
| A server that never answers, an endless loop | No picture, and it ended |
| `alert`, `window.open`, errors in the console, a 404 | Dismissed, never opened, and each error was told |

| Tried in Firefox | What came |
| --- | --- |
| A picture | 1.0 to 1.2 s |
| A redirect to Flab | **It reached Flab,** and the picture was of it |
| A page that never finishes | It didn't end by itself |

| Does the picture reach the model? | What came |
| --- | --- |
| Claude Code | Yes. A number and three circles that were only drawn on the page came back right, 3.7 s after the question (two conversations, two short messages in each), without a question to the person in the mode that asks. Claude Code also keeps a copy of the picture in its own folder for the session. |
| OpenCode | Yes, as an image in the next request, also when the operation was called from its script |

## What follows

- **Chromium's family takes the picture** (Chromium, Chrome, Edge, Brave), started by Flab over pipes. Firefox doesn't, because nothing holds it at one address.
- **Both walls are needed:** the interception for where the page goes, and the rule for names for all else that it asks for.
- **The agent asks with an operation of `flab mcp`,** which both engines already have. Nothing had to change in Flab's adapter for Claude Code.
- **The step in the conversation has to be known by more than one name.** Claude Code calls Flab's server `flab_` with the beginning of the session's id, and OpenCode calls the operation from its script, so that the step would only say "execute".
- **Clicking and typing would take** a browser that stays between two calls and ends with the turn, names for the elements of a page (from its accessibility tree), and `Input.dispatchMouseEvent` and `Input.insertText`. The walls stay the same. What changes is what it can do: a press can order or delete something on that server.

**Not tested:** Edge, Brave, a Mac, Chromium as a Snap, and a Linux that allows browsers no sandbox of their own. There it doesn't start, and the agent hears that. Flab never switches the sandbox off.

## Repeat it

`crates/flab-core/src/page_look/browser.rs` has all that is told to the browser. `ui/tests/core/page-look.spec.ts` tries the walls with the real Chromium, and `crates/flab/tests/runs/page_look.rs` the limits, and OpenCode with a fake model. For Claude Code, start Flab as in [0169](0169-one-batch-with-real-engines.md#repeat-it), open a page beside the conversation on which a number is drawn in a `canvas`, and ask for that number.
