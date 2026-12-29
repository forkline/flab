# 93. Can the checks run the page tests in WebKit?

28 December 2026 · Playwright 1.66.1 with its WebKit 2413, on GitHub's `ubuntu-24.04` runners and on a Linux computer · For [0108](../decisions/0108-the-desktop-app.md) and [0057](../decisions/0057-the-field-is-flabs.md)

## Question

Flab's window on Linux is WebKit, and the checks ran the page tests only in Chromium. One test failed in WebKit on one computer every time. Are these tests steady enough in WebKit to block a merge, and what does a person meet of what fails?

**Short answer:** yes. Six tests failed. Behind two were faults of Flab: one in every browser, one in WebKit.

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
| The line in the conversation had no keyboard after the map was closed | 1 job of the merge request | The test pressed the line a second time and closed the map at once. The message of the line arrived after “Close”, and Flab opened the map again. No person is that fast. | Test |
| A new map had the keyboard on no row | 1 of 30 rounds of its test | See below. | **Flab** |
| The form of a connection stuck out on a phone, in one theme | 4 of 5 rounds of its sixth, never before | Measured right after the tiles came, they were 52 pixels wider than the page. The pictures taken a moment later fit. It didn't happen on the computer. | Test |

- With the first and the third fixed: 17 jobs of 18. With the first three: 18 of 18.
- Then each of the 39 tests where the keyboard goes into a tool ran 30 times, and all tests 5 times. Of the first, 7 jobs of 8 passed: one found the late message again, which the first fix of that test didn't wait for. WebKit tells the page later that the keyboard went to another frame, so the test still saw it in the map. Of the second, 26 jobs of 30 passed, and the form failed in the others.
- The last two fixes of the tests ran only on the computer, not on GitHub.
- A job takes 7 to 13 minutes, the longest part of the tests in Chromium about 14. Installing WebKit's packages took 40 to 70 seconds, and once 19 minutes, when the mirror of the packages was slow.

### The keyboard in a new map

- WebKit ignores `focus()` in a frame of another origin that nobody has used, unless it handles something that a person did (`Element::focus` in WebCore). The map is such a frame: it's new, and what the person pressed is in the conversation.
- **A test that looks into a frame counts as somebody using it.** So the tests saw a row with the keyboard, mostly. In 3 openings with nothing looking into the map, no row got it, also without any delay.
- Somebody at Flab's own window on Linux then has the keyboard in the map and on no row, and the arrows did nothing. Now the first arrow, Home or End brings it to the tree. Its test looks into the map only after the key, and fails without the fix.
- A test of where the keyboard goes within a frame has to keep out of that frame until the end.

## What follows

- The checks run the tests in WebKit, in 6 parts, beside those in Chromium. That is 6 more of the 20 jobs that a free account runs at once ([88](0088-releasing-after-the-checks.md)).
- “Setup” comes first among the buttons at the end of the navigation, where it moves none of them: at the side, in the narrow bar and at the top.
- **Still open:** the dock is in the middle of the window, so it moves all its buttons when “Setup” comes or goes.

**Not tested:** the window of the app itself, and the WebKitGTK of a system. A fault that comes less than once in 30 jobs can still be there.

## Repeat it

`pnpm test:webkit --shard=1/6` to `6/6` in `ui/`, several times, on runners of the same kind.
