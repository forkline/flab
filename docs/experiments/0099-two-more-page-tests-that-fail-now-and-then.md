# 99. Why did two more page tests fail now and then?

30 December 2026 · Chromium 161 and WebKit 2413 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0057](../decisions/0057-the-field-is-flabs.md)

## Question

A run of the checks on main and one of a merge request that only changes documents failed, each in one test that had passed before. Are the tests at fault or Flab, as in [98](0098-four-more-page-tests-that-fail-now-and-then.md)?

**Short answer:** Flab, both times. One fault was repaired already. The other let a button count the moment it appeared.

## Setup

- The page snapshots and pictures of the failed jobs.
- On one computer: each test many times over, on all processors and on two, with four tests at once.
- Each failure made on purpose, with a request held back.

## Result

| Test | Cause | At fault |
| --- | --- | --- |
| A ticket that a person sends to a conversation (WebKit) | The first row of [98](0098-four-more-page-tests-that-fail-now-and-then.md), in another test. The card arrived while the test filled the field, the page put the keyboard back on "Add", and the words went nowhere. So "Send" stayed off. The run didn't have the repair yet. | **Flab**, repaired in 98 |
| With the keyboard alone, on a phone, and with a long name (Chromium) | "Show the preview" appeared as a button that counts, and was switched off a moment later. The test looked in between, and its `Enter` then did nothing. | **Flab** |

### A button that counts the moment it appears

- The card of a tool that the agent made says first "Flab is building it.", with only "Put it away". Building can take longer than the half second that everything waits.
- The button that came with the answer was ready at once. It was switched off only when the browser saw that the card had changed its size, which is after the page has changed and before it is drawn.
- **A tool that may do nothing makes a card of the same height before and after.** Then nothing switched the button off at all, and it stood where "Put it away" had been. A press on its way to that one opened the preview.
- Now everything waits from the moment Flab's answer is shown.

| | As it was | With the repair |
| --- | --- | --- |
| The test, with the look at the button at the moment it appears | 8 of 8 failed, as on the runner | 0 of 8 |
| A test of the tool that may do nothing | 4 of 4 failed | 0 of 80 |
| The test as it is, on all processors | 0 of 60 failed | 0 of 20 |
| The test as it is, on two processors | 0 of 100 failed | 0 of 50 |

The picture taken just before the key shows the keyboard in the field. So the wait that begins when the keyboard comes from outside wasn't the cause. Focusing the button scrolls only inside the part above the field, which doesn't move it.

## What follows

- What an answer of Flab adds to the strip makes its buttons wait, said where the answer is taken in. A watch on sizes is for what nobody announces.

## Repeat it

`pnpm exec playwright test --repeat-each=50` with the name of the test. For the button: hold back `api/tools/*/preview` for more than half a second, and note `aria-disabled` in a `MutationObserver`.

**Not tested:** WebKit on this computer, where it doesn't start, and Firefox. The first failure was made in Chromium, by typing key by key after the field got the keyboard.
