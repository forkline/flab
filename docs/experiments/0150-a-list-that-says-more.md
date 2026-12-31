# 150. Is a list of 1,000 conversations as fast when it says more of each?

31 December 2026 · release build, Rust 1.100.0 · For part W1 of [the workspace plan](../plans/workspace-and-harnesses.md), [what a list says of each one](../decisions/0061-a-conversation.md#what-a-list-says-of-each-one)

## Question

A list now says of each conversation since when it is so, your last message and what came back. Does the list of 1,000 conversations take longer than before?

## Setup

One conversation with the fake model: a message of 460 characters and 50 answers with a command between them, which makes 100 entries. The last answer is longer than the 1,000 characters that a list has of it, and the message longer than the 300, so every row is as large as it gets. Its folder is copied 999 times. The list is asked over HTTP, 9 times after each of 5 starts. The build of this change and that of the commit of `main` that it was merged with (425bf41) ran in turns, three times each, on a computer with other work on it and a load of 3 to 6.

## Result

| | Before | As built |
| --- | --- | --- |
| The list, 50 rows | 52 ms | 53 to 54 ms |
| The list, 500 rows | 51 to 53 ms | 63 to 64 ms |
| A start and the first list, which reads every record | 640 to 641 ms | 677 to 679 ms |
| The answer with 50 rows | 66 kB | 134 kB |
| `flab.db` | 4.4 MB | 6.7 to 6.8 MB |

- **50 rows, which is what the page and a tool ask for, take 1 to 2 ms longer.**
- **500 rows take 11 ms longer.** The words of each row are fetched on their own. The page asks for 500 only to show what each takes on the disk, which looks at every folder.
- **Reading every record again takes 38 ms longer,** 6%. That happens once after an update, and when the index is gone.

## What went wrong on the way

The builds before the one above ran against an earlier commit of `main` (5f174d1), with a load of 10.

- **Every list was 16 ms slower at first.** A list reads the summary of every conversation and sorts them, to give back 50 of them, and a summary had become four times as large. Sorting alone took SQLite 11 ms instead of 3, on a table of the same shape. That build took 67 ms for 50 rows and 66 to 67 ms for 500, and `flab.db` had 8.5 MB. Now the summaries leave out `wanted` and `came`.
- **A table for the two gained little for its size.** At first a list read them out of all that is known of a conversation: 66 ms for 500 rows, and 5.2 MB. Now the index also keeps them in a table of their own, `conversation_words`, so it holds them twice: 63 to 64 ms, and 6.7 to 6.8 MB.
- **One target folder for the builds of two commits mixed them.** Cargo took a crate that it had built from the other commit, and the build failed. Each commit now has a target folder of its own.

## What follows

- What is long and only shown doesn't belong in the summaries that are read for every list.
- A list's answer grows by up to 1,300 characters for each row, more in bytes outside of Latin letters.

## Repeat it

`pnpm build:tests` in `ui`, then `node tests/core/measure-list.ts`. For a release build or another commit, set `FLAB_TARGET` to a folder whose `debug` is a link to it.

## Not tested

- Conversations of a product with several repositories, whose places are read for each row.
- Conversations with many turns, and a slow disk.
- A clock that goes back between your press and the line that it leads to. The press then isn’t counted, so what you stopped yourself can show as new or as failed.
