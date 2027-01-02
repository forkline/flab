# 0002. A small core, and everything else is an extension

**Accepted** on 23 December 2026

## Context

Flab is a tool for making your own tools. Design programs such as Affinity show the idea: many tools work on one document, and you arrange them as you like. In Flab the shared document is your product and everything known about it.

Extension systems often fail in one way: the built-in features use private paths, so extensions stay second class.

## Decision

- The core runs without a UI. It owns the shared model, runs factories, keeps history, enforces permissions and loads extensions.
- Everything else is an extension, including our own conversation and diff viewer. There are four kinds: tool, engine, connector and checker.
- Our extensions get no shortcuts. If ours need something the API doesn't offer, we fix the API.
- People, tools and agents use the same API and the same permission checks.
- One screen is built in: the [recovery screen](0105-the-recovery-screen.md), for when an extension breaks.
- What can't be a tool is a part of Flab, such as [a terminal](0110-a-terminal-is-a-part-of-flab.md).

## Alternatives

| Option | Why not |
| --- | --- |
| Eight plugin kinds, as in the earlier design | Too many concepts. Four cover the same uses. |
| Built-in UI plus a plugin API | The API is never good enough, because we don't depend on it ourselves. |
| Only declarative panels | Good for most panels, but a tool must be able to be anything. See [0015](0015-three-ways-to-make-a-tool.md). |

## Consequences

- The shared model and the API are the most expensive things to change later. Both stay small, and unstable until several quite different tools work on them.
- Every tool pays the cost of isolation, including ours. We measured it first. See [0014](0014-isolated-tools.md).

## See also

[Architecture](../architecture.md) · [Extending Flab](../extensions.md)
