# 96. What can OpenCode do beyond a turn, over ACP and over HTTP?

30 December 2026 · OpenCode 2.6.6, a scripted model, Linux · For [0007](../decisions/0007-acp-for-engines.md)

## Question

Over ACP: does OpenCode take a message in a running turn, fork a session, list and load them, and stop one subagent? Does it tell modes, effort, context, tasks, commands and compaction, and take images? Over HTTP: can it go back to a message with its files, and say its limits? Is HTTP worth an adapter of Flab's own?

## Setup

- `opencode acp` with a small client written by hand, and `opencode serve` on a free port of localhost.
- A scripted model that speaks OpenAI's form. Flab's fake model has the same form, but keeps no headers, states no token counts and can't refuse, so the try had one of its own. No account.
- Each program ran in a container of bubblewrap with a home folder, data folders and process space of its own. **An empty `HOME` isn't enough:** OpenCode looks for skills in the folders above the project too, past the root of the Git repository. A test that works anywhere below a person's home folder can read the skills in it.
- "Documented" below means OpenCode's page about [ACP](https://opencode.ai/docs/acp) or its [API](https://opencode.ai/docs/server), read on the same day. The rest was only observed.

## Result over ACP

`initialize` answered (shortened by `authMethods`):

```json
{"protocolVersion": 1,
 "agentCapabilities": {
   "loadSession": true,
   "mcpCapabilities": {"http": true, "sse": false},
   "promptCapabilities": {"embeddedContext": true, "image": true},
   "sessionCapabilities": {"additionalDirectories": {}, "close": {}, "delete": {}, "fork": {}, "list": {}, "resume": {}},
   "_meta": {"opencode/child-session-updates": true}},
 "_meta": {"steering": {"supported": true}},
 "agentInfo": {"name": "OpenCode", "version": "2.6.6"}}
```

### A message in a running turn

`_session/steering` with `{"sessionId": …, "prompt": […]}`. `initialize` names it, and the documentation doesn't.

| When | Answer | What happened |
| --- | --- | --- |
| A command runs | `{"outcome": "injected"}` | The command ran to its end. The model got its result and the message together, in the same turn. |
| The model writes | `{"outcome": "injected"}` | It wrote to its end, then answered the message in the same turn. One end for both. |
| With an image | `{"outcome": "injected"}` | The model got it |
| Nothing works | `{"outcome": "promptRequired", "reason": "noRunningTurn"}` | Nothing |
| Then `session/cancel`, before it was read | `injected`, then the turn is `cancelled` | **It stays, and the model gets it with the next message** |
| `session/prompt` instead | Error `-32603`, "Session already has an active ACP prompt" | The turn went on. Documented. |

Nothing says when the model reads the message, and ACP has no way to take it back.

### Fork, list and load

| Tried | What happened | |
| --- | --- | --- |
| `session/fork` | A new session with the whole history, also during a turn. Then it has no call that was still running. The history isn't repeated. The model is told in a `<fork-notice>` that this is a copy. | Documented |
| From a message | Not over ACP: it takes no message | Observed |
| `session/fork` with an unrelated folder | Error `-32602`, "does not belong to cwd" | Documented |
| `session/fork` with a **clone** of the repository | **It succeeds, and the fork works in the first folder.** `pwd` said so. | The documentation allows another folder of the same project, and doesn't say where the fork works |
| `session/list` | Id, folder, title and time, newest first, 100 on a page, with a filter for the folder. Also a session that began with `opencode run`. | Documented |
| `session/load` of that one | Its history was repeated, and it went on | Documented |

### One subagent

| Sent | What happened |
| --- | --- |
| `session/cancel` with its id, after `session/resume` | Nothing. It went on. |
| `session/close` with its id | **Only it stopped,** with its command. `child_update` said `interrupted`, the other one went on, and the main agent heard "Subagent cancelled" and went on. The same for one that the main agent waited for. |
| `session/close` for one that has an agent below it | The lower one went on. **When that was done, the stopped one began to work again.** After closing the lower one first, both stayed stopped. |
| `session/close` with the main session, between turns | The subagents went on, and nothing about them arrived any more |

The documentation says that `session/close` interrupts and detaches a session. It doesn't mention subagents.

### What it tells

| | What arrives | |
| --- | --- | --- |
| Modes, model | Config options, as known | Documented |
| Effort | A config option `effort` (`thought_level`), only for models with variants. Its choices differ between models. `high` reached the model as `reasoning_effort`. | Documented |
| Context | `usage_update` with `used` and `size`, once, at the end of a turn. For a model of your own without a size it said 200,000, which nobody had told it. | Documented, but for the 200,000 |
| Tasks | **Never as ACP's `plan`.** By default there is no such tool. With `"experimental": {"todo": true}` in its settings, the model has `todowrite`, and the list is in `rawInput.todos` of an ordinary tool call, with `content` and `status`. | Observed |
| Commands | Each with a name and a description, without a hint for arguments. Skills are in the same list, and nothing tells them apart. | Documented |
| Images | Taken, and repeated by `session/load`. The model's settings didn't say that it takes images, and it was sent one anyway. | Documented, but for the last |
| Compaction | To a client that announces `session.compaction`: `compaction_update` with `in_progress`, then `completed` with the summary, or `failed` with the reason. To others `_meta["opencode/compaction"]`, without the summary. The same for `/compact` and when it does so by itself. | Documented |
| A model that is busy | `_meta["opencode/retry"]` with `nextRetryAt`, then `null` | Documented |
| A limit that is reached | The prompt fails: `{"errorName": "provider.quota", "status": 429, "retryAfterMs": 7200000}` in `data`, from the provider's `retry-after`. **Nothing comes before.** | Documented |

