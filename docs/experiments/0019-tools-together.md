# 0019. How fast do tools hear from each other, and what do many shared things cost?

**23 December 2026**

## Question

Tools share things, events and actions through the core ([0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-adds-kinds-actions-and-events-under-a-name-with-an-owner) to [0003](../decisions/0003-definitions-and-records.md#a-journal-before-anything-happens)). Is that quick enough to feel like one program? And every look at Lab compares all files of shared things. How many can there be?

## Setup

- `lab` built for release, Linux 6.18, Chromium 153. The computer was busy with other work, so the times are rather too high than too low.
- Two tools that don't know each other. One saves a thing or publishes an event with the time in it. The other one compares that with its own clock. 40 times each, at different moments.
- Then 1,000 and 5,000 things with one line of about 330 bytes each, one page open.

## Result

**Between two tools:**

| | Middle | Range |
| --- | --- | --- |
| From saving a thing to seeing it in the other tool | 95 ms | 17 to 202 ms |
| From publishing an event to hearing it | 105 ms | 11 to 204 ms |

The core looks for changes every 200 ms, and that is most of it.

**Many shared things:**

| | None | 1,000 | 5,000 |
| --- | --- | --- | --- |
| A request that is about something else | 0.6 ms | 3.7 ms | 21 ms |
| The list of all of them | 0.6 ms | 11 ms | 59 ms |
| Processor while a page is open and nothing happens | 0.3 % of one | 2.1 % | 9.2 % |

Making a new database out of 5,000 files took 215 ms.

**What went wrong on the way:**

- **After a question, a click in another tool didn't count.** Lab gives the keyboard back to the tool that had it, with `frame.focus()`. After that, Chromium went on naming that frame as the active one, even when the person clicked in another. So Lab refused what the other tool asked for, every time. `frame.contentWindow.focus()` doesn't have this problem. Tests with one tool never showed it.
- **The run list changed its selection without showing it.** What a tool stores was in each browser. Now it's in Lab, so the list on a computer found the selection of the phone, and took it over during an update.

## What follows

- Fast enough. Nobody waits for another tool.
- A thousand shared things cost nearly nothing. **From about 5,000 on, each look should compare less,** for instance only folders whose time changed. Nobody has that many yet, so it's not built.
- Tests with one tool aren't enough for anything about the keyboard.

**Not tested:** things with a long history, a journal of many months, a slow disk or a network drive, macOS, and several pages at once.

## Repeat it

`node ui/tests/core/measure-together.ts` after `pnpm build:tests` in `ui/`. The top of the file says how to use a release build.
