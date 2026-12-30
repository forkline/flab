# 0014. Every tool runs in its own isolated frame, and the shell asks before a tool does what can't be undone

**Accepted** on 23 December 2026. Pointing at a part of a tool came on 24 December 2026.

## Context

Agents will write many of the tools, some of them while following text that they have read, and people will install tools from others. A tool must not reach your files, your network or other tools, and a stuck one must not freeze Flab. The question was whether our own tools could live with the same isolation and still feel fast.

Isolation leaves three things to settle:

- **The shell never sees the keys that you press inside a tool,** and that is where the keyboard is most of the time.
- **Some things that a tool can ask for can't be undone.** Cancelling a run ends the work of an agent. Opening a link sends the whole address to someone else's server, so a tool could put what it has read into it.
- **The shell can't look into a tool's frame,** and "make this wider" needs a "this".

## Decision

### Every tool has a frame, a host and a process of its own

- Every tool is a web page in a frame with `sandbox="allow-scripts"`. That includes ours.
- **Every opened tool gets a random host of its own,** so the browser gives it its own process.
- **A policy without network access:** a content security policy, plus `Connection-Allowlist` for what that misses.
- **A tool talks to Flab through one message port.** Flab checks each message against what the tool declared.
- **A heartbeat finds a stuck tool,** and Flab offers to reload or close it.
- **A tool can't draw outside its frame.** Flab draws the command palette, notifications, approvals and anything dragged between tools.
- **A tool that goes to another page is stopped.** WebKit says that a frame loaded also after a link to a heading in the same page, so the shell asks the page that it knows whether it is still there, and stops the tool if it doesn't answer.
- **An error names its file and line.** WebKit hides both for what a timer or an event throws in a page without an origin, so there the library runs those inside a `try`.

The parts are in [Flab UI](../../ui/README.md#how-isolation-works).

### A tool passes on Ctrl+K, and only while it has the keyboard

- The library watches for Ctrl+K (⌘K on a Mac) and sends a message without any content.
- **The shell opens the palette only if that tool's frame has the focus.**
- **A tool can open it at most twice in three seconds,** unless you ran a command in between. So a tool that keeps asking leaves you time to close it.
- When the palette closes, the keyboard goes back to the same place in the tool.

### The shell asks before a tool cancels a run or opens a link

**The shell asks, in its own dialog and with its own words.** The tool never sees the dialog and can't answer it.

| A tool asks for | The shell shows |
| --- | --- |
| `flab/run.cancel` | The title of the run as Flab knows it, and that it can't be undone |
| Opening a link | The full address. Only `http` and `https`. It opens from your press on the dialog's button, because WebKit opens nothing later, in a new tab that doesn't know where it came from. |

- **Only while the tool has the keyboard,** which means that you just did something in it. Otherwise the answer is no.
- **At most twice in three seconds,** together with the command palette. It may have been your press that was one too many, so the page says that nothing opened and that you can press again.
- **The way back has the focus,** so pressing Enter by accident changes nothing. It counts at once, and [the yes after half a second](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared), so a press that was for the tool is no yes.
- **For the tool, "no" is an answer like any other.**
- **Answering and resuming don't ask again when the tool came with Flab.** They are what you came for, and the question is already on the screen. For every other tool the shell asks before these too ([0035](0035-one-file-for-a-tool.md)). The core takes only one answer to a question.
- **When nobody knows whether an action happened, its result is `unknown`:** the reply got lost, or the core failed half way. The tool says so plainly and doesn't guess.
- **Starting a run belongs to the shell,** not to a tool. What it sends stays the same until you change what you wrote, so sending it again after a lost reply never starts a second run.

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
| Trust every request | A tool could take the keyboard while you type somewhere else |
| **Asking** | |
| The tool asks by itself | A tool that means harm wouldn't |
| Ask for every action | People stop reading, and then the question protects nothing |
| Undo instead of asking | An agent's turn can't be taken back |
| Let the sandbox open windows (`allow-popups`) | A tool could send out everything it reads in one address, without anyone seeing it |
| Show only the host of a link | What leaves your computer is in the rest of the address |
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
- Flab keeps Ctrl+K for itself, and a tool can't use it. Another shortcut goes the same way, with its own message and the same check.
- A tool without the library doesn't pass the keys on, unless it sends the message itself. It also can't be pointed at. You can still describe the part in words.
- A link takes two clicks.
- An action that a tool adds says itself whether Flab asks before it ([0017](0017-tools-communicate-through-flab.md)).
- Flab records which tool answered a question ([0027](0027-signing-in-a-page.md)).
- A tool could lie about its part. The agent then looks in the wrong place, and you see that in the preview.

## See also

[Extending Flab](../extensions.md#how-tools-work-together) · [Architecture](../architecture.md#trust) · [Experiment 2](../experiments/0002-frames-that-freeze.md) · [0015](0015-three-ways-to-make-a-tool.md), for asking an agent to change the part
