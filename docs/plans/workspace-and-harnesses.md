# A workspace like T3 Code's, and harnesses in depth

**Agreed on 30 December 2026.** Nothing here is built yet, but the engines were tried: records [96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) and [97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md). [The order of work](#the-order-of-work) says what comes when, and [what is still open](#what-is-still-open) what has to be decided before which part.

**The goal:** what a person does in [T3 Code](https://t3.codes) on the desktop in a day, they can do in Flab, with Claude Code and OpenCode in equal depth. Other harnesses come later, without changing the core or the page.

Two tracks reach it, and they meet at each milestone:

- **W, the workspace:** what you see and do. The list of conversations, the review of a change, Git, a terminal.
- **H, the harnesses:** what an engine can do, and that it reaches the screen.

The comparison was made by reading the code of both, with T3 Code at `35ab401` and Flab at `c0f37a9`. Of 80 things that a desktop user of T3 Code meets, Flab had 20, had 24 in part, and lacked 36. [The table](../research/t3-code.md#the-80-rows) says what each is worth and which part brings it. What it says of the two stays as it was at these commits, and is the measure for all that follows. Only its column "Part" changes, when a row is finished or the plan moves it.

## What parity means here

**It's the same work, not the same screens.** A row of the table is finished when it is in one of these states, or "Later" with its version:

| State | Means |
| --- | --- |
| **Has** | A person can do it in Flab, and somebody tried it in a running Flab |
| **Otherwise** | Flab reaches the same result in another way, and a decision says how |
| **No** | We don't want it, and a decision says why |

**The 20 rows that Flab "has" were only read so far.** Each is tried at [the milestone that it belongs to](#the-order-of-work), and counts from then on.

**What Flab already does differently stays:** Flab opens on Today, a conversation works in a private copy, tools are isolated, a question is answered where it is asked, and one runner belongs to one conversation.

**Not in this plan:** a phone app, several machines, an account or a relay, telemetry, Windows and macOS, and any harness after the first two. Phones and other devices stay in [V3](../plan.md#v3).

## The design in short

### The workspace is Work, and it grows

The branch `conversation-window` already makes the conversation the page of Work, with the list beside it. This plan builds on that and makes no second workspace for conversations, no second list and no second kind of conversation.

- **The list** gets what [part 9 of making by talking](live-making.md#9-what-a-list-says-and-what-you-did-with-it) proposes: what is new, what failed, pin, later, done. The [queue](live-making.md#the-queue) uses the same facts and the same order.
- **A change, its review and a pull request** are ordinary tools beside the conversation. Anybody can replace them.
- **A terminal, a web preview, notifications and keys** can't be tools ([0014](../decisions/0014-isolated-tools.md), [0016](../decisions/0016-named-commands.md)). They would belong to Flab's own page and window.

### Every harness speaks ACP to Flab

**ACP is the only way into the runner. What a harness can do beyond it is code of its own, in an adapter before the runner,** as `flab claude-acp` is today ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)).

- What ACP lacks travels as an extension of it: its own method if it has one, otherwise one with Flab's name, such as `_flab/steer`.
- What Flab knows about a harness is in one module, `crates/flab-runner/src/harness/`.
- **Each harness describes itself:** what it can do, what it can't and why, who holds the permission mode, and how well this version was tried. The core and the page read that, and never ask for a name.
- An operation that a harness lacks is refused with its reason. Flab never imitates a permission mode.
- **One exception is proposed, for OpenCode:** a short `opencode serve` between turns, only to fork from a message, to move the fork into another folder, and to go back without the files. ACP has none of them ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). [0007](../decisions/0007-acp-for-engines.md) rejects that API today, so it is decided there, with H12.

The other way was a driver for each harness inside the runner, with ACP as one of them. T3 Code does that ([the comparison](../research/t3-code.md#the-two-ways)). It would need a second form of the record, or drivers that make up ACP messages, and it puts each harness's faults into the process that keeps the record.

## What is still open

Each question has a proposal, and is decided before the part that needs it. That part waits for it, and the others go on.

| # | Question | Proposal | Changes | Before |
| --- | --- | --- | --- | --- |
| D6 | Do the list and the [queue](../decisions/0019-today.md#the-queue-one-after-the-other) work as proposed? | **Agreed on 30 December 2026** | [0019](../decisions/0019-today.md), [0061](../decisions/0061-a-conversation.md) | W1 |
| D7 | [The plan](../plan.md#v3) has notifications in V3, and [0108](../decisions/0108-the-desktop-app.md) lets a page show none and reach nothing in the window. May they come now, on your own computer only? | **Agreed on 30 December 2026,** without the text of the conversation | [0108](../decisions/0108-the-desktop-app.md), [the plan](../plan.md) | W4 |
| D8 | May a product name commands that prepare each private copy? 0055 left them out: they need one decision for conversations and runs, because a run records everything that affects its result. | Yes, for both, allowed once, and again when they change. A run records them. | [0055](../decisions/0055-where-a-conversation-works.md), [0008](../decisions/0008-one-runner-per-run.md) | W9 |
| D9 | May Flab push and open a pull request? | Yes, by a person's press, which shows what goes where. It never merges. | [0008](../decisions/0008-one-runner-per-run.md), [0055](../decisions/0055-where-a-conversation-works.md), [0070](../decisions/0070-providers-and-connections.md) | W10 |
| D10 | A message during a turn waits today. May you add it to the turn? | Yes, as a second choice beside waiting. The page says what differs: Claude Code makes it the next turn if it is writing its answer, and in OpenCode it stays after "Stop". | [0061](../decisions/0061-a-conversation.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | H10 |
| D11 | A terminal in Flab's page? | Yes, as a part of Flab and never as a tool. When it closes, Flab ends the shell that it started and names what still runs. | [0002](../decisions/0002-small-core.md), [0016](../decisions/0016-named-commands.md), [0081](../decisions/0081-every-way-of-working.md) | W12 |
| D12 | A web preview inside the window, and not only in your browser? | Only if the week in Flab shows that it's missed | [0108](../decisions/0108-the-desktop-app.md) | After the week in Flab |
| D13 | May people use Flab with their Claude subscription? | Somebody asks Anthropic before the next release that says so. Until then as now: only the installed program, and never its token. | [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | The next release |
| D14 | May Flab switch on the engines' lists of tasks? Both have them off by default. Claude Code needs a variable, and OpenCode a setting that it calls experimental. Either gives the model a tool that it lacks otherwise. | Yes | [0007](../decisions/0007-acp-for-engines.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | The list in H5 |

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
| W2 | The list beside the conversation shows new, failed, pinned, later and done, by product or repository, and you set them there. "Done" offers to remove the private copy. | 2 parts, 600 | W1 | Open |
| W3 | Open a file or the folder of a conversation in your editor | 250 | 0b for its button. The core can begin now. | Open |
| W4 | A notification of the system when a conversation asks or comes back, and not while you look at it | 300 | D7, 0b for its message. The window can begin now. | Open |
| H1 | The module for harnesses, and the description in the record and the API | 500 | 0b | Merged |
| H2 | The core, the page and the terminal read the description | 400 | H1 | Open |
| H3 | One set of tests for all harnesses. What a description promises has to pass, and what it denies has to be refused. The checks on GitHub install OpenCode, and there a test that is skipped fails. The real `claude` takes part without an account, with a scripted model that speaks `/v1/messages`. That changes [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md), whose tests never used the real one. | 500 | H1 | Merged |
| H4 | Version and sign-in of every engine, and how well that version was tried | 300 | H1 | Open |

**You can:** leave five agents working, look away, and be called to the right one. **Then somebody works with it for a day.**

### Milestone 2. You review a change without leaving

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W5 | The whole change of a conversation and of each turn, as evidence. The runner keeps a Git tree after each turn. | 400 | 0b | Open |
| W6 | A tool that shows it: files, one or two columns, white space, find. It follows the conversation that is open. | 400 | W5 | Open |
| W7 | The queue: what W2 leaves of parts 10 to 12 of making by talking | 3 parts, 1,750 | W2 | Open |
| W8 | Comments on lines, which collect as cards at the field and go as one message, and which files you have seen | 500 | W6 | Open |
| H5 | How full the context is, the agent's list of tasks, and what each command does. For Claude Code the context comes from `get_context_usage`. The size that the adapter passes on today can be too large, and is repaired here. | 2 parts, 500 | H2, and D14 for the list. Real | Open |
| H6 | Recordings of real sessions, without private data, that the tests play again. With scripted models, both engines can make them without an account. | 400 | H3. Real | Open |
| H7 | "Summarized here", and "limit until 15:00" where the engine says it. Flab has to announce `session.compaction` to OpenCode, which says a limit only once it is reached. | 300 | H5. Real | Open |
| H8 | Effort beside the model, and the mode, as far as `conversation-window` left something open | 250 | H2 | Open |
| H9 | Pictures in a message, and the field takes them. OpenCode doesn't say which models take pictures. | 500 | H2. Real | Open |
| W17 | A menu at `/` for commands and at `@` for files and conversations, and a file that you drop or choose | 300 | H5 for the words at `/` | Open |

**You can:** read a change, comment on it and send it back, with both engines, and show the agent a screenshot. H9 and W17 moved here from milestone 3 on 31 December 2026, because one misses them often. **Then comes [the week in Flab](wave-5-living-in-it.md#step-21-a-week-in-flab).** Its list of why we left decides the order of all that follows.

### Milestone 3. From a conversation to a merged change

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W9 | Commands that prepare a private copy, and from which branch it starts | 400 | D8 | Waits for D8 |
| W10 | Commit, push, open a pull request, see its checks and comments, and send what failed to the agent with a press | 4 parts, 1,100 | D9, W6 | Waits for D9 |
| W11 | Old conversations in the palette, keys, and a title that you change or the engine gives | 2 parts, 400 | – | Open |
| H10 | Add a message to the turn that works: Claude Code, then OpenCode. While Claude Code writes its answer, the message becomes the next turn. For Claude Code, "Stop" has to take it back with `cancel_queued`. In OpenCode it stays, and the model gets it with the next message. | 2 parts, 750 | D10, 0c, H3. Real | Waits for D10 |
| W15 | Reading: fold or hide steps, coloured code, find in a conversation, and put a passage on a card | 2 parts, 700 | 0b | Open |

### Milestone 4. The rest of the day

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W12 | A terminal in the folder of the conversation | 3 parts, 1,000 | D11 | Waits for D11 |
| W13 | An address in what a command printed is a link, such as that of a server that it started. In an answer it is one already, and it opens in your browser, also from the window. | 100 | 0b | Open |
| H11 | Stop one agent of several. Both engines can, and ACP is enough. In OpenCode the agents below it are stopped first, because one that ends wakes it again. | 250 | H3. Real | Open |
| H12 | Go on from here in a second conversation, with its own private copy, also for a question on the side. OpenCode needs `fork` and `move` over HTTP for it. Never `session/fork` with the folder of the copy: it succeeds, and works in the first folder. | 500 | 0c, W5, and the exception in [0007](../decisions/0007-acp-for-engines.md). Real | Open |
| H13 | `flab opencode-acp`, an adapter over OpenCode's HTTP | – | – | Dropped: nearly all that we expected only there works over ACP. What is left happens between turns, and is in H12 ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). |
| W14 | Go back to a message, with its files, for both engines. The files come from the trees of W5, and nothing is lost: what was there stays as a tree. The engines' own ways aren't enough: OpenCode's overwrites what a person changed later in the same file, and Claude Code's knows only what its own tools changed. OpenCode can go back without them, over HTTP as in H12. | 2 parts | W5, H12. Real | Open |
| H14 | Another engine in the middle: part 17 of making by talking. Both can take what was said before without answering it. Claude Code sends one `result` more for it. | 500 | H2 | Open |
| W16 | One message to several models, each in its own private copy, and their changes side by side | 400 | W6, H2 | Open |

### Rows of medium value without a part

Proposed, and looked at again at each milestone.

| Row | Proposed |
| --- | --- |
| One conversation in several repositories (3) | No, for now. It's large, and only for code that is split. |
| A conversation in a window of its own (18) | No, until the week in Flab shows that it's missed |
| Free HTML in an answer (41) | Otherwise: [blocks](../decisions/0028-shape-of-blocks.md) and tools |
| Pictures and maths in an answer (45) | No, for now. Flab loads no pictures for an answer. Coloured code comes with W15. |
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
3. [The week in Flab](wave-5-living-in-it.md#step-21-a-week-in-flab), which V1 needs. It comes after milestone 2, because until then we would leave Flab for each review.
4. The rest of making by talking, with the open steps of `ask-agent`, and milestones 3 and 4. What the week shows decides their order.

Each part follows the [rules for every step](README.md#rules-for-every-step).

**What runs side by side**

- **The open branches go one after the other,** because they change the same files. Beside them there is room for 0a, 0c, the core of W3 and the window's side of W4.
- **After that, one part of W and one of H.** W is mostly the files of the page, H the runner and the adapters. Where both need the runner, as with W5 and H1, one waits for the other.
- **The rest of making by talking takes its turn with W,** because it changes the same files of the page.

**A milestone is closed by using it,** and not when its parts are merged:

1. Its tasks are written down before its first part is merged, as things that a person does in a day.
2. Somebody who built none of it does them in a running Flab, with the real Claude Code and the real OpenCode. A task that fails keeps the milestone open.
3. They do the same in T3 Code, and write down where Flab is slower or clumsier. What weighs most is repaired first, and the rest gets a part or a reason.
4. Somebody works with it for a day, and after milestone 2 for the week in Flab, and says whether it is done.

| Milestone | The tasks |
| --- | --- |
| 1 | Start five conversations, with both engines. Look away, and be called to the one that asks. Answer it. Find the one that failed. Pin one, put one off until later, and finish one with its private copy. Open a changed file in your editor. See why an engine can't be used, and what it can't do. |
| 2 | Read what one turn changed, and then the whole change. Comment on three lines, and send them as one message. Show the agent a screenshot. Name a file with `@` and a command with `/`, without knowing either by heart. Go through all that waits, one after the other. See how full the context is. If a limit is reached and the engine says until when, see that time. |

**At each milestone** the finished rows are tried in a running Flab, and corrected in the table. So are those that Flab already had:

| Milestone | Rows that Flab already had |
| --- | --- |
| 1 | 2, 4, 12, 24, 39, 40, 57, 69, 75, 77 |
| 2 | 23, 37, 44, 47 |
| 3 | 27, 29, 33, 34 |
| 4 | 36, 56 |

What T3 Code released since then is read too, and is no part of this plan until that is decided.

**The plan is finished** when every part is merged or dropped, each row of high or medium value is "Has", "Otherwise" or "No", or "Later" with its version, and both engines pass the same set of tests or name their reason.

## Risks

| Risk | What we do |
| --- | --- |
| We copy a product and lose our own | What only Flab does stays first: your own tools and factories. A row may end as "No". |
| The page is rebuilt by several people at once | Milestone 1 begins after the open branches are merged. Until then only 0a, 0c, the core of W3 and the window's side of W4. |
| Engines change under us | Recordings, tried versions, and unknown messages are kept and counted |
| A long list and a large diff are slow | Both are measured with 1,000 conversations and 10,000 changed lines before they are merged |
| Code of T3 Code gets in without its licence | We write our own. Whoever copies or translates a piece adds the notice of its MIT licence. |
