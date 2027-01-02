# 0007. Engines connect over ACP, isolation is theirs, and Flab asks them when a turn has ended

**Accepted** on 23 December 2026. When a turn has ended was added on 24 December 2026, the description of a harness on 31 December 2026, and the list of tasks on 1 January 2027.

## Context

Flab needs to drive several coding agents: open a session, send a prompt, follow tool calls, answer permission requests, cancel and read usage. Each has its own API. The Agent Client Protocol (ACP) standardises this, as LSP did for language servers. OpenCode supports it directly, and Claude Code and Codex through adapters ([ACP research](../research/acp.md)).

An engine runs with your user account. In our test, OpenCode's shell wrote outside the working copy without asking, even with its strictest setting for file tools ([experiment 4](../experiments/0004-writes-outside-the-copy.md)). We started a sandbox based on bubblewrap. It worked, but every engine, provider and toolchain needed its own exceptions, and the network had to stay open for the model ([experiment 6](../experiments/0006-bubblewrap-sandbox.md)).

An engine can end a turn while agents that it started still work. When they are done, the main agent goes on by itself, often with the message that has the outcome. Flab ran the checks and ended the engine at the end of the turn, so it could check half of the work. Neither OpenCode nor ACP tells a client when that later work is over. A model that thinks sends nothing, for any length of time ([experiment 26](../experiments/0026-what-opencode-says-about-subagents.md)).

## Decision

### Engines connect over ACP

- Flab speaks ACP, protocol version 1, over stdin and stdout.
- An engine is a few lines of YAML with the command that starts it.
- OpenCode and Claude Code are the engines in V1. Claude Code joins through an adapter ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md)).
- Flab keeps its own record of what the runner saw. It doesn't trust the engine's list of running commands ([0012](0012-record-before-acting.md)).
- **One exception, for OpenCode's history.** To copy a session from before a message, and to move the copy into another folder, ACP has no way. Flab runs `opencode api --standalone` for each such request, between turns ([0061](0061-a-conversation.md#going-back-and-going-on-aside)). The server that it starts is private to that command and ends with it, so there is no port and no password. It gets none of your settings and loads nothing of the project. Decided with H12 on 2 January 2027.

### A harness describes itself

A harness is an engine such as OpenCode or Claude Code. What Flab knows about each is in one file of `crates/flab-runner/src/harness/`: how to recognise it, what it does beyond ACP, and its description. `engine.rs` stays the only code that sends ACP. A harness says what to send and what an answer means. Another harness needs only its adapter and one new file there, which may use the adapter's own code.

**The core, the terminal and the page ask for no name either.** The page gets what depends on the engine from the core, with the words that name it. The core and the terminal ask the harness that the command starts:

- which program has to be there, and whether it is,
- what a person reads about what it may do, how to change what it asks first, and how to get it,
- what a repository starts or uses by itself. Flab says it before, and the end of the day waits if it changed,
- its version, how well that version was tried, and whether somebody is signed in.

**None of this is in a description, and each of these goes by the command that Flab starts.** A description has what an engine says about itself, and much of the above protects somebody. For a command that Flab doesn't know, the answers are the careful ones: it is a command of your own, Flab can't tell what it may do, and it has no version or sign-in that Flab could ask for. Flab looks in a repository only for the harnesses that can say what to look for.

**The version and the sign-in are what the installed program says about itself.** Nothing is sent to a model, and Flab reads no file of a sign-in. The program gets a time limit, no terminal, no input and an empty folder of Flab's, and Flab ends it through its own handle. Who asks while an engine is being asked gets the same answer, so one question runs at a time for each.