A message can carry text for the model alone (`"annotations": {"audience": ["assistant"]}`). The model got it, and `session/load` didn't repeat it.

## Result over HTTP

`opencode serve` was there after 0.6 s, and refused a request without its password. Its description lists 217 operations and calls itself "Experimental HttpApi surface".

| Tried | What happened |
| --- | --- |
| Going back: `revert/stage` with a message and `files: true` | The files were as before that message, **also those that a shell command had changed or deleted**. It answers with a diff. `DELETE …/revert` brought everything back, `revert/commit` made it last. The next message also makes it last. |
| The same with `files: false`, then `revert/commit` | Every file stayed as it was. The open `opencode acp` went on, and its model got only what came before that message. |
| What it leaves alone, with files | Files outside the folder, ignored files, commits that the agent made, and new files of the person |
| A person's later change in a file that the agent had changed too | **It's gone** after going back, and there again after `DELETE …/revert` |
| In a folder without Git | It says that it worked, with `"files": []`, and no file changes |
| While it works | 409, `SessionBusyError` |
| `fork` with `before: <message>`, then `move` to another folder | The fork had only what came before, and worked in the other folder. The model is told. |
| Stopping one subagent | `interrupt` with its session, or `job/{id}/cancel`. As `session/close` over ACP: the one below went on. |
| `usage/limits` | `null` without an account of OpenCode. The documentation says that it covers only OpenCode's own plans. |
| `context/usage` | What fills the context, by part, and at what size it will be summarized (84,000 of 100,000) |
| `diff` | The changes of a turn, also from a shell |

### Both on the same data

`opencode serve` on the data of an `opencode acp` that was idle:

- It forked from a message and moved the fork. `opencode acp` then took the fork up with `session/resume` in the new folder.
- It went back to a message with its files. The same `opencode acp` went on from there without being started again.
- It couldn't stop a subagent of the other process: `{"interrupted": false}`.

Starting it, a fork, a move and ending it took 0.5 s together.

## What follows

**An adapter over HTTP isn't worth it.** What we expected only there works over ACP, but for two operations: a fork from a message or into another folder, and going back. Both happen between turns, so a short `opencode serve` on the same data could do each of them. It would listen only on localhost, with a password that Flab makes, and Flab would end it through its handle.

**That isn't allowed yet.** [0007](../decisions/0007-acp-for-engines.md#alternatives) rejects this API twice: for driving OpenCode, and for asking whether it still works. Its reasons still hold: it is one engine, and the API is experimental. An exception for these two operations is decided there, with the first part that needs it (H12). Going back (W14) needs it too. Until then this is only what the try showed.

The names are those of the parts in [the plan](../plans/workspace-and-harnesses.md#the-parts).

| Part | | Limit |
| --- | --- | --- |
| H5, context | Possible | Only at the end of a turn |
| H5, tasks | Possible with a limit | Only if the person switches on an experimental setting. It has to be read out of a tool call. |
| H5, what a command does | Possible | It is sent already |
| H7, "Summarized here" | Possible | Flab has to announce it |
| H7, limits | Possible with a limit | Only once one is reached, and only if the provider says until when |
| H9, pictures | Possible | It doesn't say which model takes them |
| H10, a message in the turn | Possible | Nobody hears when it's read. After "Stop" it's still there, and Flab has to say so. |
| H11, stopping one agent | Possible, over ACP | Those below it have to be closed first |
| H12, going on in a second conversation | Possible with a limit | Over ACP only in the same folder. For a private copy it needs `fork` and `move` over HTTP. **Never `session/fork` with the copy's folder:** it succeeds and works in the first one. |
| H13, `flab opencode-acp` | Not needed | See above |
| W14, going back with the files | Possible with a limit | Over HTTP. With its own files only in a Git repository, and it takes a person's later change of the same file along. It can also go back without them, so Flab's own trees can bring the files. |
| H14, another engine in the middle | Possible, as far as OpenCode goes | What was said before can go along for the model alone |

[OpenCode](../research/opencode.md) has what we rely on.

## Not tested

A real model, and whether it follows a message in the turn. An account of OpenCode with a limit. Two processes that write to the same data at the same moment. Large repositories, submodules and links when going back. Forks of a session with subagents that still work. Other versions, macOS.

## Repeat it

Start `opencode acp` with temporary `HOME` and `XDG_*` folders, outside of your home folder, and a model as in `crates/flab-fake-model`. Send `initialize`, `session/new` and a prompt whose answer calls `shell` with `sleep 3`, and `_session/steering` meanwhile. For HTTP, start `opencode serve --hostname 127.0.0.1 --port 0` with a password in `OPENCODE_PASSWORD`. `/openapi.json` describes the operations.
