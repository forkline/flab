# Changelog

## 0.1.0

Not released yet. It is tried first as release candidates, of which 0.1.0-rc.5 is the newest.

The first release.

- `npm install -g @forkline/flab`, or `npx @forkline/flab`, on Linux with x86-64 or arm64 and glibc 2.28 or newer.
- `flab`, one program with the page, its tools and the connectors for GitHub, Forgejo and Forkline inside, and `flab-app`, its window.
- `flab` opens Flab in a window of its own and gives the terminal back, and `flab <folder>` opens a window about that folder. npm brings the window along. It uses your system's WebKitGTK 4.1, 2.42 or later, and glibc 2.34 or newer. Where it can't open, Flab opens your browser and says why, with the packages to install if a library is missing. Tools have no WebGL in the window, and have it in the browser. A tool that hangs can't take it down for good: a bar offers to start it again. Closing the last window stops Flab, and runs go on.
- A window that is opened on a folder is about its product, and two windows can be about two products.
- `flab desktop`, or a button in “Settings”, adds Flab to your applications menu, and takes it out again. Started from there, Flab asks your login shell for `PATH`, so it finds the same programs as in a terminal.
- Without that window, or with `flab --browser`, `flab` starts Flab and opens it in your browser, signed in. `flab serve` runs it without a browser, for a service or SSH, and `flab open` makes a new link.
- "Setup" leads through the four things that Flab needs, one at a time, and to a first run. "Settings" has everything that you change later in six short parts, the connections among them, and takes a change back with Undo. A connection to GitHub is one press on what you want to see, such as "Issues assigned to me". What is missing in a form is said beside its field. As long as you name no engine, it is one that you have: OpenCode, or else Claude Code.
- Where Flab asks for a folder, you type its path or press “Choose…” for your system's folder dialog, on the computer that runs Flab. Over SSH there is only the field.
- Conversations with OpenCode and Claude Code, factories that run stages and checks, work items and tools of your own.
- Each engine has a usual model of its own, `models` in `settings.json`, and Flab keeps the list of models that each engine offers, so that it can be chosen from. A conversation, a request for a tool and a first run can name another one.
- You choose the engine and the model of a conversation in the field where you write, and the model also later. It counts from your next message, and a model that the engine doesn't have holds the message until you choose another one.
- You choose the mode of an engine there too, if it has any, such as “Accept edits”. It counts from your next message, and the field names it.
- A conversation shows one line for each step, which opens, and one short question at a time with the whole command. You answer it, or write what to do instead. The list of conversations stands at the left of the one that you read, and what you open, such as a work item, at its right, always in the same place. In a narrow window the list gives way to it and comes back. The list has those that need you first and then what is new. Each row says its state, its engine and its product. There you are done with one, put it off until a time that you choose, or pin it, and take it back with Undo. “Done” asks whether the private copy goes too, and says what would be lost.
- A conversation can work in your Flab repository, so that an agent can make a factory, set up a product's checks or prepare what starts by itself.
- “Ask an agent” in Tools is a conversation, with what it makes beside it, on a phone behind “Look”. You see what the agent says and does while it works, write in between, and point at the part of the tool that you mean. Then you keep it, take it back or put it into a workspace. “Ask for a change” does the same with a tool that you have. What you asked for is in Tools until you go on with it, also requests from before.
- Such a conversation can make a whole workspace: ask for the runs beside the tool, or for a second tool. It stays a draft, which you can arrange and undo step by step, until you press “Keep” for all of it.
- Ask the agent that you talk to for a panel or another tool. A preview opens by itself beside the conversation, with your work. It changes nothing: what the tool would do, such as answer a run, is a line in its panel with a button that does it, and its first command waits for your yes. You see what the tool may do before you keep it in your workspace. If it fails in the preview, one press asks the agent to fix it.
- Each engine says its version, how well Flab was tried with it and whether somebody is signed in, where you choose it and in Settings. “Check your engines” in Setup tries all of them at once.
- The list of the engine and the model says how full the context is, and what each command of the engine does. By itself, Flab says it only when the context gets full.
- “Allow” counts once you went through the whole question, in the window as it is now. The line that says where to scroll takes no room, so the answers stay in their place.
- Flab's own Git now goes by your settings (`git config --global`), and takes from a folder only simple ones, such as how lines end.
- You allow a tool's commands once, all together. While an agent makes tools, one yes holds for the conversation, keeping a tool is a yes too, and a script that changes doesn't ask again.
- What you press in a tool of yours happens at once, such as answering a run or closing a work item. Flab's page says what was done, with the way back. Cancelling a run still asks, and an answer with a message for the agent too. Without your press in it, a tool does nothing. In Firefox and Safari, where Flab can't tell for certain that you pressed in the tool, it asks as before.
- A tool reads the changes and the output that belong to a conversation, and lists the agents that it started, only with `flab/conversation` in its `reads`. Add it to a tool of your own from an earlier candidate that does so. Those of a run need only `flab/evidence`. Reload a page of Flab that was open before the update.
- What you type right after a press into a tool arrives there, also if you wrote in Flab's field just before. Letters could get lost or land in Flab's field. That was seen with the engine that Flab's window and Safari use, and wasn't tried in either of them. In a page of Flab that was open before the update, each tool that opens stops at once, with the reason “It sent a message outside its channel.”, until you reload the page.
- A link of a ticket opens at once in any tool. For an address that a tool put together, Flab asks once for the tool and the server, and you take that back in “Tools”. In Firefox and Safari it asks each time.
- `Ctrl+K`, a word and Enter open a conversation, also an old one: by its title, by what you wrote or by an answer. Commands come first, and what is found below them never moves them. “Find or delete conversations” is a command too. The words that were found are in view in every script, and a long title is there in full.
- Each conversation has an address. A reload shows the same one again, back and forward lead through those that you looked at, and a copied address opens it in another window of the same Flab. It only shows: no address sends, allows or starts anything.
- A place or a mode that you chose isn't shown in the colour of a warning any more.
- A place that you choose for a conversation stays chosen.
- A yes for the conversation, such as “Allow cargo test here”, also covers the same command with other arguments, other files of the folder and other pages of a server, and never more than the engine would remember itself. What it covers stands directly above the button. A conversation with Claude Code stays in the mode that you chose, also after a restart and after a plan.
- A run goes on when something was refused: the agent is told to do the rest without it. With Claude Code, a worker that names no mode has your own if that is `auto` or `bypassPermissions`. On a branch from elsewhere it doesn't.
- Setting up a connection on the page is your yes to it. It asks again only if somebody else's change gives it another server, token or program.
- "Update" of an extension happens at once and says what changed, with the way back. It asks first only if the new version can do more.
- When an engine answers with an error, such as a reached limit, you get its own sentence, and how long to wait if it says so.
- In a question that a tool opened, the button that says yes counts after half a second. So a click that was meant for the tool allows nothing. “No” and Esc count at once.
