# 12. Are blocks fast enough, also with a lot of data?

23 December 2026 · Linux 6.18, Ryzen 9 5950X, Chromium 161 headless · Led to [0028](../decisions/0028-shape-of-blocks.md)

## Question

1. Is the run viewer as fast as before, now that it's built from [blocks](../blocks.md)?
2. Can a table show 10,000 rows, and a log a million lines that arrive in pieces?

## Setup

- **The viewer:** the benchmark from [experiment 3](0003-frames-speed-and-network.md), with the version before blocks and the one after taking turns, five times each. Each turn opens the viewer ten times.
- **Blocks:** inside an isolated tool. The table has four columns and is shown, sorted and updated ten times. The log gets a million lines with a colour code in each, about 65 characters long. They come as fast as the page can make them, each piece in a task of its own. All of it was done three times.
- Other programs used the same computer meanwhile, with a load of 2 to 6 on 32 threads.

## Result

**The run viewer** is as fast as before. These are the medians of five turns, in an isolated frame:

| | Before | With blocks |
| --- | --- | --- |
| Open the viewer | 52 ms | 51 ms |
| Show a 50,000-line diff | 29 ms | 28 ms |
| Late frames while scrolling it, of about 900 | 1 | 1 |
| Memory added by 8 viewers, small diff | 166 MB (153 to 185) | 174 MB (168 to 184) |
| Memory added by 8 viewers, 50,000-line diff | 316 MB | 315 MB |
| JavaScript of the run viewer, not compressed | 55 KB | 81 KB |
| JavaScript of the run list, not compressed | 3 KB | 16 KB |

**The first version was slower.** It opened in about 52 ms instead of 48.5, in four of five turns. The library made its formatters for numbers and dates when it was loaded, and in a new process the first of those are slow. Mounted directly in a page that was already warm, the difference didn't show. Now each formatter is made when it's first needed.

**A lot of data,** the range over three times:

| Table with 10,000 rows | |
| --- | --- |
| Show | 17 ms |
| Sort by a text | 37 to 42 ms |
| Update while sorted | 38 to 40 ms |
| Late frames while scrolling, of 537 | 0 |
| Rows that are really in the page | 54 |

| Log with 1,000,000 lines | 1,000 pieces of 1,000 | 20,000 pieces of 50 |
| --- | --- | --- |
| Until all have arrived | 349 to 562 ms | 418 to 459 ms |
| Of that spent in the log | 234 to 351 ms | 212 to 216 ms |
| Longest piece | 10 to 37 ms | 8 to 10 ms |
| Late frames while they arrive | 1 of 76 | 0 of 79 |
| Late frames while scrolling, of 537 | 0 | 0 |
| Memory added | 202 to 204 MB | 214 to 216 MB |

**Two things a sandbox doesn't allow:**

- A `<form>` never sends its `submit` event, because the frame lacks `allow-forms`. The form block listens to its button and to Enter instead.
- A link can't open anything.

## What follows

- Blocks can replace the code in our own tools without a loss of speed.
- A library that every tool loads must do nothing until it's asked. Check a change to it in a new process, not in a warm page.
- A log keeps a million lines at most. Beyond that the oldest ones go.

**Not tested:** other browsers, a slow computer, a real phone, and rows with much longer texts. A visible browser may also behave differently from a headless one.

## Repeat it

In `ui/`: `pnpm bench` for the viewer and `pnpm bench:blocks` for the rest. To compare two versions, let them take turns, and don't run anything else. Our own first comparison overlapped with another benchmark, and we threw it away.