- **The page asks by itself, so no server of an engine is started for that** ([0102](0102-first-start-without-a-tour.md#settled-while-building)). A harness says which questions have to wait for a press. Claude Code has none. Of OpenCode only the version is asked without one: who is signed in takes a server of its own, so Flab asks that after somebody had it try the engine and it answered. The result of the try doesn't wait for it. The answer is added to that try, never to a newer one, and is given with its time until the next one. A try that fails keeps nothing about it.
- **How well the version was tried** comes with the answer, in the words of the description, so the page needs no rule of its own. It is information and holds nothing back.
- **"Not signed in" is only said where the engine says it,** and otherwise "unknown", never a guess. Claude Code says both, with the exit code of `claude auth status`.
- **OpenCode never says no.** It can be signed in to several providers, take keys from variables and from its settings, and has models that need none. It is signed in if it lists a key or an account for a provider whose models it lists ([experiment 131](../experiments/0131-what-opencode-says-about-itself.md)).
- **The server that answers for OpenCode gets none of its settings,** because it would run the plugins and MCP servers that they name. What a source of settings of an organisation does then [wasn't tried](../experiments/0131-what-opencode-says-about-itself.md#not-tested). `--version` starts nothing, and is asked with the person's own variables and settings.

Two things go by the name in the settings instead: **the title of an engine and the order to begin with.** A harness says under which name Flab offers it without being told. An engine of that name has its title and its place in the order, also if the person put a command of their own under it. Where the settings name no engine, that order decides, and a model that names none was written for the first.

**The files that an engine reads or runs without being asked don't depend on the engine of a start.** A check of a branch names those of every harness, with those that belong to none, such as `AGENTS.md`.

The description of a session says:

- **which engine it is,** with a name to show and the version of the engine itself. For Claude Code that is the version of `claude`, which the adapter says, and not that of the adapter.
- **how well this version was tried:** it is one that Flab was tried with, another one, or unknown, and which ones were tried.
- **who holds the permission mode.** The engine does, or that is unknown. Flab never holds or imitates one.
- **what it can do and what it can't, with the reason,** by the name of the operation. Only operations that Flab uses are there. One that isn't there isn't known, which is neither yes nor no.

**Whether it takes pictures** is `take_pictures`, from `promptCapabilities.image` in the answer to `initialize` ([0061](0061-a-conversation.md#pictures-in-a-message)). Without it, a message with pictures isn't sent.

**Whether it takes a message into a running turn** is `add_to_turn`, and whether "Stop" takes that back is `take_back_added` ([0061](0061-a-conversation.md#a-message-for-the-turn-that-works)). Without the first, the message waits. The engine's own method for it takes what a prompt takes, and its answer has `outcome`: `injected`, or `promptRequired` if no turn works.

**Flab asks an engine to continue a session, to delete one, or whether it works only if the description says that it can.** Otherwise it is refused with the reason, also if that isn't known.

It comes from the command, the answer to `initialize` and the answer that opens a session. A new event, `session.described`, keeps it in the record right after `session.opened`. Older records don't have it. The API gives it for the latest session of a conversation, and for each engine: from the latest conversation that had the command which the engine has now, and otherwise as far as that command says.

**How full the context is goes through the harness too,** though a description doesn't have it. The API gives it as `context` in a conversation's `usage`, with `used` and `size`. ACP's way is `usage_update`, where a size of 0 stands for one that isn't known. A harness can read more into an engine's updates:

- **OpenCode says 200,000 for a model whose size nobody told it,** and a model can have exactly that. So this one size comes with `size_unsure: true`: show `used`, and warn of nothing from it. After a summary that went through, OpenCode says nothing until the next turn, so what it said before is dropped ([experiment 133](../experiments/0133-how-full-an-engine-says-its-context-is.md)).
- **For Claude Code only what the adapter marks as said of the session counts** ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled)). Records from before have a size that can be too large.

**A summary and a limit go through the harness too,** and a description says whether it can tell them (`tell_summaries`, `tell_limits`). What a person sees is in [0061](0061-a-conversation.md#a-summary-and-a-limit).

- **A summary** is ACP's `compaction_update`. OpenCode sends it only to a client that announces `session.compaction`, so Flab does, to every engine.
- **A limit** is read from the error of the prompt. OpenCode names it there (`errorName`, such as `provider.quota` or one that ends in `-limit`), with `retryAfterMs`. For Claude Code the adapter puts it there.

**The agent's list of tasks goes through the harness too** ([D14](../plans/workspace-and-harnesses.md), agreed on 1 January 2027). Both engines have it switched off, and switching it on gives the model a tool that it lacks otherwise. What a person sees of it is in [0061](0061-a-conversation.md#the-agents-list-of-tasks).

- **Only for a conversation.** The same code starts the engine of a stage of a run and of "Try it". Those get the engine as it was.
- **One switch turns it off,** for both engines: "Agents keep a list of tasks" in Settings, on the page of the engines, or `"task_lists": false` in `settings.json`. It is on by default, and counts from the next start of an engine. Off, Flab adds nothing, the engine is as your own settings have it, and the description says nothing. A list that an engine sends is still shown.
- **It is a variable of the engine's process,** which the harness of the command names. Flab writes into no settings of yours, and reads none of an engine's files for this. What your environment sets counts, and Flab adds only what it leaves open.
- **For Claude Code** the variables are in [0100](0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled).
- **For OpenCode** it is `todo`, added to your `OPENCODE_FLAGS`. `experimental.todo` in `OPENCODE_CONFIG_CONTENT` switches the same, but OpenCode reads all of its experimental settings from the one source that wins, so the others of yours would stop counting ([research](../research/opencode.md#settings-that-it-calls-experimental)). `-todo` in your `OPENCODE_FLAGS` keeps the list off.
- **OpenCode's own `todo: false` doesn't count in Flab's conversations.** The variable wins over `experimental.todo: false` in your settings files, so the switch in Flab's settings is the way to say no. Flab could keep to the file only by reading it, and found no other way:
  - **Nothing that Flab can give a process ranks below your own settings,** where your `false` would win by itself.
  - **OpenCode can't be asked.** Its server, which could say it, is private to `opencode acp`, and over ACP there is no such question.
  - **Reading your settings files** would mean finding and reading them as OpenCode does, which can change with each version, and they can hold keys. That is too much for one switch.
- **The description says whether a session got it,** as `list_tasks`: it can, or it can't, such as because of what you set. In a run, and for an engine that Flab doesn't know, it says nothing. The page shows a list where there is one, and asks no name.
- **There is one shape, ACP's `plan`:** entries with a text and a status, and the whole list each time. Claude Code's adapter is Flab's own and sends that. OpenCode never does: its list is in the input of an ordinary tool call, and its harness reads it from there once that call ran to its end. Both are translated when the record is read, like [how full the context is](#a-harness-describes-itself). The record keeps what the engine said, so a newer Flab can read more of it.
- **The list is the latest of the main agent, in its session.** An empty one is a list too: it takes the one before away. A new session, and one that is lost, have none.
- **It is a stranger's text:** cleaned, at most 100 entries of 500 characters each, and how many were left out is said. A status that Flab doesn't know stays as it is.

**It survives a newer Flab.** Fields, operations and values that a version doesn't know are kept when it reads and writes them again. A field or an operation whose value has another type than the version expects counts as unknown, and isn't written again. The rest stays. Neither makes a line of the record unreadable. If what is there isn't a description at all, only the description is left out.

**The text in it is a stranger's,** so it is cut and cleaned. What an engine says about itself never widens what it may do. **`id`, `name` and `tried` are what the engine says about itself,** so they are for showing and wording only: any engine can claim to be another. Whatever protects somebody goes by the command.

### Every promise and denial is tested

`crates/flab/tests/harnesses/` starts each real engine as a conversation does, with a scripted model, without an account, and with an environment that starts empty. It reads the description that the session gave, and has one check for each operation in it:

- **What it can do is done,** and the check sees that it happened. After a delete, for example, the engine itself no longer loads the session.
- **What it can't do isn't asked of the engine,** and the refusal has the reason of the description.
- **An operation without a check fails,** and so does a change between "can" and "can't" that the tests don't expect.
- **An engine that holds the permission mode** waits for a yes before it writes, in a mode that asks. Each mode that a session offers can be chosen. One that it doesn't offer holds the message with its reason, until another is chosen.
- **What Flab asked is read from what the engine received,** not from Flab's own record: a question that got no answer isn't in that.

Each thing that isn't as described is one line, with the engine, its version and the operation. The checks name no engine.

**What both engines say in a whole conversation is kept as a recording,** in `crates/flab/tests/recordings/`, and the ordinary tests play it again without an engine. What is compared is what a person would see: the entries of the conversation and what Flab says about it. `just record-engines` makes them again with the installed programs, a scripted model and no account, so a change of an engine shows as a change of what is seen. Paths, ids and times are replaced, long texts are cut, and a test fails if a recording holds anything that looks private ([experiment 166](../experiments/0166-recordings-of-the-real-engines.md)).

- **What each engine says about itself is asked of the real one too,** through `flab serve`, without a sign-in and with a made-up key, before and after a press: its version, what Flab says about the sign-in, that nothing it started still runs and that nothing was written beside the temporary home in the test's own folder.
- **A new harness** needs its adapter, its file in `harness/` and its entry in `crates/flab/tests/harnesses/main.rs`: how to start it, its settings for a scripted model, and how that model calls its tools.
- **Two places outside of `harness/` still know what an engine sends,** in `crates/flab-runner/src/`. A new harness that speaks plain ACP needs neither, but then this holds:
  - **`agents.rs` tells who is speaking.** It understands ACP's own `subagent_update`, after which an agent speaks with a `sessionId` of its own. A harness that sends this has nothing to do. The rest in there is OpenCode's: its notification `opencode/session/child_update`, its mark in the `_meta` of updates and requests, and what its tool answers when it gives more work to an earlier agent. A harness that tells of its agents in another way needs its adapter to send `subagent_update`, or its own notification and mark read there. Without either, its agents aren't listed, and what they say and do in the session of the main agent counts as the main agent's.
  - **`talk/wide.rs` says how far "Allow in this conversation" goes.** It goes by the `name` and the `kind` of the tool call: `bash` or `shell` with `execute`, `read` with `read`, `edit`, `multiedit` or `write` with `edit`, and `webfetch` with `fetch`. It also has to know every field of the input. With another name or an unknown field a yes covers only the same request again, which is the careful answer. For more, the adapter gives its tools these names and fields, or they are added there, after it is measured what the engine itself would remember ([experiment 94](../experiments/0094-what-an-engine-offers-to-remember.md)).
- **A new version of an engine** is installed by the checks on GitHub, which set `FLAB_REQUIRE_HARNESSES=1`. It fails there until its harness lists it as tried. If all else passes, add it to that list.

An engine that isn't installed is left out on a person's computer.

### Isolation belongs to the engine, not to Flab

- Flab doesn't add a sandbox. What an engine may do is up to the engine and its configuration.
- A worker's `mode` names one of the engine's own modes, such as a read-only one.
- An engine starts with a command you choose, so you can wrap it in a container or a sandbox.
- Flab says all this when you add an engine.
- This is about engines. Tools do run isolated, in the browser. See [0014](0014-isolated-tools.md).

### A turn has ended when nobody works any more

After a turn with other agents, the runner waits: while an agent works, as the engine told it, then while the main agent works, and then for a short time in which nobody may work. The times are in [Tech stack](../stack.md#when-a-turn-has-ended).

- **Flab asks the engine whether the main agent works,** with a request that can't change anything. No answer is no "no": a message waits then too.
- **There is no limit of Flab's own for the wait.** The time limits of the stage and of the run count while it waits, and "cancel" works.
- **An engine that can't be asked has to be silent,** and longer if something is still to be expected. While a tool call of the main agent is open, the runner waits.
- **If the engine ends first, the agents that still worked are `unknown`,** and never `done`.
- A turn without other agents ends as before, without waiting.
- The record says that the runner waited, and whether the engine or silence ended it.
- **An engine can say it with the end of the turn.** Then nothing of it works any more, and the runner doesn't wait. Claude Code does ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md)).
- **Flab asks only an engine whose description says that it can be asked,** and that said before the prompt that nothing works. Today that is OpenCode, which has to give its name and offer `_session/steering`. Otherwise the runner waits for silence.

## Alternatives

| Option | Why not |
| --- | --- |
| **The protocol** | |
| OpenCode's own HTTP API | Richer, and work survives when the client leaves. But it's one engine, and its docs call the API experimental. |
| One integration per engine | Several times the work, and different behaviour in each. |
| ACP version 2 | Still a preview, and not frozen, in December 2026. |
| **Isolation** | |
| A sandbox built into the runner | It repeats what the engine or a container already does, and needs constant exceptions. |
| An `access` field without enforcement | It would promise a protection that doesn't exist. The field was removed, because Flab couldn't enforce it. |
| **The end of a turn** | |
| Only silence | Too short, and a thinking model is cut off. Long enough, and every such turn costs a minute. |
| Send another prompt: "are you done?" | It costs tokens and changes the conversation. |
| Tell the agent not to use subagents | It isn't Flab's choice, and a model can forget it. |
| OpenCode's HTTP API, to ask | Flab would need a second connection to one engine, and that API is marked experimental ([OpenCode](../research/opencode.md#server)). |
| A limit of its own for the wait | An agent may work for hours. Limits are yours to set. |

## Consequences

- When the ACP connection closes, the agent exits and its running command is lost ([experiment 1](../experiments/0001-interrupting-an-engine.md)). That led to [0008](0008-one-runner-per-run.md).
- Features differ between engines. Cost, modes and questions to the user need a fallback.
- ACP moves fast. It is sent only from `crates/flab-runner/src/engine.rs`, so an update starts there. What one harness does beyond it is in its file.
- Flab can't guarantee that a run stays inside its copy, and says so.
- Unattended work in V3 depends on people choosing a suitable engine configuration. The docs need a tested example.
- What we learned while building the sandbox is recorded, for anyone who wraps an engine ([experiment 6](../experiments/0006-bubblewrap-sandbox.md)).
- A turn with subagents takes about one second longer.
- **It depends on how OpenCode answers a request that it can't fulfil.** If a new version answers differently, the runner falls back to silence. The tests with the real OpenCode expect `engine`, so they would notice.
- A message can still get into the main agent's turn if that agent begins more than five seconds after another one ended, or if it goes on talking after that end and then needs more than a second to begin. Flab does so with the scripted engine. **Not measured:** whether OpenCode takes that long.
- With other engines, a model that thinks for more than a minute after an agent's end can be cut off. ACP would need a state for the main agent.
- If you set no time limit, an agent that never ends keeps its run going until you cancel it, like a turn that never ends.

## See also

[Tech stack](../stack.md) · [Trust](../architecture.md#trust) · [Workers](../factories.md#workers) · [Agents in a run](../model.md#rules) · [0081](0081-every-way-of-working.md) · [ACP research](../research/acp.md)
