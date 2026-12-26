# 69. What do composed messages, `/name` with cards, `blocked_path` and `/clear` do in a real Claude Code?

25 December 2026 · Claude Code 2.1.358 with Claude Haiku, Linux · For [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)

## Question

Lab protects against the words of strangers with `client_composed` and with backticks around a `/name`. Does that hold? And what do some things do that were built from the documentation?

## Setup

A made-up repository with a skill that only a person may start (`disable-model-invocation`), a skill that reads what was added, a file for `@path`, hooks that only create a file, an `.mcp.json`, and a link that leads out of the folder. Lab with a temporary home and data folder. A small program between the adapter and `claude` added `--model haiku --setting-sources project,local --strict-mcp-config --max-turns 4`, switched off the tools that reach other sessions or the cloud, and kept what went over the streams.

For composed messages the program spoke to `claude` directly, in the form in which the adapter writes them, so that a `/name` without backticks could be tried too. The rest went through Lab's page and `lab talk`. What a skill and an `@path` put into the context was read from the session's own file, not from the model's words. 12 model requests, about $0.01 at list price.

## Result

| Tried | What happened |
| --- | --- |
| Composed, `/probe @note.txt` at the start | The skill didn't run and the file wasn't put in. |
| The same, typed | The skill ran and the file was put in. So the test can see both. |
| Composed, ``Run the skill `/probe` `` | The model called the Skill tool and was refused because of `disable-model-invocation`: the name in backticks gave no leave. |
| Typed `/cards @note.txt` with a card | The skill ran. Its arguments were the text and the `# Lab: ...` line with the card's number, and nothing of the card. The agent called `read_along` and answered with the word on the card. The `@note.txt` in these arguments was not put in. |
| Hooks of the repository | `SessionStart`, `UserPromptSubmit` and, from `settings.local.json`, `Stop` ran without a question, and a variable of `env` reached a hook. All were in the list that the page showed before. |
| `blocked_path` | It came for a `Read` and for `cat` of a path through a link that leads out. It was **where the link leads**, not the path as written. The input had the written path. |
| "In this conversation" for that | Not offered for `Read`: Lab sees the link in the input. **Offered for `cat`**: Lab doesn't read the text of a command, and the path that Claude Code named has no link. |
| `/clear` | `claude` went on under **a new session id**, in the same folder, and ran `SessionStart` again. The next start of the adapter resumed the old id, and the model knew again what had been cleared. |
| `/cd` | "/cd isn't available in this environment." |
| `cd sub`, then `pwd`, in the agent's shell | `pwd` said the session's folder, so the `cd` didn't last. Neither was asked about. |

## What follows

- The adapter no longer passes `/clear`, `/reset` or `/new` on, and says to begin a new conversation. This was tried with the scripted program only.
- Claude Code names one path, so of a command with two, only one can be compared, and the same text can lead elsewhere the next time. A command that asks about a path is therefore asked for every time, unless it says nothing but that path, in full and with no link on the way. This was tried with the scripted program only. [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#what-building-it-settled) says this now.

## Not tested

A composed `/name` without backticks in the middle of a message, so it isn't shown that the backticks are what withholds the leave. The repository's `.mcp.json`, which `--strict-mcp-config` leaves out ([experiment 67](0067-the-adapter-with-a-real-claude-code.md) saw one start without a question). `/compact`. `/reset` and `/new`, taken from the documentation as other names of `/clear`. A link that leads elsewhere after a yes. A person's own settings and hooks.

## Repeat it

Name `lab claude-acp --claude <program>` as an engine, with a program that adds the options above and passes both streams through. Read the session's file for what a skill or an `@path` put in.
