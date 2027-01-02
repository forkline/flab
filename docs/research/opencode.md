# OpenCode

Read and tried on 23 December 2026 with version 2.6.6, and again on 30 December · One of the two engines in V1, next to [Claude Code](acp.md#claude-code)

## What it means for Lab

- OpenCode already has a background service, a web page, worktrees, diffs per session and permission replies. A Lab that only did "chat, worktree, diff" would repeat it. Lab's value is the layer above: products, factories, evidence and tools.
- We drive it over [ACP](acp.md), not over its HTTP API, so that other engines work the same way.
- Its plugins show one way to handle permissions for extensions: approval is tied to the exact content of the files.

## Server

- `opencode serve` runs it in the foreground, and `opencode service` manages one in the background. The terminal, desktop and web clients all use the same server.
- It listens on localhost with a password. `opencode pair` makes a single-use link for a browser.
- The API reference lists over 200 operations and calls itself experimental. There is no stated compatibility policy.
- Going back to a message with its files, and a fork from a message or into another folder, are only here, not in ACP. A short `opencode serve` on the same data did both between turns ([experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). **Flab doesn't use it:** [0007](../decisions/0007-acp-for-engines.md#alternatives) rejects this API. Whether these two become an exception is decided there, with the part of the plan that needs them (H12).
- A resumable session log exists, marked experimental: it takes the last sequence number seen, and can follow new entries.
- `GET /api/credential` returns secrets. Never pass that API through to a tool.

## Behaviour we rely on

| Behaviour | Where we saw it |
| --- | --- |
| The ACP agent exits when its stdin closes, and its running command is lost | [Experiment 1](../experiments/0001-interrupting-an-engine.md) |
| Sessions are saved and can be loaded by a new process | [Experiment 1](../experiments/0001-interrupting-an-engine.md) |
| After loading, an old command can still be listed as running | [Experiment 1](../experiments/0001-interrupting-an-engine.md) |
| The shell writes outside the project without asking, even when file tools ask | [Experiment 4](../experiments/0004-writes-outside-the-copy.md) |
| Its server, terminal service and commands run in separate process groups | [Experiment 7](../experiments/0007-stopping-the-runner.md) |
| After a normal end, its terminal service ends by itself, 28 to 72 ms after OpenCode in 12 tries. Waiting is enough. | Runner tests |
| `opencode acp` starts a server of its own, with the variables that it got itself. It doesn't use the one in the background. | [Experiment 23](../experiments/0023-asking-an-agent-for-a-tool.md) |
| It starts all MCP servers of your settings for each session, before the first message | [Experiment 23](../experiments/0023-asking-an-agent-for-a-tool.md) |
| `OPENCODE_CONFIG_CONTENT` can switch an MCP server off only with a complete entry: `type`, `command` or `url`, and `disabled: true`. Without the others it's ignored in silence. | [Experiment 23](../experiments/0023-asking-an-agent-for-a-tool.md) |
| `mode` and `model` are ACP config options | Runner tests |
| Subagents work in the background, also after the turn has ended. It tells about them only when asked with an option of its own. | [Experiment 26](../experiments/0026-what-opencode-says-about-subagents.md) |
| `_session/steering` with an empty image changes nothing, and its answer says whether a session works | [Experiment 26](../experiments/0026-what-opencode-says-about-subagents.md) |
| `session/cancel` doesn't stop subagents | [Experiment 26](../experiments/0026-what-opencode-says-about-subagents.md) |
| If a prompt comes while the main agent goes on by itself, the client doesn't get the rest of its words | [Experiment 28](../experiments/0028-writing-while-agents-work.md) |
| `_session/steering` can say that nothing works before the client has got the last words | [Experiment 141](../experiments/0141-words-of-opencode-that-a-message-cuts-off.md) |
| `session/delete` also deletes the sessions of the subagents | [Experiment 28](../experiments/0028-writing-while-agents-work.md) |
| "Always allow" also counts in later sessions, and "Reject" ends the turn | [ACP research](acp.md#permissions) |
| The tokens of a turn come in a field that ACP has dropped | [ACP research](acp.md#token-counts) |
| An MCP server from `session/new` is forgotten. `session/load` has to list it again. | [Experiment 14](../experiments/0014-lab-as-an-mcp-server.md) |
| The model calls MCP tools from a script, with the tool `execute`. ACP shows only that name as the title. | [Experiment 14](../experiments/0014-lab-as-an-mcp-server.md) |
| Results of MCP tools over 2,000 lines or about 50 kB lose their middle | [Experiment 14](../experiments/0014-lab-as-an-mcp-server.md) |
| With `HOME` and the `XDG_*` folders set elsewhere, it doesn't touch the user's own data | Runner tests |
| `_session/steering` puts a message into the running turn. If the turn is then cancelled, the model gets it with the next one. | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |
| `session/close` with the id of a subagent stops only that one. One below it goes on, and wakes it again when it is done. | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |
| `session/fork` copies a whole session. With the folder of a clone it succeeds, and the fork still works in the first folder. | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |
| It never sends ACP's `plan`. A list of tasks is an experimental setting, and then an ordinary tool call. | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |
| It says nothing about a limit before one is reached | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |
| A quota that is used up (a 429 with the code `insufficient_quota`) fails the prompt with `provider.quota` and `retryAfterMs`. After a 429 for the rate alone it waits as long as `retry-after` says and tries again, and the turn doesn't end meanwhile. | [Experiment 166](../experiments/0166-recordings-of-the-real-engines.md) |
| It takes a summary only if it has a heading of the form that it asks for, such as `## Objective`. Otherwise it asks once more, and then says that it failed. | [Experiment 166](../experiments/0166-recordings-of-the-real-engines.md) |
| A command such as `auth list` starts the background service, which stays. With `--standalone` it has a server of its own, which ends with it and loads the plugins and MCP servers of the settings. | [Experiment 131](../experiments/0131-what-opencode-says-about-itself.md) |
| It looks for skills in the folders above the project too, past the root of the repository | [Experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) |

## Settings that it calls experimental

Read on 1 January 2027 in the source of the tag `v2.6.6`.

- `experimental.todo: true` gives the model the tool `todowrite`, which takes the whole list each time, with `content` and `status` of each entry: `pending`, `in_progress`, `completed` or `cancelled` ([`todo.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/tool/plugin/todo.ts)). It asks for the permission `todowrite` like other tools.
- `OPENCODE_FLAGS=todo` switches the same on. It is a list with commas, a name with `-` before it switches one off, and the variable wins over every settings file ([`resolve.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/flag/resolve.ts)). `all` leaves `todo` out ([`flag.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/schema/src/config/flag.ts)).
- **All experimental settings are read from one source,** the highest that has `experimental` at all, and the content of `OPENCODE_CONFIG_CONTENT` is above the files of a project ([`config.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/config.ts)). So an `experimental` block there takes the place of the person's own.
- Over ACP, the call of a tool has its `name` when it begins, its input while it runs, and at its end only its id and its outcome ([`tool.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/acp/tool.ts)).
- **The sources, from the lowest:** those of integrations and of `.well-known`, the global folder, the file of `OPENCODE_CONFIG`, the files of the project and its `.opencode` folders, `OPENCODE_CONFIG_CONTENT`, and the managed ones of the computer. A later one wins ([`config.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/config.ts), [`discovery.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/config/discovery.ts)). So nothing that another program can give its process ranks below the person's global file: `OPENCODE_CONFIG` ranks above it, and `OPENCODE_CONFIG_DIR` takes the place of its folder.
- **A client of `opencode acp` can't ask what counts.** It starts a server of its own, with a password that only the two have ([`standalone.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/services/standalone.ts)), and over ACP it adds only `_session/steering` ([`agent.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/acp/agent.ts)). Even that server's `GET /api/experimental/flag` leaves `todo` out: it names only the flags that a client acts on ([`flag.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/server/src/handlers/flag.ts)).
- **Run on 2 January 2027:** `OPENCODE_FLAGS=todo` gives the model `todowrite` in a session over ACP, and it wins over `experimental.todo: false` in the `opencode.json` of the project ([experiment 166](../experiments/0166-recordings-of-the-real-engines.md)).

## Titles of sessions

Read on 31 December 2026 in the source of the tag `v2.6.6`, and not tried.

- A new session is stored without a title. A model makes one from the first message, at most 100 characters, and ACP sends it with `session_info_update` when the session is renamed ([`title.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/session/title.ts), [`sessions.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/acp/sessions.ts)).
- Where a title is missing, `session/list` gives `New session - ` or `Child session - ` and the date, and older sessions can have that stored ([`session-title-fallback.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/util/src/session-title-fallback.ts)). It says nothing, so Flab passes it over.
- A fork gets the title of its parent with ` (fork #1)`, counted up from there, and none if the parent has none ([`projector.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/core/src/session/projector.ts)). A child session has no form of its own. So a fork of one that has a stored fallback is `New session - <date> (fork #1)`, which Flab passes over too.

## Plugins

A package can extend the server, the terminal, the desktop app or offer its own calls.

- Server plugins register tools, commands, agents, MCP servers and providers. No sandbox is described for them.
- Desktop plugins declare capabilities such as process, network and secrets. The user approves them, and the approval is tied to a SHA-256 of the files. We want the same for [named commands](../decisions/0016-named-commands.md).
- The web version doesn't load third-party plugins.

## Sources

[Docs](https://opencode.ai/docs/) · [server](https://opencode.ai/docs/server) · [web](https://opencode.ai/docs/cli/web) · [plugins](https://opencode.ai/docs/build/plugins), for the [server](https://opencode.ai/docs/build/plugins/server) and the [desktop app](https://opencode.ai/docs/build/plugins/gui) · [client](https://opencode.ai/docs/build/client) · [repository](https://github.com/anomalyco/opencode), MIT licence
