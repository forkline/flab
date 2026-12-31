# 108. Why did a press on "Open … large" not open the tool?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test that what fails in a preview goes to the agent with one press](../../ui/tests/core/talk-tools.spec.ts), in Chromium, on a branch that changes only another test. "Ask the agent to fix it" didn't come in 20 seconds. The tool of that test connects and then throws five errors from timers. Were the errors lost on their way to Flab?

**Short answer:** no. Flab had them and showed the first one. The press on "Open … large" never opened the tool: the button moved up as it was pressed, and the press went into the preview below it.

## Setup

- The page of the failed test as it was 20 seconds later: still the workspace, with the alert "It broke" in the preview. The first line of the conversation had the keyboard and said "Press Enter to use the keys here", which it does after a frame took the keyboard.
- A probe that noted, at each frame, where the button is and whether it counts.
- A test that holds back one thing at a time: Flab's answer with the preview of the tool, or the tool's files.

## Result

- The card of a preview is there before Flab has built the tool, with "Open … large" in its heading, and that button counted half a second later.
- Flab's answer adds a sentence about what the tool may do below the preview. The conversation's strip hangs from its bottom, so the heading with the button moved up 28 px.
- The button waits again after that. A press that is on its way at that moment doesn't meet the button: at its old place is the preview, a frame of its own, or the alert.
- With the answer held back until the button counted, then let through, a press at the old place left the page as the failed test's: same focus, same line, same alert, no "Ask the agent to fix it". The press itself wasn't noted on the runner, so this is what fits and not what was seen there.
- With the tool's files held back for 0.3, 1.5 and 5 seconds, the page of the tool opened and had the button each time. An error is kept in the tool's own page until Flab has connected, so one that comes early isn't lost, and the page of the tool runs it anew.
- A probe with the same steps, without holding anything back, opened the page 20 times of 20 before the repair. The answer has to take more than half a second, and then come in the moment between the last look at the button and the press.
- The same held-back press was lost in the same way at `b2f90c3`, before [Flab's script in each tool's page](https://github.com/forkline/flab/pull/45), at `b6ad981`, with it, and at `a290c01`, with [the Work page](https://github.com/forkline/flab/pull/43). The button moved 28 px each time. So neither brought it: the button and the sentence are from [when the preview began to open by itself](https://github.com/forkline/flab/pull/28). How often the moment comes before and after those two changes wasn't measured.

## What follows

- "Open … large" counts only once Flab has answered, as "Keep it…" already counts only once the tool is built. Until then it is pale, and from then on its card has its full height.
- The new test holds the answer back and fails without the change. The test that failed is as it was.
- A person who pressed in that moment saw no page open. The press was in the preview, so Flab took the keyboard out of it, and the tool and its error stayed in the conversation. Nothing was kept or sent: a preview can do nothing outside of itself.

## Repeat it

`pnpm exec playwright test tests/core/talk-tools.spec.ts -g "Open “Plain” large"`, with and without the change of the card.

**Not tested:** Flab's window and Firefox.
