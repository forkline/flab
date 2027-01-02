# 164. Is a change of 10,000 lines as quick to read as a small one?

2 January 2027 · development build, Chromium 161.0.8219.4, Linux · For [the change beside it](../decisions/0061-a-conversation.md#the-change-beside-it)

## Question

Somebody presses "10 files changed". How long until the first lines can be read, and is it smooth to go through them, to show them in two columns and to find a word? The size in the plan is 10,000 changed lines.

**Short answer:** Yes. From the press to the first lines it takes 0.10 s with 100 lines, 0.15 s with 10,000 in ten files, and 0.18 s with 10,000 in one file. Going through them keeps 60 pictures a second. Every button answers within 0.08 s.

## Setup

- A conversation with the fake engine, which wrote new files with lines of code of about 80 signs. The change is read from the real Flab, and its tool is in its sandbox as always.
- A window of 1,440 × 900, with the list, the conversation and the change beside each other. Broken lines and colours are on.
- The time begins when the press arrives in the page, and ends with the picture that has the first line. The tool isn't open before, so its start is in it.
- To go through it, the list moves on by its own height in each picture, from the top until far into the change.

## Result

The middle one of five, with the fastest and the slowest.

| | 100 lines in 1 file | 10,000 in 10 files | 10,000 in 1 file |
| --- | --- | --- | --- |
| From the press to the first lines | 97 ms (all five) | 148 ms (147 to 247) | 181 ms (166 to 197) |
| The longest time between two pictures while going through it | 17 ms | 17 ms | 17 ms |
| One column to two | 26 ms (26 to 27) | 26 ms (26 to 29) | 78 ms (76 to 81) |
| Two columns to one | 28 ms (26 to 28) | 25 ms (25 to 29) | 29 ms (28 to 30) |
| Without white space | 28 ms (27 to 28) | 28 ms (23 to 46) | 39 ms (36 to 42) |
| Finding a word that is in each line | 23 ms (23 to 24) | 25 ms (24 to 28) | 33 ms (31 to 35) |
| Rows that are on the page at the start | 80 | 80 | 80 |

## What follows

- **The tool draws only the rows near the ones in view,** 80 at a time, and keeps the place of the rest. That is why the size hardly shows.
- What is left grows with reading the patch, which the tool does at once. At 4 MB, the most that Flab gives, there can be several times as many lines.

## Not tested

- Firefox, Safari, a phone, and a slower computer.
- Lines of thousands of signs, such as in a file that a build made.
- A repository of 50,000 files. What its tree costs is in [161](0161-what-a-tree-after-each-turn-costs.md).

## Repeat it

```sh
cd ui && pnpm build && cargo build
LINES=100,10000 TIMES=5 node tests/core/measure-change.ts
```
