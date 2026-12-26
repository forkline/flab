# Embedding tools

Read on 23 December 2026 · Led to [0001](../decisions/0001-flab-runs-factories.md#the-stack) and [0014](../decisions/0014-isolated-tools.md) · Tested in [2](../experiments/0002-frames-that-freeze.md) and [3](../experiments/0003-frames-speed-and-network.md)

## What it means for Lab

Sandboxed frames are the right base. They aren't enough alone: they don't stop network access, endless loops or memory use. Each gap needs its own answer.

| Gap | Our answer |
| --- | --- |
| Network | Content security policy and `Connection-Allowlist` |
| Endless loops | A host, and so a process, for each opened tool, and a heartbeat |
| Memory | None yet. Unload tools that aren't visible, once it matters. |

## Sandboxed frames

- Without `allow-same-origin`, a frame has an origin of its own that never matches anything, so it can't reach Lab's page, cookies or storage.
- Never combine `allow-scripts` and `allow-same-origin` for a page from the same origin. It can remove its own sandbox.
- The `sandbox` attribute doesn't block requests. Only a policy does.

Source: [MDN, iframe](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/iframe)

## MCP Apps

An extension of MCP that lets a server deliver a small interface to a chat app. The specification of 26 January 2026 is stable.

- A tool points to a `ui://` resource, which the host shows in a sandboxed frame.
- The frame and the host exchange JSON-RPC messages.
- The default policy allows no network. The server lists the domains it needs.
- An action can be visible to the model, to the interface or to both.
- It has no saved state and no communication between views.

**For Lab:** we use the same isolation, but our tools follow selections, keep data and share kinds, which MCP Apps doesn't cover. It also assumes a chat. Supporting it later, as a way to show other people's MCP interfaces inside Lab, looks feasible. What OpenCode and ACP carry of it today is in [Interfaces that an agent makes](generated-interfaces.md#opencode).

Sources: [repository](https://github.com/modelcontextprotocol/ext-apps) · [specification](https://github.com/modelcontextprotocol/ext-apps/blob/main/specification/2026-01-26/apps.mdx) · [which clients support it](https://modelcontextprotocol.io/extensions/client-matrix)

## Tauri

A way to ship a web interface as a desktop app, with a Rust backend. Version 2.13 in December 2026.

- It uses the web engine of the operating system, so our isolation would have to be proven again on each system. `Connection-Allowlist` needs Chromium 152.
- We didn't find out whether a frame inside the main window can reach Tauri's own commands. Test that before trusting it with tools from others, or give tools a window without any capability.
- A program shipped next to the app runs with your full user account.

**For Lab:** the browser first. A desktop app is a separate project, and starts by repeating experiments 2 and 3 in each web engine.

Sources: [architecture](https://v2.tauri.app/concept/architecture/) · [security](https://v2.tauri.app/security/) · [isolation](https://v2.tauri.app/concept/inter-process-communication/isolation/) · [extra programs](https://v2.tauri.app/develop/sidecar/)

## The library

How a tool is made, and how the isolation is built, is in [the UI readme](../../ui/README.md).
