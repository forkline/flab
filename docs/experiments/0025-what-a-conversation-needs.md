# 25. What does a conversation need from OpenCode and Git?

24 December 2026 · OpenCode 2.6.6, Git, Linux on a Ryzen 9 5950X · For step 13 of the [plan](../plans/wave-4-the-working-day.md#step-13-conversation)

## Question

A run starts an engine, asks once and ends it. A conversation goes on for hours, with long pauses. So:

1. What does an engine cost while it waits, and how long does it take to come back?
2. What happens to the session after "Stop", after "No", and when a permission waits?
3. Can uncommitted files go into a private copy without touching the checkout? How long does a copy take in a large repository?

## Setup

A small client that speaks ACP over stdin and stdout, OpenCode with an empty home folder, and a fake model in the same program. OpenCode's settings let it ask before each command. Each OpenCode ended because its stdin was closed. No process got a signal.

For Git, a new repository with 50,000 text files of 100 lines (440 MB), a private copy made with the same commands as for runs, and one file of each kind: changed, staged and changed again, new, removed and ignored.

## Result

**The engine:**

| | |
| --- | --- |
| Start until it answers `initialize` | 0.32 s |
| `session/new` | 0.51 s |
| Memory while it waits | 565 MB before the first turn, 556 MB after 60 turns |
| Processor while it waits | 0.03 s in 5 s |
| A turn with an answer of 1,900 characters, without the time of a model | 37 ms |
| Ends after its stdin is closed | 15 ms |
| Back in a new process with `session/load` | 0.30 s and 0.56 s. It repeated 133 messages. |
| Back with `session/resume` | 0.30 s and 0.48 s, without repeating anything |
| Memory of a process that came back | About 380 MB |

**The session:**

| What | What happened |
| --- | --- |
| `session/cancel` during an answer | The turn ended after 8 ms as `cancelled`. The next message worked in the same process. |
| A permission answered after 2 s | The command ran, and the turn went on |
| "Reject" | The turn ended as `cancelled`, and the model wasn't asked again. The next message worked. |
| The request | Has the whole command and the folder in `rawInput`, and the tool's name. Also a `description` that the model writes. |
| The chosen model in a new process | Still the chosen one, both ways |
| `session/delete` | Worked, and the session was gone from `session/list` |

**The copy:**

| | |
| --- | --- |
| Clone and working copy, 50,000 files | 3.3 to 3.8 s, three times. Each has all 440 MB of files again. |
| List what isn't committed | 54 ms |
| Make a commit of it in the private repository | 241 ms |
| Bring the working copy to it | 96 ms |
| The checkout and its `.git` afterwards | Unchanged: the status, the index, the stash and the list of files in `.git` |
| What came along | The changed, staged, new and removed files. `.env` and `node_modules` didn't. |

## What follows

- **Ending an engine that nobody uses is cheap:** it comes back in under a second. Keeping it costs about half a gigabyte. Five forgotten conversations would take more than two. See [0061](../decisions/0061-a-conversation.md).
- **Lab can stay with `session/load`,** which runs use already. `session/resume` saves 80 ms and isn't offered by every engine.
- The model writes the `description`, so it can differ for the same command. Lab must not compare it. See [0055](../decisions/0055-where-a-conversation-works.md#three-answers-to-a-request).
- "Stop" and "No" keep the session. The screen has to say that "No" ended the turn.
- Lab can take uncommitted files along with an index of its own and `GIT_OBJECT_DIRECTORY` in the copy. See [0055](../decisions/0055-where-a-conversation-works.md).

## Not tested

- A real model, and a session with hundreds of thousands of tokens. Coming back can take longer then.
- Whether a session can be loaded after the computer lost its power in the middle of a turn.
- Several requests for permission at once, and forms.
- What `session/delete` leaves in OpenCode's files.
- Submodules, Git LFS, partial clones, and repositories with a million files.
- A disk that isn't fast, and one that doesn't share or compress data as this one does.

## Repeat it

The client was a throw-away script. The tests of step 13 repeat its checks with the real OpenCode and the fake model. For Git, in a repository with uncommitted changes and with its private copy in `$COPY`:

```sh
cp .git/index "$COPY/take.index"
export GIT_INDEX_FILE="$COPY/take.index" GIT_OBJECT_DIRECTORY="$COPY/repo.git/objects"
export GIT_ALTERNATE_OBJECT_DIRECTORIES="$PWD/.git/objects"
git add --all
git commit-tree "$(git write-tree)" -p HEAD -m "Your changes that weren't committed"
```
