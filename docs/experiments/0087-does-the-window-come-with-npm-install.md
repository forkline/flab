# 87. Does the window come with `npm install`?

27 December 2026 · Flab 0.1.0-rc.2, Tauri 2.13.1, Rust 1.100.0, Docker 29.10 on x86-64 · For [0107](../decisions/0107-distribution-name-and-licence.md) and [0108](../decisions/0108-the-desktop-app.md)

## Question

The npm packages are to carry `flab-app`, Flab's window, beside `flab`. What has to build it, how large is it, does `flab` find it as npm installs it, and what happens where it can't start?

## Setup

- `flab-app` built in a container of Ubuntu 22.04 with `libwebkit2gtk-4.1-dev`, for x86-64, and across for arm64 with the arm64 packages of the same Ubuntu. `flab` built with zig as the release does.
- The install test of `packaging/install-test`, on Debian 13, Ubuntu 22.04 and Fedora with and without the libraries of the window, and its window case also on Debian 12 and Ubuntu 24.04 and 26.04, with a screen of Xvfb in each container and somebody who isn't root.
- For DNS prefetch and preconnect, a container of each distribution with `flab` as installed, a server with a page of the test in place of Flab's (`flab serve --ui`), and `/etc/resolv.conf` pointing at a name server that writes down what it is asked.

## Result

**Built on Ubuntu 22.04, the window needs glibc 2.34** and runs on every distribution tried. It can't be built like `flab`: it links to the libraries of WebKitGTK and GTK.

| | x86-64 | arm64, built across |
| --- | --- | --- |
| `flab-app` | 7.3 MB, 2.4 MB compressed | 6.6 MB, 2.3 MB compressed |
| `flab` | 78.6 MB | 68.2 MB |

The npm package of x86-64 is 32.6 MB to download and 86.7 MB unpacked. On Debian 12 and 13, Ubuntu 22.04 and 24.04 and Fedora, the package of WebKitGTK depends on GTK 3, `bubblewrap` and `xdg-dbus-proxy`, so naming that one package is enough.

**`flab` finds it as npm installs it.** With the libraries, the window opened and signed in from a global installation and from `npx`, on Debian 12 and 13, Ubuntu 22.04, 24.04 and 26.04 and Fedora, and WebKit's processes of the page had their filter for system calls. Without them, also through pnpm and Bun, `flab` said that a library is missing, not that the window isn't installed, and opened the browser.

**At first the window opened only on Arch.** The WebKitGTK of Debian, Ubuntu and Fedora is built without WebRTC, so it has no `PeerConnection` switch, and `flab-app` took that for a WebRTC that it couldn't switch off ([83](0083-is-a-tool-contained-in-flabs-window.md#which-webkit-has-which-switch)).

**A window that failed left the browser on a dead link.** The app said what was wrong before it had stopped the Flab that it started, `flab` took that one for a running one, and it ended a moment later. `flab` now waits for it.

**A test of the window took a newer WebKit for granted.** WebKitGTK 2.52 on Ubuntu 24.04 throws at `location.href = 'http://xn--0t.localhost'`, which 2.54 takes, so the page of the test stopped there. It goes on now.

**DNS prefetch and preconnect don't get out of the window.** A page asked 20 times for each, with another name each time, and a name server of the test was the only resolver. The control is a plain WebKit view with the same page. WebKit always skips the first lookup.

| | WebKitGTK | Control: names, connections | Flab's window |
| --- | --- | --- | --- |
| Debian 12 | 2.50.6 | 19, 20 | 0, 0 |
| Debian 13 | 2.54.5 | 19, 20 | 0, 0 |
| Ubuntu 22.04 | 2.50.4 | 19, 20 | 0, 0 |
| Ubuntu 24.04 | 2.52.6 | 19, 20 | 0, 0 |
| Fedora 45 | 2.54.5 | 19, 20 | 0, 0 |

`prefetch`, `preload` and a frame got nothing out in the control either, so they say nothing.

**A container of Docker has no window** without three of its protections lifted: its system call filter refuses the namespaces of WebKit's sandbox, its AppArmor profile refuses the mounts, and the parts of `/proc` that it hides keep the sandbox from mounting a new one. With them in place, `flab` said that the sandbox doesn't start, and opened the browser.

**Ubuntu's restriction of user namespaces** couldn't be tried: it is in Ubuntu's kernel, and the containers used another one. Of the `apparmor` packages, 24.04 has profiles named `unprivileged_userns` and `lxc-usernsexec` and none for `bwrap`, and 26.04 has `bwrap-userns-restrict`.

## What follows

The window is in the npm package of each system, beside `flab`. The release builds it on Ubuntu 22.04. A missing library gets the names of the packages, and a system without a sandbox gets the browser.

**Not tried:** the window on arm64, any real desktop, Ubuntu's restriction on an Ubuntu kernel, and the other ways out of a tool on these distributions. The workflows were checked with actionlint and their steps run by hand, not on GitHub.

## Repeat it

The install test as [Releasing](../releasing.md#try-the-packages-on-your-computer) says. For the ways out, the page adds `<link rel="dns-prefetch" href="//said-N.dns.test/">` and `<link rel="preconnect" href="http://127.0.0.2:8001/">` every 500 ms, with a listener on that address.
