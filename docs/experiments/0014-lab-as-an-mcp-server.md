# 14. What does OpenCode do with an MCP server that Lab gives it?

23 December 2026 · OpenCode 2.6.6, `rmcp` 3.17.0, Linux

## Question

ACP lets a client pass MCP servers to a session. Does OpenCode use them, also in a session that it loads again? What does it do with a secret in the server's variables? And is the official Rust library worth its size?

## Setup

- `opencode acp` with a home folder of its own, the fake model and a client written by hand.
- A small MCP server that writes down every message, its arguments and its variables.
- The server is passed as `{name, command, args, env}`, with a random key in `env`.
- For the key: a search through all files of OpenCode, everything it sent, and the arguments of all processes. Also with `--log-level debug` and `all`, and with `--print-logs`.
- For the size: release builds of a minimal server with `rmcp`, and of the same program with only `serde_json` and `tokio`. Then Lab before and after.

## Result

**Starting it**

- It starts the server for `session/new`, and ends it by closing stdin.
- **It doesn't remember the server.** A new process that loads the session starts only what `session/load` lists.
- It first tries `server/discover` from the version of July 2026, and then falls back to `initialize` with 2025-11-25.
- The server gets all of OpenCode's variables, 131 here, plus the ones from the list.
- If the command doesn't exist, the session works anyway. There is a warning in OpenCode's log, and nothing over ACP.

**Using it**

- **The model doesn't get the operations as tools.** It gets one tool, `execute`, which runs JavaScript: `return await tools.lab.read_run({})`. The server's instructions are in the system prompt.
- Over ACP, the call is called `execute`. Which operations it used is in `rawOutput.metadata.toolCalls`.
- It doesn't ask for permission, unless it is set up to.
- **Long results lose their middle.** 490 lines of 100 bytes arrived whole, and 60 kB in one line didn't. 1,990 short lines arrived whole, and 2,100 didn't. The full text is saved in OpenCode's data folder.

**The key** wasn't in OpenCode's files, logs, messages or in any arguments. It is in the variables of the server's process, which only the same user can read.

**The library**

| | Bytes |
| --- | --- |
| Minimal server with `rmcp` | 4,685,784 |
| The same program without MCP | 1,017,304 |
| `lab` before | 15,382,088 |
| `lab` after, with everything in this change | 19,668,976 |

## What follows

- The runner passes the server both times, with a new key.
- Lab's parts are at most 30,000 bytes and 1,000 lines.
- The key goes into `env`. See [0031](../decisions/0031-operations-for-agents.md).
- `lab mcp` has to speak the new and the old protocol, so we use the library.

**Not tested:** whether a real model finds and uses the operations behind `execute`, and any other engine.

## Repeat it

`cargo test -p lab opencode` does the main part with the real OpenCode: both turns of a session, the operations, and the search for the keys in all files and arguments. For the limits on long results, let the fake model call an operation that returns more than 30,000 bytes, and look at the next request.
