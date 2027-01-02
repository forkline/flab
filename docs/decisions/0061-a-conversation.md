# 0061. A conversation is a thing of its own, and a runner holds its engine

**Accepted** on 24 December 2026. [Another engine in the middle](#another-engine-in-the-middle) was accepted on 28 December 2026, and isn't built. [What a list says of each one](#what-a-list-says-of-each-one) was agreed on 30 December 2026, with the queue, and is built. [Pictures in a message](#pictures-in-a-message) was decided on 31 December 2026. It is built, and [how they get into the field](0057-the-field-is-flabs.md#pictures) is in 0057. [The list beside the conversation](#the-list-beside-the-conversation) was decided and built on 31 December 2026, and [its address](#its-address) on 1 January 2027. [A message for the turn that works](#a-message-for-the-turn-that-works) was decided and built on 2 January 2027. [When it tells you](#when-it-tells-you) was decided and built on 2 January 2027.

## Context

A conversation and a run both have an engine, a private copy and a record. But a run is one factory version working on one work item, with stages, checks and a result ([model](../model.md)). A conversation has none of these, and it is never finished.

An engine can also start agents of its own. In OpenCode 2.6.6 they work in the background: the turn can end while one is still working, and when it is done, the main agent goes on by itself, without a message from us ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)). So the end of a turn isn't the end of the work.

The process that holds an engine must not be the page or the core, or a restart would lose the turn ([0008](0008-one-runner-per-run.md)).

## Decision

**A new kind, `flab/conversation`,** next to `flab/run`. It uses the same runner program, the same way to talk to engines and the same code for private copies. It doesn't use the parts for stages, checks and limits.

**One folder for each,** `conversations/<id>/` in Flab's data folder:

