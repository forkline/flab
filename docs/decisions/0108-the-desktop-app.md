# 0108. Flab opens in a window of its own, which is a second program that can only show it

**Accepted** on 27 December 2026. [A notification](#a-notification-besides-the-window) was proposed on 1 January 2027, and isn't built.

## Context

Until now `flab` served Flab in a terminal and opened a tab of the browser. The terminal had to stay open, the tab got lost among the others, and every browser isolates tools a little differently ([0014](0014-isolated-tools.md)).

A window shows tools that others wrote, signs itself in and starts Flab. So it must not give a tool more than a browser does. [Experiment 81](../experiments/0081-can-flab-be-a-desktop-app-with-tauri.md) built one with Tauri and WebKitGTK and found what is missing, and [experiment 82](../experiments/0082-does-the-window-hold-with-chromium.md) did the same with Chromium.

## Decision

**`flab` opens Flab in a window of its own and gives the terminal back.** `flab <folder>` opens a window about that folder. Where there can't be a window, `flab` opens the browser as before and says why in one sentence. `flab serve` and `flab open` stay as they were.

### Two programs

`flab-app` is the window, built with Tauri 2 and the WebKitGTK 4.1 of the system, 2.42 or later. `flab` has nothing of it inside, because a server without a desktop has no WebKit, and a program that is linked to it doesn't start there. Everything but `flab-app` still builds and is tested without WebKitGTK.

`flab` looks for `flab-app` beside itself and then in `PATH`. `FLAB_APP` names another one, and empty means none: then it is always the browser.

The npm packages of Flab [have both](0107-distribution-name-and-licence.md), beside each other. If a library of the window is missing, the sentence also names the package that brings WebKitGTK, and with it GTK and the sandbox's programs, on Debian and Ubuntu, Fedora and Arch.

### What the window can do

It shows Flab's page, and that is all. No command, plugin, capability or address of Tauri can be reached from the page. If one of these settings can't be made, there is no window.

| Setting | What it is for |
| --- | --- |
| **Tauri's message handler and scripts are taken out** | WebKit gives the handler to every frame, so a tool would have it too |
| **Only Flab's own addresses load,** in the window and in its frames. One that the app can't read is refused. | A page that leaves could be anybody's, or one of Tauri's |
| **A link to elsewhere opens in the system's browser,** and only on a real press | A tool could send something out in an address |
| **A proxy that leads nowhere,** for all but Flab's own port | Preconnect and the like ignore the page's policy |
| **WebRTC, WebTransport, preconnect, preload and prefetch are off** | The same |
| **A filter stops DNS prefetch,** and all pings with it | WebKit 2.54 has no switch for it, and looks names up past the proxy. A name can carry data. |
| **WebGL and WebGPU are off** | What they keep on a graphics card isn't in the size of a process, so [the limit](#a-tool-that-takes-too-much-memory) wouldn't hold |
| **WebKit's sandbox is on** | A fault in WebKit that a tool makes use of would have all your files |
| **The app has a cache folder of its own** | WebKit's sandbox lets a page's process change all of `~/.cache`, where other programs keep what they later run |
| **A process for each window** | A tool that loops stops its own window and no other |
| **No camera, microphone, place or notifications** | Flab asks for none of them |

**A switch alone is no proof.** Which switches WebKit has depends on its version and on who built it: most distributions leave WebRTC out, and then there is none for it. A switch that is missing could also have a new name. So before Flab loads, the app asks an empty page in the same window whether the feature is there, also when it has switched it off. If it is there, or nobody can tell, there is no window. Which question shows what, and which system has which switch, is in [experiment 83](../experiments/0083-is-a-tool-contained-in-flabs-window.md#which-webkit-has-which-switch).

**The sandbox is checked, not only asked for.** WebKit leaves it out in some containers without a word. So the app looks at the processes themselves: each one that shows a page needs a filter for system calls and its own view of the files. It looks before Flab's page loads, and again whenever another page is shown.

What WebKit keeps, such as the key of the signed-in page, is in `app/webkit/` in Flab's data folder, which only you can open.

### A folder dialog, besides the window

`flab-app` also shows things for `flab` without a window: a sentence that nothing else would show (`--say`), and the folder dialog behind ["Choose…" on Setup](0102-first-start-without-a-tour.md#settled-while-building) (`--choose-folder <folder>`). That one is a process of its own with GTK's folder chooser and nothing else, no WebKit, no page and no socket. It prints the chosen path as its bytes with a NUL after them, so that every name arrives as it is, and ends.

**The window gets nothing new.** The page asks Flab, as for anything else, also in a browser, and Flab starts the process with arguments only, without a shell. So there is still no command, message handler or address for a page or a tool to call.

- **It is the desktop's own dialog where there is a portal.** GTK 3 asks the XDG desktop portal for it only with `GTK_USE_PORTAL=1`, which Flab sets for this process, and shows its own where there is none.
- **Where `flab-app` isn't there or can't start,** such as without a library, `zenity` or `kdialog` shows the dialog, on KDE `kdialog` first. Without any of them there is no button.
- **It ends with whoever asked.** `flab-app` ends when its input closes, so also if Flab is killed. `zenity` and `kdialog` don't look at that: Flab ends them, and after a crash of Flab they stay until you close them.
- **It isn't tied to the window.** The desktop decides where it appears, and it can be behind the window, or on the screen of the computer that runs Flab when the page is on another one, so the page says both and offers to stop waiting. To put it in front, the app would have to tell Flab the window's number through its socket, which only takes what to show and gets no other message for this, and on Wayland the window would have to export a handle.
- **Tried with GTK's own dialog and with the GTK portal** ([90](../experiments/0090-a-folder-dialog-from-flab.md)). Not on KDE or GNOME.

### A notification, besides the window

**Proposed on 1 January 2027, and not built.** [When a conversation asks or comes back](0061-a-conversation.md#when-it-tells-you), and you don't look at it, a notification of the system says so.

**Flab itself shows it, not the window and not the page.** `flab serve` is the only one that sees every conversation, also while no page is open, and it is the same for the window and a browser. It talks to the desktop's notification service, `org.freedesktop.Notifications` on the session's message bus, with a library in Rust that needs nothing of the system. **The window gets nothing new:** a page still may not show notifications, and there is no command, message handler or address for one.

- **Each call has a time limit,** and no conversation, page or run waits for it.
- **Without a press where the service has none.** Some services only show text.
- **None where there is no desktop:** over SSH, in WSL, on a server, in a service that doesn't know the session's display, and where nothing answers on the bus. "Settings" says which of these it is. The list on the page shows everything as before. Flab [runs on Linux only](0107-distribution-name-and-licence.md) so far, so macOS and Windows have to be decided with Flab for them.
- **One Flab tells for each data folder.** If several serve it, a lock decides which one.
- **It ends with Flab.** Closing the last window ends the Flab that the app started, so nothing tells you about a conversation that goes on after that. Who wants it runs `flab serve`. Flab takes its notifications away when it ends. One that a crash left behind does nothing when you press it.

**A press goes the way that `flab` goes.** Flab remembers which conversation each notification is about. From the bus it takes only the number of a notification that it got from this service itself, and each counts once.

1. **If the app runs,** its [socket](#one-app-for-each-data-folder) is asked to show the conversation. The window that has it open already comes to the front, or else the one without a folder, which opens if it isn't there. That one goes to `#work/conversation/<id>` without loading again, so what you typed stays.
2. **Otherwise Flab opens as with `flab`,** at that conversation: in its window, or in the browser with [a link that leads there](0027-signing-in-a-page.md#signing-in). That is so also if a page is open in a browser already. It can be on another computer, and Flab can't tell, so the browser here might not be signed in.

The notification for several conversations opens Flab, where the list has those that need you first.

**So the socket learns to show a second thing:** a conversation, besides a folder. The message stays one, with one more field. Only an id fits in it: the app refuses an address, a path and everything else, and puts the address together itself. An id that this Flab doesn't know only shows the window. The socket still tells nothing but whether that worked. A page and a tool don't reach it, and whoever does could open the same address in any way.

The desktop gives each press a permission to bring a window to the front, which Flab passes on. So this should work on Wayland too, where a terminal has none. It has to be tried.

### A page that stops answering

In WebKit all tools of a window share one process with Flab's page, so **a tool that loops freezes the window**. Chromium and Firefox keep them apart.

WebKit reports that only after a key or the wheel, and not after a press of the mouse. So the app asks the page every two seconds whether it still answers. After three seconds without an answer, a bar of the app, not of the page, says that a tool keeps Flab busy, with "Wait" and "Start this window again". If that happens again within five minutes, the bar first offers the [recovery screen](0105-the-recovery-screen.md), where the tool can be turned off, because it would freeze the window again. The app never starts the window again unasked, because that drops what you typed.

### A tool that takes too much memory

A tool that sends messages in a loop makes its process grow by half a gigabyte each second, because the page never gets to read them. Within a minute that is all the memory of the computer, and other programs end. WebKit's own limit doesn't help: the thread that would check it is the one that the tool keeps busy.

So the app looks ten times a second how large the process of each page is, and ends it, through WebKit, at **2 GB**. On a computer with less than 8 GB it is a quarter of the memory, but never less than 1 GB. The longest conversation that we have, 5,000 messages with large edits, needs 0.7 GB. The window then says that a tool used too much memory, with "Start this window again", and the second time within five minutes with the recovery screen first. This is the one time that the app ends a page unasked: waiting would cost more than what you typed.

A tool can also make the app itself and WebKit's network process grow. Both have a limit of 1 GB. At the first, the app ends the page that is at work most. At the second, WebKit starts its process again.

**Memory of the graphics driver is in no size of a process,** and a chip without memory of its own takes it from the computer's. The app adds what the driver tells about it. NVIDIA's own driver tells nothing, and we had no other card to try it with. So a tool in the window has no WebGL, where it could take the most. **A canvas and the layers of a page can be on the card too.** Where the driver tells nothing, they remain uncounted.

If the app can't read the size of a process for five seconds, it ends the page as well.

Several windows can each stay below their limit and still fill a small computer. The numbers are in [experiment 85](../experiments/0085-a-tool-that-takes-all-the-memory.md).

### Flab behind the window

- **The app uses a Flab that already serves the data folder,** and leaves it running when it closes.
- **Otherwise it starts one as its child,** with `flab serve --until-stdin-closes`. The pipe ends it also if the app crashes. The app stops only this child.
- **If Flab ends unexpectedly,** the window says so and offers to start it again. Until then it reaches nothing, not even Flab's port, because another program can have taken it ([0027](0027-signing-in-a-page.md#consequences)). This holds also for a Flab that somebody else started.
- **The port is the one of the last time,** or 7373. If another program has it, it is the next free one, which is then kept, because a signed-in page belongs to its port.
- **Closing the last window** first runs the question about the end of the day, where one is due ([0021](0021-triggers-in-products.md)). The window first goes to an empty page, and after three seconds in any case its process is ended: WebKit would let it work for ten more without a window. Then the app stops its own Flab. Runs and conversations go on, because each has a process of its own ([0008](0008-one-runner-per-run.md)). While the end of the day runs, closing the window again closes it at once. If the page wants to ask first, as a browser's tab can, its question comes up. Today it does that for what Flab hasn't taken yet, and not for a message that you typed and didn't send.

### Signing in

It stays as [0027](0027-signing-in-a-page.md) has it. The app asks `flab open` for a link, through a pipe, and gives it to the page. The code is in no argument, log or title. If the page asks to sign in, such as after 30 days, the app gives it a new code, at most three times a minute. So nobody meets the sign-in page.

### One app for each data folder

A socket in the data folder reaches the running app. It takes one message, "show this folder" or "show [this conversation](#a-notification-besides-the-window)", with what the desktop gave to bring a window to the front. There is no secret in it and nothing else to ask for. The folder and the socket are only for you, the app checks who is on the other end, and a message has a largest size and one time limit for all of it. If the app runs and doesn't answer within 15 seconds, `flab` opens the browser and says why. A lock decides who the app is, so a socket that a crash left behind is nobody. Two `flab` at the same moment take turns.

**One window for each folder,** and one without. The folders of a product count as one, however they are written, and so does a repository that is no product yet. The window opens `#folder/<folder>`, and the page does the rest.

**A subcommand always wins** over a folder of the same name, which is reached with `./name`. A word that is neither gets the suggestion for a mistyped command.

`flab` refuses this inside a tool and a run, as before.

### In the applications menu

`flab desktop`, or the button in [Settings](0102-first-start-without-a-tour.md#setup-and-settings-share-nothing), writes a desktop entry and an icon, both inside of `flab`, into `$XDG_DATA_HOME` or else `~/.local/share`. `flab desktop --remove` deletes them. Nothing adds them by itself, and nobody is asked. Over SSH and in WSL, Setup doesn't show it.

- **Only files that say that they are Flab's** are written over or deleted, and never a link. Each is written whole or not at all.
- **No entry for a program that won't stay:** from the cache of `npx`, `pnpm dlx` or `bunx` it is refused, as inside a tool or a run.
- **It names the native `flab`,** not the launcher of npm, which needs a Node that a desktop session may not have ([experiment 89](../experiments/0089-flab-from-the-applications-menu.md)). With npm and Bun that path stays over updates. With a version manager of Node, npm's moves with Node, and pnpm has a new folder for each version, with no path beside it that stays.
- **A start of Flab keeps the entry working.** If the program that it names is gone, the one that starts takes its place, only in Flab's own entry, which is never made this way. While two installations are there, the entry stays. After an update pnpm keeps the old version in its store, so there a later version from the same store takes its place as well.
- **Started from the menu, Flab asks your login shell for `PATH`,** because a desktop session often lacks what a shell adds, such as the folders of `nvm` or `~/.opencode/bin`, and then no engine is found. It runs `$SHELL -i -l -c`, or the shell of your account, for at most 5 seconds, takes only `PATH`, and starts itself again with it. If the shell fails, Flab goes on with the `PATH` that it has and says so in `app/menu.log`.
- **Without a terminal nothing is only printed.** If Flab can't start, a question of `flab-app` says why, or else a notification, or else only the log. A link that signs in is never printed to nobody: without a window and without a browser, Flab says so and stops.

## Alternatives

| Option | Why not |
| --- | --- |
| Chromium, with Tauri 3 and CEF | It isolates better, and freezes nothing. But it is alpha, 157 MB, and pins a Chromium that gets old. [We change once that holds](../experiments/0082-does-the-window-hold-with-chromium.md#what-follows). |
| Electron | The same size, and a second runtime with Node in it |
| The browser with `--app` | Not every browser has it, and nothing tells when its window closes |
| One program | It wouldn't start on a server |
| The server inside the app | It would end with every fault of WebKit |
| Tauri's plugin for one instance | It goes by the name of the app, so another data folder reaches the first window, and without a message bus there are two |
| Leave Flab running after the last window | It hides a process from the person ([0012](0012-record-before-acting.md)). Who wants that runs `flab serve`. |
| Open the window without the sandbox, with a warning | Nobody can judge that warning |
| Add the entry while installing | No package has an install script ([0107](0107-distribution-name-and-licence.md)) |
| `Exec=flab` | A desktop session often doesn't have its folder in `PATH` |
| Notifications of the page | The window would have to allow them, a browser asks for a permission first, and without an open page there are none |
| Notifications of `flab-app`, or with Tauri's plugin | None with a browser, and the window would get a right that it doesn't need |
| `notify-send` for notifications | Older versions can't tell that somebody pressed, and it would be one waiting process for each |
| Start a frozen window again by itself | A tool that loops as it starts would do so for ever |

## Consequences

- [Experiment 83](../experiments/0083-is-a-tool-contained-in-flabs-window.md) measured each of these settings in the program as built.
- **Isolation is as good as in Chromium for the network, and worse for a tool that loops:** it freezes the window, and one that takes much memory costs you the page. In Chromium only the tool ends. The browser stays: `flab --browser`.
- **A tool that draws with WebGL works in the browser and not in the window.** There it gets no such context. None of Flab's own tools needs one.
- **What a tool can send out was measured with WebKitGTK 2.54.5 on an Arch system.** Elsewhere the app checks its settings, as above, and only DNS prefetch and preconnect were measured, on Debian 12 and 13, Ubuntu 22.04 and 24.04 and Fedora ([87](../experiments/0087-does-the-window-come-with-npm-install.md)).
- **The part of WebKit that talks to the network has no sandbox.** That is how WebKitGTK is made. A tool's code doesn't run in it.
- **On X11 every program can see the keys and windows of the others,** also the process of a page. The sandbox doesn't change that, and Wayland does.
- **Ubuntu 23.10 and later give a sandbox only to programs with an AppArmor profile.** WebKit starts its sandbox with `bwrap`. The `apparmor` package of Ubuntu 26.04 has a profile for it, that of 24.04 has none ([87](../experiments/0087-does-the-window-come-with-npm-install.md)), so we expect no window there until somebody adds one as root. Flab doesn't, and opens the browser. **Not tried on either desktop.**
- Raising an open window works on X11. On Wayland the desktop decides, and a terminal usually has nothing that allows it. So `flab` says that the window is open already.
- WebKitGTK is fixed with the system's updates, without a release of Flab. A system without them has an old WebKit.
- `npm install` brings the window, but not the libraries of the system, which npm can't, and no entry in the applications menu: [that is one command](#in-the-applications-menu).
- Where no window can open, a start from the menu opens the browser, and Flab serves in the background without a terminal until you log out.
- In a container that Docker makes as usual, the sandbox can't start, so there is no window there.
- The page and the tools have to work with WebKitGTK 2.42, which lacks some of what newer browsers have. The tool library fills that in, and the tests in WebKit take the same away ([experiment 86](../experiments/0086-what-the-oldest-webkitgtk-lacks.md)).
- **Not tried:** GNOME, KDE, a real graphics card, input methods, a screen reader, the window on arm64, macOS and Windows.

## See also

[Architecture, trust](../architecture.md#trust) · [Tech stack](../stack.md) · [0014](0014-isolated-tools.md) · [0027](0027-signing-in-a-page.md) · [0105](0105-the-recovery-screen.md)
