# A workspace like T3 Code's, and harnesses in depth

**Agreed on 30 December 2026.** Nothing here is built yet. [What a person decides](#what-a-person-decides) says what is answered, and what still waits.

**The goal:** what a person does in [T3 Code](https://t3.codes) on the desktop in a day, they can do in Flab, with Claude Code and OpenCode in equal depth. Other harnesses come later, without changing the core or the page.

Two tracks reach it, and they meet at each milestone:

- **W, the workspace:** what you see and do. The list of conversations, the review of a change, Git, a terminal.
- **H, the harnesses:** what an engine can do, and that it reaches the screen.

The comparison was made by reading the code of both, with T3 Code at `35ab401` and Flab at `c0f37a9`. Of 80 things that a desktop user of T3 Code meets, Flab had 20, had 24 in part, and lacked 36. [The table](../research/t3-code.md#the-80-rows) says what each is worth and which part brings it. What it says of the two stays as it was at these commits, and is the measure for all that follows. Only its column "Part" changes, when a row is finished.

## What parity means here

**It's the same work, not the same screens.** A row of the table is finished when it is in one of these states:

| State | Means |
| --- | --- |
| **Has** | A person can do it in Flab, and somebody tried it in a running Flab |
| **Otherwise** | Flab reaches the same result in another way, and a decision says how |
| **No** | We don't want it, and a decision says why |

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

The other way was a driver for each harness inside the runner, with ACP as one of them. T3 Code does that ([the comparison](../research/t3-code.md#the-two-ways)). It would need a second form of the record, or drivers that make up ACP messages, and it puts each harness's faults into the process that keeps the record.

## What a person decides

**Answered on 30 December 2026, all as proposed**

| # | Question | Answer |
| --- | --- | --- |
| D1 | Which comes first: this, or [making by talking](live-making.md)? On 28 and 29 December it was decided that making comes first, and the queue after it. | What is built of making by talking is merged. Then milestones 1 and 2 of this plan, which take the queue forward, and then the rest of making by talking. |
| D2 | Six branches are open. May the loop commit, push and finish them, and which of their open steps still count? | Yes, as far as they are built, plus the page of `fewer-questions`. The open steps of `ask-agent` come after milestone 2. |
| D3 | May the loop merge? | Yes, when all checks pass on top of the current `main` and somebody else reviewed it. It stops at each milestone. |
| D4 | May the loop use your sign-in to engines for its tries? | Yes, with small tasks in temporary folders, and at most ten tries for a part |
| D5 | When is [the week in Flab](wave-5-living-in-it.md#step-21-a-week-in-flab), which V1 needs? | After milestone 2, because until then we would leave Flab for each review |

**Still open, each before the part that needs it.** Each has a proposal. A part that needs an answer waits for it, and the others go on.

| # | Question | Proposal | Changes | Before |
| --- | --- | --- | --- | --- |
| D6 | Do the list and the [queue](../decisions/0019-today.md#the-queue-one-after-the-other) work as proposed? | Yes | [0019](../decisions/0019-today.md), [0061](../decisions/0061-a-conversation.md) | W1 |
| D7 | [The plan](../plan.md#v3) has notifications in V3, and [0108](../decisions/0108-the-desktop-app.md) lets a page show none and reach nothing in the window. May they come now, on your own computer only? | Yes, without the text of the conversation. | [0108](../decisions/0108-the-desktop-app.md), [the plan](../plan.md) | W4 |
| D8 | May a product name commands that prepare each private copy? 0055 left them out: they need one decision for conversations and runs, because a run records everything that affects its result. | Yes, for both, allowed once, and again when they change. A run records them. | [0055](../decisions/0055-where-a-conversation-works.md), [0008](../decisions/0008-one-runner-per-run.md) | W9 |
| D9 | May Flab push and open a pull request? | Yes, by a person's press, which shows what goes where. It never merges. | [0008](../decisions/0008-one-runner-per-run.md), [0055](../decisions/0055-where-a-conversation-works.md), [0070](../decisions/0070-providers-and-connections.md) | W10 |
| D10 | A message during a turn waits today. May you add it to the turn? | Yes, as a second choice beside waiting | [0061](../decisions/0061-a-conversation.md), [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | H10 |
| D11 | A terminal in Flab's page? | Yes, as a part of Flab and never as a tool. When it closes, Flab ends the shell that it started and names what still runs. | [0002](../decisions/0002-small-core.md), [0016](../decisions/0016-named-commands.md), [0081](../decisions/0081-every-way-of-working.md) | W12 |
| D12 | A web preview inside the window, and not only in your browser? | Only if the week in Flab shows that it's missed | [0108](../decisions/0108-the-desktop-app.md) | After W13 |
| D13 | May people use Flab with their Claude subscription? | Somebody asks Anthropic before the next release that says so. Until then as now: only the installed program, and never its token. | [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) | The next release |

A decision record changes in the same pull request as the part that needs it.

## The parts

Sizes are changed lines with tests, and guesses. Each part can be built, reviewed and merged alone. "Real" means that somebody has to try it with a real engine.

**State** is one of: open, waits (for what), merged, dropped (why). What is being built is a draft pull request, and not a line here.

### Milestone 0. Solid ground

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| 0a | The research page about T3 Code: the table of 80 rows, and how both connect harnesses. This page, with the answers. | Docs | D1 | Merged |
| 0b | The open branches are saved, pushed and merged. Likely order: `preview-opens`, `fewer-questions` with `security-design`, `conversation-window`, `ask-agent` with `workspace-agent` | – | D2, D3 | Open |
| 0c | Tries with real engines, each with a record. Does OpenCode take a message in a running turn, a fork and a list over ACP? Can it go back, say its limits and stop one agent over HTTP? Does Claude Code run with the fake model and an empty home folder? | Small | D4 | Open |

**Between the branches:**

- What "Allow in this conversation" covers, and which mode counts after a conversation goes on, is decided on `security-design` and built on `fewer-questions`. `conversation-window` adapts to it.
- `preview-opens` asks for each command that a tool runs, and `fewer-questions` once for a tool. The second one counts.
- `workspace-agent` has changes that `ask-agent` lacks. They have to come along.

### Milestone 1. You see everything, and what each engine can do

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W1 | What a list says, and what you did with it: part 9 of making by talking | 400 | 0b, D6 | Waits for D6 |
| W2 | The list beside the conversation shows new, failed, pinned, later and done, by product or repository, and you set them there. "Done" offers to remove the private copy. | 2 parts, 600 | W1 | Open |
| W3 | Open a file or the folder of a conversation in your editor | 250 | 0b for its button. The core can begin now. | Open |
| W4 | A notification of the system when a conversation asks or comes back, and not while you look at it | 300 | D7, 0b for its message. The window can begin now. | Waits for D7 |
| H1 | The module for harnesses, and the description in the record and the API | 500 | 0b | Open |
| H2 | The core, the page and the terminal read the description | 400 | H1 | Open |
| H3 | One set of tests for all harnesses. What a description promises has to pass, and what it denies has to be refused. The checks on GitHub install OpenCode, and there a test that is skipped fails. | 500 | H1 | Open |
| H4 | Version and sign-in of every engine, and how well that version was tried | 300 | H1 | Open |

**You can:** leave five agents working, look away, and be called to the right one. **Then somebody works with it for a day.**

### Milestone 2. You review a change without leaving

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W5 | The whole change of a conversation and of each turn, as evidence. The runner keeps a Git tree after each turn. | 400 | 0b | Open |
| W6 | A tool that shows it: files, one or two columns, white space, find. It follows the conversation that is open. | 400 | W5 | Open |
| W7 | The queue: what W2 leaves of parts 10 to 12 of making by talking | 3 parts, 1,750 | W2 | Open |
| W8 | Comments on lines, which collect as cards at the field and go as one message, and which files you have seen | 500 | W6 | Open |
| H5 | How full the context is, the agent's list of tasks, and what each command does | 2 parts, 500 | H2. Real | Open |
| H6 | Recordings of real sessions, without private data, that the tests play again | 400 | H3. Real | Open |
| H7 | "Summarized here", and "limit until 15:00" where the engine says it | 300 | H5. Real | Open |
| H8 | Effort beside the model, and the mode, as far as `conversation-window` left something open | 250 | H2 | Open |

**You can:** read a change, comment on it and send it back, with both engines. **Then comes [the week in Flab](wave-5-living-in-it.md#step-21-a-week-in-flab).** Its list of why we left decides the order of all that follows.

### Milestone 3. From a conversation to a merged change

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W9 | Commands that prepare a private copy, and from which branch it starts | 400 | D8 | Waits for D8 |
| W10 | Commit, push, open a pull request, see its checks and comments, and let what failed go to the agent | 4 parts, 1,100 | D9, W6 | Waits for D9 |
| W11 | Old conversations in the palette, a menu at `/` and `@`, keys, and a title that you change or the engine gives | 2 parts, 600 | H5 for the words at `/` | Open |
| H9 | Pictures in a message, and the field takes them | 500 | H2. Real | Open |
| H10 | Add a message to the turn that works: Claude Code, then OpenCode | 2 parts, 750 | D10, 0c, H3. Real | Waits for D10 |
| W15 | Reading: fold or hide steps, coloured code, find in a conversation, and put a passage on a card | 2 parts, 700 | 0b | Open |

### Milestone 4. The rest of the day

| Part | What | Size | Needs | State |
| --- | --- | --- | --- | --- |
| W12 | A terminal in the folder of the conversation | 3 parts, 1,000 | D11 | Waits for D11 |
| W13 | An address in a conversation opens in your browser, also from the window | 150 | 0b | Open |
| H11 | Stop one agent of several, where the engine can | 250 | H3. Real | Open |
| H12 | Go on from here in a second conversation, with its own private copy, also for a question on the side | 500 | 0c, W5. Real | Open |
| H13 | `flab opencode-acp`, if 0c shows that OpenCode's HTTP is worth it | Its own plan | 0c, H6. Real | Waits for 0c |
| W14 | Go back to a message, with its files. Nothing is lost: what was there stays as a tree. | 2 parts | W5, H12, H13. Real | Open |
| H14 | Another engine in the middle: part 17 of making by talking | 500 | H2 | Open |
| W16 | One message to several models, each in its own private copy, and their changes side by side | 400 | W6, H2 | Open |

### Rows of medium value without a part

Proposed, and a person can say otherwise at each milestone.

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
| Messages on a schedule and from outside (79) | Later: [V3](../plan.md#v3) |

**The proof of the seam** is a third harness. It needs its own plan, a new adapter and one new file in `harness/`. If it needs a change in the core or the page, the seam is wrong, and we fix that first.

## The loop

**One round moves each track by at most one part.** The one who runs the loop decides, briefs and checks, and writes no code. This page and the pull requests are its memory: a new session has to be able to go on from them alone.

1. **Look.** Fetch. Read this page, open pull requests with their checks and comments, all branches and worktrees, and [the plan](../plan.md). Others work here too.
2. **Finish before you start.** A failing check, a comment or a conflict in a pull request of the loop comes first.
3. **Choose** the first open part of each track whose needs are met, and whose files no open branch of somebody else changes. A track with an open pull request gets no new part.
4. **Settle** its open points. If only a person can, ask one clear question with a proposal, and take the next part. What waits is asked together, and once.
5. **Claim it.** A branch, a worktree in a lasting place, and at once a draft pull request with the name of the part. Its text holds what is done, what was tried and what failed, and is kept up to date. What isn't pushed doesn't count as saved.
6. **Build.** The brief has the part, its decisions, the files to stay out of, its tests, and the [rules for every step](README.md#rules-for-every-step). It builds into its own `target/`.
7. **Check.** Somebody who didn't build it reads it against the part and the decisions. `just lint`, `just test`, and the tests of the page in Chromium and WebKit. The screen is looked at in Paper and Night, on a desktop and at phone width. A "Real" part is tried with both engines, and the pull request says what was tried.
8. **Write down,** in the same pull request: the state "merged" here, what became of its rows in the table, the decisions and the design docs. What was measured or failed gets a record.
9. **Merge** as D3 says, one at a time: bring the branch up to `main`, wait until all checks are green on that, merge, and look at the checks of `main`. Only then the next one.

**Bugs that turn up on the way are fixed**

- Each fix comes with a test that fails without it.
- One that is in the part's own code goes into the part. Any other gets a small pull request of its own, which goes before the next part.
- One that lets somebody do what they may not is fixed first. It is told to a person, and isn't described in public before the fix is out.
- One on somebody else's open branch is told to them, unless that branch was handed over.
- One that needs a decision, or more than about 300 lines, goes to a person with a proposal.

**What runs side by side**

- The open branches of part 0b go one after the other, because they change the same files. Beside them: 0a, 0c, the core of W3 and the window's side of W4.
- After that, W and H. W is mostly the page, H the runner and the adapters. Where both need the runner, as with W5 and H1, one waits for the other.
- The rest of making by talking changes the same files of the page as W. So it takes its turn in that track and is no third one.

**Limits**

- Two parts are being built at most, one in each track, and three heavy builds run at once at most.
- After three failed tries at the same problem, the part waits, and its pull request says what was tried. A test is never weakened or skipped to pass.
- Nothing stops a process that it didn't start, and nobody touches a branch or worktree of somebody else without being asked to.
- A part that grows past twice its size is split first.

**It stops and tells a person** at each milestone, when nothing is left that doesn't wait for a person, when `main` is broken and one round didn't repair it, and when a finding contradicts a decision. It doesn't look again and again while it waits.

**At each milestone** somebody who built none of it goes through the finished rows in a running Flab, and corrects them. The releases of T3 Code since then are read too. What is new there becomes a list for a person, and never work of this loop.

**The loop ends** when every part is merged or dropped. Then the whole table is gone through once more: each row of high or medium value is "Has", "Otherwise" or "No", and both engines pass the same set of tests or name their reason. What is missing then is a question for a person, and not another round.

## Risks

| Risk | What we do |
| --- | --- |
| We copy a product and lose our own | What only Flab does stays first: your own tools and factories. A row may end as "No". |
| The page is rebuilt by several people at once | Milestone 1 begins after the open branches are merged. Until then only 0a, 0c, the core of W3 and the window's side of W4. |
| Engines change under us | Recordings, tried versions, and unknown messages are kept and counted |
| A long list and a large diff are slow | Both are measured with 1,000 conversations and 10,000 changed lines before they are merged |
| Code of T3 Code gets in without its licence | We write our own. Whoever copies or translates a piece adds the notice of its MIT licence. |
