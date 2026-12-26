# Model Context Protocol

Read on 23 December 2026 · Led to [0031](../decisions/0031-operations-for-agents.md) · Tested in [14](../experiments/0014-lab-as-an-mcp-server.md)

## What it means for Lab

- MCP gives an agent tools. Lab offers its operations that way, and [ACP](acp.md) tells the engine how to start the server.
- The current version is **2026-07-28**. It is very different from the ones before, and engines are in between. A server has to speak both.
- Over stdin and stdout there is no sign-in. Whoever starts the server decides what it may do, so Lab passes a key.

## What changed in 2026-07-28

| | Up to 2025-11-25 | 2026-07-28 |
| --- | --- | --- |
| Start | `initialize`, then `notifications/initialized` | No handshake. Each request carries the version and what the client can do, in `_meta`. |
| What a server offers | In the answer to `initialize` | `server/discover`, which every server must have. A client can use it to find out whether a server over stdin is a new one. |
| Results | | Have a `resultType`, `complete` or `input_required`. Lists also say how long they can be kept. |
| Asking the user | The server sends `elicitation/create` | The result is `input_required`, and the client calls again with the answer |
| Long work | Experimental, in the protocol | An extension. The client asks for the state. |

## For a server

- Mistakes that an agent can correct are results with `isError`, so that the model sees them. An unknown tool is a protocol error.
- `tools/list` should always have the same order, which helps to keep prompts in the cache.
- `readOnlyHint` and the other annotations are only hints. A client shouldn't trust them.
- What it offers may depend on who asks.

## For approvals, later

An operation that needs a person has two ways: answer `input_required` and be called again, or return at once and let the agent ask for the result. The first depends on the engine, which has to show the question. In Lab a person answers in Lab, so the second fits better. **This is our conclusion, and we haven't tried it.**

## The Rust library

`rmcp` is the official one, Apache 2.0. We use 3.17.0, from 22 December 2026, with only its server and stdin and stdout. It answers both kinds of clients without code of ours. It changes quickly: three releases in eight days.

## Sources

[Changes](https://modelcontextprotocol.io/specification/2026-07-28/changelog) · [versions](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning) · [discovery](https://modelcontextprotocol.io/specification/2026-07-28/server/discover) · [stdin and stdout](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio) · [tools](https://modelcontextprotocol.io/specification/2026-07-28/server/tools) · [rmcp](https://github.com/modelcontextprotocol/rust-sdk)

Not read: resources, prompts, HTTP, authorization, and the pages of the tasks extension.
