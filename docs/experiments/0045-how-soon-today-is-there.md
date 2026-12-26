# 45. How soon is Today there, with a lot of work?

24 December 2026 · Linux 6.18, Ryzen 9 5950X, Chromium 161 headless · Belongs to [0019](../decisions/0019-today.md#what-needs-you)

## Question

Lab opens on Today, so this is what you wait for every morning. It has seven isolated tools, and most of them read all work items and all runs. Is it there at once with 1,000 work items and 500 runs?

## Setup

`measure-today.ts` starts a real core with a daily file of 30 tasks, 1,000 work items (100 are due, 100 are for today, 100 wait, 100 are old) and 500 finished runs. It loads the page 20 times and notes when each panel has its text. Other programs used the same computer meanwhile.

**The limits** were written down before anything was measured. The times are from loading the page, as a median.

| What | Limit |
| --- | --- |
| "Needs you" can be read | 500 ms |
| All seven panels can be read | 1,000 ms |

## Result

| What | One run, no work items | 1,000 work items, 500 runs | Limit |
| --- | --- | --- | --- |
| "Needs you" can be read | 144 ms (slowest 159) | 408 ms (slowest 466) | 500 ms |
| All seven panels can be read | 151 ms (slowest 172) | 474 ms (slowest 578) | 1,000 ms |
| The very first time after Lab started | 187 ms | 958 ms | none |

The core was a debug build, so an installed Lab is faster. The first time is slower because Lab reads each new folder of a run once. These 500 were new, which doesn't happen on a normal morning.

## What follows

- Each tool reads the whole lists itself, and works out what it needs. The page asks Lab once for all of them, so seven tools cost little more than one.
- Nothing has to be prepared in the core. That keeps the rules where your own tools can use them.
- Five rows and a button keep "Needs you" quick to draw, and quiet.

**Not tested:** a phone, a slower computer, a release build, and tickets, whose tracker decides how long they take. "Needs you" shows the rest without waiting for a tracker.

## Repeat it

`pnpm build:tests`, then `node tests/core/measure-today.ts` in `ui/`. `TIMES=5` is quicker.
