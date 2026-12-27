# 81. Can Flab be a desktop app with Tauri?

27 December 2026 · Tauri 2.13.1, wry 0.58.2, WebKitGTK 2.54.5 (GTK 3), Linux · For [0014](../decisions/0014-isolated-tools.md), [0027](../decisions/0027-signing-in-a-page.md) and [0107](../decisions/0107-distribution-name-and-licence.md)

## Question

Flab is to get a window of its own, built with Tauri: `flab` opens it and gives the terminal back, `flab <folder>` opens it on that folder or gives the window of that folder the focus, and `flab serve` stays as it is. Before we build it: is a tool as isolated in that window as in a browser, does the page work in WebKitGTK, and how do windows, starting and installing work?

**Short answer:** with a few settings a tool can send nothing out, as in Chromium. It is still isolated **worse than in Chromium and in Firefox**: a tool that loops freezes the whole page, and the process that runs the tools has no sandbox as Tauri sets it up. The page works, with faults to fix first. [Experiment 82](0082-does-the-window-hold-with-chromium.md) found a way to switch the sandbox on, and tried Chromium in place of WebKit.

## Setup

- A small Tauri program whose one window loads the page of a real `flab serve` at `http://localhost:<port>`, signed in with a one-time link. The server was a build of this repository with the scripted engine, and a home and data folder of its own.
- Every window on an X server of its own (Xvfb, software rendering), in a Linux namespace with a network of its own: a name server that logs each lookup, listeners, and a capture of all packets. Windows on Wayland in a nested sway 1.12. WebKitWebDriver to drive the webview.
- The ways out of [experiment 13](0013-tools-in-firefox.md) and more, 44 in all, first from a page without a policy and then from a tool in Flab's page. Each by host name and by IP address. WebRTC also to this computer. Chromium 161 and Firefox 162 from Playwright in the same network. Firefox had the first 35.
- The browser tests of `ui/` (the `core` project) in Playwright's WebKit 27.2, which is **not** the WebKitGTK of a distribution.

## Result

### What a tool can send out

| From a tool | WebKitGTK, as Tauri sets it up | WebKitGTK with the settings below | Chromium 161 | Firefox 162 |
| --- | --- | --- | --- | --- |
| Requests, images, fonts, media, frames, workers, forms | Blocked | Blocked | Blocked | Blocked |
| Preconnect, a link with `target=_blank` | **Name lookup, and a TCP connection to any address and port** | Blocked | Blocked | **The host name got out** (also DNS prefetch and a download link) |
| WebRTC | **Packets to any address, this computer's too** | There is no `RTCPeerConnection` | Blocked | **Sent packets** |
| Navigating itself or the page, sending a form | Blocked | Blocked | Blocked | Blocked, but **a link to the page looked the name up** |

With the settings, no packet and no lookup left the computer after the tool had started. The ordinary page in WebKitGTK reached 35 of the 44 ways, so the other 9, DNS prefetch among them, say nothing about it (Chromium: 42).

What closes what, each tried alone:

