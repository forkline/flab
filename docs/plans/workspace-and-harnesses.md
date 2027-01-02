# A workspace like T3 Code's, and harnesses in depth

**Agreed on 30 December 2026.** Most of it is built: [the parts](#the-parts) say what, and what is open. The engines were tried first, in records [96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) and [97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md). [The order of work](#the-order-of-work) says what comes when, and [what is still open](#what-is-still-open) what has to be decided before which part.

**This plan is about one workspace of Flab, and not about what Flab is.** Work should give the same feeling as T3 Code. Flab goes further: it has Today, Runs, Factories and Tools beside Work, workspaces that you make yourself, and tools that extend all of them, Work too.

**The goal in Work:** what a person does in [T3 Code](https://t3.codes) on the desktop in a day, they can do in Flab, with Claude Code and OpenCode in equal depth. Other harnesses come later, without changing the core or the page.

Two tracks reach it, and they meet at each milestone:

- **W, the workspace:** what you see and do. The list of conversations, the review of a change, Git, a terminal.
- **H, the harnesses:** what an engine can do, and that it reaches the screen.

The comparison was made by reading the code of both, with T3 Code at `35ab401` and Flab at `c0f37a9`. Of 80 things that a desktop user of T3 Code meets, Flab had 20, had 24 in part, and lacked 36. [The table](../research/t3-code.md#the-80-rows) says what each is worth and which part brings it. What it says of the two stays as it was at these commits, and is the measure for all that follows. Only its column "Part" changes, when a row is finished or the plan moves it.

On 31 December 2026 both were used side by side for the first time ([record 151](../experiments/0151-a-walk-through-t3-code-and-flab.md)). Parts W18 to W23, H15 and H16, the arrangement of Work and the targets come from that.

## What parity means here

**Work gives the same feeling as T3 Code.** Agreed on 2 January 2027: whoever works there finds the same things in the same places, the same order of steps and the same calm. Until then the rule was "the same work, not the same screens".

- **Where the two differ in Work and no reason is written down, Flab does it as T3 Code does.**
- **That is where Work begins, and not where it ends.** You add your own tools, arrange it anew, or make another workspace from it. T3 Code's way is the arrangement that comes with Flab.
- **Being extended goes before being alike.** What a tool can be is built as a tool, such as the change and its review, so that anybody can replace it. Nothing is built into the page only because T3 Code has it there.
- **The other workspaces go their own way.** T3 Code is no measure for them, and likeness in Work takes nothing away from them.
- Flab keeps its own themes, words and code.

A row of the table is finished when it is in one of these states, or "Later" with its version:

| State | Means |
| --- | --- |
| **Has** | A person can do it in Flab, and somebody tried it in a running Flab |
| **Otherwise** | Flab reaches the same result in another way, and a decision says how |
| **No** | We don't want it, and a decision says why |

**The 20 rows that Flab "has" were only read so far.** Each is tried at [the milestone that it belongs to](#the-rows-at-each-milestone), and counts from then on.

**It is also judged in use:**

- The same task takes no more presses than in T3 Code.
- What one sees there without a press, one sees here without a press too.
- Somebody who comes from T3 Code finds their way in Work at once.

Where Flab differs on purpose, the reason is written down, [beside the target](#the-tasks-and-their-targets) or in a decision.

**What Flab already does differently stays:** Flab opens on Today, a conversation works in a private copy, tools are isolated, a question is answered where it is asked, and one runner belongs to one conversation.

**Not in this plan:** a phone app, several machines, an account or a relay, telemetry, Windows and macOS, and any harness after the first two. Phones and other devices stay in [V3](../plan.md#v3).

## The design in short

### The workspace is Work, and it grows

The branch `conversation-window` already makes the conversation the page of Work, with the list beside it. This plan builds on that and makes no second workspace for conversations, no second list and no second kind of conversation.

- **The list** gets what [part 9 of making by talking](live-making.md#9-what-a-list-says-and-what-you-did-with-it) proposes: what is new, what failed, pin, later, done. The [queue](live-making.md#the-queue) uses the same facts and the same order.
- **A change, its review and a pull request** are ordinary tools beside the conversation. Anybody can replace them.
- **A terminal, a web preview, notifications and keys** can't be tools ([0014](../decisions/0014-isolated-tools.md), [0016](../decisions/0016-named-commands.md)). They belong to Flab itself: to its page, its window or its server.

### The arrangement of Work

The list is on the left, the conversation in the middle, and what one looks at beside it on the right:

```
┌─────┬────────────┬────────────────────────┬────────────────────┐
│ bar │ list       │ title         [editor] │ the change         │
│     │            ├────────────────────────┤ this turn | all    │
│     │ Needs you  │ your message           │                    │
│     │ New        │ 8 steps                │ cart.js       +4   │
│     │ At work    │ the answer             │   25 + count() {   │
│     │ Earlier    │                        │                    │
│     │            │ 2 files changed Commit…│                    │
│     │            │ field                  │                    │
│     │            │ in a private copy      │                    │
└─────┴────────────┴────────────────────────┴────────────────────┘
```

- **The navigation is the narrow bar** in Work, so that there is room for three columns. At 1440 pixels the bar has 84, the list about 260, and the conversation and the change share the rest.
- **The change is there only when you open it.** Without it, the conversation has the room. It is a tool like any other, and the same place takes another one.
- **In a narrow window the list gives way.** Below about 1200 pixels, so also at 1024, the change takes the place of the list, and closing it brings the list back. Only what a person opened does that. Without the change, all stays as it is. A list that somebody brings back stays while they go through it.
- **Whoever has arranged Work keeps their own arrangement.** "Arrange" can change this one like any other.

T3 Code also has a card with the folder, the branch and the numbers of the change. Flab needs none: the line at the field says how much changed, and the one below it where the conversation works.

### Every harness speaks ACP to Flab

**ACP is the only way into the runner. What a harness can do beyond it is code of its own, in an adapter before the runner,** as `flab claude-acp` is today ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)).

- What ACP lacks travels as an extension of it: its own method if it has one, otherwise one with Flab's name, such as `_flab/steer`.
- What Flab knows about a harness is in one module, `crates/flab-runner/src/harness/`.
- **Each harness describes itself:** what it can do, what it can't and why, who holds the permission mode, and how well this version was tried. The core and the page read that, and never ask for a name.
- An operation that a harness lacks is refused with its reason. Flab never imitates a permission mode.
- **One exception, for OpenCode:** `opencode api --standalone` between turns, only to fork from a message and to move the fork into another folder. ACP has neither ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md), [0007](../decisions/0007-acp-for-engines.md#engines-connect-over-acp)).

The other way was a driver for each harness inside the runner, with ACP as one of them. T3 Code does that ([the comparison](../research/t3-code.md#the-two-ways)). It would need a second form of the record, or drivers that make up ACP messages, and it puts each harness's faults into the process that keeps the record.

## What is still open

Each question has a proposal, and is decided before the part that needs it. That part waits for it, and the others go on.

| # | Question | Proposal | Changes | Before |
| --- | --- | --- | --- | --- |
| D6 | Do the list and the [queue](../decisions/0019-today.md#the-queue-one-after-the-other) work as proposed? | **Agreed on 30 December 2026** | [0019](../decisions/0019-today.md), [0061](../decisions/0061-a-conversation.md) | W1 |
| D7 | [The plan](../plan.md#v3) has notifications in V3, and [0108](../decisions/0108-the-desktop-app.md) lets a page show none and reach nothing in the window. May they come now, on your own computer only? | **Agreed on 30 December 2026,** without the text of the conversation. How is said in [0108](../decisions/0108-the-desktop-app.md#a-notification-besides-the-window) and [0061](../decisions/0061-a-conversation.md#when-it-tells-you). | [0108](../decisions/0108-the-desktop-app.md), [the plan](../plan.md) | W4 |
| D8 | May a product name commands that prepare each private copy? 0055 left them out: they need one decision for conversations and runs, because a run records everything that affects its result. | Yes, for both, allowed once, and again when they change. A run records them. Taken as proposed on 2 January 2027. | [0055](../decisions/0055-where-a-conversation-works.md), [0008](../decisions/0008-one-runner-per-run.md) | W9 |
| D9 | May Flab push and open a pull request? | **Taken as proposed on 2 January 2027:** by a person's press, which shows what goes where. It never merges. How is said in [0055](../decisions/0055-where-a-conversation-works.md#out-of-your-computer). | [0008](../decisions/0008-one-runner-per-run.md), [0055](../decisions/0055-where-a-conversation-works.md), [0070](../decisions/0070-providers-and-connections.md) | W10 |
| D10 | A message during a turn waits today. May you add it to the turn? | **Taken as proposed on 2 January 2027, and Enter adds.** Waiting is the second choice. The page says what differs: Claude Code makes it the next turn if it is writing its answer, and in OpenCode it stays after "Stop". | [0061](../decisions/0061-a-conversation.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | H10 |
| D11 | A terminal in Flab's page? | **Taken as proposed on 2 January 2027:** yes, as a part of Flab and never as a tool. When it closes, Flab ends the shell that it started and names what still runs. | [0110](../decisions/0110-a-terminal-is-a-part-of-flab.md), [0002](../decisions/0002-small-core.md), [0016](../decisions/0016-named-commands.md), [0081](../decisions/0081-every-way-of-working.md) | W12 |
| D12 | A web preview inside the window, and not only in your browser? | **Agreed on 31 December 2026,** in three steps: you see the page (W24), you point at a part of it (W25), and the agent looks at it too (W26). It shows only an address on this computer that you opened yourself, and it reaches nothing of Flab's. It's no full browser: tabs and sign-ins stay in yours. How the wall is built is in [0111](../decisions/0111-the-page-of-a-server-on-this-computer.md). | [0014](../decisions/0014-isolated-tools.md), [0108](../decisions/0108-the-desktop-app.md) | W24 |
| D13 | May people use Flab with their Claude subscription? | Somebody asks Anthropic before the next release that says so. Until then as now: only the installed program, and never its token. | [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | The next release |
| D14 | May Flab switch on the engines' lists of tasks? Both have them off by default. Claude Code needs a variable, and OpenCode a setting that it calls experimental. Either gives the model a tool that it lacks otherwise. | **Agreed on 1 January 2027,** for conversations, with a switch in Flab's settings that turns it off | [0007](../decisions/0007-acp-for-engines.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | The list in H5 |

A decision record changes in the same pull request as the part that needs it.

## The parts

Sizes are changed lines with tests, and guesses. Each part can be built, reviewed and merged alone. "Real" means that somebody has to try it with a real engine.

**State** is one of: open, waits (for what), merged, dropped (why). What is being built is a draft pull request, and not a line here.

### Milestone 0. Solid ground

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| 0a | The research page about T3 Code: the table of 80 rows, and how both connect harnesses. This page. | Docs | – | Merged |
| 0b | The open branches are finished, as far as they are built, and merged, with the page of `fewer-questions`. Likely order: `preview-opens`, `fewer-questions` with `security-design`, `conversation-window`, `ask-agent` with `workspace-agent` | – | – | Merged |
| 0c | Tries with real engines, each with a record: [OpenCode](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) and [Claude Code](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md). What they mean for a part is said there. | Small | – | Merged |

**Between the branches:**

- What "Allow in this conversation" covers, and which mode counts after a conversation goes on, is decided and built on `fewer-questions`, in its changes to [0055](../decisions/0055-where-a-conversation-works.md) and [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md). `conversation-window` adapts to it.
- `preview-opens` asks for each command that a tool runs, and `fewer-questions` once for a tool. The second one counts.
- `workspace-agent` has changes that `ask-agent` lacks. They have to come along.

### Milestone 1. You see everything, and what each engine can do

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W1 | What a list says, and what you did with it: part 9 of making by talking | 400 | 0b, D6 | Merged |
| W18 | A title that says something: the one that the engine gives, one that you give, otherwise a short form of the first message. OpenCode sends one already. | 200 | 0b | Merged |
| W20 | What the private copy holds stays in view. Once the conversation changed something, the line at the field counts all that a branch would get, with + and −, until a branch of your repository has it, and not only what the last turn changed. | 100 | 0b | Merged |
| W2 | The list beside the conversation shows new, failed, pinned, later and done, by product or repository, and you set them there. "New" is a group of its own. Each row names its engine and its product. "Done" offers to remove the private copy. "Done" and "Later" can be undone. How it works is in [0061](../decisions/0061-a-conversation.md#the-list-beside-the-conversation). | 2 parts, 700 | W1, W18 | Merged |
| W19 | [The arrangement of Work](#the-arrangement-of-work): the list on the left, the narrow bar, and room on the right for one tool. After "Arrange", one small button takes the place of the row "Arranged only on this computer". How it works is in [0099](../decisions/0099-a-workspace-is-a-file.md#the-file-yours-and-for-now). Still open: after a reload, what was in front isn't kept, and below 1200 pixels a work item that you opened is behind the lists again. At 1440 pixels the first work item takes half of the room without anybody opening it. "… more needs you" leads to an empty new conversation if somebody closed the list of conversations altogether. Between about 1000 and 1023 pixels, the three columns may scroll sideways. | 250 | With W2 | Merged |
| W3 | Open a file or the folder of a conversation in your editor. The button for the folder is in the title of the conversation. | 250 | 0b, W1 and W18 for its button | The button for the folder and the choice in Settings are merged ([0109](../decisions/0109-open-in-your-editor.md#the-button)). A file has no button yet: its name in an answer leads to its change, and no tool opens an editor. |
| W21 | An address for each conversation, for a reload, the way back, a link and a notification. The palette finds conversations, also old ones ([0088](../decisions/0088-finding-and-deleting.md)). | 2 parts, 300 | 0b | Merged, up to [what is open in the palette](#open-in-the-palette). How the address works is in [0061](../decisions/0061-a-conversation.md#its-address). Still open: the window has no line with the address, so nothing copies it there. |
| W4 | A notification of the system when a conversation asks or comes back, and not while you look at it. A press on it opens that conversation, by going to [`#work/conversation/<id>`](../decisions/0061-a-conversation.md#its-address). | 300 | D7, W21, 0b for its message. The window can begin now. | Merged. Not tried yet with the notification service of a real desktop, so also not whether a press brings the window to the front on Wayland. |
| H1 | The module for harnesses, and the description in the record and the API | 500 | 0b | Merged |
| H2 | The core, the page and the terminal read the description | 400 | H1 | Merged |
| H3 | One set of tests for all harnesses. What a description promises has to pass, and what it denies has to be refused. The checks on GitHub install OpenCode, and there a test that is skipped fails. The real `claude` takes part without an account, with a scripted model that speaks `/v1/messages`. That changes [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md), whose tests never used the real one. | 500 | H1 | Merged |
| H4 | Version and sign-in of every engine, and how well that version was tried. Setup tries every engine that it finds, and not only one. | 380 | H1 | Merged |
| H15 | The mode is in view before the first message, also in the first conversation with an engine. "As in its settings" says what it means there. | 200 | H2 | Merged |
| H16 | An approval that reads easily: the path once and from the repository on, no words that only the engine uses, a limited height, and its buttons always in view. The number of the line is the real one, and a missing line break at the end is named only where it is missing. | 200 | 0b | Merged |

**You can:** leave five agents working, look away, and be called to the right one.

#### Open in the palette

W21 left these for later:

- A row doesn't say that a conversation is done, put off or asks you.
- What was found isn't looked for again while the palette is open.
- A word in the middle of Japanese or Chinese text isn't found, here and in the list of all conversations. There are no spaces around it, so the search takes it for a part of a longer word.

### Milestone 2. You review a change without leaving

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W5 | The whole change of a conversation and of each turn, as evidence. The runner keeps a Git tree after each turn. | 400 | 0b | Merged. [How](../decisions/0061-a-conversation.md#the-change-of-each-turn). |
| W6 | A tool that shows it: files, one or two columns, white space, find. It follows the conversation that is open. The files are open at first. "This turn" and "all" are in view, and "this turn" follows the newest one. In a narrow window the list gives way to it. | 600 | W5, W19 | Merged. [How](../decisions/0061-a-conversation.md#the-change-beside-it) |
| W8 | Comments on lines. They collect as cards at the field, with file and line, go as one message together with text and pictures, and stay visible in it. Which files you have seen. | 500 | W6 | Merged. [How](../decisions/0061-a-conversation.md#comments-on-lines-and-what-you-have-seen) |
| W22 | Reading an answer: the steps of a finished turn fold into one line, as [the conversation window](conversation-window.md#what-there-is-and-what-became-of-it) has decided, coloured code, and an answered question stands there with its answer, for both engines | 400 | 0b | Merged. [How](../decisions/0061-a-conversation.md#reading-what-it-did). |
| W23 | "Keep…" shows the change first, before it asks what should become of it, and proposes a short title | 150 | W6, W18 | Merged. [How](../decisions/0057-the-field-is-flabs.md#next-step-makes-work). With W10, "Commit…" took its place. |
| H5 | How full the context is, on a press, and by itself only when it gets full. The agent's list of tasks, and what each command does. For Claude Code the context comes from `get_context_usage`. The size that the adapter passes on today can be too large, and is repaired here. | 2 parts, 500 | H2, and D14 for the list. Real | How full the context is, what each command does and the list of tasks are merged. Both real engines give the list ([experiment 166](../experiments/0166-recordings-of-the-real-engines.md)). |
| H6 | Recordings of real sessions, without private data, that the tests play again. With scripted models, both engines can make them without an account. | 400 | H3. Real | Merged. `just record-engines` makes them again ([experiment 166](../experiments/0166-recordings-of-the-real-engines.md)). |
| H7 | "Summarized here", and "limit until 15:00" where the engine says it. Flab has to announce `session.compaction` to OpenCode, which says a limit only once it is reached. | 300 | H5. Real | Merged. [How](../decisions/0061-a-conversation.md#a-summary-and-a-limit). |
| H8 | Effort beside the model, and the mode, as far as `conversation-window` left something open | 250 | H2 | Merged: [the field](../decisions/0057-the-field-is-flabs.md#the-engine-and-the-model-are-in-the-field). Not tried with a real engine. |
| H9 | Pictures in a message, and the field takes them. OpenCode doesn't say which models take pictures. Flab and both engines take them ([0061](../decisions/0061-a-conversation.md#pictures-in-a-message)). You paste, drop or choose them at [the field](../decisions/0057-the-field-is-flabs.md#pictures), and see them in the message. For later: go on without a picture that a model refused, in a new session of the engine. | 500 | H2. Real | Merged |
| W17 | A menu at `/` for commands and at `@` for files and then conversations, also in the middle of a text, and a file that you drop or choose | 300 | H5 for the words at `/` | Merged. Before the first message the menu has no commands, because an engine says them in a session. Not tried with a real engine. |
| W13 | An address in what a command printed is a link, such as that of a server that it started. In an answer it is one already, and it opens in your browser, also from the window. | 100 | 0b | Merged |
| W24 | The page of a server on this computer, beside the conversation, in the place of the change. A press on an address on this computer then opens it here, with a button for your browser. All other addresses open in your browser, as before. It can be loaded again, shown as wide as a phone or a desktop, and is there again after a reload. Record [0111](../decisions/0111-the-page-of-a-server-on-this-computer.md). Not in the window of the app yet: there it opens in your browser. | 400 | W6, W13 | Merged, in the browser |
| W7 | The queue: what W2 leaves of parts 10 to 12 of making by talking | 3 parts, 1,750 | W2. After H9 and W17 | The first part, [going through it](live-making.md#10-the-queue), is merged. [Later and an empty queue](live-making.md#11-later-pin-and-an-empty-queue) and [both ways](live-making.md#12-both-ways-and-one-list) are open |

**You can:** read a change, comment on it and send it back, with both engines, show the agent a screenshot, and look at the page that it works on. H9 and W17 moved here from milestone 3 on 31 December 2026, because one misses them often. W13 moved here from milestone 4 on the same day, because W24 needs it.

### Milestone 3. From a conversation to a merged change

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W9 | Commands that prepare a private copy, and from which branch it starts | 400 | D8 | Merged. [How](../decisions/0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy). |
| W10 | Commit, push, open a pull request, see its checks and comments, and send what failed to the agent with a press | 4 parts, 1,100 | D9, W6 | Merged. [How](../decisions/0055-where-a-conversation-works.md#out-of-your-computer). Not tried with a real GitHub or a real signing. |
| W11 | Keys that you can change | 200 | – | Merged |
| H10 | Add a message to the turn that works: Claude Code, then OpenCode. While Claude Code writes its answer, the message becomes the next turn. For Claude Code, "Stop" has to take it back with `cancel_queued`. In OpenCode it stays, and the model gets it with the next message. | 2 parts, 750 | D10, 0c, H3. Real | Merged for both engines, with the record and the API ([0061](../decisions/0061-a-conversation.md#a-message-for-the-turn-that-works)). A real Claude Code read an added message in its turn ([experiment 169](../experiments/0169-one-batch-with-real-engines.md)). With OpenCode it was tried with scripted models only. The field has it too ([0057](../decisions/0057-the-field-is-flabs.md#while-it-works)). |
| W15 | Reading: find in a conversation, and put a passage on a card | 350 | 0b | Merged |
| W25 | Point at a part of the page in the preview, and write what you want. Both go to the agent with your message, as a comment on a line does. It's tried first, with [a record](../experiments/0173-what-is-at-a-place-in-the-page.md), because Flab has to look into a page that isn't its own. | 400 | W8, W24 | Merged. [How](../decisions/0111-the-page-of-a-server-on-this-computer.md#you-point-at-a-part-of-it). The place works with every page, and the name of the element only with a small script in it. |

### Milestone 4. The rest of the day

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W12 | A terminal in the folder of the conversation | 3 parts, 1,000 | D11 | Merged: the core and the page |
| H11 | Stop one agent of several. Both engines can, and ACP is enough. In OpenCode the agents below it are stopped first, because one that ends wakes it again. | 250 | H3. Real | Merged: both engines, the core and the button. Tried with a real Claude Code, not with a real model behind OpenCode ([experiment 169](../experiments/0169-one-batch-with-real-engines.md)). |
| H12 | Go on from here in a second conversation, with its own private copy, also for a question on the side. OpenCode needs `fork` and `move` over HTTP for it. Never `session/fork` with the folder of the copy: it succeeds, and works in the first folder. | 500 | 0c, W5, and the exception in [0007](../decisions/0007-acp-for-engines.md). Real | Merged: the core and the page. [How](../decisions/0061-a-conversation.md#going-back-and-going-on-aside). Tried with a real Claude Code, not with a real model behind OpenCode ([experiment 169](../experiments/0169-one-batch-with-real-engines.md)). |
| H13 | `flab opencode-acp`, an adapter over OpenCode's HTTP | – | – | Dropped: nearly all that we expected only there works over ACP. What is left happens between turns, and is in H12 ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). |
| W14 | Go back to a message, with its files, for both engines. The files come from the trees of W5, and nothing is lost: what was there stays as a tree. The engines' own ways aren't enough: OpenCode's overwrites what a person changed later in the same file, and Claude Code's knows only what its own tools changed. OpenCode can go back without them, over HTTP as in H12. The trees go with the private copy, so after "Remove the copy" there is nothing to go back to, and they don't have ignored files or those over 5 MB. A content that stayed in the repository can be missing because Git removed it. Then it says for that file that it isn't there any more. | 2 parts | W5, H12. Real | Merged: the core and the page. [How](../decisions/0061-a-conversation.md#going-back-and-going-on-aside). Tried with a real Claude Code, not with a real model behind OpenCode ([experiment 169](../experiments/0169-one-batch-with-real-engines.md)). |
| H14 | Another engine in the middle: part 17 of making by talking. Both can take what was said before without answering it. Claude Code sends one `result` more for it. | 500 | H2 | Open |
| W16 | One message to several models, each in its own private copy, and their changes side by side | 400 | W6, H2 | Open |
| W26 | The agent looks too: it opens the page that you see in the preview, takes a picture of it, and checks its own work | 400 | W24, H9. Real | Merged: the core, both engines and the page. [How](../decisions/0111-the-page-of-a-server-on-this-computer.md#the-agent-looks-at-it-too). What takes the picture was [tried first](../experiments/0174-the-agent-takes-a-picture-of-the-page.md). |

### Rows of medium value without a part

Proposed, and looked at again at each milestone.

| Row | Proposed |
| --- | --- |
| One conversation in several repositories (3) | No, for now. It's large, and only for code that is split. |
| A conversation in a window of its own (18) | No, until somebody misses it |
| Free HTML in an answer (41) | Otherwise: [blocks](../decisions/0028-shape-of-blocks.md) and tools |
| Pictures and maths in an answer (45) | No, for now. Flab loads no pictures for an answer. Code has [colours](../decisions/0061-a-conversation.md#colours-for-code). |
| Other actions of a project, as buttons (59) | Otherwise: a tool with [named commands](../decisions/0016-named-commands.md) |
| A tree of files (67) | Otherwise: your editor, with W3 |
| Merging a pull request, and stacks (63) | No. The Git host does it. |
| A guide through a change, written by an agent (52) | No, for now. You can ask the agent for one in a message. Which files you have seen comes with W8. |
| A page of use and cost (78) | Otherwise: a panel over the numbers, and H7 for limits |
| Waking the agent when a pull request changes (64) | With W10 you see the change and send it to the agent with a press. Waking it by itself is for later, in [V3](../plan.md#v3), because until then somebody is watching. |
| Messages on a schedule and from outside (79) | Later: [V3](../plan.md#v3) |

**The proof of the seam** is a third harness. It needs its own plan, a new adapter and one new file in `harness/`. If it needs a change in the core or the page, the seam is wrong, and we fix that first.

## The order of work

**As agreed on 30 December 2026:**

1. What is built of [making by talking](live-making.md) is merged. That is part 0b.
2. Milestones 1 and 2, which take the queue forward.
3. The rest of making by talking, with the open steps of `ask-agent`, and milestones 3 and 4. What the tasks of milestones 1 and 2 show decides their order.

**Changed on 31 December 2026:** the week in Flab, which stood between 2 and 3, is dropped. Work goes from one milestone to the next without a pause.

**Changed on 2 January 2027:** [the comparison with T3 Code](#the-last-step-side-by-side-until-it-feels-the-same) begins before the last parts of milestone 4.

**Within milestone 1,** decided on 31 December 2026:

- **W:** W1, W18, W20, W2 with W19, W3, W21, W4
- **H:** H2, H15, H16, H4

In milestone 2, H9 and W17 come before W7.

Each part follows the [rules for every step](README.md#rules-for-every-step).

**What runs side by side**

- **The open branches go one after the other,** because they change the same files. Beside them there is room for 0a, 0c, the core of W3, which is built, and the window's side of W4.
- **After that, one part of W and one of H.** W is mostly the files of the page, H the runner and the adapters. Where both need the runner, as with W5 and H1, one waits for the other.
- **The rest of making by talking takes its turn with W,** because it changes the same files of the page.

**A milestone is closed by using it,** and not when its parts are merged:

1. Its tasks and [their targets](#the-tasks-and-their-targets) are written down before its first part is merged, as things that a person does in a day.
2. Somebody who built none of it does them in a running Flab, with the real Claude Code and the real OpenCode. A task that fails keeps the milestone open.
3. They do the same in T3 Code, and write down where Flab is slower or clumsier. What weighs most is repaired first, and the rest gets a part or a reason.
4. It's done when each target is met, or a reason stands beside the one that isn't.

**Each milestone repeats [the walk through both](../experiments/0151-a-walk-through-t3-code-and-flab.md),** done by somebody else than the last time.

The parts of the next milestone don't wait for this. What it finds is repaired beside them.

### The last step: side by side, until it feels the same

**It begins when milestones 1 to 3 and H12 and W14 are merged,** up to W7 and W25, which are built beside it, as H11 is. H14, W16 and W26 come after it, because they change least in how a day in Work feels. The whole of Work is compared, and repaired in rounds. The first round takes the place of the walks at the milestones that are still missing: it does their tasks, and then a whole day.

1. **Compare.** Somebody who built none of it works in both programs with the same repository, the same tasks and both real engines: all tasks of [the tables](#the-tasks-and-their-targets), in the order of a day, with at least ten conversations, a long one and a large change. They take a picture of each state in both, at 1440 and 1024 pixels.
2. **Write down each difference** in where things are, in the order of steps, in presses, in what is seen without a press, in words and notices on the screen, in keys, and in how fast it feels. Each one is "repair", or "on purpose" with its reason.
3. **Repair,** beginning with what one meets most often.
4. **Compare again,** by somebody else, until a round finds nothing more to repair.

**It's done** when somebody who knows T3 Code does the day in Work without looking for anything, no task takes longer, and each difference that is left has its reason. What is still open after five rounds goes to a person, with pictures of both.

**Each round also extends Work:** a tool of one's own is added to it, and it is arranged anew. Both have to work as well as before the repairs.

Each round is a record in `docs/experiments/`. [Record 176](../experiments/0176-does-work-feel-like-t3-code.md) has the first two, of 2 January 2027. Both said "nearly", and both compared less than step 1 asks: only Claude Code, with a scripted model.

### The tasks and their targets

"T3 Code" is what [the walk through both](../experiments/0151-a-walk-through-t3-code-and-flab.md) needed there. A dash means that it wasn't measured. A press is a click or a key, without the typing of a text.

**Milestone 1**

| Task | T3 Code | Target |
| --- | --- | --- |
| Start five conversations, with both engines | New, type, Enter | The same, and at most 3 presses more for another engine and model |
| Tell the five apart | Seen without a press | Seen without a press: title, engine and state. No two rows read the same. |
| Look away, and be called to the one that asks | In the list within seconds | In the list within 2 s, and a notification within 5 s. One press on it opens the conversation. |
| Answer it | 1 press | At most 2 presses. The second one is on purpose: a choice alone sends nothing. An approval takes at most half of the window, with its buttons in view. |
| Find the one that failed | – | Seen without a press, and why after 1 |
| Pin one | 2 presses | 2 presses |
| Put one off until later | 2 presses | 2 presses, and it can be undone |
| Finish one with its private copy | 1 press, without a copy | 2 presses. The second one is on purpose: it says what would be lost with the copy. |
| See that something changed | Seen without a press | Seen without a press, until it is kept or thrown away |
| Open a changed file in your editor | 1 press for the folder (seen, not pressed) | 1 press for the folder, 2 for a file |
| See why an engine can't be used, and what it can't do | 1 press for why | 1 press for why, and 1 more for what it can't do |

**Milestone 2**

| Task | T3 Code | Target |
| --- | --- | --- |
| Read a finished answer | Seen without scrolling | Your message and the beginning of the answer are seen without scrolling, however many steps there were |
| Read what one turn changed | 2 presses, and 1 to open the files | 1 press, with the files open |
| Then the whole change | 2 presses | 1 press |
| Comment on three lines, and send them as one message | 2 presses for each, and Enter | The same. All three stay visible at the field and in the message. |
| Show the agent a screenshot | A button, the file, Enter | Paste and Enter, or a button. A small picture within 1 s. |
| Name a file with `@`, without knowing it by heart | A menu | A menu. A file whose name begins with the letters comes first. |
| Name a command with `/`, without knowing it by heart | A menu, also in the middle of a text | The same, with a line on what each does |
| Go through all that waits, one after the other | 1 press for each | 1 press for each, without going back to the list |
| See how full the context is | Seen without a press, once it is switched on | At most 1 press, and without one from about 80 % on. On purpose: it matters only when it gets full. |
| If a limit is reached and the engine says until when, see that time | – | Seen without a press |
| See the page that the agent works on | – | 1 press on its address, and it opens beside the conversation |
| Change to another conversation | About 80 ms | Under 100 ms |

### The rows at each milestone

**At each milestone** the finished rows are tried in a running Flab, and corrected in the table. So are those that Flab already had:

| Milestone | Rows that Flab already had |
| --- | --- |
| 1 | 2, 4, 12, 24, 39, 40, 57, 69, 75, 77 |
| 2 | 23, 37, 44, 47 |
| 3 | 27, 29, 33, 34 |
| 4 | 36, 56 |

What T3 Code released since then is read too, and is no part of this plan until that is decided.

**The plan is finished** when every part is merged or dropped, [the last step](#the-last-step-side-by-side-until-it-feels-the-same) is done, each row of high or medium value is "Has", "Otherwise" or "No", or "Later" with its version, and both engines pass the same set of tests or name their reason.

## Risks

| Risk | What we do |
| --- | --- |
| We copy a product and lose our own | Only Work feels like T3 Code, and it can be extended like every workspace. The other workspaces and your own tools go further than T3 Code does. A row may end as "No". |
| The page is rebuilt by several people at once | Milestone 1 begins after the open branches are merged. Until then only 0a, 0c, the core of W3 and the window's side of W4. |
| Engines change under us | Recordings, tried versions, and unknown messages are kept and counted |
| A long list and a large diff are slow | Both are measured with 1,000 conversations and 10,000 changed lines before they are merged |
| Code of T3 Code gets in without its licence | We write our own. Whoever copies or translates a piece adds the notice of its MIT licence. |
