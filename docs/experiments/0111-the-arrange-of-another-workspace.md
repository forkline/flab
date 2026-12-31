# 111. Why did “Enter” on “Arrange” do nothing?

31 December 2026 · WebKit and Chromium from Playwright 1.66.1, on GitHub's `ubuntu-24.04` runners and on a Linux computer

## Question

The checks failed once in [a test of arranging](../../ui/tests/core/arranging.spec.ts), in WebKit. It gave the keyboard to “Arrange” and pressed `Enter`, and the bar “Arranging” never came. Does the button take a key and do nothing?

**Short answer:** no. The test was at fault. It pressed the “Arrange” of Today, which was still in front.

## Setup

- The page of the failed test.
- A probe that went to a workspace by its address 30 times, and each time read the heading right after.
- The steps of the test, with the page hearing of the new address later.

## Result

- The test opens Today, goes to `#x` and gives the keyboard to the button named “Arrange”. Today has one too.
- In WebKit, the heading was still “Today” right after the address changed, 4 times of 30. In Chromium never. The browser has the address before the page has heard of it.
- With the page hearing of it between the keyboard and the key, the test ended on the same page as on GitHub: the workspace, its “Arrange”, and no bar. The key went to a workspace that wasn't in front any more.
- A person can't be that early. They see the workspace in front before they press.
- The steps were so since the first commit here.

## What follows

- The test waits for the heading of the workspace before it looks for anything that other workspaces have too.
- A new test holds back what the page hears of the address. It fails without that wait, in both browsers, and passes with it.

## Repeat it

`FLAB_WEBKIT=1 pnpm exec playwright test tests/core/arranging.spec.ts --project=core --project=webkit -g "follows it late"`, with and without the wait in `open`.

**Not tested:** Firefox. Other test files open a workspace in the same way, and weren't changed.
