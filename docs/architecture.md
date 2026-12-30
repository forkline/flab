# Architecture

**Status:** shape agreed on 23 December 2026. See [Tech stack](stack.md) for how we build it.

```
 Studios        your arrangements of tools
 Tools          conversation, diff, run board, comparison, yours...
 ───────────────  one API, for people, tools and agents  ───────────────
 Core           shared model · history · jobs · permissions · extensions
 ───────────────────────────────────────────────────────────────────────
 Engines        OpenCode, Claude Code, our own later
 Connectors     Git hosts, issue trackers, external factories
```

## Parts

**Core.** Runs without a UI, on a laptop or on a server you own. It owns the [shared model](model.md), runs factories, keeps history, enforces permissions and loads extensions. It knows nothing about a particular engine, Git host or tracker.

**Extensions.** Everything else, including what we ship. There are four kinds:

| Kind | What it does | Examples |
| --- | --- | --- |
| Tool | Something you open on your work to inspect it, change it or act on it | Conversation, diff, run comparison |
| Engine | Runs an agent: the conversation, model calls and tool use | OpenCode, Claude Code |
| Connector | Reads from an external system, and later acts on it. Today it's a command that prints tickets. See [0070](decisions/0070-providers-and-connections.md). | GitHub, Forgejo |
| Checker | Judges a result when a plain command isn't enough | Screenshot comparison, a model acting as reviewer |

**Workspaces.** Saved arrangements of tools. A workspace changes what you see, never what is running or who has access.

**Window.** `flab-app`, a program of its own that only shows Flab's page. `flab` opens it, and a server without a desktop does without it. It uses the Flab that runs, or starts one and stops it with the last window. See [0108](decisions/0108-the-desktop-app.md).

**Recovery screen.** The one built-in UI, plain HTML at `/recovery` that needs no script and no file of the page. When an extension or the page breaks, you can still answer what asks you, stop what runs, read your evidence, turn an extension or a workspace off and see its last change. `flab serve --safe` loads only what comes with Flab. See [0105](decisions/0105-the-recovery-screen.md).

## Rules

1. **Our extensions get no shortcuts.** If ours need something the API doesn't offer, we fix the API.
2. **Tools share the model, not each other.** A tool publishes a selection and other tools can follow it. Neither needs to know the other exists.
3. **People, tools and agents use the same API** and the same permission checks.
4. **Opening something never runs it.** Loading a workspace, product or repository doesn't start work, install code or grant access.
5. **Closing something never stops it.** Closing a window or tool leaves runs alone. Stopping is an explicit action.
6. **Removing an extension never loses your work.** Its slot stays as a placeholder and its data stays readable as plain records.
7. **The core owns runs, engines own agent turns.** Each run and each conversation has its own runner process, so work continues when the core restarts. Flab never stops an engine it didn't start.

## One core, and many programs

