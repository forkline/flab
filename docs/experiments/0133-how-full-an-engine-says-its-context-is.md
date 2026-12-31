# 133. How full does an engine say its context is, and what does it say its commands do?

31 December 2026 · Claude Code 2.1.358 and OpenCode 2.6.6, a scripted model, and one prompt with a real account, Linux · For [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md) and [0061](../decisions/0061-a-conversation.md)

## Question

Which numbers can Flab show for the context of each engine, when do they come, and can any of them be wrong? What does each say its commands do?

## Setup

- `claude -p` with the options of `crates/flab-claude`, and `opencode acp`, each with a small client written by hand.
- A small scripted server for `/v1/messages` and for OpenAI's form. It said 2,000 tokens of input, 30,000 read from the cache and 500 of output to Claude Code, and 2,000 of input and 500 of output to OpenCode.
- Each program of these ran in a container of bubblewrap with a home folder and process space of its own and no network.
- With a real account: one short prompt to Haiku in an empty folder, without tools and settings, and with `--no-session-persistence`.

## Result

### Claude Code

`get_context_usage` with `"detail": "summary"` answered in 4 to 19 ms and sent nothing to the model. Its `totalTokens` after a turn was the input of the latest request, with what came from the cache and without the output. Before the first turn it counts what a session begins with.

**The window in a turn's `result` can be larger than the session's:**

| Scripted model, default model and Haiku | `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC` not set | `=1` |
| --- | --- | --- |
| `modelUsage.contextWindow` | 1,000,000 | 1,000,000 |
| `maxTokens` before the first turn | 1,000,000 | 1,000,000 |
| `maxTokens` after it | 1,000,000 | **400,000** |
| Summarizes at (`autoCompactThreshold`) | 967,000 | 367,000 |

[Record 97](0097-what-claude-code-can-do-beyond-a-turn.md#what-it-tells) saw 400,000 without the variable too. So nothing but `get_context_usage` after a turn says what a session has.

With the real account, as Flab starts it, both said 1,000,000 for Haiku, and `totalTokens` was 3,982.

- After `/compact`, the turn streamed no message with token counts. `get_context_usage` said about 19,000 tokens where it had said 32,000.
- Sent together with the next message, the request didn't hold the turn up.
- A request that it doesn't know is answered with an error, `Unsupported control request subtype`.

**Commands:** 46 in the answer to `initialize`, with one of the project. Each had a `description`, the longest of 1,436 characters. That of a project's command ends with " (project)".

### OpenCode

| Tried | `usage_update`, after the turn |
| --- | --- |
| A model with a context of 100,000 in its settings | `used` 2,500, `size` 100,000 |
| A model without one | `size` **200,000**, which nobody had told it. Nothing marks it as made up. |
| `/compact` | **None.** `_meta["opencode/compaction"]` says `started`, then `completed`, or `failed` with the reason. The next turn sends one again. |

**Commands:** 8, each with a `name` and a `description`, the longest of 455 characters.

## What follows

- Flab keeps `used` and `size` as the engine said them last, and reads a size of 0 as unknown.
- For Claude Code the adapter asks `get_context_usage` after each `result`, and passes on no window of a `result`. It marks what it says, so that the size in older records isn't taken.
- After a summary of OpenCode that went through, Flab drops what was said before until OpenCode says it again. When Flab announces `session.compaction` ([H7](../plans/workspace-and-harnesses.md#the-parts)), OpenCode says it in another way, and this has to move with it.
- For a model of your own without a size, OpenCode says 200,000. A model can have exactly that, so Flab gives this one size with `size_unsure: true`, and nothing is to be warned from it. The size in OpenCode's settings repairs any other.
- A description keeps its beginning, up to 500 characters. A name is never cut.

## Not tested

A summary that an engine makes by itself. A real model with OpenCode. Sonnet and Opus with a real account. Other versions, macOS.

## Repeat it

Start `claude` with the options in `crates/flab-claude/src/lib.rs`, `ANTHROPIC_BASE_URL=http://127.0.0.1:<port>`, `ANTHROPIC_API_KEY=x` and a temporary `HOME`. Send `initialize`, a message, and after its `result` `{"type":"control_request","request_id":"2","request":{"subtype":"get_context_usage","detail":"summary"}}`. For OpenCode, start `opencode acp` with temporary `HOME` and `XDG_*` folders outside of your home folder, and a model as in `crates/flab-fake-model`, once with `limit` and once without. Send `initialize`, `session/new`, a prompt and `/compact`. The scripted model has to answer the request for a summary with the headings that the request names, or the summary fails.
