# Security

**Decided on 29 December 2026.** How each part works is in the records that it links to.

## In one sentence

**Flab is a layer on top of the engines that you use and configure yourself, on your own computer. It doesn't second-guess them, and it doesn't ask what they wouldn't ask.** What it adds, such as tools that an agent wrote and extensions of strangers, it holds with walls that you don't notice.

## Walls before questions

**More questions don't make anything safer.** Who is asked all the time says yes without reading. So a question is the last means and not the first.

1. **If a wall can hold it, there is no question.** A tool has no files and no network, so it can open at once.
2. **Flab never asks more than the engine would in its own terminal.** What an agent may do is set in OpenCode or Claude Code, and by the mode that you choose beside the field. A conversation that you begin there has full access until you choose another mode ([how](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-in-a-conversation-that-you-begin)). Your rules that forbid something still count. Those that ask for it count with Claude Code, and not with OpenCode.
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
| **The first command of a tool** | Once for the tool, for all its commands. For what an agent makes, once for the conversation. "Keep" of a tool is a yes too, because its plan names the commands. "Keep" of a whole workspace isn't, and takes only the versions of the tools that the page showed. | The tool runs it by itself as soon as it opens, and nobody has said yes to that before |
| **What can't be undone** | When it is done, such as cancelling a run or deleting | There is no way back |
| **A link that a tool put together** | Once for the server and the tool | The address could carry out what the tool read |
| **What a tool does with a press** | Only where Flab can't tell that the press was in the tool, as in Firefox and Safari ([0014](decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens)) | A tool could take the keyboard and use a press that was for something else |
| **What the engine asks** | When it asks. With full access that is almost never | You chose that mode, or set the engine up like that |

## What a yes risks

