# 103. Why did Flab ask about a press that was real?

30 December 2026 · Chromium 161 and WebKit 2413 from Playwright 1.66.1, on a Linux computer · For [0014](../decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens)

## Question

Two page tests failed now and then after what you press in a tool began to happen at once. In `at-once.spec.ts`, a press on "Make" brought the dialog instead of being done, once in 16 runs. In `talk-tricks.spec.ts`, Flab refused a press in a tool right after a message was sent, once on GitHub, in WebKit. Are the tests at fault or Flab?

**Short answer:** Flab in the first, the test in the second. Flab went by the time between a press on its own page and the keyboard's move into the tool. It now goes by what was pressed.

## Setup

- Flab's page tests, with the time of each press, each `blur` and each look at the keyboard written down.
- A page with two tools in frames of another origin, without Flab.

## Result

### A press soon after one on Flab's page

Flab is sure of a press in a tool if the keyboard went there after the last press on Flab's page. If it went there within 150 ms of that press, Flab took it for that press's own doing: a Tab, or a dialog that closed. Then nothing was noted, and since the keyboard stayed in the tool, no later press there counted for certain until 6 seconds after the one on the page.

- The test opens the tool with `Enter` in the command palette and clicks in the tool. In 10 runs with five tests at once, the click came 55 to 150 ms after the key went up, and the keyboard's move 195 to 290 ms after it. A little faster, and the next press asks.
- So a person who clicks into a tool right after a press beside it was asked too.

What brings the keyboard into a frame, measured without Flab:

| What happens | Chromium | WebKit |
| --- | --- | --- |
| A dialog closes, by its button or `Escape` | Never goes into the frame | Never goes into the frame |
| The page calls `focus()` | `blur` in the same call | `blur` in the same call |
| Tab to something on the page | `focusin` before the next task | `focusin` before the next task |

- So what was pressed says more than the time does. Only Flab's own call and a Tab are no press in the tool. Flab marks its own calls, and now also the one after a panel closes.
- After a Tab that didn't go to something on the page in the same moment, the next move into a tool counts as that Tab. If it was a press after all, Flab asks.
- Any other move into the tool is a press there, however soon.

### A look between the click and what Flab does

For about 5 seconds after a message is sent, Flab takes the keyboard out of a tool again, one task after a click brought it there. The test clicked until the keyboard was in the tool, and looked 2 to 4 ms after the click. Flab took it back 0 to 2 ms after the click. A look in between took a click for one that counts.

| Test | Flab's task comes 30 ms late | Failed |
| --- | --- | --- |
| As it was | Yes | 5 of 5 in Chromium, 5 of 5 in WebKit |
| As it was | No | 0 of 20 in WebKit |
| It looks one task later | Yes | 0 of 5 in Chromium, 0 of 5 in WebKit |

The first row fails in the same line and with the same sentence as on GitHub. The test checks the same as before.

### The map of the agents

`showMap` read whether a press counted without waiting for the browser to say so, which [experiment 98](0098-four-more-page-tests-that-fail-now-and-then.md#a-press-that-the-browser-says-later) found for other requests. With that word 50 ms late, a tool got no map in 5 of 5 tries. It now waits in the same way, and only for a press in the panel that asks.

## What follows

- What a move of the keyboard means is told by what was pressed, and not by how long ago.
- Whatever in Flab brings the keyboard into a tool calls `brings` first.
- A test that looks at the keyboard after a click does so one task later.

## Repeat it

The tests "a press in a tool counts right after one on Flab's page" and "a tool gets the map also if the browser says of the press a moment later" bring the moments about on purpose. For the table: note `blur`, `focusin` and `keydown` in a page with a frame of another origin.

**Not tested:** Firefox and Safari, where Flab is never certain and asks.
