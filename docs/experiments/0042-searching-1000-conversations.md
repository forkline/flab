# 42. How long does a search take in 1,000 conversations?

24 December 2026 · release build, Rust 1.100.0 · For part 10 of [step 13](../plans/wave-4-the-working-day.md#10-finding-and-deleting)

## Question

Is a search in 1,000 conversations with 100 entries each below 100 ms? How long does making the index again take, and how large is it?

## Setup

One conversation with the fake model: a message and 50 answers of 60 words, with a command between them, which makes 100 entries. Its folder is copied 999 times, and each copy gets a word of its own. The search is asked over HTTP, so the time includes the request. A Ryzen 9 5950X with ZFS, with other programs working on it and a load of 11 to 14.

## Result

| Search for | Median of 9 | Slowest |
| --- | --- | --- |
| A word that is in every conversation | 44 ms | 60 ms |
| Two such words | 45 ms | 48 ms |
| The beginning of a word | 45 ms | 51 ms |
| A word of one conversation | 41 ms | 50 ms |
| A word that is nowhere | 40 ms | 44 ms |

- **Below 100 ms.** About 35 ms of it is there for every search: a look at the files of 1,000 conversations for what changed.
- **Making the index again takes 10 s.** That is `entries.db` and `search.db` from the records, inside the first search.
- **The index takes 50 MB** (`search.db`), and `entries.db`, which other things need too, 70 to 84 MB. The records that both are made from take 75 MB.

## What went wrong on the way

- **The text around each match was its own query.** A word that is everywhere then took 112 ms. The last word of a search may be only its beginning, and FTS5 puts together all places of such a beginning again for each query. One query for all matches of an answer brought it to 44 ms.
- **The first version of the script asked a real engine.** A bench without a product writes no settings, so Lab started the OpenCode that is installed, in the bench's empty home folder. It sent one made-up question to a free model, which refused it because of its limit. The script now stops if the settings don't name the fake engine.

## What follows

- The index is brought up to date when somebody searches. That is enough at this size.
- The first search after `search.db` is gone takes seconds, and the page shows nothing until it is there.

## Repeat it

`pnpm build:core` in `ui`, then `node tests/core/measure-finding.ts`. It takes about a minute. For a release build, set `LAB_TARGET` to a folder whose `debug` is a link to it.

## Not tested

- Conversations of different sizes, and longer words than the 24 that the script uses. A real index has many more different words.
- 10,000 conversations.
- A slow disk, and a computer that didn't have the files in memory.
