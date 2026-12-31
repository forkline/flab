# 150. Is a list of 1,000 conversations as fast when it says more of each?

31 December 2026 · release build, Rust 1.100.0 · For part W1 of [the workspace plan](../plans/workspace-and-harnesses.md), [what a list says of each one](../decisions/0061-a-conversation.md#what-a-list-says-of-each-one)

## Question

A list now says of each conversation since when it is so, your last message and what came back. Does the list of 1,000 conversations take longer than before?

## Setup

One conversation with the fake model: a message of 460 characters and 50 answers with a command between them, which makes 100 entries. The last answer is longer than the 1,000 characters that a list has of it, and the message longer than the 300, so every row is as large as it gets. Its folder is copied 999 times. The list is asked over HTTP, 9 times after each of 5 starts. The build of this change and that of the commit before it (5f174d1) ran in turns, three times each, on a computer with other work on it and a load of 10.

## Result

| | Before | As built first | As built |
| --- | --- | --- | --- |
| The list, 50 rows | 51 to 52 ms | 67 ms | 53 to 54 ms |
| The list, 500 rows | 51 to 53 ms | 66 to 67 ms | 66 ms |
| A start and the first list, which reads every record | 638 to 644 ms | 668 to 670 ms | 672 to 675 ms |
| The answer with 50 rows | 66 kB | 134 kB | 134 kB |
| `flab.db` | 4.4 MB | 8.5 MB | 5.2 MB |

- **50 rows, which is what the page and a tool ask for, take 2 ms longer.**
- **500 rows take 13 ms longer.** The words of each row are fetched on their own. The page asks for 500 only to show what each takes on the disk, which looks at every folder.
- **Reading every record again takes 30 ms longer,** 5%. That happens once after an update, and when the index is gone.

## What went wrong on the way

- **Every list was 16 ms slower at first.** A list reads the summary of every conversation and sorts them, to give back 50 of them, and a summary had become four times as large. Sorting alone took SQLite 11 ms instead of 3, on a table of the same shape. Now the summaries leave out `wanted` and `came`. The index keeps these two in a table of their own, `conversation_words`, and a list reads it for the rows that it gives.

## What follows

- What is long and only shown doesn't belong in the summaries that are read for every list.
- A list's answer grows by up to 1,300 characters for each row, more in bytes outside of Latin letters.

## Repeat it

`pnpm build:tests` in `ui`, then `node tests/core/measure-list.ts`. For a release build or another commit, set `FLAB_TARGET` to a folder whose `debug` is a link to it.

## Not tested

- Conversations of a product with several repositories, whose places are read for each row.
- Conversations with many turns, and a slow disk.
