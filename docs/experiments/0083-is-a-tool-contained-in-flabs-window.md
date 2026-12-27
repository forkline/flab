# 83. Is a tool contained in Flab's window, as built?

27 December 2026 · `flab` and `flab-app` 0.1.0-rc.2 as release builds, Tauri 2.13.1, wry 0.58.2, WebKitGTK 2.54.5 (GTK 3), bubblewrap 0.13.1, Linux 6.18 · For [0108](../decisions/0108-the-desktop-app.md)

## Question

[Experiment 81](0081-can-flab-be-a-desktop-app-with-tauri.md) found with a prototype which settings keep a tool in. Do they hold in the window that Flab now has? What does the process of a page still see, and what happens when a tool loops or Flab ends?

**Short answer:** yes, since a fix of the same day. At first **a tool could send data out in host names** on WebKitGTK 2.54, which this record had missed ([below](#host-names-got-out)). No other packet or name lookup left the computer, nothing of Tauri could be reached, and the process of each page was in WebKit's sandbox or there was no window. Three things came up on the way and are fixed: the sandbox had all of the person's cache folder in it, a page that hung was noticed only after a key, and a window couldn't be closed while the end of the day ran.

## Setup

- The two release builds, with a home and data folder of their own and the scripted engine. Every window on an X server of its own (Xvfb, software rendering), in a Linux namespace with processes and a network of its own: a name server that logs each lookup, listeners, and a capture of all packets.
- The 44 ways out of experiment 81, from a tool in Flab's page: 35 that need no new page, and 9 that go to one. By name, by address, and to another port of this computer. The 9 once from a script and once after a real press on the tool. `curl` before it, to know that the listeners hear.
- The same once more in a debug build that WebKitWebDriver can steer, which the release build doesn't allow. There an ordinary page without Flab's settings went first, as a control.
- A page of ours in place of Flab's, for what Flab's own policy would stop before the window has to.
- What each process may see and do, from `/proc`.
- A tool that loops for 14 or 25 seconds.

## Result

### What a tool can send out

| From a tool | What was heard |
| --- | --- |
| 35 ways, by name | Nothing |
| 35 ways, by address and port | Nothing |
| 35 ways, to other ports of this computer | Nothing |
| 9 ways to another page, from a script | Nothing. The window stayed where it was, and no other opened. |
| The same after a press | Nothing |

The driven build gave the same. Its control, an ordinary page without the settings, reached 35 of the 44 ways, and WebRTC sent packets out and to this computer. The other 9, `webtransport`, `prefetch`, `dns-prefetch` and `popup` among them, say nothing about WebKit. For `dns-prefetch`, that hid a way out.

#### Host names got out

`<link rel="dns-prefetch" href="//secret.example.com">` makes WebKit look the name up, so whoever runs the name server of `example.com` reads what the tool wrote into it. WebKit leaves that out when the system has a proxy. It doesn't look at the proxy of the window. The first request always waits for the answer to that question, and each check had asked once, also the control.

A tool that asked 20 times, every half second:

| | Names that were looked up |
| --- | --- |
| The window as first built | **19 of 20** |
| With the filter | 0 |

WebKitGTK 2.48 to 2.52 has a switch for it, `LinkDNSPrefetch`, and older ones a setting. 2.54 has neither. But it asks the content filter of a page first, and takes such a lookup for a ping. So the app gives each window a filter that stops all pings, and Flab has no use for them. Without the filter there is no window.

There is no `RTCPeerConnection`, no `WebTransport` and no `navigator.mediaDevices`.

### Which WebKit has which switch

Read in containers from the list that WebKit itself gives, on 27 December 2026:

| | WebKitGTK | `PeerConnection` (WebRTC) | `LinkDNSPrefetch` | `SpeculationRulesPrefetch` |
| --- | --- | --- | --- | --- |
| Arch and its relatives | 2.54.5 | Yes | No | Yes |
| Debian 13, Fedora | 2.54.5 | No | No | Yes |
| Ubuntu 24.04 | 2.52.6 | No | Yes | Yes |
| Debian 12 | 2.50.6 | No | Yes | No |
| Ubuntu 22.04 | 2.50.4 | No | Yes | No |

All of them have `LinkPreconnect`, `LinkPreconnectEarlyHints`, `LinkPreload`, `LinkPrefetch` and `WebTransport`.

**Most WebKits are built without WebRTC,** so they have no switch for it. `RTCPeerConnection` was missing there also with WebRTC switched on. At first the app took a missing switch for a danger and opened no window on any of them. Now it opens on all of them, in containers.

There, Flab's page asked for DNS prefetch and preconnect 20 times each, with another name each time. In a plain WebKit view 19 names were looked up and 20 connections made, on each of the five systems. In Flab's window it was none. The page asked for that itself, not a tool, and the other ways out weren't tried there. [Experiment 87](0087-does-the-window-come-with-npm-install.md) has the numbers.

A missing switch can also mean that WebKit gave it another name, and then the feature would be on. So the app now asks the page itself, in the window that Flab will load in, with the same settings and Flab's address, and before anything is loaded:

| Feature | What shows that it is off |
| --- | --- |
| `PeerConnection` | No `RTCPeerConnection`, `webkitRTCPeerConnection` or `RTCDataChannel` |
| `WebTransport` | No `WebTransport`, in a page that counts as secure |
| WebGL | No context of the kind `webgl` or `webgl2`. It has a setting of its own instead of a switch. |
| WebGPU | No `navigator.gpu` |
| `LinkPreconnect`, `LinkPreload`, `LinkPrefetch` | `link.relList.supports(…)` says no. WebKit's loader goes by the same setting. |
| `SpeculationRulesPrefetch` | Without a switch: `HTMLScriptElement.supports('speculationrules')` says no. With a switch, WebKit says yes also when it is off, so there only the switch counts. |
| `LinkDNSPrefetch` | Nothing in a page: `supports` always says yes. The filter above stops it. |
| `LinkPreconnectEarlyHints` | Nothing: the answer of a server asks for it. Without the switch there is no window. |

In a bare view of WebKitGTK 2.54.5 with each switch on and then off, the answers were yes and no as in this table. WebRTC, WebGL, preconnect and preload are on there unless somebody switches them off. WebGPU is missing either way.

The app asks also where it switched a feature off, because that shows that the switch works. An answer that is neither yes nor no counts as yes.

### What a page can reach of the app

The page in place of Flab's has no policy, so only the window holds it. It found no `window.webkit`, `window.ipc`, `__TAURI__` or `__TAURI_INTERNALS__`, and neither did a tool. 20,000 messages to Tauri's handler: none was sent, and the log stayed as it was.

`fetch` to `ipc://`, `tauri://`, another port and an address outside failed. Going to `tauri://`, `http://tauri.localhost`, `ipc://`, `asset://`, `file://`, `data:`, `blob:`, `about:config`, another port, `127.0.0.1` with Flab's port or an address outside left the page where it was. Frames with such addresses stayed empty.

**An address that only WebKit can read** got through at first. Tauri allows what its own reader of addresses refuses, before Flab is asked. We gave WebKit 334,563 addresses that it takes, one for almost each character and for short coded names. Tauri's reader refused 24,716 of them, such as `http://xn--0t.localhost`. Now the app decides alone, and refuses them too.

**Links.** After a press, a link with `target=_blank` and `window.open` to `http://` opened in the system's browser, as one argument. Without a press nothing opened, and neither did `file://` and `mailto:` with one. A link to Flab itself opened a window.

### The sandbox

| | Process of a page | WebKit's network process | The app |
| --- | --- | --- | --- |
| Filter for system calls | Yes | No | No |
| Can get new rights | No | Yes | Yes |
| Own view of files, processes and network | Yes | No | No |
| Sees your home, products, Flab's settings and the token | No | Yes | Yes |
| Sees of Flab's data folder | `app/cache/`, and `app/webkit/mediakeys/`, which is empty | All | All |
| Sees the X server | Yes | Yes | Yes |
| Sees graphics, sound and camera devices | Yes | Yes | Yes |

A sign-in code was in the environment of none.

**The cache folder.** WebKit gives the process of a page `$XDG_CACHE_HOME` with the right to write, so at first it was all of `~/.cache`: a fault in WebKit could have changed a package that another program later installs. The app now has a cache folder of its own, in Flab's data folder, and doesn't start without it. After that no file of `~/.cache` was there. What Flab starts, such as an engine or the browser, still gets the usual one.

**Without the sandbox there is no window.**

| Tried | Result |
| --- | --- |
| WebKit's variable that takes the sandbox away, through `flab` | `flab` leaves it out. The window opens, with the sandbox. |
| The same, given to `flab-app` directly | "WebKit doesn't switch its sandbox on". No window. |
| No user namespaces, so `bwrap` fails | After 0.2 seconds `flab` opens the browser and says why. No window, and no process of the app stays. |
| `WEBKIT_FORCE_SANDBOX=0`, or the marks of a Snap or a container | The window opens, with the sandbox |

### A tool that loops

**This was too kind.** The tool here only looped. One that also sends messages in its loop took all the memory of the computer within a minute, and nobody can press a bar that fast ([experiment 84](0084-what-the-tests-found-in-webkit.md#a-tool-in-a-loop-can-take-all-the-memory)). Since then the app ends such a page by itself, as [experiment 85](0085-a-tool-that-takes-all-the-memory.md) measured.

- **WebKit's own report isn't enough.** It came 3 seconds after a key or the wheel, and never after a press or a move of the mouse. So the app asks the page itself. The bar then came 5 to 6 seconds after the loop began, with nothing pressed.
- "Wait" takes the bar away, and the page went on when the loop ended. If the page answers by itself, the bar goes too.
- "Start this window again" ended the one process, and Flab was back, signed in, at the same place.
- The second time, the bar offers the recovery screen first. It opened, signed in, with the button that turns the tool off.
- **A second window went on.** It has a process of its own, and changed to Runs while the first one hung.
- A question of the page itself, whether to leave, isn't taken for a hang.

### Starting and ending

- The app's Flab was its child, with the port of the last time, or the next free one when a stranger had that. Closing the last window took about 130 ms, and Flab and the socket were gone. A Flab that somebody else started went on.
- Three `flab` at once gave one app with two windows, for the two folders that they named.
- When its Flab was killed, the window said so, and "Start it again" brought it back on the same port. After the key of the page was deleted from the database, the page was signed in again without a word.
- No code was in an argument, the log or a title. The folders are `0700`, and the socket and the log `0600`.
- "Run it first" started the end of the day. Closing the window once more ended the app after 0.5 seconds, and the conversation went on to its end without it.
- `flab` for a folder that has a window brought it to the front on X11, with the window manager of Xfce. On Wayland, with a sway that had no screen, a new window opened, in the sandbox and in front, and an open one stayed where it was.
- The first window was there after 0.5 seconds, another one after 0.3.

## What follows

- The settings are in [0108](../decisions/0108-the-desktop-app.md#what-the-window-can-do), which each start makes or refuses.
- The tests of `flab-app` repeat what works on any computer: the sandbox, the messages, the addresses, signing in, the bar, and starting and ending. The packets and the killed Flab need a namespace, so they stay here.
- **A message that you typed and didn't send is lost when you close the window,** without a question, as in a browser's tab. The page would have to ask.
- When WebKitGTK gets a new major version, this is to be done again: its sandbox decides what it shows, and that isn't written down. A new version can also bring a new way out without a new switch, as 2.54 did.
- **A way that the control doesn't reach is not measured.** It needs another try, or the source.

**Not tried:** a real fault of WebKit, the ways out on Wayland, GNOME and KDE, and, but for the two above, with any WebKitGTK but the 2.54.5 of an Arch system, and Ubuntu's AppArmor profiles. On a computer with X11, the process of a page can still see what other programs show.

## Repeat it

`cargo build -p flab-app && cargo test -p flab-app` for what the tests cover, with Xvfb and `bwrap` there.

For the rest, the namespace of [experiment 81](0081-can-flab-be-a-desktop-app-with-tauri.md#repeat-it). The tool begins by itself when its panel opens, because nothing can steer a release build, and `xdotool` presses. Take a picture of each step: a press that went beside the tool also sends nothing. The driven build has the feature `automation`, which no release has.
