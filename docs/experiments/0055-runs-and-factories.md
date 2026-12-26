# 55. Are Runs and Factories there at once, and does typing keep up?

24 December 2026 · Linux 6.18, Ryzen 9 5950X, Chromium headless · Belongs to [0004](../decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it)

## Question

The Factories workspace reads every factory and every run, and the core checks a `factory.yaml` while you type it. Is Runs there at once with 500 runs, Factories with 50 factories, and does typing never wait?

## Setup

`measure-factories.ts` starts a real core with 500 finished runs and 50 factories, one of them with 25 stages and many ways back. It loads each workspace again 20 times, and then types into the file of the large factory with 60 ms between keys.

**The limits** were written down before anything was measured. Times are medians unless it says otherwise.

| What | Limit |
| --- | --- |
| Runs, with all 500 counted, after loading the page | 1,000 ms |
| Factories: list, drawing and file of the large one, after loading the page | 1,000 ms |
| From a key to the frame that shows it | 20 ms, and 100 ms at the slowest |
| From the last key of a mistake to its words | 1,000 ms |

## Result

The core was a debug build. Other programs used the computer meanwhile, with a load of 28 to 43 on 32 threads.

| What | Result | Slowest | Limit |
| --- | --- | --- | --- |
| Runs, with all 500 counted | 165 ms | 264 ms | 1,000 ms |
| Factories: list, drawing and file of the large one | 281 ms | 381 ms | 1,000 ms |
| From a key to the frame that shows it, 326 keys | 3 ms, 95 in 100 within 16 ms | 18 ms | 20 ms, 100 ms |
| From the last key of a mistake to its words, 20 times | 182 ms | 327 ms | 1,000 ms |

No task held the page up for more than 50 ms while typing.

All limits are met. The first time after Lab started, Runs took 3.9 to 8.4 s, because Lab reads each new folder of a run once. These 500 were new, which doesn't happen on a normal morning. There was no limit for it.

A first try took 0.8 s to show a mistake: a change was sent 250 ms after the *last* key, so someone who never stops typing would see nothing. It's now sent at once, or as soon as the change before it is there, so that a reload loses little.

## What follows

- Factories and runs can be read whole by each tool, as Today does. Nothing has to be prepared in the core.
- The file is checked by the core, one request at a time, and typing doesn't wait for it.
- The runs list shows the first 30 finished runs, so 500 of them cost no more to draw.

**Not tested:** a phone, a slower computer, a release build, and a `factory.yaml` of thousands of lines.

## Repeat it

`pnpm build:tests`, then `node tests/core/measure-factories.ts` in `ui/`. `TIMES=5` is quicker.
