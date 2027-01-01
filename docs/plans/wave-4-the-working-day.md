# Wave 4: the working day

Built from the pieces of wave 3. If one of these needs a private path into Flab, the API is missing something. Fix the API. Its second half, added on 25 December 2026, is [work everywhere](wave-4-work-everywhere.md).

## Step 13. Conversation

**Result:** talk to an engine in Flab, about a product, a run or nothing in particular.

**Measured first:** a conversation with 500 or 5,000 messages is smooth in its isolated frame while an answer arrives, so it is a tool like any other. With a CPU that is four times slower it missed one limit: up to 10% late frames while scrolling fast, where 5% are allowed. Part 7 has to bring that down. See [experiment 24](../experiments/0024-a-long-conversation-in-its-frame.md). The real one was [measured at the end](../experiments/0077-the-real-conversation-tool-with-a-long-conversation.md).

**The answers** to what had to be settled first:

| Question | Answer |
| --- | --- |
| Where it works | A private copy. Your folder only if you choose it. [0055](../decisions/0055-where-a-conversation-works.md) |
| Permissions | Once, or in this conversation, compared by the whole command or path. [0055](../decisions/0055-where-a-conversation-works.md#three-answers-to-a-request) |
| Who may write and allow | You, in a field that belongs to Flab, under any tool. [0057](../decisions/0057-the-field-is-flabs.md) |
| How text arrives | `view.follow`, for every tool. [0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new) |
| What Flab sends along | Cards that you see first. [0057](../decisions/0057-the-field-is-flabs.md#what-goes-along) |
| What it becomes | A work item, a run or a branch, with a summary that you edit. [0057](../decisions/0057-the-field-is-flabs.md#next-step-makes-work) |
| What it is, and its files | A kind of its own, held by a runner. [0061](../decisions/0061-a-conversation.md) |

### The parts, in the order to build them

Each can be tested and merged alone. After part 7 you can use it. Sizes are changed lines with tests, estimated.

| # | Part | Where | Needs | Lines |
| --- | --- | --- | --- | --- |
| 1 | [An engine that stays open](#1-an-engine-that-stays-open) | `flab-runner` | | 500 |
| 2 | [The conversation's runner and files](#2-the-conversations-runner-and-files) | `flab-runner` | 1 | 1,200 |
| 3 | [Permissions and forms](#3-permissions-and-forms) | `flab-runner` | 2 | 750 |
| 4 | [Its place](#4-its-place) | `flab-runner` | 2 | 700 |
| 5 | [The API and the commands](#5-the-api-and-the-commands) | `flab-core`, `flab` | 2 to 4 | 1,600 |
| 6 | [Following](#6-following) | `flab-core`, `ui/tool`, `ui/shell` | 5 | 650 |
| 7 | [The tool and the strip](#7-the-tool-and-the-strip) | `ui/tools`, `ui/shell` | 6 | 2,000 |
| 8 | [What goes along](#8-what-goes-along) | `flab-core`, `flab`, `ui/shell` | 7 | 700 |
| 9 | [Next step](#9-next-step) | `flab-core`, `ui/shell` | 7 | 600 |
| 10 | [Finding and deleting](#10-finding-and-deleting) | `flab-core`, `ui/shell` | 7 | 600 |
| 11 | [Measuring the real one](#11-measuring-the-real-one) | `ui/bench`, `docs` | 8 to 10 | 300 |

### 1. An engine that stays open

`Turn::run` starts an engine, asks once and ends it. Split it into three: open (start, `initialize`, new or loaded session, model), one turn, and close.

- Runs use the three one after the other and behave as today. Their events don't change.
- **The first part of [step 23](#step-23-agents) is there already.** `agents.rs` knows who speaks, and `rest.rs` when nobody works any more. Use both, and don't write them again.
- OpenCode's `session/cancel` doesn't stop subagents, nor the main agent after them ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)). In a run, the engine ends. Here, "Stop" has to end the engine too if agents still work, and the next message loads the session again.
- Between two turns it goes on listening, recording and answering requests.
- The permissions of a turn become a function that is given, instead of `Reject` or `Allow`.

**Tests:** all of today's. New: two turns in one process, "Stop" and then another turn, "Stop" while agents work and then another turn, an engine that ends between two turns, one that writes between two turns.

**Done when** no test of runs had to change.

**Built.** The new tests are in part 2, because only a conversation has two turns.

### 2. The conversation's runner and files

`flab runner talk <folder>` works on `conversations/<id>/`. See [the files](../decisions/0061-a-conversation.md#decision).

```json
conversation.json
{"id":"01k…","at":"…","by":{"who":"person","through":"page"},"product":"billing",
 "place":{"type":"copy","repository":"/…","commit":"4f1c2ab…","taken":["src/receipt.rs"]},
 "engine":{"name":"opencode","command":["opencode","acp"],"model":null}}

said.jsonl
{"id":"m1","at":"…","by":{…},"type":"message","text":"Why is it one cent off?","along":[{"about":{…},"title":"Run 12","text":"…"}]}
{"id":"a1","at":"…","by":{…},"type":"answer","request":"r1","answer":"conversation"}
{"id":"s1","at":"…","by":{…},"type":"stop","turn":3}
```

- Other lines in `said.jsonl`: `take_back` (a waiting message), `forget` (a remembered answer), `title`, `model`.
- New events: `message.sending`, `turn.ended` with its reason, `turn.interrupted`, `permission.waiting`, `form.waiting`, `session.lost`, `engine.idle`. The engine's messages keep their form.
- It knows its agents and their states, and from them its own state. See [0061](../decisions/0061-a-conversation.md#decision).
- Synced before going on: `message.sending`, answers, and the end of a turn.
- It ends after `idle_minutes` from `settings.json`, 10 by default, `null` for never.
- A line that this version doesn't know is kept, and ignored with a note in the log.

**Tests,** with the fake ACP agent: a message that arrives while the runner is ending; two messages during a turn; one that is taken back; a second runner that finds the lock taken; a record that ends in the middle of a turn becomes `interrupted`, and nothing is sent again; an engine that can't load the session; idle, and back again; a turn that ends while an agent works, and 10 minutes that don't count until it is done; a main agent that goes on by itself; an agent of an agent; an interrupted one becomes `unknown`; a message, and "Stop", while only agents in the background work. The interrupted record is written by the test. No process is stopped for it.

**Done when** ten messages with an idle end between each are one session for the fake model, with the real OpenCode.

**Built,** in `flab-runner` as `talk`: `create`, `say`, `has_runner`, `work` and `inspect`, which gives the state. For part 5: `flab runner talk`, `idle_minutes` in the settings, and a runner after each `say` if `has_runner` says that there is none, in that order.

### 3. Permissions and forms

- A request becomes `permission.waiting` with all that the engine sent. The runner waits for a line in `said.jsonl`.
- A remembered answer has the kind, the tool's name, and what [the record](../decisions/0055-where-a-conversation-works.md#what-allow-here-is-for) says for that kind, from `rawInput` and `locations`. The order of fields doesn't count.
- Without `rawInput` or the tool's name, `conversation` is refused as an answer.
- "Stop" answers all open requests with `cancelled`.
- `initialize` announces `elicitation.form`. A form with a field type that Flab doesn't know can only be skipped.

**Tests:** the same command again, also with another `description`; one more space; another file with the same change; the same file with another change; the same command in another folder; an answer after a new start of the runner; two requests at once; two answers to one request; no `rawInput`; "No" with a message for afterwards; "Stop" while one waits; forms with a choice and a text.

**Done when** a request waits while nothing else of Flab runs, and an answer an hour later lets the turn go on. The test waits a second, not an hour.

**Built.** Two more kinds of lines in `said.jsonl`: `form` with the values, or without them to skip, and `forget`. `inspect` lists what is open, with the answers that are possible and what "in this conversation" would cover, and what is allowed. "No" and the message for afterwards are one call of `say`, so either both are written or none.

### 4. Its place

- Reuses `create_worktree`. New in `git.rs`: list what isn't committed with sizes, take files along as a commit, and copy ignored files from `.worktreeinclude`.
- Taking along uses an index of its own and writes into the copy, as in [experiment 25](../experiments/0025-what-a-conversation-needs.md). Only ticked files are added.
- Taking along doesn't change the dates of files in the checkout's `.git` either. Git sets them for objects that it would write again, so Flab hides your store from it for that moment.
- `create_branch` makes the branch, as for runs, out of one commit ([0057](../decisions/0057-the-field-is-flabs.md#next-step-makes-work)).

**Tests:** compare the checkout, its index and `.git` before and after, byte for byte. Files that are changed, staged and changed again, new, removed, renamed, with spaces and line breaks in the name, a link, a link that leads outside. No commit yet. Not a repository. A checkout in the middle of a merge. Two conversations from one checkout at once.

**Done when** none of these tests changes a byte in the checkout, apart from the branch that you asked for.

**Built.** `talk::checkout` looks at a checkout. `place` in `conversation.json` also has `included`, the ignored files that you saw in the list. For "my folder" it has `commit` and `changed`, which part 5 fills in from the same look. A `branch` line, with a name if you like, makes the branch. "Next step" names the tree in it too ([0057](../decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once)).

### 5. The API and the commands

| Call | What it does |
| --- | --- |
| `GET /api/products/{name}/place` | Commit, repositories, uncommitted and included files, other conversations in "my folder", and why there can't be a copy |
| `POST /api/conversations` | Makes one with its first message. Needs a `key`, as a run does. |
| `GET /api/conversations` | A list, the newest first: `product`, `state`, `text`, `before` |
| `GET /api/conversations/{id}` | Title, state, place, model, tokens, agents, what is allowed, what is open |
| `GET /api/conversations/{id}/entries` | `before` and `limit` for a page, `since` for what is new, `agent` for one of the agents or `all` |
| `POST /api/conversations/{id}/messages` | Another message. Also needs a `key`. |
| `POST /api/conversations/{id}/answer` | `once`, `conversation` or `no` with a message, or the values of a form |
| `POST /api/conversations/{id}/stop` | Ends the turn. Names the turn, so a late click can't stop the next one. Takes back the messages that wait, in the same step, unless it says `send: true`. |
| `POST /api/conversations/{id}/change` | Title, model, taking back a message or a remembered answer |
| `POST /api/conversations/{id}/branch` | Makes the branch |

An entry:

```json
{"n":412,"at":"…","agent":"main","type":"tool","title":"cargo test","kind":"execute","state":"completed","exit":0,
 "seconds":4.2,"output":"…","changes":[{"path":"src/receipt.rs","added":3,"removed":1,"evidence":"…"}]}
```

- Types: `message`, `answer`, `thought`, `tool`, `permission`, `form`, `note`, and `agent` where another one began.
- A new table in SQLite: `conversation`, with a stamp as for runs. The entries have a database of their own, `entries.db`, because it is written many times a second while somebody follows. Both can be made again from the files.
- Commands: `flab talk "…"` with `--product`, `--in-my-folder` and `--take`; `flab talk <id> "…"`; `flab conversations`; `flab allow <id> once|conversation|no`; `flab stop <id>`; and `flab show <id>` shows one. Inside a run or a conversation, they are refused.
- Requests of a page that name a tool are refused for everything that changes something here.
- `flab/conversation` can be used in `reads`, `inputs` and queries of panels.

**Tests:** every call with each kind of asker; the same `key` twice; a database made again from the files gives the same list and entries; a file cut in the middle of a line; a restart of the core in the middle of an answer; two agents that write at the same time, in OpenCode's form, in ACP's, and only marked.

**Done when** a whole conversation with a permission works from a terminal, without the page.

**Built.** `crates/flab-runner/src/talk/entries.rs` is the only place that makes entries, and `crates/flab-core/src/conversations.rs` has the operations. For part 7:

- **An entry gets its number from `events.jsonl` alone,** so it never changes. A message is an entry once it is sent. Those that wait are in `waiting` of the conversation.
- **Large things are evidence of the conversation:** a change, all of an output, and what went along. `view.read` gets them like the evidence of a run.
- **"Stop" gives back the texts that it took back,** in `taken_back`, for the field.
- **`may_talk` is the first line of every operation that changes something.** It lets only a person and whoever has the token through. A command that a tool runs gets the variable `FLAB_IN_TOOL`, and `flab` refuses there what only a person may do, `flab open` included.
- `flab talk` and `flab allow` wait until nothing works any more or an agent asks for something. `--no-wait` doesn't.
- `along` can't be given yet. That is part 8.

### 6. Following

`view.entries` and `view.follow`, as in [0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new). Also `conversation.grew` in the stream of changes, and the look every 25 ms.

**Tests:** all pieces in order and once, with a tool that is slow, one that never answers, a tool that changes its input, one agent and all of them, a lost connection, a new start of the core, and two tabs. Nothing looks every 25 ms when nobody follows.

**Done when** the time from a line in the file to the tool is under 60 ms (p95), and 40 minutes of text at ten times the normal speed don't make the memory of the page grow. The test makes that text in a few seconds.

**Built.** The core counts a request with `since` as following, for 10 seconds, if the conversation works. So the page asks at least every 4 seconds, and a page that is gone costs nothing soon after. `end` says how much of the record was read and how long the texts were that can still grow. So the core keeps nothing for each follower, and it puts together what a slow tool missed. A line arrives after 25 ms (p95), and the page doesn't grow. The core keeps more memory than we wanted. See [experiment 31](../experiments/0031-following-a-conversation.md).

### 7. The tool and the strip

**The tool `flab/conversation`** only shows. From the measurement it takes: the newest 50 messages first, older ones in small steps, `content-visibility` for each message, boxes of 50 beyond the newest 500, one drawing for each frame, and the wheel that ends "stay at the end". New is a way to have fewer late frames with a slow CPU, such as drawing the next messages while nothing else happens. Measure it with `--turns 5`, and not with a single run.

- Keys lead from message to message, and "Keep the text of all messages" for screen readers is the first thing that `Tab` reaches.
- Tool calls are one line with their state, time and exit code. Text without a colour code, and nothing from the engine becomes HTML.
- `diff` gets two options, one to hide the list of files and one for a short diff without rows that come and go.
- An agent below the main one is one line where it began, with its title, state and time. It opens to its own entries. The map of all agents is [step 23](#step-23-agents).
- It has the place at the top if that is "my folder", and "interrupted", "waiting to be sent" and "can't go on" in words.

**The strip** is in the shell, for each tool with `talks` in its `extension.yaml`:

- open requests with "Allow once", "Allow in this conversation" and "No", and forms
- the field: `Enter` sends, `Shift+Enter` makes a new line. While it works, "Stop" is next to it.
- the first line, which says how the conversation is. After the keyboard was in a tool it says "Press Enter to use the keys here". When Flab has just taken the keyboard back and it is your turn, this stands where "It's your turn" was, with "Keys are here, not in the tool." in front where there is room. A screen reader has both, presses the line like a button, and is told it again when a key did nothing. So a press in a tool adds little below it, and what was pressed stays in sight. What counts is in [0057](../decisions/0057-the-field-is-flabs.md#a-key-that-was-meant-for-the-tool-does-nothing-in-the-strip).
- **"Stop" never starts something new.** If a message waits, there are two buttons. "Stop" also takes the message back and puts its text into the field. "Stop and send" ends the turn, and the message goes out.
- without a conversation: product, place, uncommitted files, engine
- drafts, and `flab/conversation.draft` for tools

**"Needs you"** gets the open requests of all conversations, next to the questions of runs.

**Tests:** in the browser with the real core and the fake model: long answers, 100 tool calls, a permission while the page is closed, a reload in the middle of an answer, another page that answers first, a tool that hangs while you write, your own copy of the tool, one that tries to send. Keyboard only. Paper and Night, desktop and phone. By hand: `Ctrl+F`, and a real screen reader.

**Done when** you can hold a conversation in Flab instead of in a terminal, and your own copy of the tool can do all that ours can.

**Built.** The tool is in `ui/tools/conversation`, and the strip in `ui/shell/src/talk`. For the next parts:

- Where conversations are, and what a press counts for: [0057](../decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared).
- "Allow here" isn't offered, and doesn't count, for a request with `..` or a symbolic link in a path ([0055](../decisions/0055-where-a-conversation-works.md#what-allow-here-is-for)).
- What goes along comes above the field in `Strip.svelte`. `source.ts` has every request to the core.
- "Needs you" is a number at Work, in the title of the page and at "All conversations", and a command for each one that asks. The list of all of them comes with [Today](#step-16-today).
- The entries of a conversation and evidence still arrive if the conversation changes meanwhile. Before, an answer on its way was dropped.
- **The limit of 5% late frames isn't met reliably** with a slow CPU, from the middle of a conversation. Boxes of 20 messages and guesses of their height brought it down, and laying out the next ones early or in idle time didn't help. Part 11 measures again. See [experiment 40](../experiments/0040-the-conversation-tool-on-a-slow-computer.md).
- **Not tried by hand yet:** `Ctrl+F`, a real screen reader, and a real phone with its keyboard.

### 8. What goes along

- `POST /api/along` with references gives the cards with their exact text, and changes nothing.
- "Add what is selected" in the strip. The button says what it would add, so the page asks `/api/along` when the selection changes, one request at a time and then only for the latest one, and again on the press.
- `flab mcp` in a conversation has `read_along`, with an id from the message and an offset. `read_run` and `read_evidence` stay as they are, for runs. The key names the conversation and lasts as long as the engine process.

**Tests:** the text that the fake model gets is the text on the card, byte for byte; more than 20 KB; hidden characters; a run that changes between the card and sending: the text that you saw is sent; an agent that asks for something that isn't on a card.

**Built.** `crates/flab-core/src/along.rs` says what a card has for each kind, and [0057](../decisions/0057-the-field-is-flabs.md#what-goes-along) why the page sends the cards back. The strip part is `ui/shell/src/talk/Along.svelte`. For the next parts:

- `waiting` in a conversation has titles only. `POST …/change` with `take_back` and `…/stop` answer with `taken_back`, which has all of each card.
- There are cards for a product, a work item, a run, evidence, a ticket, the file of a factory and a record of a tool. A note (step 15) needs one in `along.rs`.
- **Nothing is added by itself,** also not to a new conversation. The form of part 9 that makes a work item or a run from a conversation can't count on cards.
- A message has `along` in `POST /api/conversations` and `…/messages`, and one that waits shows it. `flab talk` can't add anything.
- The conversation tool opens each card of a sent message and shows its text word for word, from the evidence that the message's entry names.
- A conversation's `said.jsonl` can have lines of up to 1 MB. Part 10's search must not index the `whole` of a card as something that somebody said.
- No tool that comes with Flab selects a product or evidence, so in Flab as it is, those two cards only come from tools of your own.

### 9. Next step

The form from [0057](../decisions/0057-the-field-is-flabs.md#next-step-makes-work). "A note" appears with step 15.

**Tests:** all three without an engine; "let the engine write it" while you type; a branch from a copy with files taken along; a run that starts from that branch; the same button twice.

**Built.** "Next step" is beside the line about the place, and opens `ui/shell/src/talk/NextStep.svelte` over the page. The operations are in `crates/flab-core/src/next.rs`, with `GET` and `POST /api/conversations/{id}/next` and `…/summary`, and [0057](../decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once) says the rest. What came of a conversation is a line above the field, and a work item and a run link back to it. For the next parts:

- **A note** (step 15) is a fourth choice in the form.
- **A run has no limits of its own** in this form, as "Start a run" has.
- **Commands** have no way to do this yet. `flab work show` says where an item came from.
- **A linked repository that the engine moved** to another commit, such as a newer version of a submodule, can't go into a branch from a conversation yet. Flab says why. Runs take it.
- **Flab's Git on a private copy** runs in a Git folder of Flab's own, made each time, with its own settings and index, which borrows the objects of the private repository. It takes over Flab's list of ignored files, and reads from the files which commit the engine is on. This counts for runs too.
- **Linked repositories in a copy:** to see whether one has changed files, `git add` starts `git status` in it, which would run what the settings there say. So Flab has `git add` leave every linked path alone, and then records them itself as Git would, which reads no more of a repository than the commit that it is on.
- **A submodule** may be on a commit that only a tag has. Files in one that aren't committed stop a run that would make a result of them, and a branch of a conversation, with the folder and some of their names. “Next step” says it before ([0008](../decisions/0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result)).
- **The five minutes** for Git on a copy stop Git itself, and not a filter of yours that it started. A Git folder of Flab's own without its `lock` file is never removed.
- **Deleting** (part 10) leaves work items that name a conversation that is gone. They have to say so.

### 10. Finding and deleting

- A search with FTS5, which is part of the SQLite that Flab is built with. The index can be made again.
- `POST /api/conversations/{id}/delete` and `…/remove-copy`. The answer without `sure` says what would be lost.
- The list with size, product and state.

**Tests:** deleting while it works is refused; a deletion that ends half way is finished at the next look; nothing outside the folder goes, also with links in the copy; the engine's own session is deleted, and no other.

**Measure:** a search in 1,000 conversations with 100 entries each, under 100 ms.

**Built.** See [0088](../decisions/0088-finding-and-deleting.md). The core is `removal.rs` and `search.rs` in `flab-core`, and what a person sees is `ui/shell/src/talk/Finder.svelte`. A search takes about 45 ms ([experiment 42](../experiments/0042-searching-1000-conversations.md)).

### 11. Measuring the real one

`pnpm bench:conversation` with the real tool, the real core and the fake model, against the limits of [experiment 24](../experiments/0024-a-long-conversation-in-its-frame.md). Also the way from the engine to the screen. Then the prototype in `ui/bench` goes away.

**Done when** the numbers are in an experiment, and we have used it for a day.

**Measured,** in [experiment 77](../experiments/0077-the-real-conversation-tool-with-a-long-conversation.md). Differently from above: the engine is one of the measurement that follows a script, so that it can write pieces at a set speed. It is smooth on a normal computer with up to 5,000 messages. With a slow CPU, late frames from the middle aren't reliably below the limit with 1,000, and are far above 5% with 5,000. The prototype is gone. **Still open:** using it for a day.

### Not in this step

Pictures in messages, several engines in one conversation, a conversation that starts another one, commands that prepare a copy, and `session/fork`.

## Step 14. Work items

**Result:** a work item can say what comes next.

- New fields: next step, waiting for (a person, a deployment, a date), and look again at.
- One field to create one, from anywhere: "Fix the rounding tomorrow at 10" fills in the date, and you can correct it.
- A finished run doesn't close its work item. Flab suggests it.
- Old items appear as one count, once a week, with "close" as the easiest answer.

**Settled:** each item is a file in Flab's data folder, with SQLite as the index. See [0032](../decisions/0032-work-items-in-files.md).

| Part | State |
| --- | --- |
| Files, the new fields, who asked, history, and the move from an older database | Done in the core |
| Creating, listing with filters, changing, closing and opening again, over HTTP and as `flab add`, `work`, `show`, `change`, `close` and `reopen` | Done |
| Starting a run from a work item with `flab run --work <id>` | Done |
| A date from one line | Done, in English: `POST /api/work/read-line` and `flab add`. It gives a reason instead of a guess. See [experiment 15](../experiments/0015-dates-from-one-line.md). |
| Suggesting to close | The API says when: `closing_suggested_by`. The page shows it with a button. |
| The field to create an item from anywhere, showing and correcting the date | Done: Ctrl+I. See [0032](../decisions/0032-work-items-in-files.md#one-field-makes-a-work-item). |
| All of the above on the page, with two tools: Work items and Work item | Done. What a tool may do to a work item is in [0032](../decisions/0032-work-items-in-files.md#what-a-tool-may-do). |
| Where an item comes from | Done. See [0032](../decisions/0032-work-items-in-files.md#what-it-was-made-from). |
| Old items as one count, once a week | Done, in "Look again today" of [Today](#step-16-today) |

## Step 15. Notes and decisions

**Result:** what you learn about a product is kept in Git and reaches whoever works on it next.

**All parts are built.** The design is in [0106](../decisions/0106-notes-of-a-product.md): the file, which notes reach an agent, who writes one, and when one is possibly outdated.

### The parts, in the order to build them

Each can be tested and merged alone. Sizes are changed lines with tests, estimated: about 5,300.

| # | Part | Where | Needs | Lines |
| --- | --- | --- | --- | --- |
| 1 | The file and `flab check` | `flab-factory` | | 600 |
| 2 | Seeing them | `flab-core`, `ui` | 1 | 1,000 |
| 3 | Writing one | `flab-core`, `ui` | 1, 2 | 1,000 |
| 4 | To the agent | `flab-core`, `flab-runner`, `ui` | 1 | 1,200 |
| 5 | Notes that you put on work | `flab-core`, `ui` | 2, 4 | 500 |
| 6 | Possibly outdated | `flab-core`, `ui` | 2, 3 | 600 |
| 7 | The other ways to one | `ui`, `flab-core` | 3 | 400 |

A part that adds something that tools see or ask for also writes it into [Extending Flab](../extensions.md).

**1. The file and `flab check`.** `note.rs` reads the front matter as for a worker file, with the limits, the refusals and the warnings. `check` looks into `products/*/notes/`. Matching of `about`, alone and tested here.

- Tests: each field at its limit and one more; an unknown field; a plain file; CRLF; each kind of hidden character and an emoji with a joiner; conflict lines; 501 notes; a glob across folders, a folder, an entry with a repository and a file name with a `:`.
- Done when `flab check` names each mistake with its line.

**Built:** `crates/flab-factory/src/note.rs`, with `read_note`, `matches_path` and `about_in`. `flab check` counts the notes and follows no link.

**2. Seeing them.** The kind `flab/note`, read from the folder, saying what isn't committed and what has a mistake. `GET /api/products/{name}/notes` and `…/{note}` with the history. The tools Notes, with search, and Note. Notes in Work and on the page of a repository.

- Tests: no Flab repository, no notes, 500 notes, a broken one, hostile titles, a repository of two products, a tool without `reads: [flab/note]`.
- Done when a note that was written in an editor can be found by a word of its text and opened.

**Built:** `crates/flab-core/src/product_notes.rs` and the tools `notes` and `note`, whose panels say "Product notes" and "Product note" so that they aren't taken for the notes of a work item. Differently from above: the API is `GET /api/notes?q=` and `GET /api/notes/{product}/{name}`, because the list is of all products and each tool filters it. In Work, the panel opens by itself once there is a note, as the automations in Runs do. Notes aren't a source of queries yet, so a dashboard of your own can't count them.

**3. Writing one.** Flab's own form, with the plan, the difference and one commit. "A note" in "Next step", with "Let the engine write it" and a text of its own for that. The product is chosen if the conversation has none.

- Tests: a tool, an agent, a command and the token are refused; the file changed after the form opened; other changes that are staged or not committed stay byte for byte; a change by hand to this note is in the difference; a merge going on; a detached `HEAD`; an ignored file; hidden characters and a fake token in the text.
- Done when a conversation ends as a note in `git log`.

**Built:** `POST /api/notes/{product}/{name}/save`, `NoteForm.svelte`, the request `flab/note.edit`, and "A note of a product" in "Next step". Differently from above: fields that Flab doesn't know and comments stay in the file; a new note can also be written from Commands.

**4. To the agent.** The choice of notes, in one place for runs and conversations. The prompt of a run and its record, the card and its own limit, `read_note`, the words that ask for suggestions, and what the start form shows. Nothing on a stranger's branch unless ticked.

- Tests: the fake model gets the text of the record byte for byte; 64 KB and one more; the list at 101; a path named with a line number, a bare file name, a path that isn't in the commit; a branch that changes a file that a note is about; a commit to the notes while a run works; a note that isn't committed; marks inside a note; a stranger's, a member's and an unknown branch; `read_note` of another product is not possible.
- Done when a run on an item that names a file has its note in the record, and a worker reads a second one from the list.

**Built:** the choice in `crates/flab-factory/src/note/choice.rs`, what it gets in `crates/flab-core/src/note_agents.rs`, `read_note`, `POST /api/runs/notes` for the forms that start a run, and `notes` of a start: what is ticked, what is taken off, and what the form showed. Differently from above: ticking and taking off are for one start, and nothing is put on a work item yet (part 5). Runs that start without a form, such as with `flab run`, get what the choice says. [Experiment 74](../experiments/0074-do-real-models-read-and-suggest-product-notes.md) tried it with a real model.

**5. Notes that you put on work.** `product_notes` of a work item, its form on Work item, and adding and taking off in the start form and on a new conversation.

- Tests: 11 notes; a tool and an agent are refused; a renamed note; an older file without the field.
- Done when an item without any path gets the note that you chose.

**Built:** `product_notes` of a work item, its form of Flab's own (`AttachedNotes.svelte`, asked for with `flab/work.attach`), "Add a note…" in the start forms, and a card of its own for each in a new conversation. A first message waits until the cards are there. Differently from above: there is no new way to add a note to a conversation, because one that is selected can be added as anything else.

**6. Possibly outdated.** The commit to confirm, the comparison, what is shown, "Still right" and "Use the new path". Notes become a source of queries, with the facts of a note, among them how many files changed.

- Tests: a changed, renamed and deleted file; changed and changed back; a branch of your own; a remote that is behind the confirmed commit; a commit that isn't there; no remote; "Still right" with changes by hand.
- Done when a change on the default branch marks the note, and one press ends it.

**Built:** `crates/flab-core/src/outdated.rs`, `POST /api/notes/{product}/{name}/confirm`, the request `flab/note.confirm`, the section "Still right?" of the Product note tool, and `flab/note` as a source of queries. Differently from above: "Still right" on the note's page opens Flab's own question, because a tool draws that page. A rename is found as Git finds it, and "Use the new path" is only there for an entry that names the file, not for a glob.

**7. The other ways to one.** "Keep as a note" at a run, "Keep as a decision" at an answered question of a run or a permission, and "Keep in the product" at the notes of a goal, with a selection.

- Tests: a question with options and a message; a permission that was refused; a selection; no id of Flab's in `from`; nothing is saved without the form.
- Done when an answer that you gave a run is a note with its question and options.

**Built:** "Keep as a note" and "Keep as a decision" in the Run tool, "Keep as a decision" at an answered permission in the Conversation tool, and "Keep in the product" in the form for the notes of a goal. All of them open `NoteForm`. Differently from above: a question that an engine asked in a conversation with a form has no button yet. Right after you typed or sent something in Flab, a press in a tool doesn't count for a few seconds, as for other actions of tools. A run or a check without an agent keeps no notes, and the forms that start a run or a check show none for such a factory.

**After part 4,** tried with the cheapest real model whether it reads a note from the list, and whether it says at the end what to keep: [experiment 74](../experiments/0074-do-real-models-read-and-suggest-product-notes.md).

## Step 16. Today

**Result:** the first screen of the day. See [the default view](../extensions.md#the-default-view).

**Built** as seven tools in `ui/tools`, each with a copy that you can make your own:

| Part | Settled in |
| --- | --- |
| Needs you, now, look again today, finished, waiting, the end of the day | [0019](../decisions/0019-today.md#what-needs-you) |
| Agenda and tasks from the daily file | [0019](../decisions/0019-today.md#the-daily-file). The setting is one line in `settings.json` and not in a studio file, because others can read the Flab repository. |
| Panels that are as high as what they show | [0099](../decisions/0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets) |
| How soon it's there | [Experiment 45](../experiments/0045-how-soon-today-is-there.md) |

**New for all tools:** the kind `flab/day`, the rules for what needs you, `asTimePasses`, `first` in a list, and the height.

**Still open:**

- Moving a panel comes with [step 18](#step-18-arranging), for all workspaces. Closing, adding and copying work.
- The row of a conversation leads to Flab's plain view of a thing until [step 13](#step-13-conversation) has a page for it.
- A calendar connector.

## Step 17. Runs and Factories

**Runs:** what is working, waiting and finished, the live output of the selected run, spending against limits, and starting a run.

**Factories:** the list, the drawing and the YAML side by side. Selecting a stage marks its lines, and the other way round. Mistakes show as you type, from the same checker as `flab check`. Saving is a commit. Drawing stages by hand waits for V2.

**Built** on 24 December 2026, as ordinary tools:

| Part | What | Settled in |
| --- | --- | --- |
| Runs | Waiting for you, working and finished. Live output, spending against limits, also where there is none, and limits for one run when you start it. | [0004](../decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it) |
| Factories | The list, the drawing and the file, with drafts and saving | [0004](../decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it), [0004](../decisions/0004-factories-in-yaml.md#the-editor-is-a-plain-text-field), [0099](../decisions/0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets) |
| Speed | 500 runs and 50 factories | [Experiment 55](../experiments/0055-runs-and-factories.md) |

**Missing:** a new factory or a new worker can't be made in Flab. Make its files in your editor and commit them. Flab shows a new factory at once, and runs can use it once it is committed.

**Open:** a log that is still running is only read again when the run has an event. During a long check that says nothing else, what you see can be old.

## Step 18. Arranging

**Result:** every workspace can be rearranged and saved, and a dashboard is one file.

**The design is in [0099](../decisions/0099-a-workspace-is-a-file.md):** the file, what is yours and what is shared, the gestures, and what a file can cause. If the folder keeps the name `studios/`, only paths change.

**When:** right after [step 23b](#step-23b-forkline-on-the-map), together with [part 6 of step 22](#part-6-configured-dashboards).

### The parts, in the order to build them

Each can be tested and merged alone. Sizes are changed lines with tests and documents, estimated. The first estimate was 2,500, and 300 for part 3. It counted neither the file with its mistakes, nor what is yours, nor the commit. Making tools by hand, which also has a form, a plan and a history, took about 8,000.

| # | Part | Where | Needs | Lines |
| --- | --- | --- | --- | --- |
| 1 | [A file is a workspace](#1-a-file-is-a-workspace) | `flab-factory`, `flab-core`, `flab`, `ui/shell` | | 1,500 |
| 2 | [Flab's own are files](#2-flabs-own-are-files) | `ui/shell` | 1 | 800 |
| 3 | [Panels inside of a file](#3-panels-inside-of-a-file) | `flab-core` | 1 | 500 |
| 4 | [What you open stays](#4-what-you-open-stays) | `ui/shell` | 2 | 300 |
| 5 | [Comments in lists](#5-comments-in-lists) | `flab-factory` | | 500 |
| 6 | [Yours](#6-yours) | `flab-core`, `ui/shell` | 1 | 750 |
| 7 | [Arranging in words and with keys](#7-arranging-in-words-and-with-keys) | `ui/shell` | 4, 6 | 1,100 |
| 8 | [Dragging, and the lines](#8-dragging-and-the-lines) | `ui/shell` | 7 | 650 |
| 9 | [On a phone](#9-on-a-phone) | `ui/shell` | 7 | 250 |
| 10 | [Into the repository](#10-into-the-repository) | `flab-core`, `ui/shell` | 5, 6 | 800 |
| 11 | [New ones](#11-new-ones) | `ui/shell`, `flab-core` | 3, 7 | 650 |
| | **Together** | | | **7,800** |

**After part 1, somebody can keep a dashboard:** a file with tools in columns, and panels made with the form in Tools. With part 3, all of it is in one file. With 6, 7 and 11, it's made in the page. The list can stop after any part. Lines, phone and dragging are the first to wait.

**At the same time, without the same files:**

| Lane | Parts | Files |
| --- | --- | --- |
| Page | 2, 4, 7, then 8, then 9 | `board.svelte.ts`, `WorkspaceView.svelte`, `App.svelte`, `Slot.svelte`, new `layout.ts` |
| Core | 3, 6, 10 | `tools/workspaces.rs` and `http/workspaces.rs`, both new in part 1, and `tools.rs`. In the page only `api.ts`, `core.ts` and new components. |
| Alone | 5, at any time, also before 1 | `rewrite.rs`, `draft.rs` |

Part 11 is last, because it touches both.

### 1. A file is a workspace

**Built,** on 25 December 2026. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#the-file).

- **`crates/flab-factory/src/workspace.rs`** reads and checks the whole format, with `Fields` and `Reporter` like the other files. What a later part shows is a mistake that says so: `tabs`, `columns` in `panels`, `flows` and `phone` until part 2, and `query` until part 3. An unknown field is reported, and the rest counts. `flab check` reads the folder. A tool that isn't there is no mistake of the file.
- **`Tools::look`** compares the files of `workspaces/` as it does tools. The last one that worked is kept in the data folder.
- **`GET /api/workspaces`** gives the list with the layout, the problems and which panels wait. The event is `workspace.changed`. No tool can read this kind.
- **The page** has these after its own ones, in the navigation and the commands. The list isn't fixed any more: `rooms`, `WorkspaceId` and the address follow it. `Board` gets the names of panels from the file instead of numbers, and `resolve`, `follow` and `choices` go on working with them.
- **A panel's place is CSS.** The grid has a line for every edge of a panel. The order of the panels in the page never changes ([experiment 65](../experiments/0065-moving-a-frame.md)).
- **A tool with commands waits,** as in [0099](../decisions/0099-a-workspace-is-a-file.md#what-a-file-can-cause). Which ones you opened is in the data folder, with the hash of the tool's name and its inputs. This belongs to part 1, and not to a later one.
- **Documents:** the model, "Studios" in Extending Flab, and `kind: studio` in `tool.rs`.

**Tests:** every line of the table of mistakes. A circle. 21 panels. A title with hidden characters. A file that changes while it's open: a panel that stays keeps its frame. Two files with one title. An allowed command doesn't run after the file pins another value, until somebody presses.

**Done when:** you write ten lines in your editor and see your tools side by side, and following each other, without a reload.

### 2. Flab's own are files

- `today.yaml`, `work.yaml`, `runs.yaml` and `factories.yaml` in `crates/flab-core/src/workspaces`. The page with made-up data reads the same files when it is built, as it does themes. `workspaces.ts` keeps only icons and what is said below the title.
- Tabs, columns within `panels`, `flows` with columns that fill up on their own, and `phone`.
- A tab says if its panel asks for something or has a mistake. Selecting something brings the tab that shows it to the front, only after a press of the person.
- `showRun`, `showWork` and `showTalk` look in the workspace in front first, then in Flab's own.
- `today.yaml` in the repository doesn't take the place of Flab's until somebody says so. The line and the button for it are here.

**Tests:** the pictures of all four are the same as before, except for the heights on Today. The order on a phone is today's.

**Built,** on 25 December 2026. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#flabs-own-workspaces). Pictures of the four with sample data, at 1440 and 390 pixels, were compared before and after: only Today on a wide screen differs, as its two columns now fill up on their own.

### 3. Panels inside of a file

- Flab builds each one like a saved panel, from its part of the file, under the name `local/<workspace>.<panel>`. No folder can have such a name. Its version depends only on its own part, so moving it builds nothing.
- `folderOf` names the file. "Ask for a change" isn't offered.
- `commands` there, or a `from` that isn't a kind, is a mistake that says what to do instead.

**Tests:** the same panel in `tools/` and in a workspace gives the same page. The case of [0089](../decisions/0089-dashboards-are-configured.md#the-case-configured), as far as its other pieces are built. 20 panels at once: how long until all are there.

**Built,** on 25 December 2026. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#panels-in-the-file). 20 small panels in one new workspace were all there after about 3.5 seconds, with a debug build. Of 0089, a board and the map that follows it work, on runs: tickets and columns by lines are other pieces.

### 4. What you open stays

What was opened, closed, pinned or followed without arranging is kept in the tab, as a list of such changes and not as a layout. So a new file can change below it. "Changed for now", "Keep" and "Put back". "Keep" needs part 6, and comes with whichever is later.

**Tests:** a reload with an opened map, a closed panel and a pin. The file loses the panel that something for now followed.

**Built,** on 25 December 2026, with "Keep". What is opened from a list now comes where the detail is, as a tab, so that the list stays in sight. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#the-file-yours-and-for-now).

### 5. Comments in lists

**Built.** `write_yaml` in `flab-factory` changes a list with one entry to a dash in place ([how](../extensions.md#with-the-form)):

- entries are found by `id`, and columns by the panels in them; one with an `id` that is there once also goes into another list
- entries move, come and go, and the text of the others stays
- the comments of an entry go along, with the new indentation
- a new entry with more than two fields is written over several lines, as is one with a list of fields inside or longer than 80 characters; a shorter one stays on one line, as its neighbours do

The check that reads the result again stays, and so does writing the file anew if that fails. A list in brackets is still written as a whole.

**Tests:** 1,500 boards with random moves, additions, removals and changes, with comments, tabs and Windows line ends, from a fixed seed: the result says what was wanted, no comment is missing or doubled, and untouched panels are the same text.

### 6. Yours

- `workspaces/<name>.json` in the data folder: text, revision, base, the one before, and which tools you opened.
- `POST /api/workspaces/{name}/arrange` with the parts and the revision. Only for Flab's page, as in `may_edit`.
- The lines "Arranged only on this computer", "The file changed" and "Flab's own one is different now", with the difference. Since 31 December 2026 they are behind one button beside "Arrange".

**Tests:** two tabs. A file that changes, disappears and comes back. A broken file in the data folder costs only what is yours in that workspace. An agent and a tool get no.

**Built,** on 25 December 2026. `POST /api/workspaces/{name}/arrange` takes a whole arrangement as data, or none to go back, or `undo`. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#the-file-yours-and-for-now).

**Added on 26 December 2026:** a reload right after "Done" could take back a step that was still waiting to be sent. Now [leaving asks first](../decisions/0099-a-workspace-is-a-file.md#leaving-the-page-while-something-is-on-its-way) while something is on its way, and what Flab doesn't take stays in the tab.

### 7. Arranging in words and with keys

- **`layout.ts`:** the six operations as functions from one layout to the next, without the page. Everything that arranges uses these.
- The mode, the covers, "Place", "Add a panel" for tools that exist, the keys, undo, "Put back".
- Nothing counts in the first half second after it moved, as in [0057](../decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared).

**Tests:** 10,000 random operations keep every panel once and no empty column. Each operation with the keyboard alone. A screen reader hears where a panel went. No frame loads again.

**Built,** on 25 December 2026. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#arranging). The operations are in `ui/shell/src/layout.ts`, the steps and what is said about them in `arranging.svelte.ts`. What a screen reader says was checked as the text of a live region, not with one. "Add a panel" adds tools that there are; the form is part 11.

### 8. Dragging, and the lines

Pointer events, so that a finger on a tablet works like a mouse. The places on the panel below, `Esc` to stop, resizing, scrolling at the edge. The lines from `choices` and `resolve`.

**Tests:** drag to all six places, with a mouse and by touch. Many moves while tools answer: nothing stops for 50 ms.

**Built,** on 25 December 2026, in `Overlay.svelte`. Touch was tried with the made-up finger of a browser, not on a device. During 60 moves with runs starting, no task of the page took 50 ms.

### 9. On a phone

The list with "up", "down" and `⋯`, which changes `phone`.

**Tests:** the large screen is the same afterwards. Every control is 44 pixels high.

**Built,** on 25 December 2026. `⋯` opens "Place" without what only a large screen has. Tried at 390 px in a browser, not on a phone.

### 10. Into the repository

- "Save to the file" with `Repository::open_at_top`, as connections do it: the plan, both versions if the file changed, and one commit.
- The pins that stay out. History, going back and removing. Then the note that a file with the name of one of Flab's counts here.

**Built,** on 25 December 2026. What was settled on the way is in [0099](../decisions/0099-a-workspace-is-a-file.md#into-the-repository): a file with changes that nobody committed is refused, a pin stays out unless the repository has the thing, and history, going back and removing are in the commands. The ticks for settings ([step 22](#step-22-tickets), part 6) wait for settings; the plan of a save is where they go.

**Tests:** the table of [0015](../decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first), for this folder.

### 11. New ones

"New workspace", empty, as a copy or from an example. "Make a panel" with the form of Tools, which puts the result into the place that you chose, or into `tools/` if it needs a command. "Workspaces" with the order, hiding, and what Flab opens on.

**Tests:** from "New workspace" to the case of [0089](../decisions/0089-dashboards-are-configured.md#the-case-configured) with the page alone.

**Built,** as [0099](../decisions/0099-a-workspace-is-a-file.md#new-ones) says. `crates/flab-core/src/tools/workspaces/made.rs` makes, orders and removes them, and `ui/shell/src/NewWorkspace.svelte` and `Workspaces.svelte` are the dialogs. The case is in `ui/tests/core/new-workspace.spec.ts`, with a made-up tracker whose connection file is written before: setting up a connection is [its own page](../decisions/0101-shared-and-yours.md). Settings of a panel can't be declared in the form.

**Where a person had to think,** found while writing that test, and changed afterwards:

- A board with lines of your own starts from [a few lines for its kind](../extensions.md#with-the-form), and not from the words of a state.
- A line about your own work offers "Also read my work items" at the line, and the form says its mistakes in its own words.
- Removing the last line leaves "Add a line".
- A list from a command asks for its title under "First line", and takes a likely one from what the command printed.
- "Second line" takes several fields from the start.
- "New workspace" offers the examples that Flab brings, so that the case is a few presses.

By hand in the form, the case took 69 presses before and takes 64 now. From the example it takes 11, the connection's setup included. Still to watch with somebody new: the lines of the case are out of the order that the form starts with, so five of them are added and moved "Forward" one place at a time.

### Done when

The four workspaces are files, and you can go back to any of them. And a person makes the dashboard of [0089](../decisions/0089-dashboards-are-configured.md#the-case-configured) without code, in the page or by writing its file, in a few minutes, and changes its columns. That also needs part 6 of [step 22](#step-22-tickets). Somebody who hasn't seen it tries both, and we watch where they hesitate.

## Step 22. Tickets

**Result:** your tickets on a board, chosen by a filter, and what is happening with each one. See [0070](../decisions/0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example).

**Parts 1 to 5 are built,** on 24 December 2026: the block, the board in panels and in the form, the tool that reads, tickets that become work items, and connections to GitHub and Forgejo. What was settled on the way is in [0070](../decisions/0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example), and how fast it is in [experiment 27](../experiments/0027-a-board-with-many-cards.md).

```
 Tickets    [ My open bugs ▾ ]   is:open assignee:@me label:bug        as of 10:42
 ┌ To do  4 ──────┐┌ In progress  2 ┐┌ Needs you  1 ──┐┌ In review  1 ──┐┌ Done  6 ┐
 │ #318 Slow list ││ #301 Rounding  ││ #297 Old login ││ #288 New icons ││ …       │
 │ acme/shop      ││ Run: build     ││ Run asks you   ││ Checks passed  ││         │
 └────────────────┘└────────────────┘└────────────────┘└────────────────┘└─────────┘
```

| Part, in this order | What |
| --- | --- |
| 1. The `board` block | `columns` (a field), `order`, `title`, `note`, `state`, `tones`, `actions` and `onSelect`, as in `list`. A count for each column. Empty columns stay if `order` names them. A value that isn't in `order` gets a column at the end, so no card disappears. |
| 2. In panels and the form | `show: { board: … }` for `flab/work`, `flab/run`, kinds of tools, and commands. The guide for agents gets its line. |
| 3. The tool, only reading | An example in `examples/tools/tickets`: the command, the filter, saved filters, and the choice of what makes the columns |
| 4. Tickets and work | "Make a work item" on a card. The work item keeps the ticket's address as a field, and not in its text. The card shows the state of its runs. |
| 5. Providers and connections | GitHub moves out of the tool into a provider, and the board asks for `flab/ticket`. Several connections at once, a form to set one up, Forgejo as the second provider, and a guide for others. See [0070](../decisions/0070-providers-and-connections.md). |
| 6. Configured dashboards | [0089](../decisions/0089-dashboards-are-configured.md), [below](#part-6-configured-dashboards) |
| Later | Moving a card, changing labels, and closing, each as an action that asks first |

- On a phone, one column at a time, with the names and counts above.
- With the keyboard: arrows within a column and between columns.
- More than 100 cards in a column: the first ones, and how many more there are.
- The titles of tickets are text from strangers. They are never shown as HTML, and a run that starts from one treats them as information.

**Settled for part 4:** a work item has `source: { kind, id, url }`. See [0032](../decisions/0032-work-items-in-files.md#what-it-was-made-from).

**Tests for part 5:** who can allow a connection, a changed command, one provider that is slow, huge or broken next to one that works, the same question from many panels, and a fake Forgejo with a made-up token.

**Tests:** a fake `gh` with 0, 1 and 500 tickets, one that isn't signed in, one that says that the limit is reached, one without the right for Projects, hostile titles, each line of the progress table, and two that fit at once.

**Done when:** the same block shows your work items by state in a panel of ten lines, and a ticket moves from "To do" to "In review" by itself while a run works on it and you open the pull request.

### Part 6. Configured dashboards

Right after [step 23b](#step-23b-forkline-on-the-map), together with [step 18](#step-18-arranging). Sizes are changed lines with tests, roughly estimated.

| In this order | Lines |
| --- | --- |
| [Step 18](#step-18-arranging): workspaces as files, with panels inside, and arranging. Its parts 1 and 3 are enough for a dashboard that is written by hand. | 7,800 |
| Facts: the format, GitHub, Forgejo, and those that Flab adds. **Built.** | 1,100 |
| Columns as rules, in the block, the file and the form. **Built.** | 600 |
| A work item from a ticket in any panel. **Built.** | 100 |
| ["Older than"](../decisions/0089-dashboards-are-configured.md#2-columns-are-rules). **Built.** | 200 |
| Pull requests as tickets. **Built,** not tried with a real account. | 400 |
| "Works on", and the map follows a ticket. **Built.** | 750 |
| [Shared and yours](#shared-and-yours), parts 1 and 2, before the example | 1,150 |
| Asking an agent for a workspace | 200 |

A [judge](../decisions/0089-dashboards-are-configured.md#6-if-lines-arent-enough-an-extension-judges) is about 700 more, and isn't built until columns aren't enough for a real case.

**The last part is the example itself.** **Built,** not tried with a real account: [`examples/workspaces/requests.yaml`](../../examples/workspaces/requests.yaml) with [`examples/connections/requests.yaml`](../../examples/connections/requests.yaml), the finished dashboard for a maintainer, to copy into your Flab repository ([how](../extensions.md#what-others-ask-of-you)).

- **Only configuration.** If it needs code, a piece above is missing.
- **It works after one form:** the workspace asks the connection `requests`, whose shared file has everything but the filter. "Set it up" asks for that, with an example, and `gh` is signed in. The file says in a few comments what each column means and which ones people change first.
- **What needs you comes first,** and the oldest first within a column. Requests that nobody answered are never hidden behind a label.
- **What bots opened** isn't between the requests of people. It has a panel of its own, with a count.
- **"Waits for them" for more than 30 days** is a column of its own. Flab closes nothing by itself.
- **On a phone** the columns that need you come first.
- **Two people can use one copy** with two filters, and neither changes a shared file.
- **Tested** with a fake `gh` that has one ticket for each column, so that the example can't stop working unnoticed.
- **Tried** for a few days on real repositories before it's called done, and changed by what that shows.

#### Shared and yours

How colleagues have the same workspaces with other accounts, filters and settings: [0101](../decisions/0101-shared-and-yours.md). Each part can be merged alone. Sizes are changed lines with tests, estimated.

**Parts 5 and 6 are built,** settings of tools and panels, also into the file with a tick, with what was settled in [0101](../decisions/0101-shared-and-yours.md#7-settled-while-building-part-5). The form for making tools can't declare a setting yet.

**Parts 1 and 2 are built,** on 25 December 2026. What was settled on the way is in [0101](../decisions/0101-shared-and-yours.md#6-settled-while-building-parts-1-and-2). The tests use a fake tracker and a fake Forgejo.

| # | Part | Needs | Lines |
| --- | --- | --- | --- |
| 1 | **Your side of a connection.** `connections/` in the data folder over the shared one, value by value. `yours: true` for a setting, "Not here", another `uses`, a shared one that is gone. The form saves to yours, says where a value comes from, and has "Save to the file" with ticks. | The facts, because both change the same files | 900 |
| 2 | **"Set it up" in its place.** A panel that asks a connection that isn't there, or isn't complete, says so and opens the form filled in. | 1, and parts 1 and 3 of [step 18](#step-18-arranging) | 250 |
| 3 | **Two accounts of GitHub** on one computer: `account` in `runs` | 1 | 350 |
| 4 | **The fact `assigned`** | The facts | 100 |
| 5 | **Settings of tools and panels:** the declaration, values in a workspace file and yours, `where` and `since`, `flab.settings`, the form under `⋯`, and the wait of a tool with commands | Parts 1, 3 and 6 of step 18 | 1,100 |
| 6 | **Settings when a workspace is saved:** "in the file too", and the warnings | 5, and part 10 of step 18 | 150 |

**Before the maintainer's example:** 1 and 2. Without them, its first user would write a name into a shared file. **After it:** 3 to 6, of which 3 waits until somebody needs two accounts on one computer. A list of all that a repository still needs from you belongs to [step 20](wave-5-living-in-it.md#step-20-first-start).

**Step 18 doesn't change for this.** Its parts 1 and 3 can be built as they are. `settings` in a panel is an unknown field until part 5, so a file that gives a tool one already works without it. `{name}` in a `where` has to be an input until then.

**Tests:**

- Every line of the table about a `git pull` in [0101](../decisions/0101-shared-and-yours.md#3-your-yes-is-about-what-comes-out). A token's file never goes to a server that wasn't allowed, whichever of the two files changed.
- Two data folders on one repository, with a fake `gh`: two filters, two boards, and nothing changed in the repository.
- "Save to the file" with an account, a token's path and a home folder: none of them is in the commit.
- A fake `gh` with two accounts: each connection gets its own, and no token is in a log, an argument or an answer to the page.
- One person without a Flab repository, and one with: no text speaks of colleagues, and "only here" shows only if the file says something else.

**Done when:** two people use the maintainer's example from one repository, each with their own tickets, and `git status` is clean for both.

## Step 23. Agents

**Result:** you see the agent that you talk to and all agents that it started, live. See [0081](../decisions/0081-every-way-of-working.md#one-map-as-a-tool-of-its-own).

Folded, inside the conversation:

```
 You      Move all callers to the new API
 Foreman  I split this into three parts.
          ▸ 4 agents · 2 work · 1 asks you
```

Always visible, next to it:

```
 ┌ Conversation ───────────────┐┌ Agents ────────────  Tree | Time ┐
 │ Foreman  I split this into  ││ ● Foreman ─┬─ ✓ Find callers      │
 │          three parts.       ││            ├─ ● Change shop  2 min│
 │                             ││            │    └─ ● Run tests    │
 │ [ Write to the foreman…   ] ││            └─ ! Change billing    │
 └─────────────────────────────┘└───────────────────────────────────┘
```

| Part, in this order | What |
| --- | --- |
| 1. The runner knows agents | It asks the engine for updates about subagents and records them with the agent they belong to. What an agent said is only what it said itself. A turn ends when all its agents are done. It reads OpenCode's form and the one of ACP. This repairs runs, so it comes first. |
| 2. The data | `agents` in a run and in a conversation: id, parent, title, state, start, end, what it does now, tokens and cost if known. The same over HTTP and for agents. For the map, each is a `flab/agent` with its connection, where it is, when it was last seen, what can be done with it, its role and stage, and the states "queued" and "waiting", so that others such as Forkline can provide them later. See [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is). |
| 3. The `agents` block | The tree. Selecting, folding, and a list for screen readers that says the same. |
| 4. The tool, next to the conversation | Follows a conversation or a run. A selected agent can be read. If it asks for something, the map leads to the question in Flab's strip. |
| 5. Folded in the conversation | The line with the counts, which opens the tool of part 4 next to the conversation. See [0081](../decisions/0081-every-way-of-working.md#the-folded-line-asks-flab-for-the-map). |
| 6. Time | Lanes over time as the second look |
| 7. Runs as branches | Runs that began in the conversation, with their stages |

Next to each other works from the start. Above and below each other needs [step 18](#step-18-arranging).

**Settled** in [experiment 26](../experiments/0026-what-opencode-says-about-subagents.md): a request for permission from a subagent, subagents of subagents, one that fails, stopping while some work, and one from before the session was loaded. All parts are done, see [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is) and the [block](../blocks.md). The runs of a conversation are those of "Made from this conversation" (see [0057](../decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once)): one function answers for the list, the folded line and the map, so they can't differ. Time shows what was recorded (see [model](../model.md)): when the main agent had a turn and waited, when an agent was asked about, when a run asked. What wasn't recorded, such as a subagent that waits for its own, or any of it in an older record, shows from start to end. 30 agents with two runs stay calm in both looks, see [experiment 57](../experiments/0057-does-the-map-stay-calm.md).

**Open:** hidden characters in the prose of Markdown should be shown, except where a script or an emoji needs them. Today the `text` block shows only those that turn text around there. Code, links and the other blocks show all of them.

**Tests:** the fake model with three levels, 1, 30 and 300 agents, a subagent that outlives the turn, two that report at once, one with a hostile title, and an engine that says nothing about its agents.

**Done when:** you give a foreman a task that needs three agents, watch them in both ways, answer a question of one of them, and never have to ask what is going on.

## Step 23b. Forkline on the map

**Result:** what a foreman hands to Forkline shows on the map, and you talk to a foreman there in Flab. These are "See" and "Talk" of [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is). It needs steps 22 and 23, and the conversation of step 13. The design is in [0084](../decisions/0084-forkline-on-the-map.md).

```
 ● Foreman ─┬─ ✓ Find callers
            └─ ● Change shop ─── ◌ Task ☁ Forkline · queued
 ▸ Forkline · Flab can’t tell which of this was started here

 ┌ ☁ To Forkline · acme/shop  …  ────────────────────────────────┐
 │ Which database should the test use?     [ Staging ] [ A copy ] │
 │ [ Your answer…                                               ] │
 │ Starts a turn there and uses your runner time  [ Send answer ] │
 └────────────────────────────────────────────────────────────────┘
```

Each part can be tested and merged alone. Sizes are changed lines with tests, estimated.

**All parts are built,** on 25 December 2026. Not tried yet with a real engine, as "Done when" asks. A real Forkline was [read once](../experiments/0063-the-first-look-at-a-real-forkline.md), in an account without a foreman run, so nothing about one is tried.

**Added afterwards:** a connector without a token gets the ids of a conversation's tasks only [after a yes](../decisions/0084-forkline-on-the-map.md#before-an-id-goes-out), asked below the conversation.

| Part, in this order | What | Lines |
| --- | --- | --- |
| 1. Agents from connections | `flab/agent` from a connector: the line, its limits and cleaning. A list of them in the core, asked every 5 or 30 seconds while somebody looks. A token that only looks, as an option, used instead of the other one. | 900 |
| 2. The Forkline connector, reading | Runs, workers, tasks, runners and events. The connection, its question, and the guide. A fake Forkline. | 700 |
| 3. On the map | The Agents tool follows a connection, next to a conversation and a run. A conversation's map has a connection's group only if a start call of its record can't be placed. The states and words, times, "last seen". After this part you see it. | 600 |
| 4. Changing through a connector | `change`, `writes`, only from Flab's page, the journal | 700 |
| 5. Reading a foreman | `about`, turns as entries, the conversation tool for a conversation elsewhere | 600 |
| 6. The strip | Send, answer, wake, cancel, conflicts and the words for what can't be done. After this part you talk. | 900 |
| 7. Below which agent | The direct call of the start tool in Flab's record, and a session that Forkline names once it has such a field | 350 |

**Tests:** a fake Forkline on this computer that answers in the shapes of the published OpenAPI file, with made-up tokens. No real Forkline, and no network.

- **Who can change:** a tool, an agent and a program with Flab's token are refused. A look never sends a `POST`, and with a `read_token` never carries the other one. A change can't reach an address that isn't in `writes`.
- **Conflicts:** a question that was replaced, one that was answered elsewhere and answers `200`, workers that changed, a cancelled run, a run that can't be woken, `429` with `Retry-After`.
- **Sent once:** the connection breaks after the fake took the message; "Send again" makes one turn. A changed text gets a new key.
- **Hostile:** titles, questions, options, answers and names of runners with markup, control characters and very long texts. An error that repeats the token.
- **Slow and broken:** an answer after the time limit, a huge one, broken JSON, an unknown state, a missing field, a page of events that is empty but has a cursor.
- **Cost:** no request when nobody looks, and how many one look takes with 0, 1 and 20 open runs.

**Done when:** a foreman here hands work to Forkline with its harness's own tools and you see it on the map, and a foreman there asks you something and you answer it in Flab, without opening another page.

## Step 26. Blocks in answers

**Result:** an agent answers with a plan, a chart or a choice where that says more than text, and Flab draws it in the conversation. See [0028](../decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text) and [the contract](../blocks-in-answers.md).

**The measure is one case:** a foreman shows its plan and asks for a choice, once in a conversation here and once on Forkline. You read the plan, press an answer, change a word, send it, and the foreman goes on.

| # | Part | Needs | Lines |
| --- | --- | --- | --- |
| 1 | **Drawn in the conversation:** the reader with its limits, `table`, `bars`, `line`, `numbers` and `timeline`, "As written", and what can't be drawn. The fake model writes the answer. After this you can use it. | | 700 |
| 2 | **Plan, choice and form:** a press writes into the field, a second one replaces it (`instead`), and an answered one asks no more | 1 | 600 |
| 3 | **Telling the agent:** the few lines and `blocks_in_answers` in `flab mcp`, made from the table of the reader. The setting, off until part 4. "Copy the instruction" for a foreman elsewhere. | 2 | 350 |
| 4 | **Measuring with a real engine,** see below | 3, a person's yes | 200 |
| 5 | **A foreman on Forkline:** the case above with the fake Forkline, a block in an answer that Forkline cut, and a `choice` while a question of `ask_owner` is open. Built: a press writes into the field for Forkline, and while Forkline asks something it says why it can't. | 2, step 23b | 200 |
| 6 | **Live values:** `query` in place of `rows` | 1, `works_on` in [part 6 of step 22](#part-6-configured-dashboards) | 500 |

Sizes are changed lines with tests, estimated.

**All parts are built.** Part 6 was built on 25 December 2026, as [live values](../blocks-in-answers.md#live-values); what was settled on the way is in [0028](../decisions/0028-shape-of-blocks.md#live-values). A query can't say "of this conversation" yet. Part 4 is [experiment 62](../experiments/0062-do-real-models-write-blocks.md): every question below has the answer that it asks for with the few lines, so the setting is on for who never chose. `pnpm measure-blocks --model=<one> --model=<another>` in `ui/` says what it would send; with `--start` it sends it, and writes a table and every answer. `--task=` and `--told=` run a part, and `--most-tokens=` is a limit. It counts the tokens that Flab keeps: input, output and a total, which also has what was seen before and the thinking.

**Part 4 says if the setting can be on for everybody.** It uses a person's models and costs money, so it starts only after their yes, with the number of requests and the models named before. About 60 requests: ten tasks, two models, and nothing, the few lines or the whole text. Four tasks need only text, four are better with a block, and two are the foreman's.

| Question | On for everybody if |
| --- | --- |
| Does a block come where text would do? | Not once in the tasks for text |
| Does the model read the format before its first block? | Always, or its block is right all the same |
| Are the blocks right? | All but one at most, and that one can be read as written |
| Does the whole text arrive? In OpenCode's code mode, the model's own script decides what comes back. | Yes |
| What does it cost? | The tokens that the engine reports, new and seen before, are near the estimate in [0028](../decisions/0028-shape-of-blocks.md#how-an-agent-knows) |
| Does a foreman use its `question` and not `choice`, where it has one? | Yes |

**Tests:** each example of the contract, a block cut at every place, one with 1,000 rows, hostile names, all themes, 390 px, a screen reader's text, a reload, and an answer from before a change of the contract.

**Done when:** the case above works here and on Forkline, and an answer without a block costs and looks as it does today, except for the few lines.

**Not in this step:**

- **"Open as a page"** for a piece of HTML in an answer, about 400 lines. Next to look at when the blocks have been used for a while.
- **MCP Apps.** We look again when ACP carries them ([what is missing](../research/generated-interfaces.md#opencode)).

## Step 27. Claude Code

**Result:** Claude Code is an engine like OpenCode, in conversations and in factories, with the `claude` that you installed and signed in to. Why this way: [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md), which is proposed. What was tried: [experiment 64](../experiments/0064-can-claude-code-be-an-engine.md).

Each part can be merged alone, in this order. Sizes are changed lines with tests, estimated. Every test uses a scripted program in place of `claude`, never the real one.

| # | Part | Lines | Done when |
| --- | --- | --- | --- |
| 1 | **A turn.** A crate `flab-claude` and `flab claude-acp`: start with a chosen session id, resume, text and tool calls as they arrive, stop, tokens and cost added up over processes, and a refusal of a version that doesn't work | 1,300 | A conversation with the scripted program answers, stops, ends its engine and comes back, and the runner didn't change |
| 2 | **Permissions and questions.** "Allow once" and "Reject", the command or path in full, `AskUserQuestion` as a form, leaving plan mode as a question, changes of `Write` and `Edit` as diffs | 650 | Each request shows in Flab, "In this conversation" works, and nothing is written into the folder's settings |
| 3 | **Model, effort, mode.** As config options. The mode and the model that are really used are recorded and shown, with a warning for `bypassPermissions` | 500 | A conversation shows the mode before the first message goes out |
| 4 | **Flab's operations.** `flab mcp` over stdin, loaded at once, allowed, and the first turn waits for it | 300 | `read_along` is called without a question, and the key is in no argument |
| 5 | **Agents.** Subagents as `subagent_update` with their words, state and end, their requests under their own id, and the adapter says when the work of a turn is over | 700 | The map shows one in the foreground and one in the background, and nothing waits for silence |
| 6 | **An engine you can choose.** `claude` in the settings when it is installed, the choice in a new conversation and for making tools, the words of each engine (what it asks, what "Reject" does, cost at list price, folder trust, files removed after 30 days) | 500 | Nothing on the screen says OpenCode where Claude Code runs |
| 7 | **In factories.** The default mode of a Claude worker, what is refused, and the guide | 300 | The example factory runs with a Claude worker and the scripted program, and a refused command shows in the run |
| 8 | **Skills.** A message that begins with `/` reaches Claude Code as it was typed, with only the names of its cards after it, which the field says, and an unknown name is said before it is sent | 350 | "/name" with a card runs the skill |
| 9 | **By hand, with a real Claude Code,** after a person's yes, on a small model. **Two rounds done** ([experiment 67](../experiments/0067-the-adapter-with-a-real-claude-code.md), [69](../experiments/0069-who-can-start-something-in-claude-code.md)). Left: a session begun in the interactive program, which processes stay after `SIGTERM`, a plan written to a file, and agents in Claude's cloud (`task_type` `remote_agent`, only in the SDK's types), which the map leaves out, never shows as local ones | 150 | An experiment record |

**Built:** parts 1 to 8. The example factories name a mode only for reviewers, so they also fit Claude Code. What they settled is in [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled).

**Stays out:** listing and continuing sessions that you began elsewhere, deleting Claude Code's files, forks and rewind, agent teams, workflows, images, a message into a running turn, stopping one subagent, the SDK's adapter (it can be named as an engine, and isn't tested).