The core keeps no state in memory. See [0012](decisions/0012-record-before-acting.md#the-core-keeps-no-state-in-memory).

- **Every operation is a function of `flab-core`.** HTTP, the commands and `flab mcp` are thin layers over the same functions. The commands call them directly, so they work without a running Flab.
- **A run's folder is the truth about it.** Before anything is read, the core compares the run folders with SQLite and reads the ones that changed. While a client listens, it looks every 200 ms.
- **A client can send a `key` when it starts a run.** Asking again with the same key returns the same run, and a different request with that key is refused.
- **Events say what changed, not how.** A client then reads it again. An unknown cursor gets `reset`, which means "read everything again".
- **Paths of this computer are in `settings.json`** in Flab's data folder, never in the Flab repository.

## Making a tool

Creating a tool is a core feature. You describe what you need, and an agent writes it. That is a run like any other, of a small factory inside Flab: the agent works in a copy, Flab checks and builds what it wrote, and you look at a preview and keep it, ask for changes or throw it away. The agent never writes into your Flab repository. See [0015](decisions/0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run) and [0015](decisions/0015-three-ways-to-make-a-tool.md#you-see-what-an-agents-tool-may-do-and-what-changes-before-you-keep-it). A tool is a folder of files in Git from the start, so you can review it, share it or throw it away. Every change that you make on Flab's page is a commit of that one tool, which you see first and can take back. See [0015](decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first). Flab builds it in a process of its own that has limits and never runs its code. See [0035](decisions/0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own).

A tool can read the model, publish selections, request actions and store its own kinds of data. It can show anything, from a simple table to a custom editor. See [Extending Flab](extensions.md).

What tools save is in Flab's data folder: `records/` has the things that they share, `stored/` what each one keeps for itself, and `journal/` the actions and events. All of it is plain JSON, and SQLite only has an index. See [0003](decisions/0003-definitions-and-records.md#shared-things-are-files-that-only-grow) and [0003](decisions/0003-definitions-and-records.md#a-journal-before-anything-happens).

## Conversations

A conversation is a thing of its own, next to a run. It has a folder with two files that only grow: what people said, and what happened. A runner holds the engine, ends it when nobody has used it for a while, and loads the session again with your next message. See [0061](decisions/0061-a-conversation.md).

- **It works in a private copy,** as a run does. In your own folder only if you choose that for this conversation, and then the screen always says so. See [0055](decisions/0055-where-a-conversation-works.md).
- **A tool shows it, and Flab's page has the field where you write.** So your own conversation tool can do as much as ours, and no tool can speak for you. See [0057](decisions/0057-the-field-is-flabs.md).
- **A request of an engine is drawn by Flab,** above the field and under "needs you", with all that is asked. The answers stay in sight at the bottom of the question while its text goes by above them, with "No" first. They do so only below the start of their own question, which is its title and the first line of what is wanted. Before that they are at the end of the text, so those of a second question never appear under the first one. A line separates two questions, and after an answer the next one is shown from its start. Flab's own words about "Allow here" come after the end of what is asked, above the answers. On a screen lower than 360 px the answers come after the text instead, because they would cover all of it. See [0055](decisions/0055-where-a-conversation-works.md#what-you-see-before-you-answer).
- **You see what Flab sends along** before it goes, and nothing goes along unless you add it. The engine gets it between marks that its text can't end, and can read the rest of a long one. See [0057](decisions/0057-the-field-is-flabs.md#what-goes-along) and [0057](decisions/0057-the-field-is-flabs.md#what-goes-along).

- **A tool gets the text as it arrives,** and only what is new. See [0017](decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new).

The runner, the API, the commands, the page and what goes along are built. The way from a conversation to work and the search aren't yet. See [step 13](plans/wave-4-the-working-day.md#step-13-conversation).

## Trust

- **Tools run isolated.** They start with no file, network or command access. A tool declares what it needs, you approve it once, and Flab asks again only if the request grows.
- **A command of a tool runs only after you allowed exactly it,** with the content of its scripts. Any change asks again. A command that you allowed isn't isolated: it can do whatever you can. See [0016](decisions/0016-named-commands.md#you-allow-a-command-with-its-content). One that follows its output has no limits, and ends when nobody looks at it any more. See [0016](decisions/0016-named-commands.md#a-command-that-follows).
- **A tool from an agent is trusted no more than one from a stranger.** Its preview opens by itself and can't do anything: what it makes stays in the preview, and a run is only answered, a command only run and an address only opened after a press on a line of Flab's. See [0015](decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything). Only you, on Flab's page, can ask for a tool and keep one.
- **Engines are trusted programs, and so are connectors that are a command.** They run with your user account, and Flab says so when you install one. A separate process is not a sandbox.
- **An extension in TypeScript that has no page isn't trusted.** It runs in a process without files, network and environment, which is locked before it sees the code. Flab makes its requests, only to the servers that it names, and adds the token itself. Flab's own connectors run like this. A program that it `runs` is not locked, and counts like a command. See [0072](decisions/0072-what-an-extension-is-made-of.md#the-contract), [0075](decisions/0075-where-typescript-runs.md#which-servers), [0075](decisions/0075-where-typescript-runs.md) and [0075](decisions/0075-where-typescript-runs.md#what-needs-a-yes).
- **Whoever can write to an engine can run commands.** So no tool and no agent can send a message, allow a request or start a conversation. You allow a request once, or the same command or file for this conversation. See [0055](decisions/0055-where-a-conversation-works.md#three-answers-to-a-request).
- **Flab asks before a tool does something that can't be undone,** such as cancelling a run, or opening a link that could carry data out. See [0014](decisions/0014-isolated-tools.md#the-shell-asks-before-a-tool-cancels-a-run-or-opens-a-link).
- **Only Chromium keeps a tool completely offline.** In other browsers a tool can still send data out through host names, and the page says so once. See [experiment 13](experiments/0013-tools-in-firefox.md). [Flab's own window](decisions/0108-the-desktop-app.md) closes those ways itself, and doesn't open if it can't. There a tool that loops freezes the window, and a bar outside of the page offers to start it again. One that takes too much memory is ended with its page.
- **Flab's own window can do nothing for the page.** No command of the app can be reached from it, it loads only Flab's addresses, and the process that runs the tools is in WebKit's sandbox. Whoever is on its socket can only have a folder opened. See [0108](decisions/0108-the-desktop-app.md#what-the-window-can-do).
- **Agents inside a factory get only what that factory grants.** The core checks every request made through Flab's API. What an engine may do outside that API, such as writing files or using the network, is up to the engine and its configuration. Flab doesn't add a sandbox. An engine is started with a command you choose, so you can wrap it in a container or sandbox yourself.
- **An agent in a run can read its own run through Flab, and nothing else.** It has a key for one turn. The engine of a conversation can read what is on the cards that you sent, with a key that lasts as long as its process. That stops mistakes, not a program that means harm: an engine can read your files, and Flab's token is one of them. See [0031](decisions/0031-operations-for-agents.md).
- **Flab records who asked, as far as it knows.** The way in decides that, never the request itself. A command counts as "your account", because Flab can't tell you from a script. It is stored with the run: in `origin.json` for the start, and in the runner's events for answers, for resuming and for the end of a cancelled run. The file `cancel` carries it to the runner. See [0027](decisions/0027-signing-in-a-page.md#who-asked).
- **Flab's API is for you alone.** It listens only on this computer, checks the `Host` and `Origin` of every request, and asks for a token that only your user account can read. Without that, any web page you visit could talk to it.
- **The recovery screen counts as much as the page.** Its forms are taken only from Flab's own origin, its key is its own and goes only in the body of a form, and no tool can send it anything. See [0105](decisions/0105-the-recovery-screen.md).
- **Flab's page signs in with a link that works once.** `flab` and `flab open` make the link, and the page exchanges it for a key of its own. The page never sends that key. It sends nothing before Flab proved that it knows the key too, because another program can have the port while Flab isn't running. See [0027](decisions/0027-signing-in-a-page.md).
- **The page and the tools have different hosts.** `localhost` serves the page and the API, and `<random>.localhost` serves the files of one opened tool and nothing else. The files of Flab's own tools need no key, because they hold nothing of yours. A tool from your Flab repository has one in its host name, which only a signed-in page knows. See [0035](decisions/0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them).
- **Where the core found a tool decides what it is.** Flab's own tools come from inside `flab`, and all others are yours. A tool can't say it is one of Flab's.
- **A connection is yours to allow.** Neither a tool nor an agent can add, change or allow one. A tool that reads `flab/ticket` sees the tickets, and not the command that got them.
- **Flab keeps no secrets of other systems.** They are never in Git, tool code or prompts. A connector uses the sign-in of its own command line tool, or names a file in the connection, from which Flab adds the token to requests.
- **Before content leaves your machine for somewhere new,** Flab shows what is going and where.
