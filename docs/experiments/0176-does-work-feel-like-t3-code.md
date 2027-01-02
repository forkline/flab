# 176. Does Work feel like T3 Code?

2 January 2027 · T3 Code 0.1.18, Flab at [`a537e35`](https://github.com/forkline/flab/tree/a537e35) in round 1 and [`c4b0be0`](https://github.com/forkline/flab/tree/c4b0be0) in round 2, both debug builds, Claude Code 2.1.358 with a scripted model, Linux · For [the last step of the workspace](../plans/workspace-and-harnesses.md#the-last-step-side-by-side-until-it-feels-the-same)

## Question

Work should [give the same feeling as T3 Code](../plans/workspace-and-harnesses.md#what-parity-means-here). Does it, after a day's tasks in both? What still differs, and what should be repaired first?

**Short answer:** nearly, both times. In round 1 it looked right but didn't respond right: typed keys went nowhere, presses were lost, and a sent message was gone for a moment. In round 2 one reason was left: the keyboard still left the field after two common actions.

**Few tries were made,** on a busy computer. This says what to repair, and not how often something goes wrong.

## Setup

- The web page of both, the same tasks in both, and the real Claude Code with the same scripted model. Nothing went to a real model.
- 1440 × 900. In round 1 also once at 1024 × 768, at 390 × 844 and in dark.
- Each in its usual mode. In round 1 that was full access in T3 Code and asking before changes in Flab. In round 2 it was full access in both.
- T3 Code works in the folder of the repository, and Flab in private copies, as each does unless one chooses otherwise.
- In round 2 both were fresh, and they were measured in turns. In round 1 the same script ran in one right after the other.
- Other work ran on the computer, with a load between 18 and 40. Compare the two programs within one round. Small differences between the rounds say nothing.

## Result

### Times

In milliseconds, least / median / most.

| | T3 Code, round 1 | Flab, round 1 | T3 Code, round 2 | Flab, round 2 |
| --- | --- | --- | --- | --- |
| Change to another conversation | 41 / 52 / 72 | 47 / 51 / 100 | 35 / 66 / 133 | 65 / 66 / 106 |
| New conversation, until the field is ready | 66 / 88 / 117 | 23 / 27 / 41 | 77 / 86 / 156 | 32 / 35 / 39 |
| First letter | 9 / 13 / 26 | 13 / 15 / 16 | 15 / 17 / 24 | 12 / 14 / 15 |
| Enter until the message stands, new conversation | 36 / 44 / 72 | 364 / 448 / 745 | 35 / 42 / 72 | 4 / 10 / 12 |
| The same in one that is there | 35 / 49 / 75 | 146 / 258 / 452 | 46 / 70 / 71 | 3 / 79 / 82 |
| Open a change of 25 files | 55 / 59 / 85 | 170 / 187 / 236 | 62 / 90 / 99 | 212 / 275 / 380 |
| Load the page again | 652 / 813 / 963 | 272 / 289 / 352 | 1154 / 1321 / 1562 | 557 / 613 / 845 |
| Title after Enter | Not measured | At the end of the turn | 708 / 724 / 825 | 817 / 1145 / 1368 |

- **Enter and the title are 3 or 4 tries each** in round 2, and the others 7 to 15. For the times of round 1, the number of tries wasn't written down.
- A time below about 16 ms is less than one picture of the screen.
- Under a load of 50 to 78, round 2 also saw single slow ones in both: in Flab 3.9 s to load the page again, 1.2 s to open a change and 1.6 s to change the conversation. In T3 Code 1.9 s and 0.7 s for the first two. They aren't in the table.
- Only opening a change was clearly slower in Flab in round 2, about three times.

### Round 1

**Verdict: nearly.** The picture was there: one page, one head, a calm list, the change at the right. In the hands it wasn't.

Eight things to repair, and what round 2 said of each:

| | Round 1 | After the repair |
| --- | --- | --- |
| 1 | The keyboard wasn't in the field, in 0 of 5 cases. In T3 Code it was in 5 of 5. | In part: see round 2 |
| 2 | Presses counted for nothing, and nothing said so. A row opened 2 of 8 times right after sending, and 9 of 12 presses on Enter right after "New" were lost. | Gone: Enter counted 12 of 12 times, and a row opened 42 of 42 times in a second run |
| 3 | A sent message was gone for half a second | Gone |
| 4 | The change cut long lines, and unchanged lines didn't unfold | Gone. Code in the answer beside it was still cut. |
| 5 | A title came only when the turn was over | Gone |
| 6 | The field and what stood above it said things twice | Gone |
| 7 | Searching the list was a dialog for removing | Gone |
| 8 | "Done" left the finished conversation on the screen | Gone |

Two smaller things of round 1 were repaired too: a line about your arrangement stayed until a reload, and the text moved down when a turn ended.

**The largest difference was not among them:** T3 Code begins with full access, and Flab asked before changes. That was a question of trust, and it was decided the same day: a conversation that you begin has [full access, and Flab remembers the mode that you chose](../decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own).

### Round 2

**Verdict: nearly.** Sending, changing conversations, several at a time, questions, stopping and going on, searching and putting away felt the same as in T3 Code, or better.

| | Found | Since then |
| --- | --- | --- |
| 1 | The keyboard left the field after finding with `Ctrl+F` and `Esc` (every try), and after a click into the conversation (4 of 4, as decided until then) | Repaired |
| 2 | "New" within about 0.2 s after Enter put the next message into the conversation before it, and nothing said so: 4 of 4. From 0.3 s on: 0 of 10. At a load of 50 to 60 it also happened at 0.5 and 0.6 s. T3 Code kept them apart 6 of 6 times. | Repaired: where you go after Enter wins |
| 3 | "In my own folder" has to be chosen again for every conversation | Open. Somebody has to decide it. |
| 4 | After "Commit" in a private copy, nothing said how the change gets into your folder | Repaired: the dialog has the command |
| 5 | Small: code in an answer was cut beside the change, a conversation that you stopped said "New" after a reload, the list didn't follow the open conversation, and one model stood three times | Repaired |

**Repaired means that it is in the code.** Nobody compared it in both programs again yet.

### Seen once

In the first run of round 2, 2 of 8 rows didn't open and one of ten presses on "Done" did nothing. Neither happened again, and nothing was changed for them.

### Where Flab did better

Both rounds said so of these: each conversation has a private copy and so its own changes, "Needs you" and work in progress stand at the top of the list, "Go back to here" has "Undo", and a comment on a line is quick to make and to read.

## What follows

- A third round, which compares the repairs again, once what is open here is repaired or has its reason.
- It should do what [the last step](../plans/workspace-and-harnesses.md#the-last-step-side-by-side-until-it-feels-the-same) asks and these two didn't: both engines, all tasks of the tables, and at least ten conversations with a long one.

## Repeat it

Start both on `127.0.0.1` with data folders of their own, on the same repository, and give the real Claude Code in both the same scripted model. Do the same tasks in each, one program after the other, and take a picture of each state in both. For the times, write down how many tries and the load.

**Not tested:**

- OpenCode, and any real model
- a release build of Flab
- in round 2: a phone, dark and a narrow window
- pointing at a part of a page in the preview
- T3 Code's card that asks before a command, and its desktop app
