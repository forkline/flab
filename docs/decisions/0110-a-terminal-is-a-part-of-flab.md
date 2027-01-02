# 0110. A terminal is a part of Flab, and it ends only the shell that it started

**Accepted** on 2 January 2027

## Context

A day of work needs a shell in the folder of the conversation, above all when that folder is a private copy. A terminal can't be a tool: a tool has no commands but the ones that it names ([0016](0016-named-commands.md#a-command-is-a-list-of-words)), and a shell takes any. It is also what a person does in their own way, which Flab doesn't prescribe ([0081](0081-every-way-of-working.md)). So it belongs to Flab, as the one other thing that can't be an extension besides the [recovery screen](0105-the-recovery-screen.md) ([0002](0002-small-core.md)).

## Decision

**It is your shell,** the program that `SHELL` names or else `/bin/sh`, in a pseudo terminal, in the folder of the conversation: its private copy if it has one. It gets the variables that Flab has, without Flab's own, without those of a run, a tool, an agent's or Git's session, and without those that describe the terminal that Flab was started in.

**Only Flab's page with your session reaches it,** with the same check of host, origin and key as everything else. A tool that the page asks for, a program with the token and an agent get 403, and one place in the code says so. The terminals aren't part of the core's operations, so no command, no operation over MCP, no run and no saved wish has them.

**Nothing of it is written down.** What it printed is in memory only, so a conversation and its agent don't get it. It is kept so that a reload or a second window shows the same: the latest 1 MiB of each terminal. A conversation has at most 8, and there are at most 32.

**Output without an end costs little.** Flab reads at most 8 MiB a second from a terminal, and beyond that the program waits. A page gets at most 256 KiB in one piece and 33 pieces a second. One that is slower misses the oldest, is told how much, and holds nothing up.

**Closing ends one process: the shell that Flab started.** Flab closes its side of the terminal, as closing a window does, waits a second, and then ends the shell through the handle that it got when starting it. It signals no group and nothing by name. Then it names what still runs of the shell's session, with its id and command, and leaves it alone. For that it reads the list of processes, which it does for nothing else.

**Flab closes its terminals the same way when it stops,** and the terminals of a conversation whose private copy you remove, or that you delete. A reload of the page leaves them.

**The shell takes the place of a small `flab` process.** Flab opens the terminal, starts itself with it, and that process makes the terminal its own and becomes the shell, with the same id. So Flab needs no `unsafe` code, and its side of the terminal is closed on exec from the moment it is open. No runner, agent or command that Flab starts meanwhile gets it.

### On the page

**It is below the conversation, one key or one button away.** ``Ctrl+` `` (the usual keys, which [Settings changes](0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change)), the button in the bar of the conversation and a command show it and hide it. Hiding closes nothing, and a dot on the button says that a shell goes on. The keyboard goes into the terminal when it is shown, and back to the message when it is hidden. Its height is dragged, or moved with the arrows, and kept. On a phone it has the whole view, with a way back and a row of the keys that a phone lacks.

**Every other key belongs to the shell,** except Ctrl+C while text is selected, which copies it. A paste asks nothing, and tells a program that wants to know that it was pasted.

**The key goes on from Flab's own tools only.** The conversation is such a tool, so the key works there as well. One that somebody else made can't show or hide the terminal, and so can't move what you type into a shell or out of it. While you type in the terminal, no tool can take the keyboard ([0014](0014-isolated-tools.md)).

**The screen is [xterm.js](https://github.com/xtermjs/xterm.js)** (MIT): `@xterm/xterm` 6.0.0, and `@xterm/addon-fit`, which fits it to its room. It is loaded when a terminal is first shown, so the page starts as before, and it needs no change of the page's content security policy. It always writes what a screen reader reads, as nobody can tell who uses one.

**Flab trusts what a program prints as little as elsewhere.**

- An address is a link by the same rules as in the output of a command. A program that gives a text its own address (OSC 8) gets no link, because the text could say another one.
- A program can't read or write the clipboard.
- When a program asks the terminal something, such as where the cursor is, the library answers as if it had been typed. After a reload the same question is printed again, and then the answer is dropped, or the shell would take it for a command. Of several windows that show a terminal, one answers.

**One reads on, the one that is seen.** The page follows no terminal that is hidden or behind another tab. It takes the next piece when the last one is drawn, and then leaves the rest of the page as much time. What is typed goes one request after the other. If one fails, what waits behind it isn't sent, because half of a command is worse than none.

## Alternatives

| Option | Why not |
| --- | --- |
| A tool with a command that runs a shell | A command is a list of words that a person allowed once. A shell would make that yes mean anything. |
| `pty-process` or `portable-pty` | Small and maintained, but both mark Flab's side to be closed on exec only after it is open. A runner that starts in that moment would give an agent your terminal. |
| `unsafe` code of Flab's own to start the shell | What the standard library and `rustix` do safely is enough. |
| End the whole session or group of the shell | Flab stops only what it started ([0008](0008-one-runner-per-run.md#flab-stops-only-what-it-started)). |
| Keep the output on disk, to have it after a restart | It holds whatever you typed and printed, passwords too. |
| A terminal with its own place in a workspace, as a panel | It belongs to one conversation and its folder. Below it, nobody has to look which one it is. |
| The screen of [ghostty-web](https://github.com/coder/ghostty-web) | WebAssembly, which the page's content security policy would have to allow. |
| A question before several lines are pasted | A shell that knows bracketed paste runs none of them until Enter. |
| A shell that outlives the core, as a run does | Something has to hold it. A terminal is what you look at, and `tmux` does this for whoever wants it. |

## Consequences

- **Closing a terminal does what closing a window does.** The system hangs up the programs in the foreground, and some shells, such as bash, pass that on to what they run in the background. What ignores it goes on, and is named.
- A program that made a session of its own, such as a server that detaches, isn't named.
- If the core is killed, the system closes the terminals, which hangs them up too.
- **A terminal isn't kept from a program that runs with your account,** such as the shell of an engine: like any terminal, it can be looked into by such a program, and such a program can sign in as a page ([security](../security.md#what-is-trusted)).
- **Ctrl+W, Ctrl+T and Ctrl+N stay with the browser,** which gives them to no page. In a shell, Ctrl+W deletes a word, and in the browser it closes the tab. Alt+Backspace deletes a word as well.
- The keys that show and hide the terminal are Flab's, also in the shell. With the usual ``Ctrl+` `` that is so on a Mac too. A program in the terminal that wants them doesn't get them, unless you choose others.
- On a phone, text in the terminal can't be selected.
- Another window learns of a new terminal when it comes to the front.
- One size holds for all windows: the last one that changed it.

## See also

[Architecture](../architecture.md#parts) · [Security](../security.md#the-walls) · [The plan](../plans/workspace-and-harnesses.md#milestone-4-the-rest-of-the-day)
