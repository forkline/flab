# 122. Why was there no folder after “Stop”?

31 December 2026 · Chromium 161 and WebKit from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [the test of “Check it here”](../../ui/tests/core/check-here.spec.ts), in WebKit. It pressed “Stop” while Flab fetched, and then looked for what was half fetched. The folder for it wasn't there at all. Did Flab remove too much?

**Short answer:** no. The test was at fault. It pressed “Stop” before Flab had begun to fetch.

## Setup

- The page of the failed test.
- A test in which the request for the branch reaches Flab a second late.

## Result

- The form says “Flab is getting the branch” and has its “Stop” from the start. Flab makes the folder only once it has read the settings and the remote of the checkout.
- With the request late, the test failed with the same error as on GitHub, in both browsers.
- A person saw what is true: “You stopped it. Nothing was run.”
- The test was so since the first commit here.

## What follows

- The test waits until something is half fetched, and then presses “Stop”. So it also says that something was there to go away.
- A new test brings the request late. It fails without that wait, in both browsers.
- Looking at what else can be between the press and the commands found [a fault of Flab](0123-the-stop-that-was-forgotten.md).

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/check-here.spec.ts --project=core --project=webkit -g "hears of the fetch late"`, with and without the wait in `stopFetching`.

**Not tested:** Firefox.
