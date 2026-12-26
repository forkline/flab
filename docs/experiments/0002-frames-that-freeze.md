# 2. Can a stuck tool freeze the others?

23 December 2026 · Chromium 161 on Linux · Led to [0014](../decisions/0014-isolated-tools.md)

## Question

Every tool runs in a sandboxed frame. If one enters an endless loop, does it freeze Lab's page or the other tools? Does closing it end the loop?

## Setup

A page with two sandboxed frames. One gets a message that starts `for(;;);`. We then check whether the page answers, whether the other frame answers, and how much processor time the browser uses after the stuck frame is removed. We tried four ways of giving a frame its address.

## Result

| Address of each frame | Page | Other frame | After removing the stuck one |
| --- | --- | --- | --- |
| `srcdoc` | Works | **Frozen** | Loop goes on, one core fully busy |
| Same host as the page | Works | **Frozen** | Loop goes on |
| Another port, shared by the tools | Works | **Frozen** | Loop goes on |
| **A host for each tool**, such as `a.localhost` | Works | **Works** | Loop ends |

A host for each tool under one shared parent, such as `a.lab.localhost` and `b.lab.localhost`, works too. That matters for a Lab on a server.

## What follows

- Frames with the same host share a browser process, even when each one is sandboxed.
- Every opened tool gets a random host, `<random>.localhost`, on the same port as Lab.
- A heartbeat finds a stuck tool after about four seconds, and Lab offers to reload it.

**Not tested:** Firefox and Safari.

## Repeat it

`pnpm test` in `ui/`. See `stuck.spec.ts`, including the case "without a host of its own, a stuck tool would freeze the other tools".
