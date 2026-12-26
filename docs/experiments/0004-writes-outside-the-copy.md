# 4. Does an engine stay inside its working copy?

23 December 2026 · OpenCode 2.6.6 over ACP · Led to [0007](../decisions/0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab)

## Question

A run has its own copy of the repository. Does the engine ask before it writes somewhere else, such as your real checkout?

## Setup

The fake model tells OpenCode to write to a file in the original repository, once with its `write` tool and once with a redirect in its shell. The runner rejects permission requests by default, so a request would stop the write.

## Result

| Setting | `write` tool | Shell redirect |
| --- | --- | --- |
| Default | Writes, doesn't ask | Writes, doesn't ask |
| `OPENCODE_PERMISSION={"external_directory":"ask"}` | Writes, doesn't ask | Writes, doesn't ask |
| `OPENCODE_CONFIG_CONTENT={"permission":{"external_directory":"ask"}}` | **Asks** | Writes, doesn't ask |

## What follows

- A separate copy prevents accidents. It isn't protection.
- OpenCode's own setting covers its file tools and not its shell. Someone who needs more has to wrap the engine's command.
- Lab says this when you add an engine.

**Not tested:** Claude Code, Codex and newer versions of OpenCode.

## Repeat it

See `crates/lab-runner/tests/runner/opencode.rs`, which covers the last row's `write` case.
