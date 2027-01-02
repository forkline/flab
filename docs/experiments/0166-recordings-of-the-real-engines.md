# Recordings of the real engines

2 January 2027

## Question

Can both engines be recorded with a model that we script, without an account, and can the recording be played again through Flab, so that a person sees the same? And do they say a summary, a limit and a list of tasks as the documents have it?

## Setup

- OpenCode 2.6.6 and Claude Code 2.1.358, each with a temporary home folder and `flab-fake-model`, as the [tests of the harnesses](../../crates/flab/tests/harnesses/main.rs) start them. Claude Code got a made-up `CLAUDE_CODE_OAUTH_TOKEN` for the limit.
- A small program, `tape`, stood between Flab and the engine, and kept every line of both sides in the order in which it passed.
- One conversation for each engine had a tool call, an approval, a question, a list of tasks, a picture, another model and mode, `/compact` and "Stop". A second one ran into a limit.

## Result

**All four play again and show the same.** Together they have 190 kB. What is compared are the entries of the conversation and what Flab says about it, not the bytes.

To play one, the tape waits at each point for the same kind of message from Flab, and puts Flab's ids and folder in the places of the recorded ones. It also asks Flab's MCP server for its tools, as the engine did, because Flab waits for that.

**What the programs did that the documents didn't say:**

- **OpenCode's list of tasks is there with `OPENCODE_FLAGS=todo`,** also where the project's `opencode.json` has `experimental.todo: false`. Until now this was [read in the source](../research/opencode.md#settings-that-it-calls-experimental) only.
- **OpenCode takes a summary only with a heading of its form,** such as `## Objective`. Without one it asks the model once more, and then says `failed`.
- **Claude Code asks for a summary twice** if the answer has no `<summary>` block.
- **Only a quota ends OpenCode's turn.** A 429 with `insufficient_quota` fails the prompt with `provider.quota` and `retryAfterMs`. A 429 for the rate alone, with `retry-after: 7200`, left the turn open: after 60 s nothing had come that ended it.

**Not tried:** a real model, a real account, a limit that a subscription really reached, and the update that OpenCode sends while it waits to try again.

## What follows

- `just record-engines` makes the recordings again. Run it after an update of an engine: a difference in what is seen is a change of the engine, and it shows in the diff of the recordings.
- The recordings play in the ordinary tests, without an engine. They notice a change of Flab's reading, not a change of an engine that isn't recorded again.
- While OpenCode waits out a rate limit, a conversation only says that it works. Whether it should say until when is open.

## Repeat it

Install both programs and run `just record-engines`. It needs no account and no network beyond this computer. The tape is [`tape.rs`](../../crates/flab/tests/recordings/tape.rs), and what is recorded is in [`scenarios.rs`](../../crates/flab/tests/recordings/scenarios.rs).
