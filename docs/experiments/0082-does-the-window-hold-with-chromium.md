# 82. Does the window hold with Chromium, Tauri 3 and CEF?

27 December 2026 · Tauri 3.0.0-alpha.7, `tauri-runtime-cef` 3.0.0-alpha.8 (13 December), CEF 156.0.30 with Chromium 156.0.8078.96, GTK 4, Linux x64 · For [0014](../decisions/0014-isolated-tools.md), [0027](../decisions/0027-signing-in-a-page.md) and [0107](../decisions/0107-distribution-name-and-licence.md)

## Question

[Experiment 81](0081-can-flab-be-a-desktop-app-with-tauri.md) built the window with WebKitGTK and found a tool isolated worse there than in a browser. Tauri 3 has a runtime that brings Chromium along (CEF). Does the same prototype hold with it, and what does it cost?

**Short answer:** yes. A tool is isolated as in Chromium with no settings at all, and none of the faults of WebKit appear. The cost is the engine: 157 MB to download, a release of Flab for every security fix of Chromium, and a runtime that is still alpha. **Recommendation: build the window with WebKit now, and change to CEF when it is stable.**

| | Tauri 2, WebKitGTK | Tauri 3, CEF |
| --- | --- | --- |
| Ways out of a tool | None, with four settings | None, with no settings |
| A tool loops for 20 s | The whole page is frozen | The page goes on, "isn't responding" after 3.8 s |
| Sandbox of the tools | Off; on with a few lines of the app | On |
| Faults of the page | 7, and a notice that doesn't belong | 1 |
| Download and disk | 4.4 MB, the engine is the system's | 157 MB and 383 MB |
| Oldest systems | Ubuntu 22.04, Debian 12; not AlmaLinux 9 | Ubuntu 24.04, Debian 13 (GTK 4.14) |
| Fixes of the engine come from | The distribution | Flab, about every week |
| Cold and warm start | 0.54 s and 0.48 s | 0.81 s and 0.82 s |
| Memory, idle CPU | 367 MB, 0% | 537 MB, 1% |
| Wayland | Yes | Only through XWayland |

## Setup

As in [81](0081-can-flab-be-a-desktop-app-with-tauri.md): a program whose one window loads the page of a real `flab serve`, in a namespace with its own network, name server and X server. The sandbox was set to `Required`. Chromium's debugging port was open for the tests only. Where a window manager mattered, the program ran in sway 1.12 through XWayland. The times are a new run of all of them on one machine, without a graphics card.

## Result

### What a tool can send out

The 44 ways, by name and by address, with the headers that Flab sends today and nothing else: **nothing left the computer**, and no WebRTC packet, to this computer neither. 41 of the 44 got out from a page without a policy. Speculation rules, the DNS prefetch of a link and a popup didn't, so they say nothing. Flab's page takes it for a Chromium that keeps tools offline.

**The program itself calls Google.** Within two minutes it looked up `update.googleapis.com`, `clients2.google.com`, `redirector.gvt1.com`, `www.google.com` and `www.gstatic.com`, to check for updates and ask the time. It was the same with component updates, Safe Browsing and spell checking switched off, and with the runtime's proxy option set to a proxy that isn't there.

### A tool that loops, and the sandbox

While a tool looped for 20 seconds, the page and another tool were never silent for more than 53 ms, and Flab said the tool isn't responding after 3.8 s.

The processes of the tools ran with a system call filter, in namespaces of their own for users, processes and the network. No setuid helper was needed. Where the system gives no user namespace, the program **ends with "No usable sandbox!"**. It never ran without. Leave the file `chrome-sandbox` out: beside the program and not owned by root, it makes the message about itself. The default policy, `Auto`, drops the sandbox with only a line in the log in an AppImage on such a system (read in the source, not tried).

**Ubuntu 23.10 and later** give user namespaces only to programs with an AppArmor profile. An install through npm can't add one, so we expect the program not to start there until somebody adds it as root. We couldn't try it.

**WebKit can have its sandbox after all,** without a change to wry: the app makes a WebKit context with the sandbox on, and hands Tauri a view of it that the window's view is related to (`with_related_view`). The tools ran with a filter and their own view of the files; tools, the clipboard and dragging a panel worked, and the settings of 81 still stopped everything that a page without a policy tries by itself (navigations weren't tried again). Without user namespaces the program ends. It costs about 30 ms of a start. wry's handlers for downloads and for WebDriver stay on its own context, so they would have to be connected to ours (read in the source). The same restriction of Ubuntu stops this sandbox too.

### Tauri's commands

With no capability, every command was refused from the page. The two holes of 81 are both there:

- The runtime puts `window.ipc` into **every frame**, also a tool's, and it can't be taken away. Tauri refuses the messages for want of a key and prints the right key to stderr for each: a tool sent 20,000 in 140 ms. So the app must not keep stderr without a limit.
- The page can navigate to `http://tauri.localhost`, and a command of the app then answered. The navigation guard closes it.