| File | What is in it | Who writes it |
| --- | --- | --- |
| `conversation.json` | What doesn't change: when, who, product, place, commit, engine, and [what it was asked for with](0055-where-a-conversation-works.md#what-you-chose-stays-chosen) | The core, once |
| `said.jsonl` | What people did: messages with what went along, answers to requests, "Stop", titles | The core, a line each |
| `events.jsonl` | What happened: the engine's messages as they came, starts, ends, the use of remembered answers | The runner |
| `repo.git`, `worktree` or `files` | The private copy, or the empty folder | |
| `trees.git` | [What that folder held before and after each turn](#the-change-of-each-turn) | The runner |
| `pictures/` | [The pictures of its messages](#pictures-in-a-message) | The core |
| `looks/` | [What its agent looked at](0111-the-page-of-a-server-on-this-computer.md#the-agent-looks-at-it-too): the addresses that you opened beside it, and the last pictures | The core and `flab mcp` |
| `engine/<n>.log` | What the engine wrote to stderr after its nth start | The engine |
| `lock`, `runner.log`, `agent.json`, `operations.jsonl` | As in a run | |
| `shown.jsonl`, `shown/`, `tools/` | [Tools that its agent made](0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too): what was shown and decided, the last revisions, and what the agent is writing | The core and `flab mcp` |

Both `.jsonl` files only grow. Each has one writer, so nobody has to merge anything.

**A message is safe before anything happens with it.** The core writes it to `said.jsonl` and syncs it. The runner looks at that file every 50 ms. If there is no runner, the core starts one. Before it ends, a runner gives back the lock and looks once more, so that a message can't fall in between. Whoever writes a line, and the runner when it sends one, holds a lock on `said.jsonl` for that moment. So a message is either taken back or sent, and never both. A line that can't be read, such as one broken by hand or written by a newer version, is left where it is and counted: the conversation says how many there are, so none goes missing without a word.

**Sent once, or nobody knows.** The runner records that it is about to send a message, then sends it. If it dies in between, the conversation says "it may have arrived". Flab never sends it again by itself.

**A message during a turn waits** for the end of that turn, or [goes into it](#a-message-for-the-turn-that-works), as the person chooses. One that waits is shown as waiting, and you can take it back. It doesn't wait for agents in the background, or you couldn't talk to the main one while they work. It does wait while the main agent goes on by itself, because OpenCode would leave out the rest of its words ([experiment 28](../experiments/0028-writing-while-agents-work.md)). This doesn't save all of them: OpenCode can say that nothing works before it has written the last words, and a message can then cut them off ([experiment 141](../experiments/0141-words-of-opencode-that-a-message-cuts-off.md)). If you press "Stop", the messages that wait are sent afterwards, unless you take them back. A message also waits while the private copy is made and the engine starts. No turn runs then, so the page has no "Stop and send", also in a conversation that had turns before, and "Stop" stays usable however long the engine takes. A "Stop" that leaves a message waiting doesn't keep the engine from starting.

**A message that can't be sent stays,** for example if the engine doesn't start. The conversation says why (`messages.held`). Flab tries again when you write something, choose another model, or start a runner again. A request that is only sent again, as after an answer that got lost, is none of these. After a turn that was interrupted, what waited isn't sent by itself either, because you wrote it for the end of that turn. A runner that can't read back what it wrote, because the conversation's folder was removed or moved, ends: it wouldn't see that it holds a message, and would try it without an end.

**An answer is recorded as the words that it is,** also when it has a [block](0028-shape-of-blocks.md#a-block-in-an-answer-is-text) in it. What Flab draws from it is made each time, and stored nowhere.

**A branch** is a line in `said.jsonl` too, and the runner makes it, because it holds the copy. That is only possible while nothing works and no message waits.

**Four states:**

| State | Meaning |
| --- | --- |
| `working` | A turn is going on, an agent below the main one works, or the main one goes on by itself |
| `asking` | An agent waits for you: a permission or a form |
| `ready` | Nothing works any more |
| `interrupted` | The runner or the engine went away while something worked. It stays so until the next message is sent. |

**When the main agent goes on by itself, nothing says when it is done.** There is no turn that could end. So Flab finds out as it does in a run ([0007](0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more)): it asks OpenCode, and waits for a long silence with engines that can't be asked. If the engine writes again after that, the conversation is `working` again. With silence, it can be wrong while a model thinks for long. You can write in any state.

**The conversation knows its agents.** Reading it gives a list:

```json
"agents":[{"id":"main","state":"working","started":"…"},
          {"id":"ses_…","parent":"main","title":"Find every rounding","state":"working",
           "doing":"cargo test","started":"…"}]
```

- Also `ended`, tokens and cost, if they are known.
- The states are `starting`, `working`, `asking`, `done`, `failed`, `stopped` and `unknown`. If the runner goes away, the ones that worked become `unknown`.
- Agents can have agents. `parent` says whose they are.
- Every entry says which agent it belongs to. The words of one agent are never shown as those of another.
- You can only write to the main one. ACP doesn't let a client write to the others.
- This is enough for a map of all agents, next to the conversation or folded into it. The map is a tool and a step of its own ([0081](0081-every-way-of-working.md#one-map-as-a-tool-of-its-own)).

**How Flab hears of them.** It asks for OpenCode's own messages about them (`opencode/session/child_update`), and for the form that ACP has had since November 2026 (`subagents`). Both become the same thing in Flab. Without either, a text that is only marked as coming from below still goes to that agent. The record keeps every message as it came.

**Flab not answering costs a conversation time and nothing of its text.** The page asks again, for the first messages as for what grows after them.

**An engine that nobody uses ends after 10 minutes.** It costs about half a gigabyte and comes back in under a second ([experiment 25](../experiments/0025-what-a-conversation-needs.md)). The time counts only in `ready`, and from the last thing that the engine wrote. So it never counts while an agent works or asks. An engine that can't load a session stays. It can be changed or switched off in `settings.json`. The screen doesn't mention it, because nothing is lost.

**Continuing** needs only a new message, a minute or a year later. The runner starts the engine and loads the session. What the engine repeats is dropped, because Flab has it.

### A message for the turn that works

Decided on 2 January 2027. Until then every message waited, and "Stop and send" was the only way to be heard sooner. Now you can add a message to the turn: the agent reads it between two steps and goes on. **Enter adds, and waiting is the second choice,** as in [T3 Code](../research/t3-code.md#the-field).

**Whether an engine can is in [its description](0007-acp-for-engines.md#a-harness-describes-itself),** as `add_to_turn`, and as `take_back_added` whether "Stop" takes a message back that the model didn't get. ACP has no method for it. OpenCode has one of its own, `_session/steering`, and the adapter for Claude Code offers `_flab/steer`, which takes and answers the same.

**If it can't be added, it waits,** and the conversation says why: the engine can't, or there is another reason:

- It begins with a `/`. A command begins a turn of its own.
- You chose another mode, model or level of effort since the turn began. That counts from the next turn on, and you wrote the message for it.
- One that you wrote before, also to be added, waits. They go in the order in which you wrote them.
- The engine didn't take it. Flab asks a second time only if the first was before the engine had said anything in this turn, because OpenCode says in that moment that nothing works.

A message that is to be added goes past those that are to wait.

**The record says what became of it.** `message.adding` is written before it goes out, and `message.added` with one of these words, which the page gets as `added` in the entry of the message:

| Word | Meaning | OpenCode | Claude Code |
| --- | --- | --- | --- |
| `added` | The engine has it. Whether the model read it isn't known. | The last word, if nobody presses "Stop" | Until one of the next three |
| `read` | The model got it in this turn | Never said | Yes |
| `next` | It came while the model wrote its answer, so it gets an answer of its own, right after that one | Never said | Yes |
| `taken_back` | "Stop" took it back, and the model never gets it | Only if it was still on its way | Yes |
| `kept` | After "Stop" the engine still has it. If the model hadn't got it, it does with your next message. | Yes | If it doesn't take it back |
| `unsure` | It may have arrived. The engine or the runner ended in that moment. | Yes | Yes |

One that the engine didn't take (`waits`) is no entry. It is among those that wait.

- **It belongs to the turn that it was added to,** also as `next`: Flab keeps one turn open for both answers, and [the tree of that turn](#the-change-of-each-turn) has what came of both.
- **Once, or nobody knows,** as for every message. If the turn ends before the engine has answered, nothing else goes out until it has, for 15 seconds at most. Only one that it said it didn't take is sent as a turn of its own.
- **"Stop" ends what you added too.** What waits comes back into the field, and so does one on its way that the engine didn't take. What the engine has can't come back into the field, so its entry says what became of it. After "Stop", a message begins the next turn.
- **It answers nothing.** A question that is open stays open.

### Stopping one agent

Decided on 2 January 2027. "Stop" ends all that works. A "Stop" at one running agent, where the conversation shows it and in the list of agents, ends that one and those that it started, and the others go on. It asks nothing, because the agent can be asked again.

**Whether an engine can is in its description,** as `stop_agent`. ACP has no method for it. OpenCode takes `session/close` with the id of the subagent ([experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). The adapter for Claude Code offers `_flab/stop_agent`, which is `stop_task` ([experiment 97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md)). Flab never ends a process for this: a subagent is none of its children.

- **The lowest first, one at a time.** In OpenCode one that ends wakes whoever started it, and in Claude Code one below a stopped one goes on. So the next one is asked when the last has ended.
- **Nothing says that it stopped before its engine has.** An answer to the request is not that. The record has who asked, in `said.jsonl`, and in `events.jsonl` `agent.stopping` and `agent.stop_ended` with one of: `stopped`, `ended` (it was over by itself), `refused`, `no_answer` (after 15 seconds, and it may still work) and `lost` (the engine or the runner ended first).
- **A second press changes nothing** while the first is under way. "Stop" for the turn goes on as before.
- **What it asked is cancelled**, so that no question stays of one that is ending.
- **Only a person can,** as for "Stop". A tool that you added can ask for it with `flab/conversation.stop_agent`, as for the other things that it asks Flab for.

### Another engine in the middle

**Accepted on 28 December 2026, not built.** The model can change at any time, for the next message. An engine can't, because a session belongs to the one that made it. So another engine **goes on in a new session of its own, in the same conversation and the same folder**.

- **What the new one gets is said before, and is on a card:** your messages word for word, the last answer, which files are there, and that another engine worked here before. Nothing is summed up by a model. If it is too long, the oldest go first, and the card says how many.
- **A line in the conversation says where it changed.** The old session stays, and going back to it is one more change, with what was said since.
- **Never while something works,** and what you allowed "in this conversation" ends, because the tools of another engine have other names.

### Its title

One title, worked out from the two files each time, so that the list, the bar above the conversation, search, the terminal, notes and tools all say the same (what is named after it differs on purpose, see below):

1. **Yours,** if you gave one. The engine never replaces it. You give it with "Rename…" in the menu of the conversation, and emptying it gives the title back.
2. **The engine's:** the latest that the session of the main agent sent, with ACP's `session_info_update`. An agent below it, or another session, names nothing. `null` or an empty one takes it away. OpenCode's stand-in for a missing title, `New session - ` and a date, says nothing and is passed over ([research](../research/opencode.md#titles-of-sessions)). In a new session of the conversation, the old title stays until there is another. Flab's adapter for Claude Code asks `claude` for one (below).
3. **The beginning of your first message** otherwise: its first line that says something, and further lines only while that is under 20 characters, at most 80 in all. The signs of a heading are left out, and a line that only opens or closes a block of code is passed over, unless the message has nothing else. No model sums it up, and nothing tries to understand it.

- **Claude Code's title.** The adapter asks `claude` for it with the first message of a new conversation, so that those at work can be told apart from the start. It is a few words in the language of your message, from one request to a model without tools ([experiment 168](../experiments/0168-a-title-from-claude-code.md)), which goes beside the turn: the answer is no slower and its history has nothing of it ([experiment 170](../experiments/0170-a-title-while-the-first-turn-runs.md)). Nothing waits for it. If it fails or meets a limit of your account, nothing is said, the beginning of your message stays, and the adapter asks once more after an answer. One that takes more than 20 seconds isn't said. A run, a session that goes on, and a command such as `/init` ask for none. Claude Code keeps the title in its own record too.
- **It sent none until 2 January 2027,** so that no model summed anything up. The list then showed the first 20 characters or so of each conversation with Claude Code, and rows that began alike couldn't be told apart, while OpenCode named its sessions. Rows that can be told apart are worth one small request, so there is no setting for it.
- **Each is one line,** cut at a word, without characters that can't be seen or that turn text around. A title is text from outside. Yours and the engine's can have 200 characters, and the field for yours holds no more.
- **A message can give nothing,** such as one of only an attached file. The list and the bar then say "Without a title".
- **What is named after a conversation gets a short name.** "Next step" and a branch without a name of its own propose the title. Where that would be made of your message, they take its first sentence, without the point at the end. One of more than 60 characters ends at its last comma before that, else at a word with "…". A sentence of under 20 characters says too little, and the next one comes along, if it is in the same line. So "The total on a receipt is off by a cent. Find out why, and fix it." gives "The total on a receipt is off by a cent".
- **A list that looks for words in titles,** such as `flab conversations --text`, also looks in the beginning of the first message, so that a title of the engine or yours takes nothing away.
- **A title that Flab gives when it begins a conversation counts as yours,** such as "End of the day" or "A look at shop". Flab's words are the first message there, so the engine would name its own instructions. Only a person, their program or an automation that they set can begin one. No tool and no agent can name a conversation.
- **A title moves no row.** The list stays in the order in which the conversations began.
- **Two conversations can have the same title.** No numbers are added.

### What a list says of each one

**Proposed on 28 December 2026, agreed on 30 December 2026 and built.** [The queue](0019-today.md#the-queue-one-after-the-other) needs a little more than the four states, for every conversation in the list and without opening its record again:

| New | What it is | Where it comes from |
| --- | --- | --- |
| `since` | Since when it is in this state: the oldest open question, the start of the work, or else the end of the turn or the interruption | `events.jsonl`, and `said.jsonl` before the first turn |
| `wanted` | The first 300 characters of your last message, as you wrote them | `said.jsonl` |
| `came` | The oldest open question, or else the end of what the main agent said last in the latest turn, up to 1,000 characters | `events.jsonl` |
| `failed` | The latest turn ended without an answer, and why. Not if you stopped it. | `events.jsonl` |
| `held` | Why a message of yours that waits can't be sent | `events.jsonl` and `said.jsonl` |
| `mark` | A number that only grows: how far the record was when something last came for you | `events.jsonl`, by its lines |

- **`held` and `failed` are two facts.** A message that is held was never sent, and still waits for you. A turn that failed was sent.
- **`came` is missing while it works.** An answer arrives piece by piece, and the list doesn't read the record again for each one, so it would be old.
- **What comes for you** is an answer, words that the engine says by itself after a turn, a question, an interruption and a message that is held. A second question counts while the first is open. A question that what you allowed before answers doesn't, and neither does the end of what you stopped. An interruption counts once, also when its line is written much later. `mark` is a line of the record and no time. What you pressed counts for a line only if you pressed it by then, so a later press changes nothing that was counted.
- **In a list and a query, a tool of your own gets no `wanted` and no `came`,** and only `yes` for `failed` and `held`. A query has only `held`.
- **`wanted` and `came` are in the list and with `read`,** not in search results. A list takes them for the rows that it gives, [so that 1,000 conversations are listed about as fast as before](../experiments/0150-a-list-that-says-more.md).

**What you did with it isn't in the conversation:** that you dealt with an answer, put it off or pinned it is about your attention, and no agent and no other reader has to know. It is in one small file in the data folder, `attention.json`, with an entry for each conversation. Losing it shows everything once more. Runs have no entry yet.

- **Only Flab's page reads and writes it.** A tool, an agent and the command line are refused, and no list and no query has it.
- **One fact at a time,** so two tabs lose nothing of each other: `GET /api/attention`, and `POST /api/conversations/{id}/attention` with one of `done`, `later` or `pinned`. Other open pages hear `attention.changed` with the conversation, and nobody else does: a program with the token doesn't get this event.
- **"Done" and "Later" keep the `mark` that you saw.** A larger one is new, so what came meanwhile stays new, and anything new brings back what you put off, with or without a time. A tab that saw less takes nothing back, and taking "Done" back is its own act.
- **"Done" is taken also while it works.** At first Flab refused it, because nothing had come yet to be done with. But a turn can begin in the moment in which you press, by a message from another tab or because the engine goes on by itself, and then the press failed for no reason that you could see. Nothing is lost by taking it: it covers only the `mark` that you saw, so the answer to come is new, and until then the list shows that it works.
- **A file that can't be read is put aside** under another name, and everything is shown again. Deleting a conversation removes its entry.

### The list beside the conversation

**Decided on 31 December 2026.** Flab's own page draws this list, in the panel of the tool `flab/conversations`. The buttons for "Done", "Later" and "Pin" are in its rows, and what you did there is nobody else's business, so the tool in the panel neither draws them nor learns of them. A copy of the tool that you changed is a tool like any other: it is shown instead, without these buttons.

**A row has two lines.** The title, and below it the state, the product and since when it is so, such as "Asks you · shop · 4 min". The state is first, because a narrow list cuts the end. Without a product it is the repository.

- **What every row would say is in none.** Under "Earlier" and "Done" it is your turn or you are done, so the line doesn't say it. The product is there only if the list has more than one. The engine is a small sign with its first letter at the end, also only if there is more than one, and its name is in the words that come under the pointer and to a screen reader.
- **Only what waits for you is in heavy letters:** "Needs you" and "New". In a list where all are heavy, none stands out.
- **What you began to write and didn't send** has a pen in the place of the mark, and the word "Draft". Not in the conversation that is open, where you see it. A mark of its state goes before the pen.
- **Rows don't move under the pointer.** While a mouse goes through the list, they stay where they were when it came, and only say what is new about each. They move when it has gone, rested for 3 seconds, or when you type elsewhere. What you do in the list yourself shows at once. At first they moved at any time, and one pressed the wrong one.

**Each conversation is in one group,** the first of these that is true:

| Group | What is in it | Order |
| --- | --- | --- |
| At work | It works. Shown whatever you did with it. | The latest start first |
| Done | You were done with it, and nothing came since. Folded, with how many. | The latest first |
| Later | You put it off, the time isn't there yet and nothing came since. Folded, with how many. | What comes back next is first |
| Needs you | It asks, stopped half way, can't send your message or can't be read | The latest first |
| New | An answer or a failure that came since you last had the conversation on the screen, or one that you put off until a time that has passed | The latest first |
| Earlier | All others | The latest first |

- **On the page they stand in another order:** Pinned, Needs you, New, At work, Earlier, Later, Done. "Pinned" is first, as in [the queue](0019-today.md#the-queue-one-after-the-other), and takes a pinned one out of its group, except out of "Later" and "Done". Its second line still says what it needs. The pin stays for when something comes.
- **The latest is what last came to this state,** `since`, and not what last wrote something. Otherwise the rows of those that work would change places all the time. A title moves no row. One that you put off counts from the time at which it comes back, so that what you asked for at nine isn't below all that came in the night. Under "New" that ends when you have looked at it. Under "Needs you" it keeps that time for as long as nothing else came, because a look answers nothing.
- **What you open stays where it is until you leave it.** Otherwise the row would go from "New" to "Earlier" under the pointer. An answer that comes while you look at the conversation isn't new. One that you put off until a time is, also if it is open right then, because you asked to be told.
- **A failure has a red mark and the word "Failed", also under "Earlier".** It isn't under "Needs you", because nothing waits for your answer there, and Today has the same rule.
- **By product or repository:** the list follows the product that is chosen at the top of the page. Where its conversations work in more than one repository, the list has a choice of its own for one of them. One of another product or repository is there only while it asks.

**What you do with one:**

| | Where | Presses | The way back |
| --- | --- | --- | --- |
| Open it | The row | 1 | |
| Done | A button in the row. Not where something waits for you or works. | 1 | "Undo" below the list, or "Not done" under "Done" |
| Later | The menu of the row: in 1 hour, this evening, tomorrow, next week, or when something new comes. Each says its time. | 2 | "Undo", or "Bring back" under "Later" |
| Pin | The menu of the row | 2 | "Unpin" |
| Mark as not read | The menu of the row, where an answer is there and it isn't under "New" | 2 | Open it |
| Rename | The menu of the row | 2 | |
| Remove its private copy | The menu, which says what would be lost. Or for all with nothing in them, in the group "Done". | 3, or 2 for all | None |

- **The menu of a row opens also with the other button of the mouse,** at the pointer, and with the key for menus.
- **One marked as not read is new until you open it again,** also if it was on the screen when you marked it. It is in the same file as when you opened it, so other tabs and devices have it too.
- **The buttons take the end of the first line** while the pointer or the keyboard is on the row. With a finger they are always there, in a narrow list beside the second line.
- **"Undo" takes back only your own press.** If another tab changed the same thing since, it stays as it is, and the list says so.
- **"Done" asks nothing.** It removes nothing either, so there is nothing to lose by it: the private copy stays, and "Undo" gives back all of it. At first it asked each time whether the copy goes too, and the most frequent press of a day became two, with a text to read.
- **The room that copies take is freed from the group "Done",** when one unfolds it: how much they take, and one press that says how much it frees. It removes the copies with nothing in them that is only there: no changed file, no commit, nothing that Git ignores ([0088](0088-finding-and-deleting.md)). The others stay, and the button says how many. One can read such a conversation after that, and not go on with it. Nothing is removed by its age, because nobody would expect it.
- **What became of each is always said** if it isn't as one expects: what couldn't be removed is named. Before each, the page looks if it is still done and nothing came since. If an answer gets lost or the removal takes longer than an answer waits, the group says so and looks at the conversation until it is known, for at most ten minutes. It never sends the removal again. An answer with an error is said with its reason, after one look at the conversation, because the error can come after the decision. Only if nothing was decided does it say that the copy wasn't removed. Otherwise it says that [Flab tries again by itself](0088-finding-and-deleting.md), and if the look fails too, that it isn't known.
- **What was said about a press is one quiet line** below the list. It goes when one opens another conversation, with the next press or with "Hide", and not with time: nobody has to be quick to undo something. One that didn't work stays until it is hidden.
- **A press on a row always opens one,** because that is harmless: the one that was under the pointer when the button of the mouse went down, also if the rows moved before it came up. Until January 2027 a press right after they moved did nothing, which was the most frequent one: after sending, the rows move, and one goes on to the next.
- **"Done" and the menu of a row wait after the rows moved,** for half a second from when a frame showed them there. The rows move up after "Done", and a double click would be done with two. An answer or another tab can move a row under the pointer too. Then only the rows that moved wait.
- **The list keeps the open one in sight.** It scrolls to it when you open another, and when its row goes elsewhere, such as to the top with a message. Not while the pointer is on the list, and not after you scrolled away from it.
- **"Done" with the open one opens the next,** the one below it in the list, else the one above it, else the form for a new one. Until 2 January 2027 it stayed on the screen with no row chosen, so one didn't know where one was. What is put off or done doesn't come next, and neither does one that is open in another workspace. "Undo" opens the finished one again, unless you went on to another.
- **After "Done" with another one the keyboard goes to the next row,** unless you went on to something else before the answer came.
- **"Later" is a promise.** The list reads the 500 conversations that began last, and also every older one that you pinned or put off.
- **One that can't be read is under "Needs you",** also if you were done with it before. Nobody can say what came since.

**Still open:** words that an agent adds by itself after its turn bring a conversation back from "Done", but under "Earlier" and not under "New". The state stays "ready", so `since` doesn't change. The time of the last line can't be used instead, because the end of an idle engine is such a line too. The core would have to say when something last came for you.

**If the engine can't load the session,** the conversation says so and stays readable. Flab offers a new one with a summary ([0057](0057-the-field-is-flabs.md#next-step-makes-work)). It never shows a new session as if it were the old one.

**After a restart of the computer** nothing starts by itself. What was in the middle is `interrupted`, with everything that arrived until then.

**No limits** for time, turns or cost. Tokens and cost are shown if the engine reports them. OpenCode leaves out what the agents below used, so the screen says "without its 3 agents".

**How full the context is** comes with them, if the engine says it: how many tokens of the main agent's context are used, and how many there is room for, as it said last. Flab works out neither number. It's missing where the engine says nothing, and after another model or a new session until the engine says it again. One from before the latest turn comes with `earlier`. Where an engine may have taken a size without knowing it, it comes with `size_unsure`, and nothing should be warned from it ([0007](0007-acp-for-engines.md#a-harness-describes-itself)). If Claude Code answers with another model by itself, such as after plan mode, it's missing from that answer on until the end of the turn. The first answer after its process started anew says nothing about a change, so what was said before stays until that turn ends. [Where you see it](#how-full-the-context-is) is below.

**What a command does** comes with its name, in the engine's words, cut and cleaned like other text of a stranger. A name that couldn't be shown and sent as it is is left out. [Where you see it](#what-each-command-does) is below.

**The magnifier finds in the list, in its place.** What you type narrows the list: first those whose title has all of the words, at once, and then, below them, those in which the search found them, with the passage. The arrows choose and `Enter` opens, while the keyboard stays with the words. A press on a row opens it too, at the passage. `Escape` or the cross shows all again. It keeps to the product and the repository that the list shows, and "Look in all conversations" opens the dialog with the same words when there are more elsewhere. Until 2 January 2027 it opened that dialog, which has "Delete…" at every row. The dialog is for that, under "Find or delete conversations" in the menu.

**Finding old ones:** a list with the newest first, by product, and a search through titles, your messages and the answers. The command palette [finds them too](0088-finding-and-deleting.md).

**Its [title](#its-title)** says something, so that you can tell two apart.

**They stay until you delete them.** Nothing is deleted for its age or size. The list shows how much space each takes. There are two steps:

| | What goes | What stays |
| --- | --- | --- |
| Remove the copy | The private copy. If it has changes, Flab names them first and keeps them as a diff. | The text. You can read it, but not go on. |
| Delete | The whole folder, for real | One line in the journal: which one, when and who. No text, and no title. |

Flab also asks the engine to delete its session, if it offers that, and only the one that this conversation made. If it can't, Flab says that the engine still has a copy. A conversation that works has to be stopped first. Work items and runs that came from it stay, and say that it was deleted. How this is done is in [0088](0088-finding-and-deleting.md).

### The change of each turn

**Built with W5.** You review what a conversation changed, as a whole and turn by turn, also in a folder where you work yourself. So the runner keeps a Git tree of the folder **just before it sends a message**, and **after the turn and the agents that it started are done**.

**They are in a repository of Flab's own,** `trees.git` in the conversation's folder, also for a private copy. Nothing is written into your repository: no index, branch, ref, stash, reflog, hook or object, and not the date of a file.

- Files that are as the commit has them stay where they are, and Flab reads them from there.
- Where a file differs, both sides are kept, so the change can be shown after you or the agent commit something else. If Git removed one before Flab could copy it, that file is in the list and its content is said to be gone. All other files of the change are shown.

**They are of one folder in one repository.** A conversation in your own folder notes the top folder and the Git folder when it begins. If that folder belongs to another repository later, or the repository reads the objects of others than before, there is no tree, and it says why. Git goes by your settings there and not by those of the folder, [as everywhere](0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing).

**Your home folder gets none.** If the folder that the trees would cover is your home folder or contains it, as when your home folder is itself a Git repository, Flab keeps no tree, and the change of the conversation says why. Git ignores little there, so private files would be copied into Flab's data folder. The folders are compared as what they are, so a link or another spelling of the path changes nothing.

**Nothing that is in the folder runs, and nothing outside of it is read.** The agent wrote there, so there is no `git add` and no index of it. Git lists the files with an empty index, for its ignore rules, with `trees.git` and its own configuration, so no filter, attribute, hook, `core.fsmonitor` or other setting of the folder counts.

Flab copies each file into a folder in `trees.git`, and Git hashes the copies as their bytes are. Each part of a path is opened from the one before it and never through a link, so a folder or a file that is swapped for a link in the meantime counts as gone. A name with `..`, `.git` or an empty part, which only a commit made by hand has, is left out and named.

**What is in a tree:** what the commit has, and the other files that Git doesn't ignore, with their modes. A link is its target, and is never followed. A repository that the commit links is the commit that it is on, if its Git folder is inside this folder or this repository. Otherwise it counts as unchanged. Binary files are in it.

**What isn't in it:**

| Not in a tree | What is said |
| --- | --- |
| A file with a name that is usually private: `.env` and `.env.*` (not `.env.example` and `.env.sample`), a private key, `.netrc`, `.npmrc`, `.pgpass`, a file with credentials. Also one that the commit has | Its name, and that it was added, changed or removed, as far as its size and time tell. Flab doesn't read it |
| What Git ignores, such as `.env` and built files | Nothing. What it ignored when the first tree was taken stays out, also if the agent changes the rules, and so do the ignored files that went into a private copy. What is ignored stays out also when it is committed later. Only what the first commit had counts in spite of a rule |
| A file over 5 MB, and one that can't be read | Its path, and that it was added, changed or removed, as far as its size and time tell. More than 1,000 of them, and there is no tree |
| A repository inside the folder, and what is in a linked one | The path of one that isn't linked |
| Flab's own data, if it is inside the repository | Its path |
| Empty folders, owners, times and other rights than "executable" | Nothing |

The ignore rules are the `.gitignore` files, `.git/info/exclude`, and the list that `core.excludesFile` names: the one of the repository as it was at the first tree, or else yours. A file that wasn't ignored at the first tree and is by a rule from later stays out from then on. If the first try at a tree fails, what it saw of this still counts.

**A secret that was copied to another name** is one that no rule of Git covers, such as `.env.local` beside an ignored `.env`. So the files above are left out by their names, of what is kept and of what is shown, by the same list as the search before [sharing](0072-what-an-extension-is-made-of.md#sharing), without its ends for data and logs. It can't help if the copy has a name of its own, such as `notes.txt`. The patch that "Remove the copy" keeps is made from the copy, not from the trees, and has every file that Git doesn't ignore.

So a tree can be written back whole, with modes and links, for what is in it. [Going back to a message](../plans/workspace-and-harnesses.md) has to leave the rest as it is.

**What it says is what differs, not who did it.** A turn is the change from the tree before its message to the tree after its work. What differs between two turns, such as what you edited yourself, is marked, and isn't counted as the turn's. It is said where something still worked when a tree was taken, and where a tree is missing, so that a change covers more than its turn. A turn that was stopped or interrupted gets its tree when the engine is done, but not after the runner was told to stop or went away. A conversation from before has none, which is said and is no error.

**It is never felt much.** An answer never waits for a tree. A message waits at most 5 seconds for all trees before it, and then goes without one. If one is being taken when you write, it gets that much time and isn't thrown away. It doesn't count as the tree before your message, because it may have read a file before you changed it: Flab takes another one, which reads only what changed. So **what you wrote before a message is in the tree before it.** After a turn, reading may take 60 seconds. What was read is remembered with each file's size and times, so only what changed is read again. The first tree of your own repository reads all its files, which in a very large one can take more than one try. The trees of one conversation stay under 1 GB, also with the old contents that are copied. [What it costs is measured](../experiments/0161-what-a-tree-after-each-turn-costs.md). Each content is one loose object, so there are no packs that pile up.

**What the record says of one:** `tree.kept` has the version of this format, the moments that it is for, the tree, the commit, the top folder, and what was left out, each path with its exact bytes. One tree can be for two moments, the end of a turn and the start of the next, if the next message was already there when the tree was begun. That something still worked is said as of when it was taken. A private copy has one from before its first turn, with turn 0. It is taken before [what prepares the copy](0055-where-a-conversation-works.md#commands-that-prepare-a-private-copy) runs, so what that writes and Git doesn't ignore is in the change of the conversation and in that of no turn. The record of a conversation has its commands as `prepare.*` events, and shows them as one folded step. `tree.failed` has the moments and the reason.

**They go with the conversation,** and with its private copy, which they borrow from. "Remove the copy" keeps the patch of all changes, and no longer the one of each turn.

**Who reads it:** the patch is `flab/evidence` of the conversation, so a tool needs both `flab/evidence` and `flab/conversation`, as for [other evidence of it](../extensions.md#following-something-that-grows). `GET /api/conversations/{id}/changes`, with `turn` or without, lists the files and names the patch. A file whose content is gone has `gone`, and no numbers of lines. It is refused to a page that names a tool: a tool gets it with `view.changes`. A patch is at most 4 MB and a list 1,000 files, and both say when there is more. While the latest turn has no tree at its end, the answer for the whole conversation says so as `behind`.

**The lines of a changed file are evidence of the change, as its patch is.** The patch has three lines around each change. So the answer also names, as `whole`, all lines that each changed file has after it: `view.read` gives them as `text`, in parts. They are the ones of the tree at the end of that change, and not those of the file as it is now. **Nothing else can be read that way.** It is only for a file that is in that change, that was changed and not added or removed, and that is no binary, not left out by its name and not over 5 MB. It needs the same two rights as the patch, and is refused to the same ones. This shows more of a file than the patch does, and the private names stay left out.

### The change beside it

**Built with W6.** The words "2 files changed" at the field are a button. It opens the tool **Change** directly after the conversation, and a second press leads to the one that is open and shows all of it there, also if it showed one turn. It is a tool like any other, in `ui/tools/change`: it reads `flab/conversation` and `flab/evidence`, and has nothing that a tool of yours can't have.

- **The files are open at first, unless there are many.** What one came for are the lines. A press on a file folds it, and its head stays in view while one reads it. With more than 5 files or 400 lines, all are folded at first: one chooses from their names and how much changed in each. What somebody unfolds stays so as long as it is the change of that turn. One file alone is always open.
- **It opens with "All".** What leads there counts all files of the conversation, so it shows them. The name of a file in an answer leads to "This turn", because one is after what was just done to it. If the file isn't in it, "All" is shown.
- **"This turn" follows the newest one.** While that one works, the change of the turn before stays there, with a sentence that says so. An earlier turn is in a list beside "All". That a turn changed no file is said only to who pressed "This turn". Who was led there sees "All", and the next turn that changes a file takes its place again. What somebody chose stays as they chose it.
- **One or two columns, broken lines and white space** are buttons, and stay as somebody chose them. Until then, long lines are broken at every width: what is cut off can be the very words that changed. In two columns, a line stands beside the one that replaced it, which is the one that has most words in common, and the words that differ are marked.
- **Without white space** the tool itself compares the lines. So it holds for the change that is there, and nothing is read again.
- **What was added has a solid edge and what was removed a broken one,** so nobody has to tell the two by their colour.
- **Code has the colours of the theme's groups,** the same ones as in an answer. See [Colours for code](#colours-for-code). Each side of a change is read by itself, so a comment that was taken out colours nothing that stays.
- **Lines that are as before are left out,** with how many, and a press shows them in their place. A gap of more than 40 shows 20 from each end, and one more press the rest. What one reads stays where it is: what is above the press, and at the beginning of a file what is below it. The keyboard stays there too. Whether a file goes on after its last change, the patch doesn't say, so its lines are read once its last ones are drawn. What was shown stays so as long as the change of the file is the same, and a gap with a comment in it is shown again.

**Only the lines near the ones in view are on the page.** The rest has its place and no content, so 10,000 lines can be read 0.15 to 0.18 s after the press, and 100 after 0.10 s ([measured](../experiments/0164-a-change-of-10000-lines.md)).

**What is open beside a conversation belongs to it:** the change, [the page of a local server](0111-the-page-of-a-server-on-this-computer.md), and [a conversation on the side](#going-back-and-going-on-aside), with what was opened from that one. The next conversation begins without them, and they are there again when one comes back. The one that somebody pressed in to get to another conversation stays, such as the map of agents, which leads back. Flab remembers all but the page of the server over a reload, and for the last 50 conversations that had something open. Before, the change stayed beside every other conversation, and was empty there. Whoever wants it beside all of them pins it, or arranges it as a panel.

**A conversation is never narrower than 480 px because something opened beside it.** If another panel stands beside it, such as a tool of yours, what opens shares its column as a tab, and the panel is there again when it closes. What you arranged stays as it is. Only with the list and nothing else there, the conversation can get narrower.

### Comments on lines, and what you have seen

**Built with W8.** A press on the number of a line opens a field under it. `Enter` adds the comment, `Shift+Enter` begins a line, and `Esc` leaves. Drag over the numbers, or press the second one with `Shift`, for more than one line.

- **A comment goes to the field of the conversation, and not to an agent.** There it is a card with file and line, together with your text and your pictures ([0057](0057-the-field-is-flabs.md#what-goes-along)). So three comments are one message, and the agent sees them together.
- **It stays at its lines too, until it is sent.** A press there changes it. Removed at one place, it is gone at the other. If a newer turn changed the lines, the card at the field still has them as you saw them, and the tool shows the comment no more.
- **The agent gets the lines as well as their numbers,** with `+` and `-`, because the numbers can be others by the time it reads them.
- **The message in the conversation shows each comment,** under its file and line. The lines open with a press.
- **One that you didn't add yet stays with its conversation,** as what you write in the field does, also through a reload and in the turn that you wrote it on. If its lines are gone when you come back, your words are above the change until you remove them.
- **The keyboard stays on its line** when the lines around it are drawn again, such as after a comment was removed at the field.
- **While you write, the change stays as it is.** One sentence says that there is a newer one, and it comes when the comment is done.
- **"Seen" folds a file,** and the line above says how many you have seen. It is remembered in this browser for what the file holds: once an agent changes it again, it is unfolded and not seen. So is a file that "All" shows with other changes than "This turn".

### Its address

**Decided on 1 January 2027.** The address of the page names the conversation that is open:

| Address | What it opens |
| --- | --- |
| `#work/conversation/<id>` | A conversation of this Flab |
| `#work/there/<connection>/<id>` | One that [goes on elsewhere](0084-forkline-on-the-map.md) |
| `#tools/make/<id>` | One that makes a tool, as before |

**A notification, or anything else that leads to a conversation, goes to `#work/conversation/<id>`.** That works for each one, whatever is arranged: if its panel was closed, it opens again, and one that makes a tool is led on to Tools. In front of the `/` is the workspace. Another workspace with a place for a conversation has such addresses too, and one without leads to Work.

- **Why the workspace comes first:** so it is with all addresses of the page, and a link opens what you had beside the conversation. The word `conversation` leaves room for other things in a workspace.
- **Room for a place in it:** what comes after the id is ignored for now. A turn or a file of a change can be named there later, and an older Flab then still opens the conversation.
- **A reload, back and forward:** each conversation that you choose is a step, and so is a new one. Back never takes text away: a draft belongs to its conversation, and the one of a new conversation stays too. The first message makes no step of its own.
- **`#work` alone is Work as you left it.** The page then writes the whole address in its place. Where no conversation is open, `#work` stays, and the history of the browser knows that this is meant.
- **It only shows.** Nothing in an address sends, allows, starts or changes anything, and no words for that will be added, because anybody can make a link. The id is only looked up, as one that a tool names ([0108](0108-the-desktop-app.md) says the same of the window). One elsewhere is read from its service, as with a press in the list. Flab remembers that you looked at it, as with one from the list, so it doesn't count as new any more.
- **One that leads nowhere says so.** The panel says that the conversation isn't there any more, or that the address may be mistyped or from another Flab, with a button to all of them. If it isn't the address of a conversation at all, a line says so, and Work is as you left it.
- **Only the id is in it.** No title and no text, since addresses are kept by the browser and get copied. A tool in its frame can't read or change the address. It can select a conversation though, also with an id that it made up. So the address gets an id only once Flab has read that conversation. What a tool selects is a step only right after a press and once a second at most. Otherwise it takes the place of the step before, so no tool can fill the way back.

| Instead | Why not |
| --- | --- |
| `#conversation/<id>`, without a workspace | The first part is always a workspace or a page, and one from a file can have this name. Back couldn't tell in which workspace you were. |
| `#work/<id>` | No room for anything else in a workspace, and a mistyped word would look like a conversation |
| A path, such as `/conversations/<id>` | The server sees and answers paths. What is behind the `#` stays in the browser. |
| The title in it, to be read by people | It is text of a conversation, and it changes |

### When it tells you

**Built with W4.** When a conversation asks something or comes back while you don't look at it, Flab shows a notification of your system. A press on it opens that conversation. Who shows it, and how the press gets there, is in [0108](0108-the-desktop-app.md#a-notification-besides-the-window).

**What it tells** is what raises [`mark`](#what-a-list-says-of-each-one), so it agrees with the list:

| It | It says |
| --- | --- |
| Asks | "Claude Code asks you something" |
| Answered | "Claude Code has answered" |
| Failed, was interrupted, or can't send your message | "Claude Code couldn't go on" |

- **A conversation is told once,** until you look at it or deal with it in another way: you answer, write, stop it, or press "Done" or "Later". So there are never more notifications than conversations that wait, also if one asks without an end. The notification keeps its words, also if the conversation asks or answers anew meanwhile.
- **Flab asks the desktop for no sound.**
- **What you stopped tells nothing,** and neither does a question that an earlier "allow" answers, what you put off when its time comes, a run, or a conversation that goes on elsewhere. The list shows them.
- **What was there before this Flab started isn't told.** The list shows it as new.
- **It goes away** once you looked at the conversation or dealt with it, when it is deleted, and when Flab ends.

**You look at a conversation** when it is on the screen, in a page that is visible and has the keyboard. The page tells the Flab that it is from which one that is, at each change and every 15 seconds. Without a word for 40 seconds, such as after a crash, it no longer counts. Flab keeps this in memory only.

- **A tool's frame counts as the page.** Who types in the conversation's own field looks at it.
- **One page that looks is enough,** whichever window, tab or browser it is in. That holds for a page on another computer too, because Flab can't tell it from one here.
- **Everything else isn't looking:** a hidden or minimised window, another tab in front, another conversation in the same window, or a window that you see while you type in another program.
- **Whoever leaves the computer with the conversation open gets no notification.** Flab doesn't watch whether somebody is there. The answer is on the screen when they come back.

**What it shows of the conversation** is never its text: no message, answer, question, command or file, also not in part. So it can't show [the title](#its-title) as the list does, because that can be the beginning of your first message, or the engine's summary of it. Below Flab's own sentence is:

1. The title, if you gave it with "Rename…" on Flab's page. Those are words that you chose as a name.
2. Otherwise the product and when the conversation began, such as "shop · begun on 1 Jan at 14:05", or only when it began.

The name of the engine is Flab's own for it, and not what the engine calls itself. Signs that a desktop could read as markup are escaped.

**You switch it off** in "Settings", under "Your day", or with `"notifications": false` in `settings.json`. It is on by default where there is a desktop. What your desktop has set for Flab's notifications counts as well.

**Nobody else can cause one with words of their own, or keep one back:**

- **A tool** has no operation for it and can't say what you look at: Flab takes that only from its own page, and refuses it for a tool, an agent, the command line and a program with the token. A tool can select a conversation, but that counts only once it is on your screen.
- **An engine or an agent** can ask as often as it likes. It gets Flab's sentence, once.
- **A program of your account** could always show notifications in any name, and read Flab's data ([what is trusted](../security.md#what-is-trusted)). It gains nothing here.

| Instead | Why not |
| --- | --- |
| The title as in the list | It can be text of the conversation, and a notification can be on a locked screen |
| Only "A conversation asks you something" | With three at work, nobody knows which one |
| Any visible page counts as looking | On a large screen Flab is often visible beside what you work in |
| Wait a few seconds after an answer, as [T3 Code](../research/t3-code.md) does | Flab already counts work in the background as working |
| Tell each question anew | One that asks without an end would flood you, and not every desktop has a limit |

### How full the context is

**You see it on a press, in the list of [the engine and the model](0057-the-field-is-flabs.md#the-engine-and-the-model-are-in-the-field),** because the room depends on the model:

| What is known | What it says |
| --- | --- |
| Both numbers | The share, and both numbers |
| A size that may be made up | How much is used, that the size isn't certain, and no share |
| Nothing, or you chose another model that hasn't answered yet | That it isn't known, and that an engine says it after a turn, if it does. An old number never stands there. |

While a turn works, after one that was cut off or failed, and after one that ended without a new number, it adds that the numbers are from when the engine last said them, and can have changed since. The line below the field says "was" then, and not "is". This holds until the engine says a new number. After a "Stop", nothing tells the page whether the engine still got to say one, so Flab drops a number that is from before the turn that was stopped. A share is rounded down, and is never more than 100%.

**By itself Flab says it only from 80% on,** in [one quiet line below the field](0057-the-field-is-flabs.md#the-engine-and-the-model-are-in-the-field). Engines make a summary of what was said earlier before the context is full: Claude Code at 92 to 97% of it in [experiment 133](../experiments/0133-how-full-an-engine-says-its-context-is.md). Details can get lost then, so the line says that, and names the engine as the one that does it. There is no line from an unsure size. A screen reader hears once that the context gets full, and gets the numbers as the description of the list.

### A summary and a limit

**Built on 2 January 2027.** Two things that happen to a conversation get one quiet line each, like "You stopped it": no card, and the same after a reload, because both follow from the record.

- **"Summarized here"** stands where the engine shortened what it remembers, under the agent that it did this for. Only a summary that went through gets one.
- **"Limit until 15:00"** stands where a turn ended at a limit, if the engine said until when. It is your clock, with the day if that is another one than the limit was met. Without a time it says "Limit reached". The line takes the place of "It failed", and the record has it as `limit.reached`. The list of conversations says the same words instead of "Failed", from `limit` beside `failed`, until the next turn.
- **What you wrote stays, and isn't sent again by itself.** Nothing of Flab's waits for the time to pass.
- **Only what an engine says in so many words.** Flab reads no time and no limit out of the text of an error. OpenCode names the limit in the error of the turn, with how long to wait. Claude Code names it [to somebody with a subscription](0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled). With a key, a limit is an error like any other, with the engine's own sentence.
- **Each harness says whether it can tell them,** as `tell_summaries` and `tell_limits` of [its description](0007-acp-for-engines.md#a-harness-describes-itself). The page asks that, and never an engine's name.

### The agent's list of tasks

**Built on 1 January 2027.** An agent can keep a list of what it has to do, where its engine has one ([0007](0007-acp-for-engines.md#a-harness-describes-itself)). A conversation gives it as `tasks`: `entries` with `text` and `status`, and `left_out` for those that are too many. It is missing while there is none. It follows from the record, so it is the same after a reload and after a restart. A tool of your own doesn't get it. Flab switches the engine's list on for its conversations, unless you [switched that off in Settings](0007-acp-for-engines.md#a-harness-describes-itself).

**You see how far it is in the field,** on a button such as "Tasks 2/5", beside "+": those that are completed, of those that weren't cancelled. A press opens the list.

- **Nothing moves when it arrives, grows or ends.** The row of the field is always there and has one height, and the button is on the side where nothing else gives way. Above the field, a list would push what you read and the answers of a question. A line of its own below would move the field when it arrives. In a narrow window the button has no word, only a sign and the numbers.
- **Where a narrow or low window shows the field as one line, while a question is open,** the button isn't there, like "+".
- **The open list keeps its size,** and what is added to it scrolls. If the agent empties it while you look, it says so, and the button goes once you close it. A question that arrives closes it, so that it doesn't cover the answers.
- **Each status has a sign and words for a screen reader.** What is in progress or cancelled says so in words too, and a status that Flab doesn't know is shown as the engine calls it.
- **It is the list as the agent left it.** A task can stay "in progress" after the turn ended.
- **A screen reader hears once that there is a list,** and gets how far it is as the name of the button.

### What each command does

The [menu at `/`](0057-the-field-is-flabs.md#commands-and-files) has all of the engine's commands with what they do, in the words of the engine or the repository and not in Flab's, as text only. A command without a description has only its name.

### What it makes

**A conversation can say that it makes a tool,** `makes` in `conversation.json`, with the folder of the tool if it is about one that you have. The page writes it when a conversation begins in Tools. In the list of conversations, `tools` says which tools its agent has shown, and `?makes=true` gives only those that make something, so Tools can show what is unfinished.

**It is only shown.** The agent reads it as information, and it gives no right to anything. No agent and no program can set it, and it can't be changed later.

### Reading what it did

**When a turn ends, its steps become one line, "Changed 2 files, ran 5 commands +12 −3 12 s".** So your message and the answer to it stand next to each other, however much there was between them. The line opens to all of them, in their order.

**While a turn works, steps that are done and stand one after the other are one line too,** in the same words. What it does now stays below as a line of its own, and so does what failed. Until 2 January 2027 each step had its line until the end, and a long turn pushed everything else out of view. A file counts once, however often it was read or changed. Words that the agent says between its steps begin a new line.

| Folded | Stays in view |
| --- | --- |
| Steps and agents that are done, thoughts | What still works or asks |
| What it said between its steps | Its last words, its answer before a message that got one of its own, and every answer with a block that you answered |
| What you allowed | The last three that failed or that you refused. The line counts more of them, "Ran 20 commands, 2 more failed". |
| Questions that were withdrawn | Questions that you answered, in one line with your answer |

- One line never takes the place of one line. Words alone aren't steps, so they don't fold.
- [A message that you added](#a-message-for-the-turn-that-works) is never folded. The turn goes on around it, so its steps stay in view until the turn ends, and then one line stands for those before and after the message.
- Each step stays an entry of its own at its place, and is only not drawn. Flab's own search opens the line that it finds something in. The browser's search doesn't look into a closed line, so there is [one of Flab's own](#finding-words-in-it).
- **What you allowed has no line of its own.** Its step says "allowed" in grey, and "Keep as a decision" is among its details. What you refused is a line, because no step says it. So is what was allowed if no step followed.
- **A failure is told once.** If the last words of the turn say the same, the line below only says that the turn failed.
- It works on the entries that the page gets. The steps of another agent and of a run are drawn as before.

**What you read doesn't move.** Before steps fold, the page remembers where the thing is that you look at: the newest one if you follow the end, otherwise the first one in view. It is there afterwards. If nothing above can come down, as in a short conversation, your message stays where it is and the answer moves up to it. Until 2 January 2027 the room above the first message grew instead, so your message moved down and left the page white above it until the next visit. The steps stay open if you are reading them: one of them is in view and you don't follow the end, or one is unfolded or has the focus.

**A conversation opens where its last turn begins,** if that turn has ended and doesn't fit. A long message still leaves two fifths of the height to the beginning of its answer. One that works opens at its end, and so does one in which something comes before you moved, and the one that you just began with a message, also if its turn ended before the page read it.

**An entry says what the page needs for this:** a message has `seconds` once its turn has ended, but not one that was added to the turn, and a form has its `questions`, each with its words and the names of its choices. So an answer is shown in the words that you chose from, and not as `q0: even`. Each engine names the fields of its form in its own way, and the runner reads both.

### Using an answer

- **Words are lines of at most 70 characters, and code and tables take the whole width.** What is wider scrolls by itself.
- **"Copy" is at each block of code and each table,** and below the last answer of a turn, beside its time. Code is copied without its fence, a table so that a spreadsheet takes it, and an answer as it was written. The tool copies with your press, because its frame can't reach the clipboard in any other way, and never reads it.
- **"Break lines"** is beside it where a line of code is longer than its room. It counts for every block from then on, in this browser. Until somebody presses it, lines are broken where the conversation is narrower than 700 px, as with the change open beside it: what is cut off there isn't looked for.
- **The name of a file that this conversation changed is a link,** if it can only mean that one. It opens the change beside the conversation, at that file, also if it changed in an earlier turn. Any other name stays a name: what an agent wrote never leads to [your editor](0109-open-in-your-editor.md), not even with your press.
- **In a long conversation, marks at the right edge** stand for your messages, with their first words, and lead to them. They come with three messages and two heights of the window, and not on a phone. Keys and screen readers have `n`, `p` and the names of the entries.

### Finding words in it

`Ctrl+F`, `⌘F` on a Mac, or the keys that you [chose for it](0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change), open a small bar at the top of the conversation, from its text and from the field. So does "Find in it" in its menu. The bar lies over the text, so nothing moves when it comes. It says "3 of 12", `Enter` goes to the next one and `Shift+Enter` to the one before.

- **It finds what one could read there,** without regard to capitals and accents, as the search of all conversations does: messages, answers, every step with what it shows of its output, thoughts that nobody opened, and what other agents did. In the parts that the page hasn't read yet it goes on as they arrive, and says so until then.
- **Going to one opens what it is in,** such as the line of the steps, a step or another agent, and closes it again when you go on to the next.
- **`Esc` leads back to where you were,** with everything closed that it opened. "Close" stays at the one that it found.
- **It doesn't look into what needs a further read:** the rest of an output that is too long to be shown, and the lines of a change until they are open. The tool Change has a search of its own, on the same keys.
- It marks the words without changing the page, so what an answer shows and what one copies stay as they were. Searching stops every 8 ms to let the page draw.

**A tool says that it can be searched** with `flab.onFind`. The shell then has the menu entry for its panel, and the keys for finding, in the tool and in its panel, go to it. Without that, the browser's own search opens as before. The tool Change says it too. In the field of a conversation, it is that of the conversation.

### A passage for the next message

**Select text in an answer, and "Quote" and "Comment" are beside it.** "Quote" puts the passage at the field as a card. "Comment" first takes a word of your own, and the card has both. With the keyboard, `q` on an answer selects its first paragraph, `Shift` with the arrows changes that, `q` again quotes it and `c` comments on it.

- The card names the message that it is from, and a press on the card leads back to it ([0057](0057-the-field-is-flabs.md#what-goes-along)).
- A passage is within one entry. The same passage again is the same card.
- **A comment that isn't added yet stays with its conversation,** also through a reload.
- A conversation elsewhere has no field here, so the buttons aren't there.

### Colours for code

Flab has one small reader for code, `@forkline/flab-tool/syntax`, and one set of colours for what it finds, `@forkline/flab-tool/code`. Answers, the tool Change and the block `diff` use both, so the same line looks the same in each of them. It knows comments, words of the language, text, numbers, names, and the lines of a diff, in about 20 groups of languages by their usual names after a fence or the ending of a file, and no grammar. It can be wrong in a rare line, such as a regular expression with a quote in it. What it doesn't know has no colours. All colours are mixed from the theme's groups and its text, and a test checks their contrast in every theme, on the colour behind code and on those of added and removed lines.

- **What a model writes can be anything,** so no pattern tries the same place in two ways, and a text or a comment without an end is taken whole. The time grows with the length only.
- It makes elements from parts of the text and never HTML. What you copy is what was written.
- The first 50 lines have their colours at once. The others get them in pieces of 5 ms, and the browser skips what isn't in view. After 300,000 characters there are no more. [Experiment 165](../experiments/0165-reading-a-long-conversation.md) has the numbers.
- While an answer arrives, only its last 50 lines are read again.
- A line of a change with more than 2,000 characters has no colours.
- A block of code is at most three quarters as high as the window, and scrolls by itself.

### Pictures in a message

**A picture comes on its own first, and the message names it.** `POST /api/pictures` takes the bytes and answers with an id, the kind, the size and the name. A message has `pictures`, a list of such ids. A message is sent again when its answer got lost, and can wait or be held for long. With ids the bytes cross once, and nothing about the message depends on how often it is sent.

- **The id is random, not made from the content.** The same picture added twice is two, so letting one go never takes another one away.
- **With the message it moves into the conversation,** synced to disk under the lock of `said.jsonl`, after every check and before the line. So a line never names a picture that isn't there. The copy that waited goes after the line. The same message sent again finds its pictures in the conversation, so it neither fails nor doubles them.
- **One that no message names** waits in `pictures/` of the data folder for 24 hours, long enough for a message that is finished after a break. The page can let it go earlier. 100 MB of them wait at most, so that no program can fill the disk with them. One upload at a time looks how much waits and adds to it.

**Kept in the folder of the conversation,** which only its person can open, and deleted with it. What a crash leaves of a conversation that was being made goes after a day. Removing the private copy leaves them, because they belong to what was said. A conversation from before has none and opens as it did. A Flab from before this keeps the lines that name them, but would send a message that still waits without its pictures.

**PNG, JPEG, GIF and WebP,** which are what Claude takes. Which one it is, its first bytes say, never its name or what the browser calls it. **Never SVG,** which is a document that can run scripts.

**The limits** are those of Claude, read on 31 December 2026 on its page about [images](https://platform.claude.com/docs/en/build-with-claude/vision). What other providers take behind OpenCode differs, so one of them can still refuse.

| Limit | Why |
| --- | --- |
| 3.75 MB for one | That is 5 MB as base64, the most that Claude takes through Amazon Bedrock |
| 3,000 pixels for a side | A conversation sends its pictures again with every turn, and with more than 20 in one request Claude refuses a longer side |
| 10 in a message | As for cards |
| 100 in a conversation | A model with 200,000 tokens of context takes 100 in one request |
| 14 MB in a conversation | Every turn sends all of them again, and some ways to reach Claude take only 20 MB a request. 14 MB are 18.7 MB as base64. |

**A conversation counts the pictures that its engine got or is still to get.** Those of a message that was taken back, or that didn't arrive, count no more. They stay in the folder, so that the message can be sent again. A conversation that has no room left says so: begin a new one.

**The size is that of everything in the file.** A WebP or PNG that says one size at its beginning and has a larger picture or frame inside is refused, so that nothing gets past the limit on a side.

**One that is too large is refused, with the reason.** Making it smaller belongs to the page, which shows the person what goes. So Flab never decodes a picture, and needs no code that a made-up one could attack that way.

**What a photo can give away is removed** before anything keeps it: EXIF with the place, the time and the device, XMP, IPTC, comments, small preview pictures and whatever follows the end. A person doesn't see any of this when they look at the photo, and would send it to a provider without knowing. No pixel changes, and the colour profile and which way up stay. Of a moving picture the frames stay, how long each shows and how often it all plays. The name of the file is kept to show it, and isn't sent to the engine.

**The page gets it back** from `GET /api/conversations/{id}/pictures/{picture}`, with the same rights as the conversation, and only a picture that a message of it names, or that its agent took of a page. The content type follows from the bytes, with `nosniff` and a policy under which it is never run as a page. The page asks with its key and shows what it got, so its own policy allows `blob:` for images.

**Whether an engine takes pictures, it says itself:** `promptCapabilities.image` in ACP, which is [`take_pictures` of its description](0007-acp-for-engines.md#a-harness-describes-itself), with the reason if not. It never follows from a name. Before the first session with OpenCode, nobody knows, so the message is accepted, and held with the reason if the engine can't. Once it is known, such a message is refused.

**Which model takes them, OpenCode doesn't say,** so Flab sends them to whichever is chosen. For a model that OpenCode knows to take text only, it puts a note in the picture's place, and the conversation goes on.

**A model can refuse a picture,** and the engine keeps it and sends it again. With OpenCode, every later turn then failed, seen with a scripted model over two later turns. Claude Code takes out a picture that couldn't be processed, but not after every refusal ([experiment 134](../experiments/0134-pictures-and-a-held-message.md)). So a turn that fails in a session with a picture has one sentence after the engine's own words: a picture may be the reason, it's sent again with each message, and a new conversation goes on without it. It stays away where the engine says in the fields of its error that something else is why: a sign-in that is missing or no longer works, or a reached limit. Flab never guesses this from the words, and its adapter for Claude Code sends words only, so there the sentence stays. Flab can't know whether the picture is why, so the sentence also follows other failures that have nothing to do with it. Going on without the picture, in a new session of the engine, is for later.

**An engine keeps copies of its own.** Claude Code writes each picture to a temporary folder and into the file of its session, OpenCode into its database. Deleting the conversation asks the engine to delete its session as before. Flab doesn't look for the temporary files.

**The record names each picture,** with its kind, size and name, and has no copy of it. An engine that repeats messages when it loads a session sends the pictures again. Their data is left out before the update is recorded, or the record would grow with every start.

### Going back and going on aside

**Built with H12 and W14, for OpenCode and Claude Code.** From before any of your messages you can go on, in the same conversation or in a second one. Only you can ask for it, on Flab's page. The history is copied with the engine's own fork, and the files come from Flab's [trees](#the-change-of-each-turn). A harness says whether it can, as `go_back` and `go_aside`.

**The point is before a message.** The files are as the tree before that message has them, and the history ends before it. Without that tree, because taking it took too long or failed, Flab refuses and says why: what the turn before left lacks what you wrote since. A message that went into a running turn is no such point: take the one that began the turn.

**Going back** keeps the same conversation (`POST /api/conversations/{id}/back`, and `/back/undo`).

- Only while nothing works, no message waits and no step of a commit or a push runs. None of those begins while the files change. The engine is ended first.
- Before anything changes, Flab keeps a tree of the folder as it is, copies the history and writes `back.starting` into the record. After a stop in the middle, the next runner does the rest from that line: a file that is done is left alone.
- Only what differs between the two trees is touched. Right before a file is replaced or removed, Flab compares it with what the tree of now has. What somebody wrote in between stays, and is named. Your agents have ended by then, but a program that one of them left running, your editor or a terminal can still write. A write in the moment between that look and the replacing is lost.
- Commits, the Git index and branches stay as they are.
- **It can be undone** until your next message, from the tree that was kept. Only the latest one, also one that failed on the way. Undoing changes only the files that going back changed, and only while they are as it made them. So what you wrote while it ran or since stays.
- The record is only added to. The entries that were left stay readable, and a note says from which one.
- **In your own folder it is refused,** and Flab offers to go on aside instead. Others write there too, and the trees don't have everything that is there.
- **Open:** the write in the moment between that look and the replacing, which swapping the two files in one step would keep (`RENAME_EXCHANGE`). And after your next message, nothing in Flab reaches the files that going back left behind, although their tree is kept.

**Going on aside** begins a second conversation (`POST /api/conversations/{id}/aside`).

- The first one is only read, also while a turn of it runs. Without a message to go on from, a running turn is left out: the second one begins from before its message.
- It has its own private copy from the same commit, with the files written from the tree. One of an empty folder gets an empty folder. One of your own folder gets a private copy of the repository, if that folder is its top and has a commit. Otherwise it is refused.
- It has the same engine, model and mode. Its entries begin with its own first message, and `aside_of` says where it comes from.
- Claude Code makes the copy of the history with the first message, as it doesn't keep one without. So if the first conversation is deleted before that, the second one can't get it.

**Why Flab's trees and not the engine's own undo.** OpenCode's overwrites what you changed later in the same file, and Claude Code's knows only what its own tools changed ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md), [97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md)).

**What neither does,** as the API says in `limits`, and in `left` for the files that it can name:

- What Git ignores, files over 5 MB, files that can't be read and files with [names that are usually private](#the-change-of-each-turn) aren't in the trees. Going back leaves them as they are and never removes them. A second conversation doesn't have them, except ignored files that a private copy takes along, as they are in your repository now.
- A content that Git removed can't be written, and is named.
- Outside the folder nothing is undone: installed packages, databases, what was sent.
- After "Remove the copy" there is nothing to go back to.
- A conversation from before this may not have noted enough to cut its history. Then it is refused.

**On the page,** both stand at each message of yours that began a turn, in a row that is there with the pointer, the keyboard or a finger. If one can't be done, its button is pale and says why.

- **"Go back to here" asks nothing,** because it can be undone. The words of the message come back into the field. If something is there already, they are only offered.
- **What was left is one line, "3 turns left behind",** at the place where you went back, with "Undo" beside it for as long as that works. It opens to all of it, paler and with nothing to press at the messages. The same line names the files that had changed outside of the turns, and those that stayed, each with its reason.
- **If going back fails after it began,** the line that says why has "Undo" too.
- **"Go on from here in a new conversation" opens in the same panel,** with the words of the message in its field.
- **"Ask on the side" is at the field while the agent works,** and in the menu of the conversation. It opens a second Conversation panel beside the first one, and takes along what you had written. The next question on the side takes that panel's place. It goes and comes back with the first one, and [shares a column as a tab](#the-change-beside-it) where there is no room for two conversations. You can put it elsewhere, keep it or close it as any other panel.
- A conversation that came from another one says so above its first message, with a link. In the list it stands below that one, as long as both are in the same group, and says "on the side" or "went on from another". The first one shows nothing.
- All three are also among the commands, for the conversation in front and your last message in it.
- **Conversation asks for them with `flab/conversation.back` and `flab/conversation.aside`,** as any tool can. Flab does them at a press in its own tool. For any other tool it asks you first, and names the tool.
- The pictures and cards of the message don't come back into the field yet.

## Alternatives

| Option | Why not |
| --- | --- |
| A run with a factory of one stage | Every list, count and comparison of runs would have to leave them out. "Finished", "succeeded" and "checks" mean nothing here. |
| A run that waits after each answer | The engine would start again with each message, 0.8 s each time. A permission in the middle of a turn doesn't fit at all. |
| One OpenCode server for everything | It ties Flab to one engine, and everything stops together |
| Going back with the engine's own undo | It loses what you changed later, or knows only some changes |
| Going back by resetting the private copy with Git | It removes what is ignored or not committed, and moves its branch |
| Ask before going back | It can be undone, and a question each time teaches you to press "Yes" |
| A place of its own for a question on the side | It would be a second way to show a conversation. A panel can be moved and replaced. |
| Going back also in your own folder | Nothing else stops there, and the trees don't have all that is in it |
| Trees as commits or refs in your repository | You would see them, and Git would keep them after you delete the conversation |
| `git add` with an index of Flab's own in the folder's repository | It runs the filters that the folder's configuration names, and writes objects there |
| Flab reads each file itself and writes a pack | A second reader of what Git already reads, and one pack for each tree |
| A picture inside the message, as base64 | It would cross again with every try, and a held message would keep it in a line of `said.jsonl` |
| A path of a file on the disk | A page has no paths, and a program could have Flab send any file |
| Shiki, highlight.js or Prism for code | Each brings a grammar or a set of patterns for every language, and a tool is [one file](0035-one-file-for-a-tool.md) that loads nothing later. They would also run on whatever a model writes, and many of their patterns weren't made for that. They know languages better. We compared what they are and measured none of them. |
| The CSS Custom Highlight API for its colours | It needs no elements, but copies, themes and the oldest browsers would each have to be tried. Parts of 50 lines are fast enough. |
| Fold steps while they arrive, and show only the last few | You would see less of what goes on, and things would move all the time |
| Read old conversations from the engine | Each engine keeps something else, and requests for permission aren't in there |
| A socket between core and runner | A second way in, which is gone after a crash. The file is needed anyway. |
| Keep every engine running | Half a gigabyte for each conversation of the day |
| End the engine after each turn | It loses what the engine started in the background, and adds 0.8 s to each message |
| Keep the text of deleted ones, as for shared things | People paste secrets into conversations. Delete has to mean it. |

## Consequences

- The runner has to be split: starting an engine, one turn, and ending it. Runs keep working as they do.
- Something that the engine started in the background, such as a development server, may end with the engine after 10 minutes. How this looks in OpenCode isn't tested.
- What an engine writes outside a turn is normal. The runner has to listen, record and answer requests all the time, not only during a turn.
- **"Stop" stops everything.** OpenCode's own way to cancel leaves agents in the background running ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)). So if some work, "Stop" ends the engine, and your next message loads the session again. Those agents are then `unknown`. If you give one of them more work later, OpenCode tells little about it.
- Deleting the engine's session also deletes those of the agents below it, in OpenCode 2.6.6. A copy of the files, which OpenCode keeps for itself, stays ([experiment 28](../experiments/0028-writing-while-agents-work.md)).
- "Who asked" gets a second kind of agent, one in a conversation ([0027](0027-signing-in-a-page.md#who-asked)).
- In the shared model, a session is what the engine has. A conversation is what you have.
- Searching needs an index of text. Losing it loses nothing.

## See also

[0012](0012-record-before-acting.md) · [0012](0012-record-before-acting.md#the-core-keeps-no-state-in-memory) · [0055](0055-where-a-conversation-works.md) to [0057](0057-the-field-is-flabs.md#next-step-makes-work)
