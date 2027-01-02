# 166. Can Flab copy a history from before a message, with each engine, into another folder?

2 January 2027 · OpenCode 2.6.6, Claude Code 2.1.358, a scripted model, temporary home folders, Linux · For [going back and going on aside](../decisions/0061-a-conversation.md#going-back-and-going-on-aside)

## Question

Which command does what [96](0096-what-opencode-can-do-beyond-a-turn.md) and [97](0097-what-claude-code-can-do-beyond-a-turn.md) found, with the least that has to run?

**Short answer:** OpenCode does it with `opencode api --standalone`, which needs no server that stays. Claude Code does it when it starts, but keeps the copy only once it got a prompt.

## Setup

A scripted model that answers with words. Each engine in a temporary home folder of its own, with no account. Two folders with the same files stand for the conversation and its copy.

## Result

**OpenCode**

- `opencode api --standalone METHOD PATH` sends one request to a server of its own, which ends with the command. It took about 0.8 s. It ends with 1 for an error.
- `POST /api/session/{id}/fork` with `before: <message>` gives a session with what came before. `POST /api/session/{id}/move` puts it into another folder. Both work with an empty folder of settings and with the settings of the project off.
- The messages of the copy keep their times and get new ids. So Flab finds the place by the time when it sent the message.
- A fork while a turn runs works. It has the message of that turn, so the cut is before it.
- The moved copy loads over ACP in the new folder. The model gets the history, and is told that the folder changed and that this is a copy.

**Claude Code**

- `--resume <session> --fork-session --resume-session-at <message of the model> --session-id <new>` works from another folder, also for a copy of a copy. The ids of messages stay.
- A copy that gets no prompt isn't kept. So Flab asks for it with the first message.
- The id of a message of the model in what Claude Code prints (`uuid`) is what `--resume-session-at` takes.
- An unknown session or message ends it with a message that says so.

## What follows

Flab notes with each turn of Claude Code the last message of the model. For OpenCode it finds the message by its time. The exception in [0007](../decisions/0007-acp-for-engines.md) is for `opencode api --standalone`.

## Not tested

A real model. Forks of a session with subagents that still work. Two processes that write OpenCode's data at the same moment. A history that was summarised. Other versions, macOS.

## Repeat it

The checks `go_back` and `go_aside` in `crates/flab/tests/harnesses/` do it with both engines. [AGENTS.md](../../AGENTS.md) applies: nothing here stops a process that it didn't start.
