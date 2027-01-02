# Tech stack

**Status:** agreed on 23 December 2026.

| Part | Choice | Why |
| --- | --- | --- |
| Core and runner | Rust, one binary | Runs for weeks unattended on a laptop or a server, and installs as one file |
| Storage | Files for work items and runs, and SQLite as an index of them | Nothing to set up. One Flab, one data folder. The index can be [made again from the files](decisions/0032-work-items-in-files.md). |
| Definitions | YAML and Markdown in Git | Easy to read, review and share |
| API | HTTP and JSON, with server-sent events for live updates | Works from the UI, a command line and scripts |
| API for agents | An MCP server, `flab mcp`, with a few operations on the same core | Every engine we care about can already use MCP |
| Engines | Agent Client Protocol (ACP) | One integration covers OpenCode, Claude Code, Codex and others |
| UI | Svelte 5 and TypeScript, served by the core | Opens in any browser, and release builds have it inside the program. |
| Terminal | A pseudo terminal through `rustix`, with no `unsafe` code of Flab's own | `rustix` is small, maintained and in use already. The crates for pseudo terminals leave a moment in which another program that Flab starts would get the terminal. The screen is xterm.js 6 (MIT), a mature one with support for screen readers, and is loaded only when somebody opens a terminal. See [0110](decisions/0110-a-terminal-is-a-part-of-flab.md). |
| Window | Tauri 2 with the WebKitGTK of the system, in a second program | Small, and WebKit is fixed with the system. Only `flab-app` needs WebKitGTK, so everything else builds and runs without it. See [0108](decisions/0108-the-desktop-app.md). |
| Notifications | zbus, a D-Bus library in Rust, without its defaults and on Tokio | Flab talks to the desktop's own service, and a server without one needs nothing for it. See [0108](decisions/0108-the-desktop-app.md#a-notification-besides-the-window). |
| Tools | Web pages in isolated frames, with a small TypeScript library | Agents write web UI well, it reloads instantly, and browsers already isolate it |
| Extensions without a page | TypeScript in QuickJS-NG, in a locked process of `flab` itself | Small, starts in milliseconds, and needs no Node. See [0075](decisions/0075-where-typescript-runs.md). |
| Compiled extensions | WebAssembly components in Wasmtime, in a locked process of `flab` itself | One file for every system, and any language that makes components. See [0075](decisions/0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache). |

Linux first, then macOS.

## Runners

Each run gets its own small process, the **runner**. It starts the engine, holds the ACP connection, runs the checks and writes everything to disk. The core can crash, restart or be upgraded, then pick up where it left off.

Later it is also the natural place for running work on another machine.

This comes from a test on 23 December 2026 with OpenCode 2.6.6. An agent was running a 10-second command when we interrupted it:

| What happened | Running command | Conversation |
| --- | --- | --- |
| Client left, OpenCode's server kept running | Finished normally | Saved |
| OpenCode's server was killed | Lost | Saved, with no clear outcome |
| The ACP agent process was killed | Lost | Saved. It could be loaded and continued. |
| The ACP connection closed, as when the app dies | Lost: the agent exited too | Saved. It could be loaded and continued. |

After reloading, the engine once still listed the dead command as running, so Flab trusts its own record of what the runner saw.

The details are in [experiment 1](experiments/0001-interrupting-an-engine.md). So work survives only if the process holding it does, and that process shouldn't be the core.

A run folder has a lock, so only one runner works on it. The lock can outlive its owner for a moment, because a child process still holds a copy, so Flab doesn't conclude a state from the lock alone. A run shows its question before the runner that asked is gone, so an answer waits a few seconds for the lock before it takes the holder for another runner.

The core stops a runner only through the run's own cancel request, and a runner stops only its own direct child. Flab never searches the system for processes to stop them. See [0008](decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started).

The runner is started in a process group of its own, so Ctrl-C in the terminal doesn't reach it. Flab never signals that group.

