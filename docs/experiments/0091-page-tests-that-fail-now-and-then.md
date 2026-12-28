# 91. Why did page tests fail now and then?

28 December 2026 · Chromium 161 from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0057](../decisions/0057-the-field-is-flabs.md)

## Question

6 of 25 runs of the checks failed, each in another test of the page, and blocked automatic merges. Are the tests at fault or Flab, and can a person meet it?

## Setup

- The logs, page snapshots and traces of the failed runs.
- The suite in its 6 parts, 5 times each, as 30 jobs of a branch of its own.
- On one computer: single tests many times over, with the processor slowed through the browser's protocol, and with a delay at the place that was suspected.

## Result

| Test | Cause | At fault |
| --- | --- | --- |
| Answers for an old binding are dropped | It counted all answers that the sample data delays. Other panels were still reading. | Test |
| Live values follow what changes | Somebody who went up in a conversation right after the part below it changed its height was thrown back to the end, also in the same moment in which it grew. | **Flab** |
| Nothing is asked for tickets | It counted the requests of Today, which the page shows first and which asks for tickets itself. | Test |
| A press before the products are there | The button on Flab's page was below a tool that had just become lower. The press went into the tool, which was still drawn there, as in [72](0072-presses-before-a-tool-is-drawn.md). | Test |
| Taking back the writing of notes | The form said "Saved." before it had what was saved. The read right after a save gave the old answer until an event said that it changed. The button got a new meaning when the new one came, and the press didn't count. | **Flab** |
| "Add to the menu" | The page looked again by itself and took the button away, rightly. | Test |
| A panel without a Flab repository | The preview of the form stays in the page, hidden, with the same title. The check passed on it before the panel had its frame, or found both. | Test |
| What is written into a work item is there after a reload | The page was loaded again before the tool had sent that the writing was put away. | Test |
| Stages, with the keyboard in a narrow window | An element in a tool that is focused while the page is still changing to the narrow layout doesn't always get the keyboard. 3 of 1,800 tries, and 0 of 3,600 after waiting for that layout. | Test |

While looking at the fifth: a button that takes a right away waited again for each thing that changed, so whoever holds the right could keep it waiting. It doesn't wait any more ([0057](../decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared)).

## What follows

- A test that presses Flab's own page waits, as one that presses in a tool does, until a move of the pointer arrives there.
- A kept tool is looked for in its panel, not by the title of its frame.
- What was just written is read anew, also before the event.
- A failure that comes once in 30 jobs or less shows only when the suite runs many times over.

## Repeat it

Run `pnpm exec playwright test --shard=1/6` to `6/6` several times on runners of the same kind. For the focus: in a loop, make the window wide and narrow again, focus a `summary` in a tool, press `Enter` and see whether it opened.

Not tested: Firefox, Safari, macOS and Windows. Why a frame doesn't take the focus while the layout changes isn't known.
