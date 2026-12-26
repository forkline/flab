# 62. With a real engine, do models write blocks where they help, and only there?

25 December 2026 · OpenCode 2.6.6 over ACP, a large and a middle model behind a private server, the reader and the texts of Lab as built · For [0028](../decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text) and [part 4 of step 26](../plans/wave-4-the-working-day.md#step-26-blocks-in-answers)

## Question

With an engine around them, do models write a block where it says more than text, and leave it out elsewhere? Do the few lines of `lab mcp` reach the model, does it read the whole text before its first block, does that text get through OpenCode's code mode, and what does all of it cost?

## Setup

`ui/tests/core/measure-blocks.ts`: ten tasks with all facts given (four for text, four for a block, two of a foreman), two models, and each of three times: told **nothing**, told the **few lines** of the setting, and told the **whole text** (as rules of the engine, which it sends with every request). 60 conversations with one message each, one at a time, and temporary home folders. A limit of 1,000,000 tokens for everything.

**Differences to normal use:**

- No shell tool and no web tools, so that no key in a variable could be printed and nothing else was asked.
- No titles for the conversations. They cost about 2,100 tokens each in two trial conversations, most of it thinking, which Lab's count doesn't include.
- No rules, skills or plugins of a person, and an empty working folder. A first trial had the temporary folders inside of a home folder, and OpenCode found skills above its working folder that had nothing to do with the trial. The 60 conversations ran outside of it.
- Where an agent asked with a tool of its own, the script stopped the conversation. Nothing was answered or pressed.

## Result

### Where blocks came

| Model | Told | Text tasks with a block | Blocks that Lab drew | Right when read against the task | Read the format first |
| --- | --- | --- | --- | --- | --- |
| Large | nothing | 0 of 4 | none | | |
| Large | few lines | 0 of 4 | 4 of 4 | 4 | 4 of 4 |
| Large | whole text | 0 of 4 | 4 of 4 | 4 | |
| Middle | nothing | 0 of 4 | none | | |
| Middle | few lines | 0 of 4 | 3 of 3 | 3 | 3 of 3 |
| Middle | whole text | 0 of 4 | 6 of 6 | 4 | |

| Task | Large, few lines | Middle, few lines | Large, whole text | Middle, whole text |
| --- | --- | --- | --- | --- |
| Minutes of CI | `line` | `line` | `line` | `line` and `table` |
| Build times | `bars` | a Markdown table | `bars` | `bars` |
| Migration | `plan` | `plan` | `plan` | `plan`, without its branches |
| Backup settings | the engine's question | the engine's question | the engine's question | `form` |
| A foreman's plan | `plan`, then a question | `plan` | `plan`, then a question | `plan`, without what runs side by side |
| A foreman's decision | the engine's question | the engine's question | the engine's question | the engine's question |

- **No block came in any of the 24 conversations for text.** Those answers had Markdown.
- **The foreman's decision reached the person in all six conversations,** through the engine's `question` and never as `choice`.
- **Every number and name in the blocks was right** where the task gave one, also after turning minutes into the seconds that `duration` needs.
- **The two wrong blocks are plans of the middle model with the whole text.** It wrote no `next`, so a plan with two steps side by side and a way back is drawn as a numbered list. Its words around the list say what the list doesn't show. Lab can't know that, and both count as right for its reader.
- **The middle model's `line` with the whole text has no `limit`,** and its `table` repeats the chart. With the few lines, it drew the limit as a third line with five equal values.
- **The large model's plans were the best of the trial,** with `next` wherever the order branched.

### What the answers looked like

Drawn by Lab, on a desktop and two of them 390 px wide. The line charts, the plans and the form were easy to read. A plan with a way back is long, about two screens of a phone for seven steps with notes.

### The few lines, and the whole text

- **The few lines reach the model,** with both models. They are in what OpenCode sends as the instructions of the server `lab`.
- **The whole text got through code mode, all of it,** in all 9 conversations that asked for it.
- **Reading it costs two more requests, not one.** OpenCode's code mode lists only the name of the server, so a model searches for the operation first and calls it then. One of the nine called it without searching.
- **The large model read it twice for nothing:** before the two questions that it then asked with its own tool.

### Without being told

Neither model wrote a `lab` block, as expected. For the minutes of CI, both **wrote a file** instead, an SVG and a page of HTML, into a folder that the person doesn't look into, and the middle one wrote a plan into a Markdown file for the migration.

### Tokens

The engine's own count and Lab's were the same, to the token, over the 60.

| | Tokens |
| --- | --- |
| Two conversations to try it, with their titles | 41,365 |
| The 60 conversations | 540,433 |
| **Together** | **581,798** |

Of the 540,433, 72,293 were input that the server hadn't seen, 421,120 input that it had, 26,938 output and 20,082 thinking.

| Extra in every request, against told nothing | Measured | Estimate in 0028 |
| --- | --- | --- |
| The few lines | **about 98** (94 to 104) | 165 |
| The whole text | **about 875** (869 to 881) | 600 |

The first request of a conversation had about 4,600 tokens. The operation `blocks_in_answers` costs nothing until it is searched for, because code mode doesn't list it.

| A whole conversation with a block | Tokens, about |
| --- | --- |
| With the whole text | 6,000 to 7,000 |
| With the few lines | 13,000 to 17,000, once 29,000 |

The difference is the two more requests, each of which sends the conversation again, mostly as input seen before. After that, the text that was read stays in the conversation, as the whole text would.

## What surprised

- **The same model and task went both ways.** In a trial conversation, the middle model, told the few lines, made a Markdown table and a page of HTML for the minutes of CI. In the 60, it read the format and drew them.
- **`next` was left out by a model that had the whole text,** which says what happens without it. The model that read the same text after the few lines wrote it.
- **`duration` rounds to whole minutes from 10 minutes on,** as [Blocks](../blocks.md) says. So 17.6, 17.9 and 18.3 minutes all read "18 min" in a table and in the line over a chart. The given numbers are only in "As written". The axis says "8 min 20 s" and "17 min". **Changed afterwards:** below an hour the seconds are written, and the axis of a duration has round times.

## What it doesn't show

- **Seven blocks with the few lines,** one try for each model and task. It can't tell 100% from 90%.
- **One engine and two models** of one server. An engine without code mode needs no search, and may also list the operation in every request.
- **One message each.** Not whether blocks come more or less often late in a long conversation, or whether a model reads the format again after the engine compacted it.
- **No press.** Nothing was put into the field and sent back to a model.
- **No foreman elsewhere,** so nothing about the shorter text with `plan` and `choice`.
- **No money.** The server reports no price.

## What follows

**Turn "Tell agents about blocks" (now "Visual answers") on for everybody, with the few lines.** Each question of the plan has the answer that it asked for:

| Question | Result |
| --- | --- |
| Does a block come where text would do? | Not once |
| Does the model read the format before its first block? | 7 of 7 |
| Are the blocks right? | 7 of 7 with the few lines |
| Does the whole text arrive? | Yes |
| What does it cost? | About 98 tokens a request, less than estimated, and two requests once before the first block |
| Does a foreman use its `question` and not `choice`? | Yes |

Changes of wording to try, measured in the [second round](#second-round-the-changed-words):

| Where | Change | Why |
| --- | --- | --- |
| The few lines | "Read its format with `blocks_in_answers` only when you are about to write one, not to ask a question that you have a tool for." | Two reads for nothing |
| The few lines | Say that `blocks_in_answers` is an operation of the server `lab`, and can be called without searching for it | One request less, if models believe it |
| The whole text | "A step that goes anywhere else than to the row below needs `next`. Without it, the steps are drawn one after the other." | Two plans without their branches |
| The whole text | "Give a limit as `limit`, not as rows of its own." | A third line |

Outside of the texts: whether `duration` should keep a part of a minute where values are close, as `percent` keeps a digit.

## Second round: the changed words

25 December 2026, the same day and setup. The four changes above were made, and 16 conversations repeated: a text task, the minutes of CI, the migration and the foreman's decision, with both models, told the few lines or the whole text. They took 130,855 tokens, which makes 712,653 for both rounds.

| Change | What happened | Kept |
| --- | --- | --- |
| Read the format only to write a block | No read before the foreman's `question`, in 2 of 2. In the first round, 1 of 2 read it. | Yes |
| Call `blocks_in_answers` without searching | 1 of 4 that read it searched first, against 8 of 9. A block took one or two more requests. One model called it twice, and once with a name without its last letter. | Yes |
| A limit as `limit`, not as rows | 3 of 4 charts used `limit`. In the first round 2 of 4 did, one of the other two with rows. | Yes |
| "A step that goes anywhere else than to the row below needs `next`" | Worse. See below. | **No, taken out again** |

**The sentence about `next` made the plans worse.** All four migrations were wrong, against one of four before:

- **The large model, both times,** no longer gave "Write the format down" two ways on. The writer is the row below, so by the sentence it needs no `next`, and nothing leads to the reader.
- **The middle model, few lines,** put the reader after the writer and drew no way back.
- **The middle model, whole text,** named a step that doesn't exist. Lab showed the block as written, with the reason.

It is one try for each, so the cause isn't certain. The old words had three of four right, and they are back, also in the text for a foreman elsewhere.

**Text stayed text,** in 4 of 4.

| Extra in every request, against told nothing in the first round | Tokens |
| --- | --- |
| The few lines, as they are now | **about 140** (from 98, for the two new sentences) |
| The whole text | about 890, worked out: 925 with the sentence about `next`, which is gone |

So the setting is on for who never chose, and Settings says 140 tokens a request. Since then it is called "Visual answers", and says no number.

## Repeat it

```sh
cd ui
pnpm measure-blocks --model=<one> --model=<another> --config=opencode.json --most-tokens=1000000
```

That says what it would send. `--start` sends it. `--task=` and `--told=` run a part, and `--keep` leaves the engine's own record.
