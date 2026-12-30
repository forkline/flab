# Changelog

## 0.1.0

Not released yet. It is tried first as release candidates, of which 0.1.0-rc.4 is the newest.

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
- A conversation can work in your Flab repository, so that an agent can make a factory, set up a product's checks or prepare what starts by itself.
- “Ask an agent” in Tools is a conversation, with what it makes beside it, on a phone behind “Look”. You see what the agent says and does while it works, write in between, and point at the part of the tool that you mean. Then you keep it, take it back or put it into a workspace. “Ask for a change” does the same with a tool that you have. What you asked for is in Tools until you go on with it, also requests from before.
- Ask the agent that you talk to for a panel or another tool. A preview opens by itself beside the conversation, with your work. It changes nothing: what the tool would do, such as answer a run or run a command, is a line in its panel with a button that does it. You see what the tool may do before you keep it in your workspace. If it fails in the preview, one press asks the agent to fix it.
- When an engine answers with an error, such as a reached limit, you get its own sentence, and how long to wait if it says so.
- In a question that a tool opened, the button that says yes counts after half a second. So a click that was meant for the tool allows nothing. “No” and Esc count at once.
