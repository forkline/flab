# 158. Can Git work in a repository without reading its settings?

1 January 2027 · Git 2.56.1, Linux · For [the rule about the settings of a folder](../decisions/0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing)

## Question

Git should read and write a repository, and know nothing of the settings in it. What it writes must get into the real one, with its own locks, also while somebody else uses Git there. Does that work, and what does it cost?

**Short answer:** Yes. `GIT_DIR` is the real Git folder, and `GIT_COMMON_DIR` a small folder of Flab's own with a `config` and links to `objects`, `refs`, `packed-refs`, `info` and the others. Git reads its settings only from there. It costs about 2 ms.

## Setup

Made-up repositories in temporary folders, with a home and settings of their own. Those for writing once with branches as files and once with `reftable`. The one for measuring has 30,000 files.

## Result

### Writing through the links

| Tried | Result |
| --- | --- |
| `update-ref`, `update-ref -d`, `pack-refs --all` through the view | The real repository has it. The links stay links, also when Git replaces `packed-refs`, and when that file wasn't there before. |
| A lock in the real repository (`refs/heads/x.lock`, `packed-refs.lock`) | Git stops at it through the view too, and the other way round |
| 60 changes by plain Git, and at the same time 60 changes and 8 deletions through the view | All are there, and `git fsck` finds nothing |
| Folders that aren't there yet, such as `logs` | Git can't make a folder at the end of a link. Flab makes it before. |

### Kinds of repositories

- **A partial clone** whose objects are there: `status`, `write-tree` and `update-ref` work. A missing object fails at once.
- **A submodule:** `status --ignore-submodules=dirty` starts nothing inside and still shows one that is on another commit. A view of its own shows its files.
- **A clone made from the view** borrows its objects from the path of the view, so `objects/info/alternates` has to be written again with the real one.
- **A linked worktree** has its own `HEAD` and index in `GIT_DIR`, and all else from the view.

### Git LFS

Tried once with Git LFS 3.8.1, whose filter only the person's own settings name, and without a server:

| Tried | Result |
| --- | --- |
| Looking at a folder with an unchanged file of LFS and a new one | Only the new one is in the list |
| A conversation in a copy with both | The engine sees their contents |
| A branch from it | Has the pointers of both. The content of the new one is in the repository's `.git/lfs`. |
| A file of LFS that the engine makes | The branch has its pointer, and the content is only in the copy. So the branch can't be checked out completely. |
| `lfs.storage` and `lfs.url` in the folder's settings, and a `.lfsconfig` | `lfs.storage` has no effect: Flab's Git uses `.git/lfs`. Nothing asked for the address. |

### The log of a branch

Each line has the name and the address of the committer, from `GIT_COMMITTER_NAME` and `GIT_COMMITTER_EMAIL` or else from the settings, and a message. `update-ref` writes the message that `-m` gives it. `git branch`, `git commit` and `git fetch` write their own, with the name of the branch, the title of the commit or all arguments.

### Time

| | |
| --- | --- |
| `git status`, 30,000 files, as usual | 20 to 22 ms |
| The same through the view | 22 to 23 ms |
| Reading the settings as a text, with `git config --file -` | 1.4 ms |

### What didn't work

Settings alone can't decide whether a file has changed: a file with other line ends counts as changed until it is added again, with the view and without.

## What follows

- The settings in the view come from a closed list.
- `GIT_COMMON_DIR` is there since Git 2.5. Newer things, such as `GIT_NO_LAZY_FETCH` (2.44), are only a second protection.

Not tried: Git LFS with a server, and a disk of a network.

## Repeat it

In a folder `view` with a `config` of its own, a copy of `HEAD`, and links to `objects`, `refs`, `packed-refs`, `shallow`, `info`, `logs` and `worktrees` of a repository:

```sh
GIT_DIR=/path/to/repository/.git GIT_COMMON_DIR=$PWD/view GIT_WORK_TREE=/path/to/repository \
  git -C /path/to/repository status
```
