# 64. Can Claude Code be an engine in Lab?

25 December 2026 · Claude Code 2.1.358 (the installed `claude`), `@agentclientprotocol/claude-agent-acp` 0.119.2 with Claude Agent SDK 0.3.355, Node 26.15, Linux · For [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)

## Question

What works, over the adapter and over Claude Code's own stream of JSON lines, and what does Lab have to build?

## Setup

Two hand-written clients, one for each way, and Lab itself with the adapter as an engine, without any change of its code. Real model (Haiku), a subscription sign-in, short prompts, temporary folders. About 80 model requests and 0.6 million tokens, nearly all read from the cache or written to it.

Kept out: the settings, hooks, plugins, skills and MCP servers of the person (`--setting-sources project,local`, `--strict-mcp-config`, `ENABLE_CLAUDEAI_MCP_SERVERS=false`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1`). Claude Code's built-in plugins and skills stay.

The package was installed into an empty folder with `--ignore-scripts --omit=optional`. That leaves out the copy of Claude Code that the SDK brings, and `CLAUDE_CODE_EXECUTABLE` names the installed one.

## Result

| # | Question | Own stream (`claude -p --input-format stream-json`) | Adapter |
| --- | --- | --- | --- |
| 1 | Answer, stop, second message, coming back | Works. See below. | Works. `session/load` repeats the history. |
| 2 | Permissions and modes | Works, over messages that are only partly documented | Works |
| 3 | Tokens and cost | For each request and each turn. The cost is a list price. | The same, in the fields that Lab reads |
| 4 | Models, effort, modes | A list of models with their effort levels before the first request. Each can be set while it runs. | `model`, `effort` and `mode` as config options |
| 5 | Questions of the agent | `AskUserQuestion` comes as a permission request. The answer goes back in its input. | A form (`elicitation/create`), if the client says it has forms |
| 6 | Subagents | All of them, also in the background | All of them, in ACP's own form. Lab's map showed one without any change. |
| 7 | `lab mcp` | A server can be given over stdin, and loaded at once. | Lab's server was loaded, its instructions reached the model, its tool was deferred |
| 8 | Skills and slash commands | Listed. `/name` as the message starts it. | Listed |
| 9 | A stage of a run | Needs ACP, so not possible today | Works with today's runner: checks, limits, the outcome line, a branch |
| 10 | Changed files | `Write` and `Edit` give the file before and a patch | A `diff` in the tool call |

### A turn

- The first text of the answer came after 0.9 s.
- `interrupt` ended the turn with `terminal_reason` `aborted_streaming`, or `aborted_tools` during a command, which was stopped. The session went on.
- A message sent while a command ran became part of that turn: one result for both. Sent while the model wrote, it got a turn of its own. It can be taken back while it waits (`cancel_async_message`). A queued message still runs after `interrupt`, which names it.
- `--session-id` chooses the id beforehand. The session is one file of JSON lines in Claude Code's folder, under a folder named after the working folder.
- `--resume <id>` brought it back after the process ended, **also from another folder**. It shows nothing of the history. An unknown id ends with an error.
- A session begun with `claude -p` can be resumed this way. **One begun in the interactive program wasn't tried:** on this computer it asked for its first-start settings, and answering would have changed them.

### Permissions

With no allow rules of the person's:

| Tried | Asked? |
| --- | --- |
| `ls`, reading a file in the folder | No |
| `cat` of a file outside the folder | Yes |
| `Write` inside or outside, `Edit` inside | Yes |
| A shell redirect to a file outside | **Yes**, unlike OpenCode ([4](0004-writes-outside-the-copy.md)) |
| The same `Write` outside in `acceptEdits` | Yes. Inside it didn't ask, and `rm` of that file didn't either. |
| Write and delete outside in `bypassPermissions` | No |
| Write in `plan` | It didn't write. It asked to leave plan mode (`ExitPlanMode`). |

- A request offers no options. It can carry `permission_suggestions`, which are what "always" would do. For one `touch` there were three together: a rule for exactly this command, written into `.claude/settings.local.json` of the folder, the folder added for the session, and **`acceptEdits` for the session**. A client that applies them all switches the mode. After that, other writes weren't asked about. The rule stayed in the file after the process ended.
- For another command the suggested rule had a wildcard after its first words.
- A rejection doesn't end the turn: the model hears the reason and goes on. `interrupt: true` with it ends the turn.

### Subagents

The stream has `task_started`, `task_progress`, `task_notification` (completed or stopped) and `background_tasks_changed`. A subagent's words and calls carry `parent_tool_use_id`, its requests `agent_id`. With `--forward-subagent-text` its text comes too. When one in the background ends, the main agent goes on by itself, and that second result says `origin: task-notification`.

`interrupt` between two turns **stopped the agents in the background** too.

### Lab with the adapter

A conversation: two turns, the model, tokens and cost were recorded, and `read_along` of `lab mcp` was found with `ToolSearch` and called. The adapter started in `bypassPermissions`, because it reads the default mode from the person's own settings, also when the client says to load none of them. So nothing was asked.

A run: the first one failed twice and then asked a person, because in the mode `default` even `Write` asks and a runner says no. With `mode: acceptEdits` it passed and left a branch.

The map: the adapter's messages of a turn with a subagent, played back to Lab by a scripted engine, gave the main agent and its child with state, start and end. The adapter gives no tokens for the child.

### Surprises

- **Plan mode used a larger model.** With `--model haiku`, the requests in plan mode went to Sonnet. The message that begins the turn still said Haiku. Only the messages of the answer tell.
- **A slash command must be the start of the message.** After a line of other text it isn't run. Lab puts cards before your words.
- An unknown `/name` isn't an error: it goes to the model.
- The person's default mode counts in every new session, also `bypassPermissions`.
- `claude -p` skips the question whether you trust a folder, so hooks in a repository's `.claude/` run.
- By default, Claude Code removes session files after 30 days (`cleanupPeriodDays`).

### Added while building the adapter

The logs of this experiment show that `total_cost_usd` and `modelUsage` of a resumed process go on from the numbers of the earlier one, also from another folder. The table and [the ACP research](../research/acp.md#the-two-engines) had said that the cost starts again. The documentation says so, and it wasn't checked against the logs.

## What follows

[0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md): an ACP adapter of Lab's own over the installed `claude`.

## Not tested

The interactive program, a session limit or a signed-out account, compaction, images, `auto` mode, agent teams and workflows, nested subagents, stopping one subagent alone (`stop_task`), deleting a session, an API key, other versions, macOS.

## Repeat it

Start `claude` with `-p --input-format stream-json --output-format stream-json --verbose` and the options above in an empty Git folder, send `{"type":"control_request","request_id":"1","request":{"subtype":"initialize"}}`, then user messages. Add `--permission-prompt-tool stdio` to be asked over the stream. For the adapter, install it with npm as above and name it as an engine in Lab's `settings.json`.
