# 123. Does “Stop” in “Check it here” hold at every step?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on a Linux computer

## Question

[Record 122](0122-stop-before-anything-was-fetched.md) showed that “Stop” can come before Flab has begun. What does the form do with each answer that is still on its way, and can anything start after “Stop”?

**Short answer:** “Stop” was forgotten while the form still read which product the pull request is of, and the branch was fetched all the same. Nothing could start a command.

## Setup

- [The page tests of “Check it here”](../../ui/tests/core/check-here.spec.ts), with a `gh` and a remote that are files and programs of the test.
- Each thing that the form waits for, held back by itself: the pull request, the products, which product has the repository, the repository of a branch, the request for the branch, and its answer.

## Result

| Held back | After “Stop” or closing, before the change |
| --- | --- |
| The pull request | The form isn't there yet, and nothing is fetched |
| The products | Closing: nothing is fetched |
| Which product it is | “Stop”: “You stopped it”, and then the branch was fetched and shown. Closing, with or without “Stop” before, and then opening another: the branch was asked for twice |
| The repository of a branch | Closing after `Enter`: the branch was fetched |
| The request, or the answer | Nothing more happens |

- The form went on after the wait without asking whether it was still wanted. It was so since the first commit here.
- After “Stop”, “Try again” and another press on “Check it here” work as at first. An answer of what was stopped, let into the page when the next form is open, doesn't show there.
- A command starts only with a press on “Run … on my computer”, which needs what the form has fetched. After “Stop” the form has none of it, also when “Stop” is pressed in the moment in which the whole answer is in the page. No request to start a run was sent.
- When the answer comes just before the press on “Stop”, “Stop” is gone and the form is there. A click at its old place, `Enter` and `Space` started nothing, in a window of 1440 × 900, 1280 × 720, 390 × 844 and 844 × 390.
- What Flab had fetched whole when “Stop” came stays for a day, as what isn't used does. Nothing on the page can start it.

## What follows

- “Stop” and closing end the wait for the product too, and a closed form asks for no branch.
- The tests of what fetched all the same fail without the change, in both browsers. The others held before it, and stay as tests of what mustn't change.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/check-here.spec.ts --project=core --project=webkit -g "counts|closing|before the form|as the branch arrives|comes after the branch"`, with and without the change of the form.

**Not tested:** Firefox and Flab's window.
