# Agent Client Protocol

Read on 23 December 2026 · Led to [0007](../decisions/0007-acp-for-engines.md) and [0008](../decisions/0008-one-runner-per-run.md) · Tested in [1](../experiments/0001-interrupting-an-engine.md), [9](../experiments/0009-real-model-over-acp.md) and [64](../experiments/0064-can-claude-code-be-an-engine.md)

## What it means for Lab

ACP lets any app drive any coding agent, as LSP lets any editor use any language server. It's separate from MCP: MCP gives tools to an agent, and ACP controls the agent itself.

- One integration covers OpenCode, Claude Code, Codex, Gemini CLI and others.
- The agent is a child process of whoever speaks ACP. In Lab that is the runner.
- The spec doesn't say what happens to running work when the client disappears. We tested it: the work is lost.

## State of the standard

| | December 2026 |
| --- | --- |
| Stable version | 1 |
| Version 2 | A preview, not frozen. It adds `replay_complete` and an idempotency key, both useful to us. |
| Transport | stdin and stdout only. HTTP is being specified. |
| Governance | Zed and JetBrains, with a plan for an independent foundation |
| Licence | Apache 2.0 |
| Rust library | `agent-client-protocol`. We use 5.10.0, the current release, through its `v1` module. |
| TypeScript library | `@agentclientprotocol/sdk` |

## What we use

