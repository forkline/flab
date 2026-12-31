# 151. How do T3 Code and Flab compare in use?

31 December 2026 · T3 Code 0.1.18 (the official npm package `t3`), Flab at [`b5001a8`](https://github.com/forkline/flab/tree/b5001a8), Claude Code 2.1.358 with Haiku 5.5, OpenCode 2.6.6 with a small model, Chromium from Playwright 1.66.1, Linux · For [the workspace](../plans/workspace-and-harnesses.md)

## Question

[The comparison with T3 Code](../research/t3-code.md) was made by reading code. What differs when one does the same tasks in both: how many presses, how long one waits, and what one sees without a press?

**Short answer:** T3 Code shows more without a press: which conversation is new, which engine it has, a title that says something, and how much changed. The largest gap is reading a change. Flab is ahead in private copies, in messages that wait, and in showing a change before you allow it.

**This was one walk, on one computer, with small tasks.** It says where to look, and not how either does with long conversations or large changes.

## Setup

- The same small repository for both: a few files of JavaScript, one failing test, no remote.
- The web page of both, at 1440 × 900 and 1024 × 900. T3 Code's desktop app shows the same page.
- About ten short messages in T3 Code and eight in Flab, with both engines, up to five conversations at once.
- In T3 Code the mode "Supervised", and all threads in the folder of the repository, which is what it does unless one chooses otherwise. In Flab private copies, for the same reason.
- A press is a click or a key, without the typing of a text.

## Result

### The tasks

| Task | T3 Code | Flab |
| --- | --- | --- |
| From the first open to the first message | About 5 presses, and 1 folder to name | About 9 presses, and 2 folders. Setup tried one of the two engines. |
| Start a conversation | New, type, Enter | The same |
| Choose engine and model | One window for engine, model, effort and permissions. An engine that can't be used says why. | One window for engine, model and mode. No effort. Claude Code's models came after a press on "Ask Claude Code for its models". |
| Another engine in a conversation | Yes. A line says so, and the new one knew what was said before. | No |
| Which one needs you | Seen without a press | The same |
| Which one is new, and which engine it has | Seen without a press | Not shown. A finished one is under "Earlier". |
| Titles | A model writes them, within seconds | The first message, cut. Two rows read the same. OpenCode sent a title within 0.7 s, and Flab doesn't use it. |
| Allow a change | The card names the file and doesn't show the change | The card shows the change. It also shows the whole path three times and words of the engine, and takes more than half of the window. |
| Answer a question with choices | 1 press | 2 presses: the choice, and "Answer" |
| Read a finished answer | The steps are folded into one line | Every step has a line, above the answer |
| Read the whole change | 1 press, and one more to open the files. It stands beside the conversation, with coloured code. | 3 presses, in the window for making a branch, as plain text |
| Read what one turn changed | 2 presses. With threads in one folder, it also showed a file that another thread had changed. | Only step by step |
| Comment on lines | Comments collect at the field and go as one message, with a picture | No |
| A picture, a menu at `@` and at `/` | Yes | No. A pasted picture did nothing, and nothing said so. |
| A message during a turn | Enter adds it to the turn, Ctrl+Enter lets it wait | It waits, and says so, with "Take back" and "Stop and send". Several can wait. |
| Stop | A button, or Escape | A button. A message that waited comes back into the field. |
| Pin, later, done | 2, 2 and 1 presses, with undo | No |
| Find an old conversation | The search beside the list finds words in messages | "Find or delete conversations", 2 presses away. The palette finds none. |
| Open in an editor, a terminal | Both on the page | No |
| At 1024 pixels | List 256, conversation 768. With the change open, 360 and 408 are left for the two. | Navigation 200, conversation 532, list 240 |

### Speed

| | T3 Code | Flab |
| --- | --- | --- |
| Another conversation | About 80 ms | 25 to 60 ms, until its title is there |
| Reload, until the text is there | About 0.8 s | About 0.2 s |

**Each was measured once or a few times, with at most five short conversations,** and the two not in exactly the same way. They say that both feel immediate, and not which is faster.

### Faults of Flab that it showed

- An approval of Claude Code said that a change in the middle of a file is in line 1, and that there is "No line break at the end". Neither was true.
- "2 files changed" with "Keep…" went away after a later turn that changed nothing, though the private copy still held both files. It counts only the last turn.
- All conversations have the same address.

### The arrangement

T3 Code has the list on the left, the conversation in the middle, and the change on the right when one opens it. Flab has its navigation on the left and the list on the right. With "Arrange" and the setting "Narrow bar", Flab can already have the list on the left. The conversation then has 648 pixels at 1024 instead of 532.

## What follows

- [The plan](../plans/workspace-and-harnesses.md#what-parity-means-here) judges likeness in use too, and [each task has a target](../plans/workspace-and-harnesses.md#the-tasks-and-their-targets).
- [Work gets an arrangement of its own](../plans/workspace-and-harnesses.md#the-arrangement-of-work).
- New parts are W18 to W23, H15 and H16. Titles, finding conversations and folded steps come earlier than planned.

## Repeat it

Start both on `127.0.0.1` with data folders of their own, and give both the same repository without a remote. Do the tasks in the table in this order, and count the presses. Somebody else does so at each milestone.

**Not tested:**

- a conversation that fails, and a limit of an engine
- T3 Code's desktop window, its notifications, and threads in worktrees of their own
- opening an editor, pushing, and opening a pull request
- long conversations, large changes, and more than five conversations
