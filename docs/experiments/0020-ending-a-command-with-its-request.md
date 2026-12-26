# 20. Does a tool's command end when nobody waits for it any more?

23 December 2026 · Chromium 161 from Playwright 1.66.1, Node 26.15, Linux 6.18, 32 threads

## Question

[0016](../decisions/0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits) has no list of running commands and no way to stop one by its id. The page only drops its HTTP request. Is that enough, also when a person closes the page or `lab serve` ends? And what does it cost to copy the files for each start?

## Setup

- A debug build of `lab serve`, a tool with four commands, and the page in a real browser.
- The command writes the time into a file every 10 ms, for about five seconds at most. The last line says when it ended, so nothing here looks for a process.
- 20 rounds of each. The script ran twice with all parts working, and both runs are in the table.

## Result

**From the moment nobody wants it until the last line,** in milliseconds. One line is 10 ms, so 0 means before the next one.

| What happens | Middle | Longest |
| --- | --- | --- |
| The request is dropped | 0 and 0 | 0 and 0 |
| The tool is closed with its button | 21 and 21 | 33 and 32 |
| The page is closed | 9 and 10 | 60 and 12 |
| `lab serve` ends | 0 and 0 | 11 and 12 |

**From the request to the answer,** with a new folder and copies of the files:

| Command | Middle | Longest |
| --- | --- | --- |
| `true` | 3.1 and 3.1 | 17.8 and 16.5 |
| A script of the tool, started directly | 2.1 and 2.3 | 2.5 and 2.8 |

**200 starts of a new script at once:** none failed. Linux refuses to start a file that another process still has open for writing, and a process that starts at the same moment can have it open. Lab tries again for up to 0.2 seconds then. We didn't count how often that was needed.

**A command with a child of its own:** the command ended at once. Its child went on for 1.7 seconds, until it was done by itself.

## What follows

- The request is enough as a leash. There is nothing to clean up afterwards.
- A copy for each start costs nothing that a person notices.
- What a command starts itself can outlive it. The docs say so, and recommend `exec` for the last program in a script.

**The first two tries of the measurement were wrong:** a click right after a frame appeared didn't reach it, and an old file made the child look as if it had ended before it began.

**Not tested:** a `lab serve` that is killed, because no test here does that. Its command would go on until it ends by itself. A page on a computer that falls asleep, macOS, and a release build.

## Repeat it

`pnpm build && pnpm build:core` and then `node tests/core/measure-commands.ts`, in `ui/`.
