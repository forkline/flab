# 59. Can Lab find the id of work that an agent started elsewhere?

24 December 2026 · OpenCode 2.6.6 over ACP, a fake model, a fake MCP server, Linux 6.18 · For [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)

## Question

An agent starts work elsewhere with a tool of its harness, such as `start_task` of a task service.
The map can hang that work below the agent if Lab learns its id from something that no model wrote.
Does what OpenCode reports have it? And can the id travel the other way, from the agent to the task?

## Setup

A small ACP client with OpenCode's option for subagents, the real OpenCode with a temporary home
folder, and a model that follows a script. No network: only the fake model was reachable. One
OpenCode at a time.

- A fake MCP server over stdin and stdout with `start_task`, `list_tasks`, `get_task` and
  `get_task_result`. It wrote down every call, with `_meta`, and what it answered. It was set up in
  OpenCode's configuration, as a person would do it.
- A fake command line, `forkline task start --json`, that prints a task id.
- A plugin in OpenCode that wrote down what OpenCode's hooks `execute.before` and `execute.after`
  of a tool get.
- The cases ran as OpenCode is by default (code mode), and most MCP cases also with
  `"codemode": false` on the server. They ran twice with the same result, the start after loading
  once.

## Result

### What arrives over ACP

A call arrives as `tool_call` with `name`, `title` and `toolCallId`, then as `tool_call_update` with
`rawInput`, and at the end as `tool_call_update` with `content` and `rawOutput`. The last one has no
name, so only `toolCallId` ties them. There is no field for the MCP server.

| | Code mode, the default | `codemode: false` | Shell |
| --- | --- | --- | --- |
| `name` | `execute` | `forkline_start_task` | `shell` |
| `rawInput` | The model's script | The arguments | The command |
| `content` | **What the script returns** | The server's text | What the command prints |
| `rawOutput` | `metadata.toolCalls`: name, state and input of each call. **No results.** | Only `metadata`, or `error` | `metadata` with `exit` |

So with code mode the id is there only if the model returns it:

| The script | Is the id in what Lab gets? |
| --- | --- |
| Returns the result of the call | Yes, as the server sent it |
| Returns `"ok"` | No |
| Returns a text with another id | Only the made-up one |
| Starts two tasks and returns the first | Only the first. `toolCalls` shows two starts. |
| Catches a failed start, returns "all fine" | No. `toolCalls` says `error`. |
| Fails after a start | No. The error lists the calls that ran, with their input. |

Lab can't tell these apart. A returned result and a text that the model put together look the same.

### Subagents

The calls of a subagent and of its subagent arrive as `opencode/session/child_update`, with the id
and the parent of that agent, in the same form as above. So **Lab knows which agent made a call**.
The MCP server is told too: every call has `_meta["ai.opencode/sessionID"]`, the session of the
agent that made it, also from inside a script. A plugin's hooks get it as well.

### Shell

The command is in `rawInput`, its output in `content`. The id is there if the command prints it, and
it can print anything: `echo` with an invented id looks like a real start. With
`f=forkline; $f task start --json >result.json` there is neither the word nor the id. A command that
prints an id and then exits with 3 is `completed`, with `exit: 3`.

### Telling a start from reading

With the name of an MCP tool, yes: `forkline_start_task` and `forkline_list_tasks`, or in
`toolCalls` `forkline.start_task` and `forkline.list_tasks`. The prefix is the name that the person
gave the server in OpenCode's configuration. A shell command can only be read as text, which isn't
reliable.

### Long, failed, queued, loaded

| Case | Over ACP and in `session export` |
| --- | --- |
| A queued task, HTTP 202 | The id is there as for 201. Only a field of the server says which it was. |
| A long result of about 130,000 characters, id at the start | There. OpenCode cuts to about 50,000 and keeps the start and the end. |
| The same, id in the middle | **Gone.** `rawOutput.metadata` has `truncated`. A file of OpenCode on this computer has the whole output. |
| 10,000 lines from the shell | The same: the middle goes |
| A start that fails after the task was made | Direct: `failed`, with the server's words. An id only if those words have it. |
| `session/load` | The main agent's calls come again as before. **Those of subagents don't.** `session export` of the subagent's session has them. |
| A new start after loading | The server gets the same session id as before |

### Other places

- **OpenCode's record,** `opencode session export`: the same as over ACP. It doesn't keep what an
  MCP server answered inside a script.
- **A plugin's `execute.after`** gets what the server really answered, whole, for direct calls and
  for calls inside a script, with the agent's session. Not after a call that failed, beyond the
  server's error text, and not the middle of long shell output. Nothing is kept, so it has to be
  written down when it happens.
- OpenCode's own HTTP server and its events weren't tried.

### The other direction

| Way | Works | Who could get it wrong |
| --- | --- | --- |
| `_meta["ai.opencode/sessionID"]`, which OpenCode adds to every MCP call | Yes, per agent | Nobody: the model writes only the arguments. The service has to read it. |
| A plugin adds `correlation_id` to the call before it runs | Yes, direct and in a script, and it replaces what the model wrote | Another plugin. **ACP doesn't show the added argument.** |
| `OPENCODE_SESSION_ID`, which OpenCode sets in its shell, per agent | Yes, `--correlation-id "$OPENCODE_SESSION_ID"` | The model writes the command, so it can give any value |
| A variable that Lab sets for the engine | The shell and the MCP server inherit it | It names the conversation, not the agent |
| The model passes an id to `correlation_id` | A scripted model read the id from the shell and passed it on | A real model can forget it or pass another one, such as that of its subagent, which OpenCode tells it |

A session id has the form that `correlation_id` allows. OpenCode puts none into the system prompt.
Whether a real model would follow instructions from Lab to pass one wasn't tested, and a fake model
can't tell.

## What follows

**Reading outputs doesn't cover OpenCode's default.** With code mode, nothing over ACP is sure to be
what the server said.

The simplest rule that never shows something wrong:

1. **The task says where it came from,** in a field that no model writes, and it is the id of a
   session that Lab knows: the line goes below that agent. For an MCP service this is `_meta`, which
   the service would have to keep, apart from `correlation_id`.
2. **Or Lab's record has a direct call** of the start tool of that connection, `completed`, whose
   JSON has `task_id`: the line goes below the agent that made the call. This needs
   `codemode: false` for that server.
3. **Otherwise there is no line.** The task stands on its own under its connection. Lab can say that
   an agent called `start_task`, which `toolCalls` shows, but not which task came of it.

Nothing is taken from a script's return value, from shell output, from a `correlation_id` that a
model can write, or from titles and times.

For [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is): "only what a call returned counts" isn't
enough in code mode, because what `execute` returns is the model's.

## Not tested

- A real model, the real Forkline, and whether its events keep a `correlation_id` as described.
- An MCP server over HTTP, which is how a remote service is reached. `_meta` is added where the call
  is made, so it should be the same.
- `_meta["ai.opencode/sessionID"]` is OpenCode's own. Nothing promises that it stays.
- How Lab could bring a plugin into OpenCode without changing a person's configuration.
- A server given by `session/new`, other harnesses, and other versions of OpenCode.

## Repeat it

Start `opencode acp` with a temporary home folder, `_meta: {"opencode/child-session-updates": true}`,
and in `opencode.json` a fake model and a fake MCP server, once with `"codemode": false`. Let the
model call `execute` with `await tools.forkline.start_task({prompt: "x"}); return "ok"`, and search
what arrives for the server's id. Put a plugin into `plugins/` that writes down
`ctx.tool.hook("execute.after", …)`. The client and the fakes aren't in the repository. All cases
take about a minute and a half.
