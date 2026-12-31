# 130. What do the real engines do when a test runs them without an account?

31 December 2026 · OpenCode 2.6.6, Claude Code 2.1.358, the fake model, Linux · For [0007](../decisions/0007-acp-for-engines.md#every-promise-and-denial-is-tested)

## Question

Can both engines run in a test that sees nothing of the person and reaches nothing outside the computer? And what did the tests find that [96](0096-what-opencode-can-do-beyond-a-turn.md) and [97](0097-what-claude-code-can-do-beyond-a-turn.md) don't say?

## Setup

- The tests in `crates/flab/tests/harnesses/`: an environment that starts empty, temporary home folders outside the person's own, a made-up key, and `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` set to a closed port of localhost, with localhost excepted.
- Claude Code with `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`.
- The connections and the files that were opened, traced with `strace -f`.
- The packages of npm: `@opencode/cli` and `@anthropic-ai/claude-code`.

## Result

### Outside the computer

Both engines work behind a proxy that leads nowhere.

| | OpenCode | Claude Code |
| --- | --- | --- |
| Tried to go out | Yes, at each start, for `models.opencode.ai`. It was the only name. | No |
| Connections on localhost besides the model's | To ports 1234, 8000 and 11434, at each start, where local model servers listen | None seen |
| Files of the person's settings or data | None opened | None opened. It also looks in the fixed folder `/home/claude/.claude/remote/`, whatever `HOME` says. |

So a model server that runs on the computer, such as Ollama on port 11434, is asked by the test's OpenCode. That stays on the computer.

### Modes of Claude Code

| Tried | What happened |
| --- | --- |
| `set_permission_mode` with `bypassPermissions`, in a session that began in another mode | Refused: "Cannot set permission mode to bypassPermissions because the session was not launched with --dangerously-skip-permissions" |
| `echo … > file` in the folder, in `acceptEdits` | It ran without a question |
| The same in `default` | It asked |

**Flab's adapter offers "Asks nothing" for every session, and doesn't launch `claude` with that option.** So choosing it in a session that began in another mode holds the message, with the words above. Nothing was changed about this here.

### Installing

Both packages put their program in place with a `postinstall` script. npm 12 runs it only for a package that is named in `--allow-scripts`, and not at all with `ignore-scripts`. The OpenCode that the tests use is `@opencode/cli`. The package `opencode-ai` has no version 2.6.6.

## What follows

- The tests for all harnesses run the real engines, on GitHub too, without a secret.
- "Asks nothing" for Claude Code needs a decision: offer it only where it can be chosen, or launch `claude` so that it can.

## Not tested

macOS. Other versions. Anything that an engine does without HTTP, such as a name asked from a server.

## Repeat it

Run `cargo build -p flab --examples` and then `FLAB_REQUIRE_HARNESSES=1 cargo test -p flab --test harnesses`. For the connections, put `strace -f -e trace=connect` before the test's program.