| Setting | Closes |
| --- | --- |
| A proxy that leads nowhere for everything but `localhost` | Preconnect and the link, not WebRTC |
| WebRTC off | WebRTC |
| The WebKit features `LinkPreconnect`, `LinkPreload`, `LinkPreconnectEarlyHints` off | Preconnect and the link |
| A guard that allows navigation only to Flab's address | No leak. It is needed for [Tauri's commands](#tauris-commands) |

In Rust, inside `with_webview`, before the page is loaded:

```rust
let mut proxy = NetworkProxySettings::new(Some("http://127.0.0.1:9"), &["localhost", "127.0.0.1", "::1"]);
context.website_data_manager()?.set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
settings.set_enable_webrtc(false);
settings.set_enable_media_stream(false);
// Features by name, with WebKitGTK 2.42's `webkit_settings_set_feature_enabled`:
// PeerConnection, LinkPreconnect, LinkPreload, LinkPreconnectEarlyHints: false
content_manager.unregister_script_message_handler("ipc");
```

The hosts of the tools, `*.localhost`, still load with that proxy.

**The page, its storage and other tools** stay out of reach: the tool's origin is `null`, and the tests of `isolation.spec.ts` for this passed in Playwright's WebKit.

### A tool that loops freezes the whole page

WebKitGTK ran the page and every tool in **one process**. While a tool looped for 20 seconds, the page was silent for 20,005 ms, and Flab's own "this tool isn't responding" never appeared. The unstable feature `SiteIsolation` changed nothing. After a click, WebKit reports that its process isn't responsive (`is-web-process-responsive`). Ending that process and loading again brought Flab back, signed in, with every tool started anew. So the app can offer that. It can't do it unasked: a tool that loops as it starts would loop again.

Chromium and Firefox keep a tool with a host of its own apart ([2](0002-frames-that-freeze.md), [13](0013-tools-in-firefox.md)).

### The process that runs the tools has no sandbox

WebKitGTK 4.1 leaves its sandbox off, and wry doesn't switch it on. The web process had no system call filter and saw all files. Switched on before the first page, in a small GTK program without Tauri, it ran in bubblewrap with a filter and its own view of the files, and Flab loaded. From Tauri's `with_webview` it is too late: WebKit ends the program with "Sandboxing cannot be changed after subprocesses were spawned". The environment variable `WEBKIT_FORCE_SANDBOX=1` did nothing. Without the sandbox, a fault in WebKit that a tool makes use of has all your files. [82](0082-does-the-window-hold-with-chromium.md) switches it on from the app, with a view of a context of its own, and wry unchanged. Chromium and Firefox have such a sandbox on by themselves; we didn't measure theirs.

### Tauri's commands

With no capability for the window's address, every command and plugin was refused from the page ("not allowed by ACL"), and the page's policy blocked `ipc://`, `tauri://` and `asset://`. Two holes stay with Tauri as it is:

- A tool has no `__TAURI_INTERNALS__`, but it has the message handler `ipc`, because WebKit gives it to every frame. Tauri refuses its messages for want of a key, and **prints the right key to stderr** for each. A tool sent 20,000 in 61 ms, so it can fill a log.
- The page can navigate to `tauri://localhost`, which counts as the app's own page. A command of the app then **answered**.

Without the handler and with the navigation guard, both are gone, and the page works as before. It needs no Tauri command at all.

### Flab's page in the webview

**Works:** signing in with the link, after which the code is gone from the address; fonts; Night (following the system); tools; Ctrl+K in the page and in a tool; the clipboard, from the page and from a tool, with no setting; dragging a panel while arranging; reading and writing a conversation.

**Faults,** all seen in the real webview:

| What happens | Why, and what would fix it |
| --- | --- |
| **A change shows after 15 seconds,** not at once | WebKitGTK's `fetch` holds back the end of a burst of chunks until more data comes, and the next is the server's keep-alive. The same without Tauri. A comment from the server 20 ms after each burst fixes it: bursts at 4, 8 and 12 s were read at 4.022, 8.025 and 12.025 s |
| A press on a conversation in the list does nothing while the keyboard is in a field of Flab | `document.activeElement` stays on the field, and Flab wants the tool's frame there. A plain page with a frame did move it, so we don't know yet what in Flab makes the difference |
| "Open it" for an outside link does nothing | Flab calls `window.open` when the dialog closes, and WebKit no longer counts that as your press. It does from the press itself |
| A link to a heading inside a tool stops the tool: "It navigated away from its own page" | Not looked into |
| Closing the window drops what you hadn't sent | Ask the page first (`try_close`): WebKit then asks "Are you sure you want to leave this page?" |
| The window keeps the title "Flab" | Pass the document's title on |
| Downloading from the page does nothing | A handler, and `blob:` in the navigation guard. Flab's page downloads nothing today |
| The notice "This browser can't keep a tool completely offline" shows | The page has to know that it is in the app |

**The browser tests** in Playwright's WebKit: 665 of 721 passed. 55 of the other 56 failed again on a second run, and all 56 passed in Chromium.

| Failed | Why |
| --- | --- |
| 7 | The test uses what only Chromium has: the clipboard permission, its debugger for touch, or Chromium itself |
| 6 | They need a process for each tool, as above |
| 1 | WebRTC sends |
| 2 | An error in a tool shows "Script error." without its file and line |
| 12 | Something isn't in view in a low window or at phone size |
| 28 | Mostly the keyboard and whether a press counts. Not traced one by one. In those we read, a button stayed off or nothing happened |

### Windows

- `tauri-plugin-single-instance` hands a second start to the first program in under 0.1 s. But it goes by the app's name on the desktop's message bus: a start with **another data folder** went to the first program too, and without a bus both ran. A socket in the data folder is what Flab needs.
- A second window for a folder, and focusing an existing one, worked on X11. Closing the last window ended the program.
- On Wayland (sway), a window asking for the focus without a token got nothing, not even a mark. With the token of a window that had just been pressed, sway marked it urgent, and focused it where set to. **A shell in a terminal usually has no token**, so `flab <folder>` may not raise an open window. A new window did get the focus. GNOME and KDE weren't tried.

### Giving the terminal back

A small launcher started the program in a session of its own, with no input, its output in a log, and a pipe for "the window is there". It returned after 0.33 s, and the program outlived the terminal. A missing display, a missing WebKit library and a missing program each showed in the terminal with exit status 1, so falling back to the browser is easy.

### Time and memory

Median of 7 cold starts (a new profile each) and 6 warm ones, from starting the program to the title "Today · Flab" with its count, and memory 8 s later (PSS of all processes). Without a graphics card, on a machine with other work.

| | App | Chromium 161 with `--app` |
| --- | --- | --- |
| Cold start | 0.50 s | 0.28 s |
| Warm start | 0.47 s | 0.27 s |
| Memory | 396 MB in 3 processes | 452 MB in 19 processes |

### Installing

- Built on Ubuntu 22.04, the program is 4.4 MB and needs glibc 2.34, `libwebkit2gtk-4.1.so.0` and GTK 3. The launcher alone needs only glibc. `flab` today needs only glibc 2.28 ([0107](../decisions/0107-distribution-name-and-licence.md)), so **the window has to be a second program**: linked into `flab`, it would stop every server without a desktop from starting it.
- WebKitGTK 4.1 is in Ubuntu 22.04 (2.50.4), Debian 12 (2.50.6), Debian 13 and Fedora (2.54.5). **AlmaLinux 9 has none, also with EPEL.** AlmaLinux 10 has it only from EPEL. On an Ubuntu 22.04 system without a desktop it pulls in 193 packages.
- A desktop entry and an icon in `~/.local/share` were found and started, without root. The window's class is the program's name, so the entry has to be named after it.

## What follows

**Is a tool in the window as isolated as in a browser?** For the network, with the proxy, WebRTC off and preconnect off: as in Chromium, and better than in Firefox. As a whole: **worse than in both**, because of the frozen page, and because of the missing sandbox until that is switched on. As Tauri sets it up, without any of this, it leaks more than in Firefox: connections to any address.

What we would build:

- **Two programs.** `flab` as today, without WebKit, and `flab-app`, which is only a window: no command, no capability, no message handler, navigation to Flab's address only, outside links to the system's browser, the settings above.
- **`flab`** asks a running app through a socket in the data folder (with the folder and the activation token), and otherwise starts `flab-app` in a session of its own, with a log in the data folder and errors in the terminal. Without `flab-app`, or where it can't start, it opens the browser as today.
- **The server stays a program of its own.** The app uses one that runs, or starts `flab serve --until-stdin-closes` as its child, on the usual port, so that the pipe stops it also if the app crashes. A server inside the app would end with every fault of the webview.
- **Closing the last window stops the server that the app started,** and asks the question of the end of the day in the window first ([0021](../decisions/0021-triggers-in-products.md)). Runs go on in their runners, engines of conversations end after their idle time, tool commands end, and timed automations wait until Flab runs again: what "Flab runs" means today. Who wants times without a window runs `flab serve`, which the app leaves alone.
- [0027](../decisions/0027-signing-in-a-page.md) turned down a server that `flab` starts in the background and leaves behind. Here what runs has a window, and ends with it.
- **Before it is the default:** the sandbox, and the first four faults in the table.

The riskiest unknowns: whether a frozen page with a button to end it is good enough, when anybody's tool can cause it; Wayland focus on GNOME and KDE; and graphics drivers, which none of this touched.

**Not tested:** a real graphics card, GNOME, KDE, input methods, screen readers, touch, Paper and switching themes in the webview, the older WebKitGTK of Ubuntu 22.04 and Debian 12 (the feature names may differ), WebKit's storage inside Flab's data folder, macOS and Windows.

## Repeat it

The program isn't in this repository. It is a Tauri 2 app with `frontendDist` set to an empty folder, no capabilities folder and no window in `tauri.conf.json`; it makes a window on `about:blank`, applies the settings above in `with_webview`, then navigates to the link from `flab open --json --no-browser`.

Run it with `WAYLAND_DISPLAY` unset on an Xvfb of its own, inside `unshare -Urmnpf --mount-proc`, so that nothing reaches your desktop or your network, and the namespace takes its processes with it. Point `/etc/resolv.conf` there at a name server that logs, and give a `dummy` interface an address for the listeners.

For the browser tests in WebKit: a Playwright config that sets `browserName: 'webkit'` and no `channel`, on the `core` project.