- **A tool or a connection may change later.** A script that is different after a pull, or that an agent changed, runs with the yes from before. Whoever can write to your Flab repository can run commands with your account.
- **"Allow … in this conversation" is wide.** After `cargo test`, the agent runs all of its tests, and the tests are files that it can change.
- **With full access, one sentence in a file can be enough.** An agent that reads a text of a stranger, such as a ticket or a web page, can be talked into a command, and nobody sees it before it runs. The text of a failure that “Ask the agent to fix it” sends is such a text too: a tool shows what others wrote, and its error can repeat it. Choose “Ask” for such work. OpenCode's “Build” asks for very little, unless your rules there say more.
- **An engine that asks nothing asks nothing here either,** also in a run, and also for a ticket that a stranger wrote. Only the branch of a stranger always works with "accept edits".
- **An update of an extension** can bring other scripts under the same commands. Flab says so after your press on "Update", with the way back.
- **A tool does with your press what it wants,** within its file. A button "Refresh" could answer a run. If a message for the agent goes with the answer, Flab shows it first. Flab says what was done, and it is two things in three seconds at most.
- **A link in what an agent or a stranger wrote** opens with your press, as in a browser, when one of Flab's own tools shows it. Its address could carry out what the agent has read.
- **Your editor trusts a folder for good.** Flab opens only editors that run nothing from a folder before you trust it, and only with your press ([0109](decisions/0109-open-in-your-editor.md)). If you trust the folder of a conversation there, that also covers what an agent writes in it later. If you trust your home folder, that usually covers every private copy and every empty folder that Flab makes for a conversation ([why](decisions/0109-open-in-your-editor.md#which-editors)).
- **A preview runs its commands by itself** after your yes for the conversation, also of tools that the agent makes later in it.

## The walls

| | Between | What holds it | Where it ends |
| --- | --- | --- | --- |
| 1 | **A tool and everything else** | A frame of its own without files, network or commands. It gets from Flab only what it declared ([0014](decisions/0014-isolated-tools.md)). | Fully offline only in Chromium 152 or later and in Flab's own window |
| 2 | **A value from a tool and a command** | It stays one word and never reaches a shell ([0016](decisions/0016-named-commands.md)) | The command itself isn't locked in |
| 3 | **The code of an extension without a page, and your computer** | A process without files, network and environment, locked before it sees the code ([0075](decisions/0075-where-typescript-runs.md)) | Its commands and programs aren't locked in |
| 4 | **Other web pages and users, and Flab** | It listens only on this computer, checks `Host` and `Origin`, and asks for a key ([0027](decisions/0027-signing-in-a-page.md)) | Whoever has your account has Flab |
| 5 | **Your tokens and the code of a connector** | Flab adds the token to the request, and locked code never sees it ([0070](decisions/0070-providers-and-connections.md#tokens)) | A program can read the file as you can. What a command prints is recorded as it is. |
| 6 | **The Git settings of a folder, and Flab's Git** | Flab's Git doesn't read them. It gets the harmless ones from a closed list ([0008](decisions/0008-one-runner-per-run.md#the-settings-of-a-folder-start-nothing)). | Only the file with an SSH key counts when Flab fetches. Your own Git in a terminal reads all of them. |
| 7 | **A terminal, and tools, agents and other web pages** | Only Flab's page with your session types into it or reads it ([0110](decisions/0110-a-terminal-is-a-part-of-flab.md)) | A program that runs with your account can look into it, as into any terminal of yours |
| 8 | **The shown page of a server on this computer, and Flab and its tools** | A frame that can go only to this one server, within a page of Flab's without a script ([0111](decisions/0111-the-page-of-a-server-on-this-computer.md)). If you point at a part of it, the page is asked what is at that place, and gets nothing else. The agent's own look at it is in a browser without your sign-in. The page can't go to another server there, and nothing in it reaches Flab ([how](decisions/0111-the-page-of-a-server-on-this-computer.md#the-agent-looks-at-it-too)). | It may do what it may in a tab of your browser. In Firefox, a loop in it stops Flab's page, and it can go back in the history of the tab. What it says of a place goes to the agent with your message, shortened and marked as the page's words, and can be a lie. So can what the agent sees there. What the page asks for besides itself, such as a frame, a worker or a `fetch`, can come from anywhere, also from other servers on this computer. Not tried in Safari. Flab's window doesn't show it. |

A way around a wall that was found is closed, and becomes a test. That holds up a release if it lets something run, send, change or read what it shouldn't. A tool of your own that is only slow doesn't.

## What is trusted

- **Engines, and the commands that you allowed.** They run with your account and can do what you can. **With full access, an agent's commands run with all rights of your account, also outside the private copy, and without a question.** A new conversation that you begin has it. OpenCode has no such mode, so there Flab [answers its approvals with a yes](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-where-the-engine-has-none), each for once. What a `deny` rule of yours forbids stays forbidden with both. What an `ask` rule names is asked with Claude Code, and isn't with OpenCode, because its request doesn't say whose rule it was. A private copy keeps an engine's work apart from yours, and isn't protection ([experiment 4](experiments/0004-writes-outside-the-copy.md)). An engine can also be talked into something by a text that it reads. To be asked, choose “Ask” beside the field, or “Build” with OpenCode: Flab remembers it. To switch full access off for good, set `permissions.disableBypassPermissionsMode` to `"disable"` in Claude Code's settings. An agent that makes a tool for you has it as well, and the tool that it makes has no more rights for that. Runs, automations and what a tool or a program begins never get it from Flab ([all of it](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-in-a-conversation-that-you-begin)). Who wants a wall can start the engine in a container.
- **Your Flab repository and your products.** What they name runs, also after a pull, as when you run the tests yourself. A tool in it asks once, with its first command, and not again when a script changes.
- **Every program with your account.** It can read Flab's data and act as you. That Flab writes down which way something came helps you to understand it later, and stops nobody.

## See also

[Architecture](architecture.md#trust) · [Extending Flab](extensions.md) · [Decisions](decisions/README.md)
