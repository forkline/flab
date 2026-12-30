# 99. Why did two more page tests fail now and then?

30 December 2026 · Chromium 161 and WebKit 2413 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0057](../decisions/0057-the-field-is-flabs.md)

## Question

A run of the checks on main and one of a merge request that only changes documents failed, each in one test that had passed before. Are the tests at fault or Flab, as in [98](0098-four-more-page-tests-that-fail-now-and-then.md)?

**Short answer:** Flab, both times. One fault was repaired already. The other let a button count the moment it could.

## Setup

- The page snapshots and pictures of the failed jobs.
- On one computer: each test many times over, on all processors and on two, with four tests at once.
- Each failure made on purpose, with a request held back.

## Result

| Test | Cause | At fault |
| --- | --- | --- |
| A ticket that a person sends to a conversation (WebKit) | The first row of [98](0098-four-more-page-tests-that-fail-now-and-then.md), in another test. The card arrived while the test filled the field, the page put the keyboard back on "Add", and the words went nowhere. So "Send" stayed off. The run didn't have the repair yet. | **Flab**, repaired in 98 |
| With the keyboard alone, on a phone, and with a long name (Chromium) | "Show the preview" appeared as a button that counts, and was switched off a moment later. The test looked in between, and its `Enter` then did nothing. | **Flab** |

### A button that counts the moment Flab has built the tool

The checks failed on the card as it was before [the preview opened by itself](../decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything).

- The card of a tool that the agent made said first "Flab is building it.", with only "Put it away". Building can take longer than the half second that everything waits.
- The button that came with the answer was ready at once. It was switched off only when the browser saw that the card had changed its size, which is after the page has changed and before it is drawn.
- With a tool that may do nothing, the card was as high before as after. Then nothing switched the button off, and it stood where "Put it away" had been.
- The card with the preview has "Keep it…" from the start, pale until the tool is built. It became ready at once in the same way.
- Now everything waits from the moment Flab's answer is shown. A card that a question has taken away says nothing, and leaves the buttons of the question alone.

| The card as it was | As it was | With the repair |
| --- | --- | --- |
| The test, with the look at the button at the moment it appears | 8 of 8 failed, as on the runner | 0 of 8 |
| A test of the tool that may do nothing | 4 of 4 failed | 0 of 80 |
| The test as it was, on all processors | 0 of 60 failed | 0 of 20 |
| The test as it was, on two processors | 0 of 100 failed | 0 of 50 |

| The card with the preview | Without its repair | With both |
| --- | --- | --- |
| "Keep it…" is still pale when the card first has the tool | 5 of 5 failed | 0 of 50 |
| A tool built after the question came leaves "Allow once" as it is | 5 of 5 failed | 0 of 50 |

The picture taken just before the key shows the keyboard in the field. So the wait that begins when the keyboard comes from outside wasn't the cause. Focusing the button scrolls only inside the part above the field, which doesn't move it.

## What follows

- What an answer of Flab adds to the strip, or makes available, makes its buttons wait, said where the answer is taken in. A watch on sizes is for what nobody announces.
- What says that must still be on the screen.

## Repeat it

`pnpm exec playwright test tests/core/talk-tools.spec.ts --repeat-each=50`. For the button: hold back `api/tools/*/preview` for more than half a second, and note `aria-disabled` in a `MutationObserver`.

**Not tested:** WebKit on this computer, where it doesn't start, and Firefox. The first failure was made in Chromium, by typing key by key after the field got the keyboard.
