# 89. What does an entry in the applications menu have to name, and what happens when it starts Flab?

28 December 2026 · npm 12.2.3, pnpm 12.29.0, Bun 1.4.5, Node 26.15.0, GLib 2.90.2, WebKitGTK 2.54.5, Linux 6.18, X11 without a graphics card · For [0108](../decisions/0108-the-desktop-app.md#in-the-applications-menu)

## Question

Where is the native `flab` after an install, and does that path stay? Does the desktop start an entry that names it, and does Flab behind the window then find your programs?

**Short answer:** with npm and Bun the path stays over updates, with pnpm it doesn't. GLib starts every odd path that we tried but one with a `%`. From the entry, Flab gets the `PATH` of the login shell, and says in a question of its own why it can't start.

## Setup

- The packed packages with a small program in place of `flab` that printed where it is, from the [registry of the install test](../../packaging/install-test/registry.mjs), installed with each package manager into a home folder of its own, then updated to a later version.
- `gio launch` on entries whose program was in a folder with a space, a backslash, quotes, `$`, a backtick, `%` or other reserved characters.
- The entry that `flab desktop` writes, in a release build, started with `gio launch` on a screen of Xvfb, from an environment with only `HOME`, `DISPLAY`, `XDG_RUNTIME_DIR` and `PATH=/usr/bin:/bin`. The home folder had a `.zshrc` that greets and adds a folder with a stand-in for `opencode`.

## Result

### Where `flab` is

| Installed with | Where the native program is | After an update |
| --- | --- | --- |
| `npm install -g` | `<prefix>/lib/node_modules/@forkline/flab/node_modules/@forkline/flab-linux-x64-gnu/bin/flab` | The same. The prefix moves with the Node of a version manager |
| `bun add -g` | `~/.bun/install/global/node_modules/@forkline/flab-linux-x64-gnu/bin/flab` | The same |
| `pnpm add -g` | `<store>/links/@forkline/flab-linux-x64-gnu/<version>/<hash>/node_modules/…/bin/flab` | A new folder. **The old one stays**, until `pnpm store prune` |
| `npx` | `~/.npm/_npx/<hash>/node_modules/…` | |
| `pnpm dlx` | `~/.cache/pnpm/dlx/<hash>/<id>/node_modules/.pnpm/…` | |
| `bunx` | `…/.bunx-<user>/…` in Bun's cache | |

The command that each of them puts in `PATH` needs Node: npm and Bun link to the launcher, a script for Node, and pnpm writes a shell script that runs Node. pnpm's folder for global packages has a new name after each update, so no path beside its store stays either.

### The entry

`desktop-file-validate` accepted every entry, and GLib started each program but the two with a `%` in their path. The specification writes `%` as `%%`, and GLib looks for the program before it reads that as one, so it takes the entry for one of a program that isn't there.

### The start

The window opened, and its First steps had found OpenCode, which was only in the folder that the `.zshrc` added. The login shell came from the account, because the environment had no `SHELL`. `flab-app` and WebKit's processes had the shell's `PATH`, and nothing of the greeting was in it.

With a database that isn't one, a question of `flab-app` showed "Flab couldn’t start" and the reason. Pressing Close left no process.

### The shell

bash and zsh with a home folder without any of their files answer `-i -l -c` in under 0.1 seconds, without a terminal and with nothing on stdin. With files that add much, such as those of `nvm`, it is longer.

## What follows

The entry names the native program, and a start of Flab puts itself there if that one is gone, or if it is a later version from the same store of pnpm. An entry for a program in a folder with a `%` is refused.

**Not tried:** any real desktop, such as GNOME or KDE, and whether their menus show the entry and icon at once; fish, which wasn't installed; Yarn; pnpm before 11, whose folders Flab only assumes; a notification that a desktop shows.

## Repeat it

Pack with `packaging/pack.mjs` and small programs, serve the folder with `packaging/install-test/registry.mjs`, and install with a `HOME`, `PNPM_HOME` and `BUN_INSTALL` of its own. The tests of `crates/flab-core/src/desktop.rs` start an odd path with `gio launch`. For the start, run `flab desktop` with a temporary `HOME` and then `env -i HOME=… DISPLAY=… XDG_RUNTIME_DIR=… PATH=/usr/bin:/bin gio launch ~/.local/share/applications/flab-app.desktop`.