| Need | In ACP |
| --- | --- |
| Start | `initialize` agrees on a version, then `session/new` with a folder and MCP servers. `session/load` needs the servers again. |
| Continue | `session/load` replays the history. `session/resume` restores it without replaying. Both are optional for an agent. |
| Model and mode | Session config options. OpenCode offers `model` and `mode` (`build`, `plan`). An older `modes` field exists, and we don't support it. |
| Follow the work | `session/update` with text, tool calls and their state |
| Permissions | The agent asks, and the client chooses one of the options. The runner rejects by default. |
| Usage | `usage_update` with context size and an optional running cost. OpenCode sends token counts at the end of the turn. See [token counts](#token-counts). |
| Stop | Cancel the turn, or close the session |

## Token counts

- OpenCode 2.6.6 adds a `usage` field to the answer of `session/prompt`. That field was never a stable part of ACP.
- Newer drafts replace it with a `token_usage` update for each model call, and a running total in `usage_update`. An agent sends the first one only to a client that asks for it when connecting.
- The Rust library dropped the old field with schema 1.26. With the library's own types, OpenCode's tokens would be lost without an error, and the token limit with them. So the runner reads that field itself.
- When an engine sends `token_usage`, Lab has to ask for it and add the updates of a turn. The new input count includes tokens read from the cache. OpenCode counts those apart today, as [experiment 9](../experiments/0009-real-model-over-acp.md) shows.

## For the conversation screen

From the ACP pages, and from watching OpenCode 2.6.6 with a fake model and a client written by hand on 23 December 2026.

### Permissions

| The documentation says | What OpenCode did |
| --- | --- |
| The agent may ask before a tool call, with options of the kinds `allow_once`, `allow_always`, `reject_once` and `reject_always` | Offered "Allow once", "Always allow" and "Reject" |
| The agent owns a remembered answer: it decides how far it goes and how long it lasts, and should say so in the option's name | The name was only "Always allow". After allowing one `echo` command it didn't ask about another one that wrote a file, **also in a new session of a new process**. It still asked about `ls`. |
| It doesn't say what a rejection does to the turn | "Reject" ended the whole turn with the reason `cancelled` |
| When the client cancels a turn, it must answer open requests with `cancelled` | Accepted it. The call became `failed` with "The user declined this tool call", and the turn ended as `cancelled`. |
| A request is advice: the agent does the work itself and is responsible for respecting the answer | Its shell can write outside the folder without asking. See [experiment 4](../experiments/0004-writes-outside-the-copy.md). |

So for step 13:

- "This session" can't be OpenCode's "Always allow". Flab has to remember it itself and answer "Allow once" each time, never by the title alone. How far each engine's "always" goes was measured later ([experiment 94](../experiments/0094-what-an-engine-offers-to-remember.md)).
- Show the command or path in full, and make hidden characters visible. The title is text from the agent.
- A request blocks the turn until it's answered. It isn't part of the history that `session/load` repeats, so Flab's own record is the only place that knows it.
- Tell the user that rejecting ends the turn in OpenCode, so the next message has to say how to go on.

### Tool calls

| The documentation says | What OpenCode did |
| --- | --- |
| A call has an id, a title, a kind (`read`, `edit`, `execute` and others), a state, places in files, content, and raw input and output | Sent all of them, and the tool's own name |
| The states are `pending`, `in_progress`, `completed` and `failed`. `pending` includes waiting for approval. | Said `in_progress` before it asked for permission. The request itself said `pending`. |
| An update carries only what changed, but new `content` replaces all of the old | A command's title starts as `shell` and becomes the command with the first update. Other tools keep their name as the title. |
| `failed` means that the call ended with an error | A command that ended with code 3 was `completed`. The code is in `rawOutput.metadata.exit`, and in the text as "Exit code: 3". |
| A change to a file is a `diff` with the full old and new text, without the old text for a new file | `edit` sent one, in the request and again at the end. `write` sent it only in the request, and none at all for a file outside the folder. |
| Ids are unique in a session | It passes on the ids of the model's provider. Our fake model repeats one, and so did OpenCode. |

So for step 13:

- Merge updates by id, and start a new call when `tool_call` arrives again with a known id.
- Don't show `completed` as success for a command. Look at the exit code if there is one.
- Compute the lines of a diff yourself, and be ready for a call without one. The run's own diff stays the truth.
- After cancelling, updates can still arrive before the turn ends.
- Text comes in pieces. Those with the same `messageId` are one message.
- Lab keeps messages exactly as they came, so the screen can read all of this from the record.

### Subagents

Read on 24 December 2026: [subagents in version 1](https://agentclientprotocol.com/protocol/v1/subagents.md), stable since [20 November 2026](https://agentclientprotocol.com/announcements/subagents-stabilized.md). Tested in [experiment 26](../experiments/0026-what-opencode-says-about-subagents.md).

| The documentation says | What OpenCode did |
| --- | --- |
| A client says `subagents: {}` when it connects. In version 2 every client has to understand them. | Ignored it. It has an option of its own, `opencode/child-session-updates`. |
| The parent announces a child with `subagent_update`: id, title, description, folder and state. Then the child's updates come with its own `sessionId`. | Sends `opencode/session/child_update`, with nearly the same in it |
| Every child has exactly one parent, and can have children itself | The same |
| The client can't prompt a child. It can stop one only if the agent says so (`cancel`). | Doesn't say so, but `session/close` with its id stops one ([experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)) |
| A request for permission carries the id of the child | It carries the id of the main session. The child is in `_meta`. |
| The end of the parent's turn doesn't mean that its children stopped. The parent can go on without a new prompt. | The same. Neither says when the parent is done. |
| The cost of the main session includes its children | It does, until the end of the turn. Nothing comes afterwards. |

### Terminals

In ACP, a terminal is a command that the **client** runs for the agent: `terminal/create`, `output`, `wait_for_exit`, `kill` and `release`. An agent may use it only if the client says it can. The client then has to check the command, the folder and the variables itself.

- Lab says that it has no terminals, and should keep doing so. Otherwise Lab would run the agent's commands, which goes against [0007](../decisions/0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab).
- OpenCode never used terminals or the client's file methods, also when we offered both. It runs commands itself.
- It sent the output of a command only at the end. During three seconds of output, nothing arrived. The screen can show that a command runs and for how long, but not what it prints.
- 1.3 MB of output was cut to its first and last 1,000 lines, 11 kB in total. The text says what is missing and names a file with all of it, in OpenCode's own data folder. `truncated` is set in the raw output.
- Colour codes arrived untouched. The documentation asks clients to make terminal codes harmless before showing them.
- Cancelling the turn also stopped a running command.

### Questions from the agent

- `elicitation/create` asks the user for something with a small form, or by opening a page. The client has to announce which of the two it supports.
- OpenCode's `question` tool uses the form. Each question becomes a list to choose from, plus a text field for another answer.
- Lab announces nothing today. The tool then fails, and OpenCode tells the model to continue with its own assumptions. A conversation should support the form.

### Text from an agent

The security page treats everything from an agent as untrusted: no scripts or raw HTML, no loading of remote images, no links that open by themselves, and the full target of a link when it differs from its text.

## Engines

| Engine | How | Tried |
| --- | --- | --- |
| OpenCode | `opencode acp` | 2.6.6 |
| Claude Code | `lab claude-acp`, Lab's own adapter over the installed `claude` ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)) | 2.1.358 |
| Claude Code, with an API key | The adapter `claude-agent-acp`, around the Claude Agent SDK | 0.119.2 |
| Codex | An adapter | No |
| Gemini CLI, Copilot CLI, Kiro, Cursor, Qwen Code and others | Listed by the project | No |

## The two engines

What a second engine had to answer. OpenCode 2.6.6 is from the tests above, Claude Code from [experiment 64](../experiments/0064-can-claude-code-be-an-engine.md), on 25 December 2026. The rows from "A message in a running turn" on are from [experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) and [experiment 97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md), on 30 December.

| Question | OpenCode | Claude Code |
| --- | --- | --- |
| Cost and tokens, and when | Tokens at the end of a turn, a running cost | Both at the end of a turn. The cost is a list price. The documentation says that it starts again with a new process. 2.1.358 carried it over to a resumed session. |
| Modes and models | `model` and `mode` (`build`, `plan`) | `model`, `effort`, and the modes `default`, `acceptEdits`, `plan`, `auto`, `dontAsk`, `bypassPermissions` |
| A session after its process ended | Loads it | Resumes it, also from another folder |
| Outside its folder without asking | Its shell writes | Writes nothing in the default mode without your allow rules, anything in `bypassPermissions` |
| A structured question | A form | A form, over the adapter |
| How far "always" goes | Further than one session, and its name doesn't say it | A rule in the project's settings, and it can switch to `acceptEdits` |
| Does rejecting end the turn | Yes | No |
| A message in a running turn | `_session/steering` | Yes, but while the model writes it becomes the next turn |
| A fork | The whole session, in the same folder. From a message or into another folder only over HTTP. | From any message, also into another folder |
| Going back with files | Over HTTP, in a Git repository, also what a shell changed | Only files that `Write` and `Edit` changed |
| Stopping one subagent | `session/close`. Those below it go on. | `stop_task`. Those below it go on. |
| Limits | Only when one is reached | With a subscription, also before one is reached. Seen with one real prompt and a scripted model. The documentation names the event only for a limit that is met. |
| Tests without an account | Yes | Yes, with a model that speaks `/v1/messages` |

## Claude Code

Read on 25 December 2026.

- It has no ACP of its own. It has [stream-json](https://code.claude.com/docs/en/headless) on stdin and stdout, and the [Agent SDK](https://code.claude.com/docs/en/agent-sdk/overview), which starts it.
- What it sends is described with the [SDK's message types](https://code.claude.com/docs/en/agent-sdk/typescript). What a client sends to stop a turn, answer a request or change the mode is mentioned there only in part.
- Its list of tasks, read on 1 January 2027: some models have the tools by default and the others with `CLAUDE_CODE_ENABLE_TODO_TOOLS=1`. They are `TaskCreate`, `TaskUpdate`, `TaskGet` and `TaskList`, one task at a time, or with `CLAUDE_CODE_ENABLE_TASKS=0` the legacy `TodoWrite`, with the whole list each time ([track todos](https://code.claude.com/docs/en/agent-sdk/todo-tracking), [variables](https://code.claude.com/docs/en/env-vars)). The `env` of its settings replaces what it gets from its environment.
- Sign-in: see [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#context). Sources: [legal and compliance](https://code.claude.com/docs/en/legal-and-compliance), [SDK overview](https://code.claude.com/docs/en/agent-sdk/overview) ("Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK."), [help page](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan), [consumer terms](https://www.anthropic.com/legal/consumer-terms).
- Also: [command line](https://code.claude.com/docs/en/cli-reference), [sessions](https://code.claude.com/docs/en/sessions), [permission modes](https://code.claude.com/docs/en/permission-modes), [MCP](https://code.claude.com/docs/en/mcp), the [adapter](https://github.com/agentclientprotocol/claude-agent-acp).

## Sources

[Overview](https://agentclientprotocol.com/protocol/v1/overview.md) · [session setup](https://agentclientprotocol.com/protocol/v1/session-setup.md) · [transports](https://agentclientprotocol.com/protocol/v1/transports.md) · [tool calls and permissions](https://agentclientprotocol.com/protocol/v1/tool-calls.md) · [terminals](https://agentclientprotocol.com/protocol/v1/terminals.md) · [prompt turn](https://agentclientprotocol.com/protocol/v1/prompt-turn.md) · [cancellation](https://agentclientprotocol.com/protocol/v1/cancellation.md) · [questions](https://agentclientprotocol.com/protocol/v1/elicitation.md) · [security](https://agentclientprotocol.com/protocol/v1/security.md) · [version 2 preview](https://agentclientprotocol.com/announcements/acp-v2-preview.md) · [session usage](https://agentclientprotocol.com/announcements/session-usage-stabilized.md) · [libraries 1.0](https://agentclientprotocol.com/announcements/sdk-1-0-releases.md) · [token usage draft](https://agentclientprotocol.com/rfds/token-usage.md) · [Rust library changes](https://github.com/agentclientprotocol/rust-sdk/blob/main/src/agent-client-protocol/CHANGELOG.md) and its [guide to version 5](https://github.com/agentclientprotocol/rust-sdk/blob/main/md/migration-v5.md) · [agents](https://agentclientprotocol.com/overview/agents) · [governance](https://agentclientprotocol.com/community/governance.md) · [Claude adapter](https://github.com/agentclientprotocol/claude-agent-acp) · [Codex adapter](https://github.com/agentclientprotocol/codex-acp)
