# 156. Does the list beside the conversation keep up with 1,000 conversations?

31 December 2026 · release build of 20231c3, Rust 1.100.0, Chromium · For part W2 of [the workspace plan](../plans/workspace-and-harnesses.md), [the list beside the conversation](../decisions/0061-a-conversation.md)

## Question

The list now has groups, a second line in each row and what you did with each conversation. With 1,000 conversations, does another one still show in less than 100 ms after a press, and is one that asks you in the list within 2 seconds?

## Setup

Two conversations with the fake model, each with one answer of about 900 characters. The folder of the first one is copied until there are 50 or 1,000. The page runs in Chromium, 1440 pixels wide, on a computer with other work on it.

- **The list is there:** from a reload until its row for the second conversation is, 9 times.
- **A press:** on the rows of the two conversations in turns, 18 times. Both ends are taken in the page, because asking from outside takes up to 100 ms by itself.
- **A question:** a new conversation whose engine asks for permission at once, 5 times. From the time that the record gives for the question until the row says that it asks.

## Result

Each is the median, with the fastest and the slowest one.

| | 50 conversations | 1,000 conversations |
| --- | --- | --- |
| From a reload until the list is there | 248 ms (242 to 255) | 1,647 ms (1,596 to 1,666) |
| From a press until the row is marked | 7 ms (3 to 13) | 8 ms (3 to 15) |
| From a press until the words of that conversation are there | 20 ms (7 to 23) | 38 ms (30 to 58) |
| From a question until the list has it | 205 ms (50 to 208) | 658 ms (369 to 714) |

With 1,000, the page has 500 rows, which is the most that it asks for.

- **Both are well within the limits.**
- **A reload with 1,000 takes 1.6 seconds.** We had set no limit for it.

## What follows

- The list needs no window that draws only the rows in view.
- Whoever wants a faster start with very many conversations begins with the 500 rows that the page asks for at once.

## Repeat it

`pnpm build:tests` in `ui`, then `CONVERSATIONS=1000 node tests/core/measure-list-page.ts`. For a release build, set `FLAB_TARGET` to a folder whose `debug` is a link to it.

## Not tested

- Long conversations, a slow computer and other browsers.
- Many conversations that change at the same time.
- Where the 1.6 seconds go.
