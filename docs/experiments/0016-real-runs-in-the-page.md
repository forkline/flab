# 16. How far is the page behind a real run?

23 December 2026 · Chromium 161 and Firefox from Playwright 1.66.1, on Linux, on an AMD Ryzen 9 5950X

## Question

The page now shows real runs, live ([0017](../decisions/0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again)). How long does a change take to appear, how much does the page ask for, and did the tools get slower?

## Setup

- A debug build of `lab serve` with a temporary home folder, and engines that follow a script and take almost no time.
- 20 runs with three stages each, started and accepted in the page. The first 10 with one tab, the others with three.
- The clock of the page against the times in Lab's own record.
- `pnpm bench` before and after the change.

## Result

**Until it's on the screen:**

| | Median | Longest |
| --- | --- | --- |
| From "Start the run" to the run in the viewer | 62 ms | 81 ms |
| From the question in the record to the question in the viewer | 95 ms | 209 ms |
| From "Accept" to the branch in the viewer | 185 ms | 200 ms |

The core looks for changes every 200 ms, and that is most of it.

**Requests for each run:** about 21 with one tab, and 40 with three. There was one stream of events in both cases.

**The tools,** isolated, before and after:

| | Before | After |
| --- | --- | --- |
| Open the viewer | 85 ms | 67 ms |
| Show a 50,000-line diff | 46 ms | 29 ms |
| Late frames while scrolling it | 2 of 179 | 0 of 181 |
| Memory for 8 viewers with a small diff | 170 MB | 189 MB |
| Memory for 8 viewers with the large diff | 314 MB | 333 MB |

We measured each only once, so small differences mean little.

**Firefox:** signing in, starting, asking before a cancel, accepting, and a core that goes away and comes back all worked. The page warned that tools aren't completely offline there.

## What follows

- Fast enough. Nobody waits for the page.
- The number of requests grows with the number of tabs, because each tab reads for itself. If that ever matters, the tab that reads the events could also pass on what it read.
- The viewer needs a little more memory than before. It shows more.

**Not tested:** hundreds of runs, a slow disk, a core on another computer, and Safari.

## Repeat it

`pnpm build:tests`, then `node tests/core/measure.ts` and `pnpm bench`, all in `ui/`.
