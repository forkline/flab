# 120. Why did a new conversation get nothing of its goal?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [a test of the notes of a goal](../../ui/tests/core/goal-notes.spec.ts), in WebKit. It pressed “Start one” and expected the card with the notes in the new conversation. No card was there, not that of the work item either. Does Flab lose the cards?

**Short answer:** no. The test was at fault. The press never arrived: the button moved down while it was pressed.

## Setup

- The page of the failed test.
- A test that holds back one thing: Flab's answer with the notes that the item reads again.

## Result

- The test changes the notes and allows writing from outside the page, as another tab would, and presses “Start one” right away.
- The item shows the notes above that button. When they come, the button moves down.
- In the failed page, the button had the keyboard and the conversation was as before. The notes were there by then.
- With the answer held back until the button was pressed down, and the press held for 0.3 seconds, the conversation had the same words as in the failed test, in both browsers. The press on the runner wasn't noted, so this is what fits and not what was seen there.
- A person reads the item before they press. Only something that writes at the very moment of their press could move the button under it, as under any list that changes.
- The test was so since the first commit here.

## What follows

- The test waits until the item shows what it has changed, and then presses.
- A new test brings the answer late. It fails without that wait, in both browsers, and passes with it.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/goal-notes.spec.ts --project=core --project=webkit -g "hears late"`, with and without the wait in `startOne`.

**Not tested:** Firefox.
