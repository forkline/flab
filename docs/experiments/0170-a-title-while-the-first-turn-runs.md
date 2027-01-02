# Can the title be asked for while the first turn runs?

2 January 2027

## Question

The adapter asked `claude` for the title after the first answer ([experiment 168](0168-a-title-from-claude-code.md)), so a conversation had none for as long as it worked first, which is when several stand side by side in the list. The request needs only the first message. Does `claude` take it during a turn, does it slow the answer, and does it get into the history?

## Setup

- Claude Code 2.1.358 with Haiku, started with the arguments of the adapter, without its MCP server. Each session with a temporary home folder, configuration folder and empty repository. A subscription sign-in, given as `CLAUDE_CODE_OAUTH_TOKEN`, and `--strict-mcp-config`.
- The control request `generate_session_title` with `persist`, written right behind the first message.
- Six messages in all: the request with the first message in three sessions, one of them with "Stop" at the first words, and none in two. In one session a second message asked the model to quote all that it had been told before.
- The same once with a small server on this machine that answers as the model, to see the requests that go out.

## Result

- **It takes it during a turn.** The title came 0.70, 0.71 and 0.89 s after the message, before or with the first words of the answer, which took 1.0 to 4.3 s in all.
- **The answer isn't noticeably slower.** The first words came after 0.90, 1.04 and 1.17 s with the request, and after 0.91 and 1.02 s without. A whole answer of about 250 words took 4.30 and 4.32 s with it, and 4.25 and 4.81 s without. The lengths differ from one answer to the next.
- **It isn't in the history.** The model quoted only the first message. The record of the session has an `ai-title` line and no message of its own for the request, and the next request to the model has nothing of it.
- **It is a request of its own** to the session's model, without tools, sent beside the one of the turn.
- **"Stop" doesn't take the title back.** It came, and the turn ended as `aborted_streaming`.

**Not tried:** more than these runs, another model, a message while a tool runs or while `claude` waits for a yes, a limit of the account that a real title request meets.

## What follows

Flab's adapter asks with the first message ([0061](../decisions/0061-a-conversation.md#its-title)). If none comes, as at a limit of the account, it asks once more after an answer.

## Repeat it

Start `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages --permission-prompt-tool stdio --model haiku --strict-mcp-config --session-id <uuid>` with a temporary `HOME` and `CLAUDE_CONFIG_DIR`, signed in. Send `initialize`, then a message, and at once `{"subtype": "generate_session_title", "description": "…", "persist": true}` as a control request. Note when `control_response` and the first `content_block_delta` come. End it by closing its input.
