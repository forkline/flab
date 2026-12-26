# 21. What does a panel cost with many runs, and how often does it ask?

24 December 2026 · Chromium 161 from Playwright 1.66.1, Node 26.15, Linux 6.18, 32 threads

## Question

[0015](../decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields) has the core look at every run for each question of a panel, without an index for any field. Is that fast enough with 1,000 and 5,000 runs? And how often does a panel ask while a run is changing all the time?

## Setup

- `lab` built for release. The computer was busy with other work, so the times are rather too high than too low.
- One real run with two workers that say what they cost. Then copies of its folder, each with its own work item, on 60 days and with 7 factories.
- Each question 30 times over HTTP. After that, a page with one and with five panels, and a run that gets a new title ten times a second, for ten seconds.
- For what a command prints: the same question to the code in the page, without a browser.

## Result

**From the question to the answer,** in the middle, with the range:

| | 1 run | 1,000 runs | 5,000 runs |
| --- | --- | --- | --- |
| Something else, for comparison: an empty list | 0.6 ms | 18 ms (18 to 23) | 92 ms (89 to 100) |
| Cost by factory | 0.6 ms | 22 ms (20 to 27) | 105 ms (104 to 111) |
| Runs per day for four weeks | 0.6 ms | 21 ms (20 to 29) | 106 ms (104 to 114) |
| The last 50 runs | 0.5 ms | 21 ms (20 to 29) | 104 ms (102 to 108) |
| 1,000 runs by cost (281 KB) | 0.5 ms | 26 ms (22 to 36) | 106 ms (105 to 111) |

An answer with bars has 509 bytes, however many runs there are.

**In the page,** "cost by factory" took 0.2 ms for 1,000 rows and 0.7 ms for 5,000.

**How often the page asks,** in ten seconds:

| | Nothing happens | A run changes 100 times |
| --- | --- | --- |
| One panel | 0 | 9 |
| Five panels, two of them with the same question | 0 | 23 |

**A new database** out of 5,000 runs took 0.9 s. Lab makes the part about runs again once after this update, because there is a new column.

**What went wrong on the way:**

- **The first copies all had the same work item.** Then the first look at 4,000 new runs took 56 s, because Lab reads all runs of a work item twice for each new one. With a work item each, it took 16 s, and Lab also wrote 4,000 work item files in that time.
- **The end took longer than the rest.** The test bench asked `lab` about each of the 5,000 runs before it removed them. Now the script removes the copies first.
- **The first changes didn't count.** They only added spaces to a file, and Lab says nothing about a run that is the same as before. The result was 0 questions, which looked wonderful.
- **A name like `__proto__` lost its condition in the page,** so a panel would have shown every row. JavaScript sets the prototype when such a name is assigned. The shared cases now have such names.

## What follows

- **The query isn't what takes time.** Before every answer, also about something else, Lab compares all run folders with what it knows. With 5,000 runs that is about 90 ms, and the question adds 12 to 15 ms. An index for a field could only save that part.
- **With 1,000 runs nobody notices.** With 5,000, five panels keep the core busy for about a quarter of the time while a run is changing. Then the look at the folders has to get cheaper, as [experiment 19](0019-tools-together.md) already says for shared things.
- **One question a second is a good limit.** Without it, five panels would have asked up to 500 times.
- **One work item with thousands of runs is slow.** Nobody has that, so nothing was done about it.

**Not tested:** thousands of shared things in a query, a command that prints megabytes, a slow disk, macOS, and several pages at once.

## Repeat it

`node ui/tests/core/measure-panels.ts` after `pnpm build:tests` in `ui/`. The top of the file says how to use a release build. It takes about two minutes.
