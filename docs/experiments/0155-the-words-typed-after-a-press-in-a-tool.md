# 155. Where did the words go that were typed after a press in a tool?

31 December 2026 · WebKit 2413 and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

Two tests press a field in a tool and type: “who presses a field in the tool types there” and “who goes from the field for a change into the tool writes there”, both in [making.spec.ts](../../ui/tests/core/making.spec.ts). In WebKit they failed now and then, and the field missed what was typed. Can the page lose it for a person too?

**Short answer:** yes. Flab took the keyboard out of the tool after nearly every such press, and gave it back when it heard that somebody had pressed there. What was typed in between was lost, or landed in Flab's own field. Now Flab hears of the press before it takes anything.

## Setup

- The pages of three failed runs on GitHub. They say where the keyboard was in the end, and not in which order things happened.
- Commit `e5e7571` with a log of every press, key and change of focus, of what the script in the tool's page told, and of what Flab did about it. The script also sent a message to Flab's window for each press, which Flab only logged. Both tests ran 20 times each in WebKit. In 6 of each 20, the word over the script's port was held back for 60 ms.
- Three new tests that hold that word back in the same way, on commit `48020ad` with and without the repair.

## Result

**What the log shows.** For a few seconds after somebody wrote in Flab's field, Flab takes the keyboard out of a tool unless the script in the tool's page tells of a press there ([decision 57](../decisions/0057-the-field-is-flabs.md)).

1. The press takes the keyboard into the tool.
2. Flab hears that its window lost the keyboard, and takes it back 0 to 5 ms later.
3. The word over the port arrives 1 to 8 ms after that, and Flab gives the keyboard back.

This was so in 39 of 40 runs. In the other one the word came in time. The keyboard moved twice for one press, and a key had two ways to get lost:

- **It comes before the word.** Flab then takes it for a sign that the person is in Flab, and doesn't give the keyboard back at all. With the word 60 ms late, that happened in 12 of 12 runs. The end was the same as on GitHub: the words were in Flab's field, or the keyboard was on the first line of the strip, where no key does anything. That this order was the reason on GitHub too is likely and not shown, because those runs have no log.
- **It comes right after the word.** In one of 28 runs without a delay, Flab had given the keyboard back, and the key 1 ms later still arrived in Flab's page. The tool got “da Lovelace”. Why WebKit does that isn't known.

**What the person loses.** The first letters, or all that they type until they press again. Right after `Enter` in Flab's field, the words land in that field, and the next `Enter` would send them to the agent.

**A message to the window is there in time.** In all 39 runs, the message to Flab's window arrived before Flab moved the keyboard. A likely reason is that the page sends it before the press moves the keyboard, and that it waits in the same line as Flab's own timer. That isn't checked in WebKit's code.

**The same thing after a change of workspace.** Somebody writes in Flab's field, goes back with the browser's button and presses into a tool there. Flab still took them for somebody who writes, and brought the keyboard to a strip that wasn't on the screen any more.

| Test | Without the repair | With the repair |
| --- | --- | --- |
| The two tests as they were, WebKit | 27 of 28 passed (with the log) | 8 of 8 passed |
| The two tests with the port 60 ms late, WebKit | 0 of 4 passed, and 0 of 12 with the log | 8 of 8 passed |
| The two tests with the port 60 ms late, Chromium | 0 of 4 passed | 4 of 4 passed |
| Back to another workspace, with the port 60 ms late, WebKit | 0 of 2 passed | 4 of 4 passed |
| Back to another workspace, with the port 60 ms late, Chromium | 0 of 2 passed | 2 of 2 passed |

The 8 runs of the tests as they were prove little alone, since they passed nearly always before. The late port shows more: every move of the keyboard would have cost a key there.

## What follows

- The script tells of a press with the mouse or a finger with a message to Flab's window too. The port stays, for the keys and in case the message is late.
- A tool can send messages to the window as well. So the script makes a secret before anything of the tool runs, gives it to Flab with the port, and names it with each press. Any other message still stops the tool, with two exceptions: the script's first message, which brings its port and the secret, and the word `flab:pressed`, with which a tool lets the page use a press to open an address ([experiment 95](0095-does-a-press-in-a-tool-open-a-window.md)). A tool can send both itself. Of the first kind only the first one counts, and that is the script's. The second gives it no keyboard and opens nothing by itself, and thousands at once stop the tool. A tool that only says that somebody pressed in it gets nothing by that, also with a secret that it tried to give Flab before. That has tests.
- The rule stays as it was: without a person's press, a tool doesn't keep the keyboard.

## Repeat it

`pnpm build:tests`, then in `ui/`: `FLAB_WEBKIT=1 pnpm exec playwright test tests/core/making.spec.ts tests/core/talk-tricks.spec.ts --project=webkit --project=core -g "tells of the press late|goes back to another workspace" --repeat-each=2`. To see them fail, take `first.js`, `host.ts` and `preview-keyboard.ts` from commit `48020ad`.

**Not tested:** Firefox, Safari on a Mac, Flab's own window, a real finger, and how often a key was lost in Chromium without the delay.
