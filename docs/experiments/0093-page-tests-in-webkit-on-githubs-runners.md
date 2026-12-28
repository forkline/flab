# 93. Can the checks run the page tests in WebKit?

28 December 2026 · Playwright 1.66.1 with its WebKit 2413, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0108](../decisions/0108-the-desktop-app.md) and [0057](../decisions/0057-the-field-is-flabs.md)

## Question

Flab's window on Linux is WebKit, and the checks ran the page tests only in Chromium. One test failed in WebKit on one computer every time. Are these tests steady enough in WebKit to block a merge, and what does a person meet of what fails?

**Short answer:** yes. Three tests failed. Behind one was a fault of Flab, in every browser. After the fixes, 18 jobs of 18 passed.

## Setup

- The 804 `core` tests of the project `webkit`, in 6 parts, two at a time in each, as jobs of a branch of its own with a number of rounds at once.
- The page snapshots and traces of the failed jobs.
- On one computer: the test that failed there, with the events of the page and the steps of Playwright written down.

## Result

| Test | Seen | Cause | At fault |
| --- | --- | --- | --- |
| A press on “Commands” didn't open them (in “1,000 work items”) | 1 of 12 jobs, and once before, also on “Runs” | “Setup” comes into the navigation when the core has answered, which can be after the page is there. It pushed the buttons above “Settings” up. The press began on “Commands” and ended on “Workspaces”, so there was no click. | **Flab** |
| A made tool is kept, and sits on top of the runs | 1 of 18 jobs | The address changes before the workspace has the new panel, and the preview, which has the same title, passed for it. The arrangement was measured before it was the new one. | Test |
| A message is taken back in front of the text of a tool | Every time on the computer, in none of 12 jobs | While `click` waits for a button, Playwright tries it again with the button at another edge of what scrolls. In WebKit, a button that is a fraction of a pixel outside then moves by a pixel, waits again as [it does after every move](../decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared), and the next try moves it back. Whether it is outside depends on the fonts. A mouse moves nothing. | Test |

- With the first and the third fixed: 17 jobs of 18. With all three: 18 of 18.
- A job takes 7 to 13 minutes, the longest part of the tests in Chromium about 14. Installing WebKit's packages took 40 to 70 seconds, and once 19 minutes, when the mirror of the packages was slow.

## What follows

- The checks run the tests in WebKit, in 6 parts, beside those in Chromium. That is 6 more of the 20 jobs that a free account runs at once ([88](0088-releasing-after-the-checks.md)).
- “Setup” comes first among the buttons at the end of the navigation, where it moves none of them: at the side, in the narrow bar and at the top.
- **Still open:** the dock is in the middle of the window, so it moves all its buttons when “Setup” comes or goes.

**Not tested:** the window of the app itself, and the WebKitGTK of a system. A fault that comes less than once in 30 jobs can still be there.

## Repeat it

`pnpm test:webkit --shard=1/6` to `6/6` in `ui/`, several times, on runners of the same kind.
