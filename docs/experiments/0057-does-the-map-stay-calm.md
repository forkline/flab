# 57. Does the map of agents stay calm when 30 agents report at once?

24 December 2026 · Chromium of Playwright, a `lab` built for debugging, a fake engine, Linux 6.18 on 32 threads · For step 23, [0081](../decisions/0081-every-way-of-working.md#one-map-as-a-tool-of-its-own)

## Question

The map is drawn again whenever an agent reports. With 30 agents, does a click or a key still show
within 100 ms, and does the page ever stop long enough to be seen?

## Setup

The **Agents** tool next to a conversation with 30 agents below the main one, on three levels, all
working. The script writes their reports into the record, as the runner does: a new tool call for one
agent after the other, 30 a second and then 300 a second. Meanwhile it selects an agent and presses an
arrow key, 40 times each. Time is from the event in the tool to the frame after it.

The computer did other work at the same time, with a load between 18 and 30.

## Result

| Reports a second | A click shows: median, 95 %, longest | A key shows: median, 95 %, longest | Stops over 50 ms | Longest time between two frames |
| --- | --- | --- | --- | --- |
| 30 | 12.7, 15.0, 16.2 ms | 10.9, 19.3, 20.4 ms | none | 33 ms |
| 300 | 11.8, 14.4, 15.0 ms | 8.8, 21.1, 29.3 ms | none | 33 ms |

The last report was on the map at the end. An earlier run of the same kind gave at most 33.3 ms.

## Again, with runs and over time

The same day, with the map as it is after parts 6 and 7: two runs of a work item from the conversation
below the main agent, both waiting for an answer by the time of most of it, and both looks. 37 lines were shown,
as what is done folds. Load about 10 to 15.

| Look, reports a second | A click shows: median, 95 %, longest | A key shows: median, 95 %, longest | Stops over 50 ms | Longest time between two frames |
| --- | --- | --- | --- | --- |
| Tree, 30 | 13.3, 17.6, 38.3 ms | 7.1, 19.4, 38.2 ms | none | 33 ms |
| Tree, 300 | 13.0, 14.2, 21.0 ms | 6.9, 13.3, 19.2 ms | none | 33 ms |
| Time, 30 | 13.7, 17.0, 19.0 ms | 6.2, 16.5, 19.0 ms | none | 33 ms |
| Time, 300 | 13.6, 23.8, 49.6 ms | 6.5, 17.0, 23.0 ms | none | 17 ms |

## What follows

Nothing has to be changed. The block keeps the rows that it has and writes only what differs.

Not measured: a slow computer or a phone, Firefox and Safari, 300 agents, and what an eye sees of the
movement.

## Repeat it

```
cd ui && pnpm build:core && node tests/core/measure-agents.ts
```
