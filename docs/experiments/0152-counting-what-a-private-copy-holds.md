# 152. What does it cost to count what a private copy holds?

31 December 2026 · Git 2.56.1, Linux · For [the field](../decisions/0057-the-field-is-flabs.md#what-the-private-copy-holds-stays-in-view)

## Question

The line at the field says how many files and lines the private copy holds that no branch has. Flab counts them in the copy itself, with the Git steps that "Keep…" takes. How long does that take in a repository with many files?

**Short answer:** about 1 second for 50,000 files of 4 kB, and a quarter of a second for 10,000. It grows with all the files of the copy, not with the changed ones.

## Setup

- Made-up repositories of 1,000, 10,000 and 50,000 files of 4 kB each, in folders of 100, committed and packed. One file in ten changed by one line. Warm file cache.
- The Git commands of one count, in this order, with a new index: `read-tree`, `ls-files --stage`, `add --all`, `write-tree`, `diff-index --cached --numstat`, `diff-tree`.
- Five runs each, the median.

## Result

| Files | Size | One count |
| --- | --- | --- |
| 1,000 | 4 MB | 0.05 s |
| 10,000 | 40 MB | 0.25 s |
| 50,000 | 200 MB | 1.10 s |

A new index knows nothing about the files, so Git reads each one. That is also so for "Keep…".

The index of the copy would know which files are unchanged, and would be much faster. The engine can write it, so it could make Git leave a changed file out. The count would then differ from what a branch gets.

## What follows

- A count is asked for the conversation that is on the screen, and never for a list. The conversation is there first, and the line comes when it is counted.
- One count at a time for each conversation on a page. It is made again after something happened in the conversation, and when the person comes back to the window.
- A list that is to show these numbers needs them kept somewhere. It must not count for each row.

Not tried: a cold cache, large files, a slow disk, and the whole way through Flab, which adds the start of a few processes and one `rev-parse` for each branch.

## Repeat it

Make the repository, change a tenth of the files, and time these with `GIT_INDEX_FILE` pointing at a new file:

```sh
git read-tree HEAD && git ls-files -z --stage >/dev/null && git add --all &&
  tree=$(git write-tree) && git diff-index --cached --numstat --no-renames HEAD >/dev/null &&
  git diff-tree -r --no-renames HEAD "$tree" >/dev/null
```
