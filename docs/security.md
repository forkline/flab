# Security

**Draft of 29 December 2026, to be agreed.** What is built is written as built. [What is still open](#to-be-agreed) has a proposal for each point.

This page says what Flab protects, from whom, and where that ends. How each part works is in the records that it links to.

## In one sentence

**Flab protects you from what you didn't choose to run,** such as a tool that an agent wrote, an extension from a stranger, or a web page that you visit. **It doesn't protect you from a program that you chose to run with your account,** such as an engine or a command that you allowed.

## What is protected

1. **Your computer:** your files, your programs and what they can do.
2. **What you can reach:** your sign-ins, tokens, clusters and your network at home.
3. **Your work:** tickets, conversations, runs and code, and that none of it is sent anywhere without you.
4. **Your word:** a yes, an answer or a commit is yours, and nobody can give it in your place.
5. **That you can work:** Flab answers, and what is stuck can be closed.

## Who is trusted

| | Trusted | Why |
| --- | --- | --- |
| You, on Flab's page | Yes | Only there can something be allowed |
| Flab's core and page | Yes | They hold the boundaries |
| An engine, such as OpenCode or Claude Code | **Yes, like any program of yours** | It runs with your account. Flab adds no sandbox. |
| A command that you allowed | **Yes, as you saw it** | It can do whatever you can. If it changes, Flab asks again. |
| A program with Flab's token | Like you, but it can't allow anything | It can read your files already |
| A tool or an extension, also one from an agent | **No** | Nobody may have read its code |
| What a model writes | **No** | It can have been talked into it |
| Text from outside: tickets, web pages, files, what a command prints | **No** | Anybody can have written it |
| Other web pages, and other users of the computer | **No** | They have nothing to do with Flab |

## The boundaries

| | Between | What holds it | Where it ends |
| --- | --- | --- | --- |
| 1 | **A tool and everything else** | A frame of its own without files, network or commands. It asks Flab, and gets only what it declared ([0014](decisions/0014-isolated-tools.md)). | Fully offline only in Chromium 152 or later and in Flab's own window. Elsewhere the page says so. |
| 2 | **A tool and a command** | You allow exactly this command with its files. A value from a tool stays one word and never reaches a shell ([0016](decisions/0016-named-commands.md)). | What you allowed isn't locked in |
| 3 | **An extension and your computer** | A process without files, network and environment, locked before it sees the code. Flab makes its requests, only to the servers that it names ([0075](decisions/0075-where-typescript-runs.md)). | A program that it `runs` counts like a command |
| 4 | **An agent and Flab** | An agent can't allow, answer in your name, write to a conversation or keep a tool ([0031](decisions/0031-operations-for-agents.md)). | It stops mistakes, not an engine that means harm: that one can read your files, and Flab's token is one of them |
| 5 | **An engine and your files** | A private copy, unless you choose your folder. A request of the engine waits for you ([0055](decisions/0055-where-a-conversation-works.md)). | **It isn't protection.** An engine can write elsewhere without asking ([experiment 4](experiments/0004-writes-outside-the-copy.md)) |
| 6 | **Other web pages and users, and Flab** | It listens only on this computer, checks `Host` and `Origin`, and asks for a key ([0027](decisions/0027-signing-in-a-page.md)) | Whoever has your account has Flab |
| 7 | **Your secrets and everybody** | Flab keeps none. It reads a token from your file, adds it to the request, and never shows or records it ([0070](decisions/0070-providers-and-connections.md#tokens)). | A command and an engine can read the file as you can |

## Rules for everything that is built

1. **What nobody decided is refused.** A new request of a tool does nothing until there is a rule for it.
2. **A yes is for what was seen:** the whole command, the whole address, these values. If they change, it is a new question.
3. **Only you can say yes, on Flab's page, with a press that was meant for it.** A tool can't cover Flab's question or press it. It can draw one that looks the same inside its own frame, and a press there allows nothing.
4. **What can't be undone, or leaves the computer, is asked first.** What does no harm isn't asked, since people stop reading questions that come all the time.
5. **What can repeat has a limit.**
6. **If a protection is missing, Flab says so** or doesn't start. It never goes on quietly.
7. **A way around a boundary that was found becomes a test,** in the same change that closes it.
8. **A change of a boundary changes this page,** and somebody who didn't build it tries to get around it before it is merged.

## What Flab doesn't protect you from

- **An engine or an allowed command that means harm,** or an engine that a text talked into it. This is the largest risk that is left. Who needs more can start the engine in a container.
- **What you send to a model.** It goes to the provider that you chose.
- **Somebody who has your account or your computer.**
- **A hole in the browser, in Linux or in WebKit.**
- **A tool that shows something wrong.** It can't do anything, but it can lie about what it shows.

## To be agreed

| | Question | Proposal |
| --- | --- | --- |
| A | **Does Flab lock engines in?** | Not before 0.1.0, and Flab says it plainly where you choose an engine. After it, a locked place as a choice. "Ask an agent" gets [a place with Flab's operations only](decisions/0055-where-a-conversation-works.md#only-flab). |
| B | **What stops a merge or a release?** | Running, sending, changing or reading something across a boundary without a yes: always. A tool that only slows Flab down: if you can't get out of it, or it comes back after a reload. Everything else is written down and fixed later. |
| C | **Browsers that can't keep a tool offline?** | They stay supported with a warning. A tool that you didn't keep asks there before it sees your work. |
| D | **Flab from another device?** | No, until it has a design of its own with a review. There is no setting that opens the port. |
| E | **A yes for a whole conversation?** | Only [as it was accepted](decisions/0016-named-commands.md#once-for-a-conversation): for commands of tools that this conversation makes, never offered first, shown while it holds, and over as soon as words of others come in. |
| F | **How does somebody report a hole?** | With GitHub's private reports, and a short `SECURITY.md` that leads there. Only the newest version is fixed. |

## See also

[Architecture](architecture.md#trust) · [Extending Flab](extensions.md) · [Decisions](decisions/README.md)
