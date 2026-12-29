# Security

**Decided on 29 December 2026.** What isn't built yet says so. How each part works is in the records that it links to.

## In one sentence

**Flab is a layer on top of the engines that you use and configure yourself, on your own computer. It doesn't second-guess them, and it doesn't ask what they wouldn't ask.** What it adds, such as tools that an agent wrote and extensions of strangers, it holds with walls that you don't notice.

## Walls before questions

**More questions don't make anything safer.** Who is asked all the time says yes without reading. So a question is the last means and not the first.

1. **If a wall can hold it, there is no question.** A tool has no files and no network, so it can open at once.
2. **Flab never asks more than the engine would in its own terminal.** What an agent may do is set in OpenCode or Claude Code, and Flab goes by that.
3. **One yes covers what belongs together:** a whole extension, or all commands of the tools that a conversation makes.
4. **A yes lasts.** A change that you or your agent made isn't asked again.
5. **What can be undone is done at once,** with a way back.
6. **No warnings about what you chose.** Where a conversation works is shown, and not in the colour of danger.
7. **Before a new question is added:** what does it stop that the engine couldn't do anyway? If nothing, it isn't added.

## What is still asked

| | When | Why |
| --- | --- | --- |
| **An extension of somebody else** | Once when you add it, and when an update can do more | It is code of a stranger that gets your account |
| **A branch or a pull request of a stranger** | Before it runs | The same |
| **The first command of a tool that an agent makes** | Once for the conversation | The tool runs it by itself, and later without the agent |
| **What can't be undone** | When it is done, such as cancelling a run or deleting | There is no way back |
| **What the engine asks** | When it asks | You set it up like that |

**Not built yet:** today Flab asks more often than this. Bringing it down to this table is the next piece of work.

## The walls

| | Between | What holds it | Where it ends |
| --- | --- | --- | --- |
| 1 | **A tool and everything else** | A frame of its own without files, network or commands. It gets from Flab only what it declared ([0014](decisions/0014-isolated-tools.md)). | Fully offline only in Chromium 152 or later and in Flab's own window |
| 2 | **A value from a tool and a command** | It stays one word and never reaches a shell ([0016](decisions/0016-named-commands.md)) | The command itself isn't locked in |
| 3 | **The code of an extension without a page, and your computer** | A process without files, network and environment, locked before it sees the code ([0075](decisions/0075-where-typescript-runs.md)) | Its commands and programs aren't locked in |
| 4 | **Other web pages and users, and Flab** | It listens only on this computer, checks `Host` and `Origin`, and asks for a key ([0027](decisions/0027-signing-in-a-page.md)) | Whoever has your account has Flab |
| 5 | **Your tokens and the code of a connector** | Flab adds the token to the request, and locked code never sees it ([0070](decisions/0070-providers-and-connections.md#tokens)) | A program can read the file as you can. What a command prints is recorded as it is. |

A way around a wall that was found is closed, and becomes a test. That holds up a release if it lets something run, send, change or read what it shouldn't. A tool of your own that is only slow doesn't.

## What is trusted

- **Engines, and the commands that you allowed.** They run with your account and can do what you can. A private copy keeps an engine's work apart from yours, and isn't protection ([experiment 4](experiments/0004-writes-outside-the-copy.md)). An engine can also be talked into something by a text that it reads. How much it may do alone is set in the engine, and who wants more can start it in a container.
- **Your Flab repository and your products.** What they name runs, also after a pull, as when you run the tests yourself.
- **Every program with your account.** It can read Flab's data and act as you. That Flab writes down which way something came helps you to understand it later, and stops nobody.

## See also

[Architecture](architecture.md#trust) · [Extending Flab](extensions.md) · [Decisions](decisions/README.md)