The runner syncs the events that must survive a power cut, and [0012](decisions/0012-record-before-acting.md#what-is-synced-to-the-device) lists them. Opening a record also syncs the run folder and the folder it's in. `run.json` and `stage.json` are synced before they get their name.

## When a turn has ended

An engine can end a turn while agents that it started still work. After such a turn, the runner waits in this order. See [0007](decisions/0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more).

1. **While an agent works,** as the engine told it. There is no limit for that.
2. **While the main agent works.** The runner asks OpenCode every 200 ms, with a request that can't change anything. A message also waits if OpenCode doesn't answer within 5 seconds.
3. **For one more second,** in which nobody may work. It is five seconds if the latest agent ended and nobody reacted to it yet.

An engine that can't be asked has to be silent for 10 seconds after the main agent's last words. It is 60 seconds if something is still to be expected: an agent just ended, or the latest sign was a thought or a tool call.

The record says that the runner waited (`agents.waiting`), and whether the engine or silence ended it (`agents.settled`). An engine whose answer to the prompt has `flab/settled` in `_meta` says that nothing of it works any more, and the runner doesn't wait.

## Tools

- Every tool runs in a sandboxed frame with no network access and no access to Flab's own page. It reaches Flab only through messages that the core checks. Our own tools work the same way.
- Flab builds `main.ts` and the library into a page itself, with [rolldown](https://rolldown.rs). Each build is a process of its own with limits. You need no Node for a simple tool. See [0035](decisions/0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own).
- The library covers reading the model, following a selection, requesting an action and storing the tool's data. A tool can use any web framework, or none.
- Sandboxed frames don't stop a tool from using too much CPU or memory, so Flab must be able to close a stuck one.
- [MCP Apps](https://github.com/modelcontextprotocol/ext-apps) uses the same isolation approach, but is designed around chat apps. We follow its security model. Showing other people's apps waits until an engine can hand them on over ACP ([0028](decisions/0028-shape-of-blocks.md#mcp-apps-not-now)).

## Testing without a model

Flab's tests use a small fake model that gives scripted answers. Factories, crashes and limits can be tested in seconds, at no cost and with the same result every time. The test above already works this way.

Some tests use the real OpenCode and Claude Code, with that model in place of theirs, without an account. One whose engine isn't installed is skipped and says so. With `FLAB_REQUIRE_HARNESSES=1`, as in CI, it fails, and so does [a version that a harness doesn't list as tried](decisions/0007-acp-for-engines.md#every-promise-and-denial-is-tested).

One test reads the documents instead: every relative link in `docs/`, `README.md` and `AGENTS.md` has to lead to a file and a heading that exist, and so has every `docs/` path that the sources name. It is `crates/flab-factory/tests/links.rs`, and runs with `just test`.

The tests of Flab's window show it on a screen of its own with Xvfb, never on yours. They are left out, with a message, where Xvfb or WebKitGTK is missing. In CI a job of its own has both, and fails at a test that was left out. `cargo test` without a name leaves out `flab-app`, and `just test`, `just lint` and `just build` include it where WebKitGTK is.

## Risks to check early

1. **Isolated frames for everything.** [Measured](experiments/0003-frames-speed-and-network.md) on 23 December 2026 with Chromium 161: an isolated viewer opens in about 50 ms instead of 12, scrolling a 50,000-line diff is just as smooth, and eight viewers need about 150 MB instead of 20. A tool in an endless loop doesn't freeze the others. A conversation with 5,000 messages is smooth too, but not quite with a slow CPU ([experiment 24](experiments/0024-a-long-conversation-in-its-frame.md)). Full protection needs Chromium 152 or later. In Firefox, a tool can still send data out through host names and WebRTC ([experiment 13](experiments/0013-tools-in-firefox.md)).
2. **ACP coverage.** Usage and cost reporting may differ between engines, and Claude Code needs an adapter. We test two engines before relying on it.
3. **Engine permissions.** Flab relies on each engine's own settings and modes, and they differ. A conversation that you begin has full access, by the engine's own mode as with Claude Code, or by Flab's yes as with OpenCode ([0100](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-in-a-conversation-that-you-begin)). In our test, OpenCode 2.6.6 could be told to ask before its file tools write outside the working copy, but its shell still wrote there without asking. See [experiment 4](experiments/0004-writes-outside-the-copy.md).
