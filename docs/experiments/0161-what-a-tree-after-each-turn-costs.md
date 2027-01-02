# 161. What does a Git tree before and after each turn cost?

1 January 2027 · release build, Rust 1.100.0, Git 2.56.1, Linux · For [the change of each turn](../decisions/0061-a-conversation.md#the-change-of-each-turn)

## Question

Flab keeps a Git tree of a conversation's folder before each message and after each turn. How long does one take, and how much room does it need, for a small repository and for one of 50,000 files? Is it ready within the 5 seconds that a message waits?

**Short answer:** With 200 files it takes at most 0.1 s. With 50,000 it takes 0.3 to 0.5 s, all of them together 7.6 MB, and the first one takes longer: 0.8 s in a private copy. In a person's own folder it is 5.4 to 5.8 s, because it reads every file, and that is more than a message waits.

## Setup

- A made-up repository with one commit. Each file has 200 lines, about 4 kB, and each folder 100 files.
- One conversation in the person's own folder and one in a private copy, with four trees each: the first one, one with nothing changed, one after 1 file changed and one after 100 files changed.
- Only the tree is timed, without an engine and without the record. For a private copy, making the copy isn't in the time. The copy is stood in for by the same folder, just as the commit has it.
- One second passes between a change and the tree, because Flab reads a file again that was only just written.
- The files had been written shortly before, so the computer still had them in memory.

## Result

The middle one of three runs, with the fastest and the slowest.

### Time

| | 200 files | 50,000 files |
| --- | --- | --- |
| **Own folder:** the first tree | 35 ms (34 to 42) | 5,748 ms (5,392 to 5,792) |
| Nothing changed | 9 ms (9 to 10) | 358 ms (346 to 382) |
| 1 file changed | 20 ms (19 to 21) | 393 ms (374 to 394) |
| 100 files changed | 75 ms (69 to 75) | 451 ms (425 to 491) |
| **Private copy:** the first tree | 26 ms (18 to 27) | 814 ms (779 to 835) |
| Nothing changed | 9 ms (all three) | 341 ms (329 to 367) |
| 1 file changed | 20 ms (19 to 22) | 404 ms (403 to 405) |
| 100 files changed | 69 ms (68 to 70) | 441 ms (421 to 475) |

### Room

The size of `trees.git` after each tree. It was the same in all runs, in the own folder and in the private copy.

| | 200 files | 50,000 files |
| --- | --- | --- |
| The first tree | 30 kB | 7.4 MB |
| Nothing changed | 30 kB | 7.4 MB |
| 1 file changed | 34 kB | 7.4 MB (17 kB more) |
| 100 files changed | 273 kB | 7.6 MB (252 kB more) |

These are the sizes of the files. What they take on the disk changed from run to run, because the file system compresses and counts late, so it isn't given.

## What follows

- **The first tree of a private copy is quick** because Git has just written its files: one with the size that the commit says isn't read.
- **In an own folder of 50,000 files, the first message goes without a tree,** after 5 s. What was read until then is remembered, so the tree after the turn has less to read, and has 60 s. The change of that first turn then can't be shown, and it says why. The later ones can. This follows from the times and the code, and wasn't tried with a conversation.
- **Room isn't a concern.** Each turn adds about what it changed.
- The time grows with the number of files, also when nothing changed, because Flab looks at each one.

## Not tested

- Files that the computer doesn't have in memory. The first tree of an own folder then takes longer.
- Large files, a slow or a network disk, and another system than Linux.
- An engine that works at the same time.

## Repeat it

```sh
FOLDERS=2 cargo test --release --package flab-runner --lib -- --ignored --nocapture what_a_tree_costs
FOLDERS=500 cargo test --release --package flab-runner --lib -- --ignored --nocapture what_a_tree_costs
```

`FOLDERS` is the number of folders with 100 files each. It works in a temporary folder, and `TMPDIR` says on which disk.