### Flab's page

**The faults of 81 don't appear:** a change showed after 0.13 s at most; a press on a conversation, a link to a heading in a tool, and "Open it" for an outside link worked; and closing the window while the page asks to stay showed "Leave site?" by itself. The window's title needs the same handler as in WebKit. Downloading wasn't tried.

**One new fault:** after a question of Flab closes, the keyboard doesn't come back to the tool that asked. When the dialog says `close`, the focus is still on its button, so `giveBack()` in `ui/shell/src/App.svelte` does nothing. Windows of Chromium 159 and 161 had it on `body` by then. It can be mended in Flab.

**The browser tests** of the `core` project, run in the program over its debugging port: 677 of 721 passed. Of the other 44:

| Failed | Why |
| --- | --- |
| 25 | The test needs a second tab or touch, which that port doesn't give |
| 10 | They also fail in Playwright's Chromium in a window on that X server, and pass without a window |
| 3 | The test asks the browser for a time zone or waits for a new window, which it can't see there |
| 3 | Passed when run again |
| 2 | The fault above |
| 1 | Not traced |

The debugging port is off unless the program opens it, and a release ignores Chromium's switches on its command line.

### Installing

- The program is 5 MB. With CEF, stripped, it is 383 MB on x64 and about 390 MB on arm64, **157 MB compressed** on each. 51 MB of it are Chromium's languages, of which Flab needs one. arm64 was only weighed, not run.
- It needs **GTK 4.14** (the runtime's window library asks for it), and NSS, ATK, D-Bus, CUPS, X11 libraries, gbm, xkbcommon, udev and ALSA. Built on Ubuntu 24.04 it needs glibc 2.34. On a 24.04 without a desktop it pulls in 132 packages. AlmaLinux 9 has GTK 4.12.
- **Through npm** it would be a package of its own that somebody installs on purpose, `@forkline/flab-app` with one package for each system: an optional dependency of `@forkline/flab` would make every server download it. npm carries packages of this size; `@openai/codex` for Linux is 163 MB compressed. We found no limit written down.
- **Licences:** CEF is BSD. Chromium's `CREDITS.html` names 492 parts, some under LGPL or MPL. The check of [0107](../decisions/0107-distribution-name-and-licence.md) can't read it, so somebody has to look, and again when the file changes.
- A first build took about 5 minutes with the download of CEF, and needs CMake and Ninja.

### How alpha it is

- Nine releases of the runtime from 13 September to 13 December, at least two of them with breaking changes.
- **It pins one exact CEF.** The one of 13 December pins 156.0.30, built on 13 November; CEF's branch 156 had five newer builds by then or the day after. Chromium has a stable release every two weeks and security fixes every week. To be current, Flab would release its app as often, and wait for Tauri or keep a fork. Whether a newer `libcef.so` of the same branch can be put in place of the old one, we didn't try.
- Open on Linux, from Tauri's issues: the main thread can use a whole processor when idle (not seen here), no keyboard on KDE's XWayland after switching back (not seen on sway), no class on the window, so a desktop can't tell it from others, and menu shortcuts don't fire.
- Wayland: the runtime always uses X11.

## What follows

**WebKit now, CEF when it is stable.** CEF is better wherever isolation and the page are concerned, and the page works in it today. But Flab runs other people's tools in that engine, so an old Chromium is a real risk, and today the runtime decides how old it is. WebKit's fixes arrive without a release of Flab.

What this costs until then: a tool that loops freezes the window. `flab` keeps opening the browser where the window can't, and the browser stays the better isolation.

Change to CEF when all of this holds: Tauri 3 and the runtime are no longer alpha; Flab can ship a CEF security release without waiting for Tauri, and its release workflow can do so unattended; Ubuntu's restriction has an answer; and somebody has looked at the credits.

**Little of the app would change:** the launcher, the socket, the server as a child, the navigation guard, outside links and the title are the same code. The engine's part, the proxy, WebRTC, preconnect, the message handler, the sandbox and asking the page before closing, goes away for a few lines that set up CEF. The work is in the build and the release.

**Not tested:** arm64 and Ubuntu's restriction as above, a real graphics card, GNOME, KDE, input methods, screen readers, the launcher with this program, macOS and Windows.

## Repeat it

As in 81, with `tauri = "=3.0.0-alpha.7"` without its default features and `tauri-runtime-cef = "=3.0.0-alpha.8"`, `Builder::runtime(Cef::default().sandbox(SandboxPolicy::Required))` and `#[tauri_runtime_cef::cef_entry_point]` on `main`. In a namespace, start the program as a user that isn't root (`unshare -U --map-user=1000`), because Chromium refuses its sandbox as root. For the browser tests, connect Playwright with `chromium.connectOverCDP` to a program that was built with `remote_debugging` for this.
