# 31. How soon does the text of a conversation arrive, and what does a long one cost?

24 December 2026 · Chromium 161 from Playwright 1.66.1, Node 26.15, Linux 6.18, 32 threads · For step 13 of the [plan](../plans/wave-4-the-working-day.md#6-following)

## Question

[0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new) has the core make entries from the files of a conversation and keep an index of them. A page follows, and gets only what is new. Is a page of a long conversation there at once? How long does a line take from the file to the tool? And does anything grow while somebody follows for a long time?

## Limits

Written down before the first measurement:

| | Limit |
| --- | --- |
| The last 50 of 5,000 entries over HTTP, with the index | 50 ms (p95) |
| The first time, when the index is made | 1 s |
| From a line in the file to the tool, at 250 pieces a second | 60 ms (p95) |
| Memory of the page after 40 minutes of text, compared with the first tenth of it | 5 MB more |
| Memory of the core, in the same way | 30 MB more |
| When nobody follows | No look at the file of a conversation every 25 ms |

## Setup

- `lab` built for release, with the scripted engine. The computer was busy with other work.
- A finished conversation with 5,000 more entries: 2,500 answers of 40 pieces and 2,500 tool calls with 2 KB of output each. Its record has 27 MB.
- A second one whose turn goes on. The script writes lines into its record, as a runner does, and each piece says when it was written. A tool in the page follows it with `view.follow` and compares that with its own clock.
- "40 minutes of text" are 600,000 pieces of 4 characters, with a tool call after every 2,000. The script wrote them in 9 seconds, but never more than 2,000 ahead of the tool.

## Result

| | Middle | p95 | Longest | Limit |
| --- | --- | --- | --- | --- |
| The last 50 of 5,000 entries | 1.3 ms | 1.7 ms | 2.7 ms | 50 ms |
| 50 in the middle of it | 1.2 ms | 1.6 ms | 2.0 ms | |
| From the file to the tool, 250 pieces a second | 13 ms | 25 ms | 41 ms | 60 ms |
| The same, 2,500 pieces a second | 14 ms | 28 ms | 437 ms | |
| Changing the title of the long one | 246 ms | 266 ms | 479 ms | |

- **The first time,** when the index is made, a page took 0.8 s for 27 MB. The limit was 1 s. A record of 136 MB took 3.2 s.
- **All pieces arrived, once.** They came about 40 times a second, however many there were. The core used 3 to 5% of one processor meanwhile.
- **When nobody follows,** the core looks at no record every 25 ms. A test counts that. It used 0.3% of a processor, and 0.4% while somebody followed and nothing came.

**Memory,** after each part of the 600,000 pieces:

| | After 60,000 | After 600,000 | Limit |
| --- | --- | --- | --- |
| Lab's page | 3.8 MB | 3.8 MB | 5 MB more |
| The tool, which keeps nothing | 1.5 MB | 1.5 MB | |
| The core | 87 MB | 139 MB | **30 MB more. Missed.** |
| The core with `MALLOC_ARENA_MAX=2` | 75 MB | 75 MB | |

The core missed its limit, with 51 MB more. It stopped growing after half of the text. An earlier build, which remembered every tool call of a turn, grew by 81 MB, and with three times as much text it went from 161 to 222 MB. With two arenas it stayed flat, so nothing piles up in Lab. It is memory that the C library keeps for each of the core's threads after it was given back.

**What went wrong on the way:** the first two tries waited forever. One waited for `follow` itself, which ends with the tool. The other one wrote words of a session that wasn't the conversation's own, so Lab took them for another agent, and gave them to nobody who followed the main one.

## What follows

- The design of [0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new) stays. No limit for the page is close.
- **Saying something in a very long conversation takes a quarter of a second,** because `talk::say` reads the whole record first, to check what is allowed right now. Nobody notices that with a usual one. It gets worse with each megabyte.
- **A turn remembers its last 200 tool calls,** and not all. What it remembers is saved with each change.
- The memory of the core can be made smaller with another allocator or fewer arenas. Nothing was done about it.

**Not tested:** a real model, a slow disk or processor, several people who follow different conversations at once, and a page in the background for hours. How smooth the real tool is comes with [part 11](../plans/wave-4-the-working-day.md#11-measuring-the-real-one).

## Repeat it

`node ui/tests/core/measure-following.ts` after `pnpm build:tests` in `ui/`. The top of the file says how to use a release build. It takes about a minute and a half. A number after it is the minutes of text.
