# 152. What does it cost to count what a private copy holds?

31 December 2026 · Git 2.56.1, Linux · For [the field](../decisions/0057-the-field-is-flabs.md#what-the-private-copy-holds-stays-in-view)

## Question

The line at the field says how many files and lines the private copy holds that no branch has. It is counted when a conversation is shown, so it must agree with what "Keep…" would keep, store nothing, and be quick enough. How?

**Short answer:** Git compares the files with an index that has the paths of a branch, and knows nothing of what they hold but what the start commit says. That stores nothing and takes about 1 second for 50,000 files of 4 kB. It grows with all the files of the copy, not with the changed ones.

## Setup

- Made-up repositories of 1,000, 10,000 and 50,000 files of 4 kB each, in folders of 100, committed and packed. One file in ten changed by one line. Warm file cache.
- The Git commands of one count, with a new index. Five runs each, the median.
- One new file of 500 MB of random bytes, one run.

## Result

### The first way, dropped

The Git steps that "Keep…" takes: `read-tree`, `add --all`, `write-tree`, `diff-index --cached --numstat`. The number agrees by itself. But `add` stores every new and changed file in the private repository, so showing a conversation copied its data files there, and a count that was interrupted could leave a large pack behind.

`git add --intent-to-add --all` doesn't help: it stores what changed files hold too. With only the new paths it stores nothing, but took 3.5 s for 20,000 of them.

### What is done

1. Read which paths a branch would have: those of the commit that the copy is on that are still there, and the new ones that aren't ignored (`ls-files`).
2. `read-tree` the commit to compare with into another index, and give it those paths with `update-index --index-info`. A new one gets the hash of an empty file, which only says that something is there.
3. `update-index --refresh`, which reads the files, and `diff-index --raw --numstat`.

| Files | Size | The first way | What is done | Comparing again |
| --- | --- | --- | --- | --- |
| 1,000 | 4 MB | 0.04 s | 0.04 s | 0.01 s |
| 10,000 | 40 MB | 0.24 s | 0.21 s | 0.03 s |
| 50,000 | 200 MB | 1.31 s | 1.17 s | 0.11 s |
| One new file | 500 MB | 8.5 s, and 500 MB stored | 2.1 s, nothing stored | |

"Comparing again" is with the same index and another commit, such as a branch: Git reads only what differs. `update-index --index-info` took 0.04 s for 20,000 new paths.

A throwaway model of the steps agreed with `add --all` and `diff-tree` in 600 made-up sequences of writes, deletes, symbolic links, folders in place of files, commits, files that Git stopped following and new ignore rules. None had a submodule.

Git says nothing of a submodule's commit here (`--ignore-submodules=all`), because `.gitmodules` can ask for one to be ignored, and Flab compares the two indexes itself. One case is known to differ: a submodule that was removed, committed and then cloned again at the same path counts as gone and as a repository of its own, so the line says that no branch can be made, although "Keep…" makes one.

The index of the copy would know which files are unchanged, and would be much faster. The engine can write it, so it could make Git leave a changed file out.

## What follows

- A count is asked for the conversation that is on the screen, and never for a list. The conversation is there first, and the line comes when it is counted.
- A page asks once at a time for each conversation. It is counted again after something happened in the conversation, and when the person comes back to the window.
- The program of a filter runs on all files that it is for on each count, also on unchanged ones, because a new index knows none of them. Git LFS would copy all of its files each time, into the folder of the count. This is a known limit.
- A list that is to show these numbers needs them kept somewhere. It must not count for each row.

Not tried: a cold cache, a slow disk, Git LFS itself, and the whole way through Flab, which adds the start of a few processes and one test of each branch.

## Repeat it

Make the repository and change a tenth of the files. Then, with `GIT_INDEX_FILE` pointing at a new file:

```sh
git read-tree -i -m HEAD && git update-index -q --refresh &&
  git diff-index --raw --numstat --no-renames HEAD --
```

For a new file, first give the index its path: `printf '100644 e69de29bb2d1d6434b8b29ae775ad8c2e48c5391\tname\0' | git update-index -z --index-info`.
