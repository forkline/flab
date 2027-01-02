# 0031. An agent in a run reads its own run over MCP, with a key for one turn

**Accepted** on 23 December 2026. Accepted on 28 December 2026: [two operations for a workspace, and what a preview says](#two-operations-for-a-workspace-and-what-a-preview-says), of which the workspace ones are built.

## Context

A worker gets the work item, the current changes and the last report in its prompt. The rest of the run it can't see: earlier visits, the full output of a check, what a person answered two stages ago. Every engine we care about can use MCP, and ACP hands MCP servers to a session.

An agent also makes mistakes and follows text that it reads. So it shouldn't be able to answer its own question, cancel a run or mix up two runs.

## Decision

**A server for each turn.** The runner gives the engine the command `flab mcp` in `session/new`, and again in `session/load`, because OpenCode doesn't remember it ([experiment 14](../experiments/0014-lab-as-an-mcp-server.md)). It speaks over stdin and stdout, and ends when stdin closes.

**The first prompt waits for OpenCode to have the operations.** OpenCode can answer `session/new` or `session/load` before it has connected the server, and then starts the turn without it ([experiment 56](../experiments/0056-does-the-first-turn-have-labs-server.md)). ACP has no message about that, so `flab mcp` notes when the engine lists the operations, and the runner waits for the note.

- The note has a hash that only the holder of the key can make. Its file is named after the key, so what an older engine process noted doesn't count.
- After 15 s the turn starts anyway, and the record and the page say that the agent began without Flab's tools. 6.4 s was the longest connect seen, on a very busy machine, and a person who waits for an answer shouldn't wait much longer for tools that may never come.
- Only for OpenCode, where it was seen. Another engine may connect its servers only with the first prompt, and would be waited for in vain.
- "Stop", the time limit and the end of the engine also end the wait.

**Three operations, which only read:**

| Operation | Returns |
| --- | --- |
| `read_run` | The work item, the product with its checks, and for each earlier visit its outcome, report and evidence ids. Also what people answered. |
| `read_evidence` | One diff or the output of one check |
| `read_note` | A [note of the product](0106-notes-of-a-product.md#which-notes-reach-an-agent) by its name, or the list of all, in parts and between marks. A conversation has it too. A run has it only if notes went with it, and reads them as they were when it started. |

- None takes the id of a run or the name of a product, so an agent can't name another one.
- All return text in parts of at most 30,000 bytes and 1,000 lines, and say how to go on. OpenCode cuts the middle out of longer results.
- Starting, answering, cancelling and resuming aren't there, and the core refuses them to an agent whichever way it asks.

### Two operations that write

Accepted on 25 December 2026. **A conversation that works on a goal can change the goal's notes with `write_notes` and add work items below it with `add_below`, after a person allowed both with one press for this goal** ([0104](0104-a-goal-and-its-notes.md#3-notes)).

- `write_notes` takes the new text and the revision that it is based on. `add_below` takes a title, a text and a product. The goal comes from the key. Both also take the id of the goal that was read, only to check that the conversation still works on it ([0104](0104-a-goal-and-its-notes.md#settled-when-it-was-built)).
- Every version of the notes stays, and a person can go back to any. An item says who added it, and a person can close it.
- Only a conversation gets them, with `read_notes`, which gives the goal and its notes. An agent in a run gets both with its first prompt and in `read_run`, and writes nothing.
- The yes is looked up at each call, while nobody else can change it, so taking it back counts at once.
- They are listed also without a goal or a yes, and then say what is missing. A person can give both in the middle of a conversation, and an engine may not ask for the list again.
- Without a goal, `read_notes` answers that there are no notes. It isn't a failure: agents call it before they know, and the person saw “Failed” in a conversation where nothing was wrong. The two that write refuse.
- `operations.jsonl` has each call, also a refused one, and not the text. If that line can't be written after something was changed, the agent isn't told that it failed: the change has a line of its own with who made it.
- **They are the only ones that write what a person reads elsewhere.** Starting, answering, cancelling and resuming stay refused, and so does changing or closing a work item, or making one anywhere else.

### Two operations for a tool

Accepted on 26 December 2026. **A conversation can show the person a tool that it wrote,** with `tool_guide` to read how and `show_tool` to hand over the files ([0015](0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too)).

- Both work only on the folder of the conversation, and read the person's tools. The person keeps the result on Flab's page, or doesn't. No operation can do that.
- **They need no yes, and the engine doesn't ask for one.** Flab tells Claude Code that `show_tool` may run, as it does for the operations that only read, because nothing that it takes runs or leaves the conversation. The operations that write notes still ask.
- OpenCode as it comes doesn't ask either. A person who set it to ask before everything is asked for these too. Flab leaves that setting alone.
- An agent in a run has neither.

### One to look at a page

`look_at_page` gives the agent of a conversation a picture of the page that its person opened beside it ([0111](0111-the-page-of-a-server-on-this-computer.md#the-agent-looks-at-it-too)). It is the only operation that answers with more than text. Its first line names the picture, so that the step in the conversation can show it, whatever an engine passes on.

### Two operations for a workspace, and what a preview says

**Accepted on 28 December 2026.** Every conversation has the first two. What a preview says is not built.

| Operation | What it does |
| --- | --- |
| `read_workspace` | How the workspace of this conversation is made, as it is now, with its turn and what the person did since the agent's last change, and the tools that can be in it. In a conversation about none, the workspaces that there are, and with a `name` one of them. |
| `show_workspace` | The whole workspace as the next step of the draft of this conversation ([0099](0099-a-workspace-is-a-file.md#with-an-agent)). It names the turn that it saw. |
| `show_tool`, with more (not built) | Takes a title and a sketch first (`soon`). With files, it waits up to 10 seconds for what the page saw, and says it [in Flab's words](0015-three-ways-to-make-a-tool.md#what-fails-reaches-the-agent-in-its-own-turn). |

- **A name only chooses once.** While a conversation is about no workspace, `show_workspace` can name one that the person has, after it read it. After that, only the person changes which one it is.
- **None keeps, allows, answers or sends.** Those stay with a person on Flab's page.
- **Neither needs a yes,** like `show_tool`, because they change nothing of the person's.
- **What the page saw goes through a file** in the conversation's folder, as `shown.jsonl` does, so `flab mcp` still needs no server. Only Flab's page can write it. If no page has the preview open, the answer comes at once and says so.

### The formats of definitions

**A conversation in your Flab repository also has `definition_guide`** ([0055](0055-where-a-conversation-works.md#your-flab-repository)). With `factory`, `checks` or `automation` it gives the format of those files, good practice and examples, and how to run `flab check`. It only reads words that are part of Flab, so the engine doesn't ask. Other conversations don't get it, because a long list of operations makes agents worse, and runs don't either.

### The key

**A key for each turn.**

- It is made right before the engine starts, and ends when the engine's turn ends, before the checks run. The next turn gets another one.
- The run's folder has only its hash, in `agent.json`. The key counts only while that file is there **and** a runner holds the run's lock, so it also ends when a runner dies. The next runner removes the old file first.
- It goes to the engine over stdin, and from there to `flab mcp` as a variable. It is never an argument, because every user of the computer can see those.
- It is checked for each call, not once at the start.
- Over HTTP it is refused with 403.

**It works on the run folder, not through the API.** A run has to go on without `flab serve` ([0012](0012-record-before-acting.md#the-core-keeps-no-state-in-memory)). `flab mcp` is a thin layer over `flab-core`, like the commands.

**What an agent does is recorded.** Each call adds a line to `operations.jsonl` in the run's folder, with the stage, the visit and why it was refused if it was. If that fails, the agent gets nothing. It is a file of its own, because only the runner writes `events.jsonl`.

**Commands inside a run are refused,** all but `flab check`. Everything a run starts has `FLAB_RUN_DIR`, and the commands look at it. Otherwise `flab cancel` in the agent's shell would go around all of this by accident.

**We use `rmcp`, the official Rust library.**

| | `rmcp` 3.17 | By hand |
| --- | --- | --- |
| Our code for the protocol | About 25 lines | 120 to 150 lines, an estimate |
| Program | 15.4 MB becomes 19.7 MB, with everything else in this change | About 3.7 MB less |
| New crates | 14, and a second version of `jiff` | None |
| Protocol versions | The current one and the older ones | Two protocols to write and to keep up to date |

The size counts little for one program that is installed once. The protocol matters more: the version of July 2026 removed the handshake, and OpenCode 2.6.6 tries the new one first and falls back to the old.

## What this doesn't protect against

**It is a limit against mistakes and confusion, not a sandbox.** An engine runs with your user account ([0007](0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab)). A program that wants to can:

- read Flab's token, its database and the folders of other runs, and use the API like any program of yours
- read the key of a running turn from the variables of `flab mcp`, or remove `FLAB_RUN_DIR`
- change files in the run's folder, `operations.jsonl` included

Another user account or a container around the engine stops these things. Flab doesn't add one.

Evidence and reports can contain text that tries to steer the agent. It read them before too, in its prompt.

## Alternatives

| Option | Why not |
| --- | --- |
| An operation that asks a person and waits (for a preview) | The turn would hang for as long as nobody is there |
| MCP over HTTP in `flab serve` | A run would depend on the server, and OpenCode would keep an address with a key |
| All operations of the API | Long lists make agents worse, and an agent could change its own run |
| The run's id as an argument of each operation | One more thing to get wrong |
| A key for the whole run | An engine that stayed behind could go on using it. Each turn also has its own stage and visit in the record. |
| The key as an argument or in a file | Every user can see arguments. A file has to be cleaned up, and engines may copy it into their logs. |
| Structured results | OpenCode passes on the text. Two forms of the same thing cost the agent twice. |

## Consequences

- If `flab mcp` can't start, OpenCode only writes a warning to its log and goes on. The run works, and the agent doesn't have the operations. Flab says so after 15 s.
- In OpenCode 2.6.6 the model doesn't see the two operations as tools. It calls them from a script with its tool `execute`. One real model found them there and handed over tools without a question for permission; it guessed a wrong name now and then, and OpenCode told it the right one ([experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md)). How other models do, we can't say.
- No operation tells an agent what fails in a preview. That reaches it only when the person presses a button, as an ordinary message ([0015](0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too)).
- An engine that is set up to ask before each MCP call gets a "no" from the runner, as for everything else it asks. In OpenCode that ends the turn.
- Actions of extensions can be added as more operations. `rmcp` lets the list depend on the key. A call that waits for a person needs a decision: MCP can ask for input and be called again, but a turn costs time while it waits.
- **Open:** how a factory grants more, such as creating a work item. The core has one place that decides ([0027](0027-signing-in-a-page.md#who-asked)).

## See also

[Model Context Protocol](../research/mcp.md) · [Architecture](../architecture.md#trust) · [Factories](../factories.md#who-controls-what)
