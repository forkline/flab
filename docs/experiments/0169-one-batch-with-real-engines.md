# Do stopping one agent, titles, going back and added messages hold with real engines?

2 January 2027 · Claude Code 2.1.358 with Haiku, OpenCode 2.6.6 with a free model, `flab serve` asked over its HTTP API, Linux · For [a conversation](../decisions/0061-a-conversation.md)

## Question

They were built against scripted and recorded engines. Does the model behind a real one behave as they expect?

## Setup

A debug build with a temporary data folder, a made-up repository and a private copy for each conversation. Claude Code with a subscription sign-in and a small program between the adapter and `claude`, as in [experiment 67](0067-the-adapter-with-a-real-claude-code.md): it kept the person's settings, hooks and servers out, chose Haiku for the session and its subagents, and noted when which line went by. Ten messages to Claude Code, 19 model requests and the title requests, $0.05 at list price. One message to OpenCode.

## Result

**Claude Code**

| Tried | What happened |
| --- | --- |
| Two agents in the foreground, one stopped | It was stopped 0.2 s after the request. The other one worked on and gave its word. The main agent said which one was stopped, gave the other's word, and started no new one. |
| Two agents in the background, one stopped, after the main agent's turn had ended | The main agent began a turn by itself: one was stopped, the other still runs. It reported that one when it ended. |
| A message added to the running turn | Read in that turn, and the answer did what it asked. |
| The title | There 0.6 s after the first answer: "Notes.txt file creation", "Parallel sleep agents alpha beta". Short, and enough to tell rows apart. |
| A message sent 0.15 s after the first answer, while the title was made | Its answer began 0.63 s later, against 0.67 s in the first turn, and 0.2 s after the title came. It didn't wait noticeably. |
| Going back to before a message | The file was as before it, after 0.7 s. Asked then, the model knew nothing of the code word that the message had told it, and remembered writing the earlier content. |
| Undo | The file was back, and the model knew the code word and what it had written last. |
| Going on aside from before the message | A copy with the file as before it, while the first conversation's file stayed. The model didn't know the code word. |

**OpenCode**

The first message wrote its file and started two subagents. Both failed 0.2 s later at the limit of the free models, and Flab showed the limit with the time when it ends. The title came 3.4 s after the message, during the turn: "Parallel subagents for notes.txt".

**Not tried:** with a real model behind OpenCode, stopping one agent, an added message, and going back or aside. More than one run of each, other models, a long history, macOS.

## What follows

Nothing to change.

## Repeat it

Start `flab serve` with a temporary `FLAB_DATA_DIR`, `models` of `claude` set to `haiku`, and `FLAB_CLAUDE` at a program that runs `claude` with `--setting-sources project,local --strict-mcp-config`. Sign in with the code of `flab open`, then use `POST /api/conversations` and its `messages` (with `add` while a turn runs), `stop-agent`, `back`, `back/undo` and `aside`. For agents that can be stopped in time, let each run a command that sleeps for a minute. [AGENTS.md](../../AGENTS.md) applies: nothing here stops a process that it didn't start.
