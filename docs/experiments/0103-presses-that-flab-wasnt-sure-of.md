# 103. Why did Flab ask about a press that was real?

30 December 2026 · Chromium 161 and WebKit 2413 from Playwright 1.66.1, on a Linux computer · For [0014](../decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens)

## Question

Two page tests failed now and then after what you press in a tool began to happen at once. In `at-once.spec.ts`, a press on "Make" brought the dialog instead of being done, once in 16 runs. In `talk-tricks.spec.ts`, Flab refused a press in a tool right after a message was sent, once on GitHub, in WebKit. Are the tests at fault or Flab?

**Short answer:** Flab in the first, the test in the second. Flab went by when the keyboard came into the tool. It now goes by where the last press was, and a few lines of its own in the page of each tool tell it.

## Setup

- Flab's page tests, with the time of each press, each `blur` and each look at the keyboard written down.
- Two tools in a workspace, pressed with the mouse and with keys.

## Result

### A press soon after one on Flab's page

A click into a tool soon after a press beside it was real, and Flab asked all the same.

- The test opens the tool with `Enter` in the command palette and clicks in the tool. In 10 runs with five tests at once, the click came 55 to 150 ms after the key went up, and the keyboard's move 195 to 290 ms after it.
- So the keyboard comes later than the press, by a time that depends on the computer. It says too little about the press.

Now a script of Flab's runs first in the page of every tool and tells Flab's page of each press there. What it tells, in Chromium and in WebKit:

| What happens in the tool | Told |
| --- | --- |
| A click, or a key such as `Enter` | Yes, with when it was |
| `Tab`, `Escape`, `Ctrl+K`, `Ctrl+I`, `Shift` alone, or a key that repeats while it is held down | No |
| The tool gets the keyboard | No |
| The tool's own code makes an event or calls `click()` | No |

- Flab is certain if the last press anywhere was in this tool, at most 5 seconds ago. Presses on Flab's own page and in other tools count for that too.
- If Flab isn't certain, it asks. Without a press in the tool, or the keyboard in it, it does nothing.
- The script never says which key it was.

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

- Where the last press was decides, and not how the keyboard moves.
- Whatever in Flab brings the keyboard into a tool calls `brings` first.
- A test that looks at the keyboard after a click does so one task later.

## Repeat it

The tests "a press in a tool counts right after one on Flab's page", "a click and a key count at once in each of two tools" and "a tool gets the map also if the browser says of the press a moment later" bring the moments about on purpose.

**Not tested:** Firefox and Safari, where Flab is never certain and asks.
