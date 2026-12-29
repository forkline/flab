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
| You, on Flab's page | Yes | Only there can a command or a connection be allowed, and a tool be kept |
| Flab's core and page | Yes | They hold the boundaries |
| An engine, such as OpenCode or Claude Code | **Yes, like any program of yours** | It runs with your account. Flab adds no sandbox. |
| A command that you allowed | **Yes, as you saw it** | It can do whatever you can. If it changes, Flab asks again. |
| Any other program that runs with your account | **Yes, there is no way around it** | It can read Flab's token and its data, and sign in as you. With the token alone it can answer a run or a request of an engine, and Flab writes down that it came this way. That it can't allow a command stops mistakes, not harm. |
| Your Flab repository, and the checks of your products | **Yes, as they are in Git** | What they name runs when you start a run, also after somebody else changed it and you pulled |
| A tool or an extension, also one from an agent | **No** | Nobody may have read its code |
| What a model writes | **No** | It can have been talked into it |
| Text from outside: tickets, web pages, files, what a command prints | **No** | Anybody can have written it |
| Other web pages, and other users of the computer | **No** | They have nothing to do with Flab |

## The boundaries

| | Between | What holds it | Where it ends |
| --- | --- | --- | --- |
| 1 | **A tool and everything else** | A frame of its own without files, network or commands. It asks Flab, and gets only what it declared ([0014](decisions/0014-isolated-tools.md)). | Fully offline only in Chromium 152 or later and in Flab's own window. Elsewhere the page says so. |
| 2 | **A tool and a command** | You allow exactly this command with its files. A value from a tool stays one word and never reaches a shell ([0016](decisions/0016-named-commands.md)). | What you allowed isn't locked in |
| 3 | **The code of an extension without a page, and your computer** | A process without files, network and environment, locked before it sees the code. Flab makes its requests, only to the servers that it names ([0075](decisions/0075-where-typescript-runs.md)). | Its commands and the programs that it `runs` aren't locked in, and need your yes. An extension of somebody else gets one yes for all of them. |
| 4 | **An agent and Flab** | With Flab's operations, an agent can't allow, answer in your name, write to a conversation or keep a tool ([0031](decisions/0031-operations-for-agents.md)). | It stops mistakes, not an engine that means harm: that one can read your files, and Flab's token is one of them |
| 5 | **An engine and your files** | A private copy, unless you choose your folder. In a conversation, a request of the engine waits for you, unless you allowed the same there ([0055](decisions/0055-where-a-conversation-works.md)). In a run nobody is there to ask, so Flab refuses. | **It isn't protection.** An engine can write elsewhere without asking ([experiment 4](experiments/0004-writes-outside-the-copy.md)), and in a run it writes in its copy without asking |
| 6 | **Other web pages and users, and Flab** | It listens only on this computer, checks `Host` and `Origin`, and asks for a key ([0027](decisions/0027-signing-in-a-page.md)) | Whoever has your account has Flab |
| 7 | **Your secrets and everybody** | Flab keeps none of other systems. It reads a token from your file and adds it to the request, and the code of a locked connector never sees it ([0070](decisions/0070-providers-and-connections.md#tokens)). | A program can read the file as you can. What an engine or a command prints is recorded as it is, also if it prints a secret. |
| 8 | **Code of others in a repository, and Flab** | A branch or a pull request of somebody else runs only after a person says so. Building a tool never runs its code. | What you merged is yours |

## Rules for everything that is built

1. **What nobody decided is refused.** A new request of a tool, or a new operation for agents, does nothing until there is a rule for it.
2. **A yes is for what was seen:** the whole command with its files, the whole address. If they change, it is a new question. Where a yes covers more, such as any value or a whole conversation, the question says so.
3. **A yes is a press that was meant for it,** in Flab's own part of the page. A tool can't cover Flab's question or press it. It can draw one that looks the same inside its own frame, and a press there allows nothing.
4. **What can't be undone, or leaves the computer for somewhere new, is asked first.** After a yes, a connection refreshes by itself. One that can only read a public server and gets nothing of yours isn't asked about. What does no harm isn't asked, since people stop reading questions that come all the time.
5. **What a tool can repeat has a limit.** How long a conversation or a run goes on is up to you: a run ends by itself only where its factory sets a limit.
6. **If a protection is missing, Flab says so** or doesn't start. The page says it once for a browser that can't keep tools offline. The window and the process for extensions don't start.
7. **A way around a boundary that was found becomes a test,** in the same change that closes it.
8. **A change of a boundary changes this page,** and somebody who didn't build it tries to get around it before it is merged.

## What Flab doesn't protect you from

- **An engine or an allowed command that means harm,** or an engine that a text talked into it. This is the largest risk that is left. Who needs more can start the engine in a container.
- **What you send to a model.** It goes to the provider that you chose.
- **Somebody who has your account or your computer.**
- **A hole in the browser, in Linux or in WebKit.**
- **A tool that lies.** It can do only what it declared and you allowed, but it can show something that isn't true.

## To be agreed

| | Question | Proposal |
| --- | --- | --- |
| A | **Does Flab lock engines in?** | Not before 0.1.0, and Flab says it plainly where you choose an engine. After it, a locked place as a choice. "Ask an agent" gets [a place with Flab's operations only](decisions/0055-where-a-conversation-works.md#only-flab). |
| B | **What stops a merge or a release?** | Running, sending, changing or reading something across a boundary without a yes: always. A tool that only slows Flab down: if you can't get out of it, or it comes back after a reload. Everything else is written down and fixed later. |
| C | **Browsers that can't keep a tool offline?** | They stay supported with a warning. A tool that you didn't keep asks there before it sees your work. |
| D | **Flab from another device?** | No, until it has a design of its own with a review. There is no setting that opens the port. |
| E | **A yes for a whole conversation?** | Only [as it was accepted](decisions/0016-named-commands.md#once-for-a-conversation): for commands of tools that this conversation makes, never offered first, shown while it holds, and over as soon as words of others come in. |
| F | **Checks that somebody else changed, after a pull?** | They run when you start a run, as when you run the tests yourself after a pull. New: where you start a run, Flab says that they changed. That isn't built. |
| G | **How does somebody report a hole?** | With GitHub's private reports, and a short `SECURITY.md` that leads there. Only the newest version is fixed. |

## See also

[Architecture](architecture.md#trust) · [Extending Flab](extensions.md) · [Decisions](decisions/README.md)
