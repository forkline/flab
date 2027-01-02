# 0014. Every tool runs in its own isolated frame, and what you press in it happens

**Accepted** on 23 December 2026. Pointing at a part of a tool came on 24 December 2026.

## Context

Agents will write many of the tools, some of them while following text that they have read, and people will install tools from others. A tool must not reach your files, your network or other tools, and a stuck one must not freeze Flab. The question was whether our own tools could live with the same isolation and still feel fast.

Isolation leaves three things to settle:

- **The shell never sees the keys that you press inside a tool,** and that is where the keyboard is most of the time.
- **Some things that a tool can ask for can't be undone.** Cancelling a run ends the work of an agent. Opening a link sends the whole address to someone else's server, so a tool could put what it has read into it. Everything else can be put right, and there a question only teaches people to say yes.
- **The shell can't look into a tool's frame,** and "make this wider" needs a "this".

## Decision

### Every tool has a frame, a host and a process of its own

- Every tool is a web page in a frame with `sandbox="allow-scripts"`. That includes ours.
- **Every opened tool gets a random host of its own,** so the browser gives it its own process.
- **A policy without network access:** a content security policy, plus `Connection-Allowlist` for what that misses.
- **A tool talks to Flab through one message port.** Flab checks each message against what the tool declared.
- **A heartbeat finds a stuck tool,** and Flab offers to reload or close it.
- **No frame finds another.** Each is in a shadow tree, so `top` has none of them, and two tools can't send each other anything past Flab ([0111](0111-the-page-of-a-server-on-this-computer.md)).
- **A tool can't draw outside its frame.** Flab draws the command palette, notifications, approvals and anything dragged between tools.
- **A tool that goes to another page is stopped.** WebKit says that a frame loaded also after a link to a heading in the same page, so the shell asks the page that it knows whether it is still there, and stops the tool if it doesn't answer.
- **An error names its file and line.** WebKit hides both for what a timer or an event throws in a page without an origin, so there the library runs those inside a `try`.

