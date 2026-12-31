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

Then every mode was set from every other one, with `permissions.defaultMode` in the person's own settings, in those of the project, or in both, and again after `--resume`:

| Mode | Taken |
| --- | --- |
| `default`, `acceptEdits`, `plan`, `dontAsk` | Always |
| `bypassPermissions` | Only if the session began in it, by the person's own settings. Then also after any other mode, and after plan mode. |
| `auto` | If the model has it. The list of models in the answer to `initialize` says so with `supportsAutoMode`. Without it: "auto mode unavailable for this model". All that were listed have it, `haiku` (Haiku 5.5) too. Haiku 4.5 and Sonnet 4.5 don't have it. They aren't listed, and are taken by their full names, so only the refusal says it. |

- **A project's settings can take `bypassPermissions` away and not give it.** If they name another mode, the session begins in that one or in `default`, and `bypassPermissions` is refused. If only they name it, the session begins in the person's mode, or in `default`.
- **The settings can switch both off,** with `disableBypassPermissionsMode` (tried in the person's and in the project's) and `disableAutoMode` (tried in the person's). Nothing in the answer to `initialize` tells of the second: the models still say `supportsAutoMode`, and `auto` is refused when it is set ("auto mode disabled by settings").
- **After `--resume`, a session begins in the mode of the settings,** whatever it was in before, except after a turn in plan mode: then it begins in plan mode. If the settings name `bypassPermissions` by then, that one is taken too.
- **Changing from a model with `auto` to one without it** ends `auto`: Claude Code goes on in `default`, and says so before it answers.
- **Leaving plan mode** with a `setMode` that names a mode which the session doesn't take leads to `default`, without an error. Nothing ran without a question that shouldn't.
- **In `auto` and in plan mode, some commands were refused** with "Auto mode is unavailable: its safety check does not run for this session". That was with the scripted model. In `auto`, `echo`, `touch` and `rm` in the folder ran. With an account it may be different.

### Installing

Both packages put their program in place with a `postinstall` script. npm 12 runs it only for a package that is named in `--allow-scripts`, and not at all with `ignore-scripts`. The OpenCode that the tests use is `@opencode/cli`. The package `opencode-ai` has no version 2.6.6.

## What follows

- The tests for all harnesses run the real engines, on GitHub too, without a secret.
- Flab offers "Asks nothing" and "Auto" only where Claude Code takes them ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)). The tests choose every mode that a session offers. Whether Flab should be able to launch `claude` so that "Asks nothing" can always be chosen is open.

## Not tested

macOS. Other versions. `auto` with an account, and settings that an organisation manages. Anything that an engine does without HTTP, such as a name asked from a server.

## Repeat it

Run `cargo build -p flab --examples` and then `FLAB_REQUIRE_HARNESSES=1 cargo test -p flab --test harnesses`. For the connections, put `strace -f -e trace=connect` before the test's program.
