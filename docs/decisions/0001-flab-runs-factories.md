# 0001. Flab runs factories itself, as one Rust program with a page in the browser, and daily work comes first

**Accepted** on 23 December 2026. Since 25 December 2026 the second engine and your own automations at a time are in V1.

## Context

The earlier design was a workspace around other tools. It observed work that other systems ran. The vision asks for more: a place to experiment with software factories and a control plane that runs them. Coding tools such as OpenCode and Claude Code run a session. Nothing we found lets one person design, run, compare and improve the system that does the work.

The core has to run unattended for weeks and install as one file. Making a tool has to be quick for people and agents. These are different needs, and they meet at the API.

The first plan put experiments second, because they are the heart of the vision. But a good comparison needs real cases, and those come from daily use.

Tests with a real model are slow, cost money and never give the same result twice. During our first engine test, the free model ran out of quota halfway.

## Decision

### What Flab is

- Flab replaces the screen people work in, including the conversation. A session is one way into the work, not the centre of the product.
- Products and factories are the two main things in Flab. Work items, sessions and runs belong to them.
- Flab schedules, runs, limits and recovers factories itself. External factories, such as Forkline, are optional connectors.
- Flab doesn't replace the agent loop (model calls, tools, context). Existing engines do that. We write our own only if experiments show where they hold us back.

### The stack

- Core and runner: Rust, one binary.
- Storage: SQLite, plus files. Work items and runs are files now, and SQLite is an index of them ([0032](0032-work-items-in-files.md)).
- API: HTTP and JSON, with server-sent events. 20 ms after the last of a burst follows an empty comment, because WebKit holds back the end of a burst until more arrives ([experiment 84](../experiments/0084-what-the-tests-found-in-webkit.md)). The same operations are offered to agents over MCP.
- UI: Svelte 5 and TypeScript, served by the core and opened in any browser.
- Linux first, then macOS. A desktop app can come later.

The whole table is in [Tech stack](../stack.md).

### The order of versions

- **V1, daily work:** a full working day in Flab, with tools you made yourself.
- **V2, compare and improve:** cases, experiments and promoting a factory.
- **V3, unattended work:** automations of products, a server, phone access, connectors and crash recovery.
- V1 is for one person, on Linux, in the browser, on their own computer, with OpenCode and Claude Code as engines ([0100](0100-claude-code-through-an-adapter-of-flabs-own.md)).
- One's own automations at a time are in V1. They start a conversation on your computer, and nothing of a product ([0021](0021-triggers-in-products.md#one-of-your-own)).
- Flab is its own first product. V1 was to be done after a week of building Flab in Flab. Since 31 December 2026 the tasks of [milestones 1 and 2 of the workspace](../plans/workspace-and-harnesses.md#the-order-of-work) are the test instead, and work goes on without a pause.
- Screens adapt to a phone in V1. Access from a phone waits for V3, because it needs secure remote access.

The steps are in the [plan](../plan.md).

### Tests use a fake model

- `flab-fake-model` is a small server with the same API as a model provider, which gives scripted answers.
- Runner tests use two engines: a scripted ACP agent for exact control, and the real OpenCode with the fake model.
- Tests use temporary home folders, work offline and never touch the user's own OpenCode data.
- Real models are used only for trying Flab by hand.

## Alternatives

| Option | Why not |
| --- | --- |
| **What Flab is** | |
| A layer above OpenCode and an external factory | It can observe factories but not improve them. It also repeats much of what OpenCode's own server already does. |
| Our own agent loop from the start | A lot of work before Flab does anything useful, and it takes away the chance to compare engines. |
| A hosted service | Local-first means your hardware, your data and no account. |
| **The stack** | |
| TypeScript for everything | Attractive while factories were going to be code. Once they became YAML, reliability and a single file mattered more. |
| WebSockets | Server-sent events are enough for one direction, and are easier to resume from a cursor. |
| A desktop app first (Tauri) | Uses a different web engine on each system, and tools depend on isolation that we've only confirmed in Chromium. |
| A database server | Something to install and maintain. One Flab needs one file. |
| **The order of versions** | |
| Experiments second | There would be nothing real to compare. |
| Unattended work early | It needs limits, recovery and trust that daily use builds. |
| Phone access in V1 | It adds remote access and its security to the first version. |
| **Tests** | |
| Recorded answers from a real model | They break whenever a prompt changes. |
| Only the scripted agent | It wouldn't notice when OpenCode behaves differently. |

## Consequences

- Flab is responsible for scheduling, limits, recovery and evidence. The earlier design left these to others.
- The same Flab has to run on a laptop and on a server you own, so work can continue when the laptop closes.
- Flab stays out of code editing, issue tracking and Git hosting, and connects to the tools that do them.
- Someone making a tool never sees Rust.
- Flab depends on the browser's isolation ([0014](0014-isolated-tools.md)).
- Until V3 someone is watching, and runs start by hand. A conversation of yours that starts at a time waits with its questions until you're there.
- The first unattended factory is dependency updates: frequent, similar every time and easy to judge.
- Factories, limits and restarts are tested in seconds and at no cost.
- Whether a prompt works well isn't tested here. That is what experiments are for in V2.

## See also

[Vision](../../README.md) · [Architecture](../architecture.md) · [Tech stack](../stack.md), with [testing](../stack.md#testing-without-a-model) · [Plan](../plan.md) · [The earlier design](../research/earlier-design.md) · [Embedding tools](../research/embedding-tools.md)