The parts are in [Flab UI](../../ui/README.md#how-isolation-works).

### The keys of Flab are a list that you can change

**Changed on 2 January 2027.** Before, Ctrl+K, Ctrl+I, Ctrl+F and ``Ctrl+` `` were fixed, and the library or the tool watched for them.

- **Flab's page has the one list of its actions and their usual keys** (`ui/shell/src/keys.ts`): the commands (Ctrl+K), a new conversation (Ctrl+Shift+O), a new work item (Ctrl+I), find in this conversation (Ctrl+F, which counts in a tool only if the tool can be searched), the terminal of a conversation (``Ctrl+` ``, which counts only from Flab's own tools), and undo and redo while arranging (Ctrl+Z and Ctrl+Shift+Z). Where keys are written, `Ctrl` is ⌘ too on a Mac. An extension's actions would join this list; none has keys today.
- **You change them in Settings, under "Keys",** where a press records the new ones. They are `keys` in `settings.json`, such as `{"commands": "Ctrl+Shift+P"}`. What can't be used there is ignored and named: an unknown action, what Flab can't read, what another action has, and what typing or the browser needs, such as a letter alone, Tab, Enter, Escape or Ctrl+W. The usual keys of an action can always be used.
- **Flab's script in a tool's page takes the keys,** the one that runs first there. Flab's page tells it, over the script's own port, the keys of the actions that count in a tool. The tool never sees the port, so it neither learns nor changes them. When one is pressed, the tool's code doesn't hear of it, and the script says only which action was meant. A press that a script of the tool makes up counts for nothing.
- **The shell opens the palette, the field or the terminal only if that tool's frame has the focus.**
- **A tool can open the palette at most twice in three seconds,** unless you ran a command in between. A tool built with an earlier library still asks for it by itself when Ctrl+K reaches it, which it only does once Flab has other keys.
- When the palette closes, the keyboard goes back to the same place in the tool.

### A tool can be searched

The keys for "Find in this conversation", `Ctrl+F` unless you [change them](#the-keys-of-flab-are-a-list-that-you-can-change), belong to the browser until a tool says that it looks for words itself (`flab.onFind`). Then Flab takes them, in the tool's page with its first script and in the panel outside of the frame, and tells the tool with a message without any content. That gives the tool the keyboard, because the person asked for it.

### What you press in a tool happens

**Changed on 29 December 2026.** Before, Flab's page asked again for nearly everything, in a dialog. You had just pressed the button, so the dialog said nothing new, and people stop reading those.

- **Only from your press, and only what the tool declared.** The tool has the keyboard, and the press is a few seconds old at most. Otherwise the answer is no. A press on Flab's page beside the tool isn't one, and neither is a key or a closing dialog that brings the keyboard into it. What the tool wants can arrive before the browser says that you pressed something, so Flab waits a moment for that ([experiment 98](../experiments/0098-four-more-page-tests-that-fail-now-and-then.md#a-press-that-the-browser-says-later)). **A script of Flab's runs first in the page of every tool** and says that somebody pressed something there, and when, but never which key. It says so over a port of its own, and of a press with the mouse or a finger also with a message to Flab's window. The tool could send such a message too, so the script's carry a secret that it makes before anything of the tool runs. Flab is certain if the last press anywhere was in this tool, at most five seconds ago ([experiment 103](../experiments/0103-presses-that-flab-wasnt-sure-of.md)). Some keys don't count for that: a Tab, which can be on its way past the tool, a key that is held down, and `Escape` and [the keys of Flab's actions](#the-keys-of-flab-are-a-list-that-you-can-change), which are for Flab.
- **Where Flab can't tell for certain that you pressed in the tool, it asks in a dialog.** That is so in Firefox, where a tool can take the keyboard by itself, in Safari, which nobody has measured ([experiment 92](../experiments/0092-was-it-pressed-in-the-preview.md)), and in every browser if you pressed something on Flab's page or in another tool since. A press in a frame that the tool has inside its own page isn't told, so Flab asks there too. Flab's own tools don't need that.
- **Answering and resuming a run, and making, changing, closing and reopening a work item happen at once.** The same for confirming a note. Flab's page says what happened, with the title that Flab knows, and has the way back or the way there. If one press did two things, it says both. The words lie beside the title of the workspace, or stand at the end of the page where there is no room for them, so nothing moves away under your next press. Their buttons count [after half a second](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared), because at the end of the page they can appear under one. After a press on them, the keyboard is in the tool again.
- **An answer to a run with a message asks,** unless the tool is Flab's own. The next worker takes the message for your words, and it can't be taken back, so the dialog shows all of it.
- **Cancelling a run still asks,** because an agent's work ends and nothing brings it back. The dialog has the title of the run as Flab knows it, and the way back has the focus. That counts at once, and [the yes after half a second](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared), so a press that was for the tool is no yes.
- **A draft of a factory needs no press,** because nothing runs it before you save it in Flab's own form ([0004](0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it)). So a tool can keep it while you type.
- **What has a form of Flab's still opens it:** a new conversation, a run, a check of a branch, a file of the Flab repository. The form is where you say what you want, and not a second question.
- **At most twice in three seconds, a tool does or asks something,** together with the command palette. After that the page says what happened, that the rest didn't, and that you can press again. So a tool can't do ten things with one press.
- **When nobody knows whether an action happened, its result is `unknown`:** the reply got lost, or the core failed half way. The tool says so plainly and doesn't guess.
- **Starting a run belongs to the shell,** not to a tool. What it sends stays the same until you change what you wrote, so sending it again after a lost reply never starts a second run.

What you risk: a tool that you kept can do one of these things when you press something else in it. You see it, and only what its file declares is possible.

This is for a tool that you have. A preview holds all of it in a line: see [0015](0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything).

### A link opens with the press

An address can carry out what a tool has read: `https://example.com/?text=…`. So this is a wall, and in the usual case nobody notices it.

- **Only `http` and `https`,** only from your press, and in a new tab that doesn't know where it came from.
- **It is held to a press in that tool,** as what a tool does is. Where Flab can't tell for certain that you pressed there, it asks with the whole address, also for a server that you allowed. That is so in Firefox and Safari, and in every browser if you pressed something elsewhere in Flab since.
- **A tool of Flab's own opens every address,** except one with a name or a password before its host, such as `http://localhost@example.org`. That reads like another place, so Flab asks with the whole address and the host, for every tool, and offers no lasting yes. The words of such a link also say where it goes.
- **Any other tool opens at once what is in a ticket that Flab gave it,** if it is exactly that address. The tool can choose among them, but can't put anything into one. Your notes on the work item of a ticket don't count, because a tool can write those.
- **For an address that the tool put together, Flab asks once for each server and tool,** and shows all of the address. "Open links to github.com from this tool" lasts. You take it back where the rights of the tool are, and another tool or extension that gets the same name asks for itself.
- **Only you on Flab's page can say yes.** Neither the tool nor an agent can.
- **WebKit needs the press itself** ([experiment 95](../experiments/0095-does-a-press-in-a-tool-open-a-window.md)). So the library sends a word without content to the page's window, right before it asks for an address. If that comes too late, a dialog has the address and a button. One press opens one address.

What you risk: after that yes, the tool can put what it reads into addresses of this server, each time you press something in it. The server's owner could see that in a log.

### An address in what a command printed

In an answer an address is a link, and so it is in what a command printed, such as that of a server that it started: in the output of a step of a conversation, and in what a run shows of a check and of what the engine reported. A press on it goes the way of every other link of a tool, so what is said above holds, and there is one place that decides where it leads. A tool of your own gets the same with `onLink` of a `log`.

- **An address on this computer opens beside the conversation** in a browser, and not in a new tab ([0111](0111-the-page-of-a-server-on-this-computer.md)). In the window of the app it opens in your browser.
- **The link says exactly the address that opens.** Nothing of the output is read as markup. Colour codes of a terminal are left out before it is looked at, and with them the target of a terminal's own link.
- **Where that isn't sure, the text stays text.** A link is `http` or `https`, in plain letters, with nothing before an `@`, and written as the browser reads it, apart from the case of the scheme and the host and the `/` of a bare one. So `http://2130706433` and `/a/../b` aren't links, and neither is an address with an invisible character or one that turns the text.
- **A host of more than 100 characters isn't a link,** because its end says where it leads.
- **An address that may be shortened isn't a link:** where a line was cut or ends in two dots or more, at the end of output that may still grow, and at the start of output of which only the end is there.
- **`0.0.0.0` opens as printed.** A server says with it that it listens on all addresses of its computer. Chromium on Linux that goes there reaches this computer, and WebKit doesn't go there at all ([experiment 159](../experiments/0159-which-browsers-go-to-0.0.0.0.md)). `localhost` in its place would be another text than the one that you pressed, and can be another server.
- **Beside the conversation, `0.0.0.0` is asked at `127.0.0.1`,** and its panel names the address that you pressed.
- **Flab itself asks an address nothing and loads nothing of it** before the press. A browser may look up a name ahead ([experiment 3](../experiments/0003-frames-speed-and-network.md), [13](../experiments/0013-tools-in-firefox.md)).
- **The work is limited.** In a log only the lines on the screen are looked at, and at most 20 addresses of a line and 200 of a step's output become links.

What you risk: the conversation and the run viewer are Flab's own, so an address there opens without a question, also one into which a stranger's program put what it had read. All of it is its text, but in a log a long line goes out of sight to the side, and with it the end of a host.

### The tool's own page says what you point at

- **The library does it,** when the shell asks it to begin. It outlines the part under the pointer, and you choose one with a click or with the keyboard. Until then, the tool gets none of these clicks and keys.
- **The agent gets what is there:** the block, a limited part of its text, and the line that made it.
- **You see what you chose before it's sent,** and can take it back.
- **All of it is the tool's word.** Flab shows it as text, limits its size and quotes it for the agent.

What the agent gets exactly is in [Extending Flab](../extensions.md#ask-an-agent).

**A preview is held by more than its frame,** since it opens by itself: [what it may do before you keep it](0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything). Where the frame isn't fully offline, Flab asks first whether it may see your work.

## Alternatives

| Option | Why not |
| --- | --- |
| **Isolation** | |
| Mount our own tools directly | Faster to open, but it breaks "no shortcuts", and one loop freezes everything. |
| Frames that share a host | They share a process. A loop in one freezes the others and goes on after its frame is closed. |
| MCP Apps as the format | Designed around chat apps. We follow its security model. Showing other people's apps waits until an engine can hand them on ([0028](0028-shape-of-blocks.md)). |
| WebAssembly or native plugins | Agents write web pages well, and pages reload instantly. |
| **Keys** | |
| The palette works only outside tools | You'd have to press Tab through a whole tool first |
| Tools send every key they don't use | Flab would see what you type in a tool, and tools could fake any shortcut |
| Tell the library in each tool which keys are Flab's | A tool would learn what you chose, and could take those keys for itself |
| A list of keys in the core | Only the page acts on keys. The core keeps what you chose as text |
| Trust every request | A tool could take the keyboard while you type somewhere else |
| **Asking** | |
| The tool asks by itself | A tool that means harm wouldn't |
| Ask for every action | People stop reading, and then the question protects nothing |
| Undo instead of asking, for everything | A cancelled run and an opened address can't be taken back |
| Ask before every link, with its whole address | It was like that. A tool that shows tickets asked with each of them, so nobody read it. |
| One yes for all links of a tool | Then any server could get what the tool reads, and nobody would see which one |
| Know the addresses that a command printed | The tool gives values to a command, and one that prints them again would let it put anything into an address |
| Let the sandbox open windows (`allow-popups`) | A tool could send out everything it reads in one address, without anyone seeing it |
| Show only the host of a link that a tool put together | What leaves your computer is in the rest of the address |
| **Pointing** | |
| Send a picture | Not every model can read one, and it can show more than you meant |
| Give the shell access to the frame | It would end the isolation |
| Mark every element with its line during the build | It works only for some ways of writing code |

## Consequences

- **Isolation costs time and memory.** Opening a viewer takes about 50 ms instead of 12, and eight viewers use about 150 MB instead of 20 ([experiment 3](../experiments/0003-frames-speed-and-network.md)).
- **Full protection needs Chromium 152 or later.** In Firefox a tool can still send data out through host names and WebRTC, and the page says so once ([experiment 13](../experiments/0013-tools-in-firefox.md)). In a Chromium older than 152, and in browsers that don't say which Chromium they are made from, the page warns once too. Flab's desktop app keeps tools offline by itself ([experiment 81](../experiments/0081-can-flab-be-a-desktop-app-with-tauri.md)), and there the page doesn't warn: it knows the window by `FlabApp/<version>` at the end of its user agent. That changes only words. Nothing trusts it, and the server never reads it. Other browsers haven't been tested.
- **In WebKit all tools share the process of the page,** in Safari and in Flab's window. A tool that loops freezes Flab, and one that also sends messages takes gigabytes within seconds. Flab's window ends such a page at a limit ([0108](0108-the-desktop-app.md#a-tool-that-takes-too-much-memory)). Because of that limit a tool in the window has no WebGL, and in a browser it does. In Safari nothing of ours can.
- **The conversation stays an isolated tool like any other.** On a computer that is four times slower it doesn't keep the limit for late frames reliably (experiments [24](../experiments/0024-a-long-conversation-in-its-frame.md) and [40](../experiments/0040-the-conversation-tool-on-a-slow-computer.md)). [Measured again](../experiments/0077-the-real-conversation-tool-with-a-long-conversation.md), 500 messages keep it, and longer ones don't reliably.
- Menus and pop-ups inside a tool are limited to its panel.
- Flab keeps the keys of its actions for itself, and a tool can't use them. Another action takes one line in the list, and what it does in the shell. The one for the terminal counts only from Flab's own tools ([0110](0110-a-terminal-is-a-part-of-flab.md#on-the-page)).
- A tool without the library passes the keys on too, since Flab's script does that. It can't be pointed at. You can still describe the part in words.
- An action that a tool adds says itself whether Flab asks before it ([0017](0017-tools-communicate-through-flab.md)).
- Flab records which tool answered a question ([0027](0027-signing-in-a-page.md)).
- A tool could lie about its part. The agent then looks in the wrong place, and you see that in the preview.

## See also

[Extending Flab](../extensions.md#how-tools-work-together) · [Architecture](../architecture.md#trust) · [Experiment 2](../experiments/0002-frames-that-freeze.md) · [0015](0015-three-ways-to-make-a-tool.md), for asking an agent to change the part
