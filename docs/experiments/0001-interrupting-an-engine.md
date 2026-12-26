# 1. Does work survive when an engine is interrupted?

23 December 2026 · OpenCode 2.6.6 on Linux · Led to [0007](../decisions/0007-acp-for-engines.md), [0008](../decisions/0008-one-runner-per-run.md) and [0012](../decisions/0012-record-before-acting.md)

## Question

Lab has to survive restarts. If the process that talks to an agent disappears while the agent runs a command, what happens to the command and to the conversation?

## Setup

A small fake model tells the agent to run `sleep 10; echo ok > proof.txt`. Once the command is running, we interrupt something, wait more than 10 seconds and check whether `proof.txt` exists. Then we reconnect. Each case has its own home, data and project folders.

A first attempt with a free hosted model failed: its quota ran out, so the command never started. That's why the test uses a fake model.

## Result

| What happened | Command | Conversation |
| --- | --- | --- |
| HTTP client left, `opencode serve` kept running | Finished | Saved, outcome `succeeded` |
| `opencode serve` was stopped | Lost | Saved, with no outcome |
| The `opencode acp` process was stopped | Lost | Saved. `session/load` replayed it and it could continue. |
| The ACP connection closed, as when the client dies | Lost: the agent exited with code 0 | Saved. It could be loaded and continued. |

- After a reload, the interrupted command was reported once as failed and once as still in progress.
- Asked whether the command had finished, a real model answered correctly that it had been interrupted.

## What follows

- The process holding the agent must not be the core. Each run gets its own runner.
- An engine's history isn't proof. Lab keeps its own record.
- A conversation can continue after an interruption. A command can't.

**Not tested:** other engines, and work that an agent started in the background.

## Repeat it

The two cases that stop a process belong in a disposable container. The case where the connection closes is safe anywhere: start `opencode acp`, send a prompt through the fake model in `crates/lab-fake-model`, and close its stdin.
