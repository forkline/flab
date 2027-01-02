# Does Claude Code give a title for a session?

2 January 2027

## Question

A conversation with Claude Code was called by the first words of its first message, so rows of the list couldn't be told apart. Does `claude` itself give a title in the stream-JSON way that Flab's adapter drives it, without a second program?

## Setup

- Claude Code 2.1.358, started with the arguments of the adapter, each time with a temporary home folder and a small server on this machine that answers as the model. A proxy that leads nowhere kept it from other hosts.
- Three runs: with a made-up API key, with the same and non-essential traffic allowed, and with a made-up `CLAUDE_CODE_OAUTH_TOKEN` and a title request that the server refused with a 429.
- After the first answer, the control request `generate_session_title` with `description` (the first message, in German) and `persist`.

## Result

- **It answers with `{"title": "…"}`.** For that it makes one request without tools, which asks for JSON with a `title`. Its instructions want a noun phrase of two to five words, in sentence case, in the language of the session.
- **The request went to the session's model,** not to a small one, with the session's effort.
- **`persist: true` writes an `ai-title` line** into Claude Code's own record of the session. `persist: false` writes nothing.
- **It gives none by itself** in this way of running: without the control request there was no title request and no `ai-title`, also with non-essential traffic allowed.
- **A refused request gives `{"title": null}`,** as a success, after a `rate_limit_event` that says `rejected`.
- **`description` is required.** Without it the answer is an error.

**Not tried:** a real model, so neither how good the titles are nor how long they take, and whether a message that is sent while the title is made has to wait for it.

## What follows

Flab's adapter asks `claude` for the title of a new conversation once, after the first answer, and doesn't ask a model itself ([0061](../decisions/0061-a-conversation.md#its-title)).

## Repeat it

Answer `/v1/messages` on 127.0.0.1 with a fixed text, and with `{"title": "…"}` where the request asks for that form. Start `claude -p --input-format stream-json --output-format stream-json --verbose --session-id <uuid>` with `ANTHROPIC_BASE_URL` there and a temporary `CLAUDE_CONFIG_DIR`. Send `initialize`, a message, and after its `result` the control request `{"subtype": "generate_session_title", "description": "…", "persist": true}`. End it by closing its input.
