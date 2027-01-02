# Can Claude Code be given full access without beginning in it?

2 January 2027 · Claude Code 2.1.358, OpenCode 2.6.6, a scripted model instead of the real service, Linux · For [Claude Code through an adapter of Flab's own](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#full-access-in-a-conversation-that-you-begin)

## Question

Claude Code takes `bypassPermissions` only in a session that began in it ([130](0130-the-real-engines-in-a-test.md#modes-of-claude-code)). Its option `--allow-dangerously-skip-permissions` seems to change that. Does it, what becomes of the other modes and rules, and who else could then set that mode? And what does OpenCode have that is like it?

## Setup

- The installed `claude`, started as the adapter starts it (`-p` with stream-json in both directions), with a temporary home, a temporary repository, a made-up key, and `ANTHROPIC_BASE_URL` at a small server on localhost that answers from a script. No message went to the real service.
- Harmless commands: `touch` of a file in the folder, and of one in a temporary folder outside.
- The default mode in the person's settings, in the project's, in both and in neither.
- The [documentation of the permission modes](https://code.claude.com/docs/en/permission-modes) and of [the settings](https://code.claude.com/docs/en/settings-reference), read on the same day.

## Result

### The option

| Tried | What happened |
| --- | --- |
| With the option, and no settings | The session begins in `default`, as without it |
| With each of the six modes as the person's default | It begins in that one |
| With a project's default mode | `acceptEdits` and `plan`: begins in them. `auto` and `bypassPermissions`: begins in `default`. |
| `set_permission_mode` to each mode, from each other one | Taken at any time, `bypassPermissions` too, and again after leaving it |
| The same without the option | Refused, as in experiment 130 |
| After `--resume` of a session that was in `bypassPermissions` | It begins in `default`. With the option the mode can be set again, without it not, and it asks. |
| `disableBypassPermissionsMode: "disable"`, in the person's settings or in the project's | `claude` starts, and refuses the mode: "because it is disabled by settings or configuration". The other modes work. The same if the person's default is `bypassPermissions`. |

`get_settings` names the settings that count and each source with its own, so the person's default can be told from the project's.

**As root** `claude` ends at once with this option: "cannot be used with root/sudo privileges for security reasons". This is from the documentation and the text in the program. It wasn't tried.

### What is still asked in `bypassPermissions`

| Tried | What happened |
| --- | --- |
| `touch` in the folder and outside of it | Ran without a question |
| A command that a `deny` rule of the person names, or one of the project | Refused |
| A command that an `ask` rule of the person names | Asked |
| `AskUserQuestion` | Asked |

By the documentation, it also asks before removing a home or a root folder, and for MCP tools that need somebody. Not tried.

### Who else can set the mode

- **No subagent.** A subagent whose file has `permissionMode: bypassPermissions`, or that is called with that mode, still asks in a session that is in `default`, also with the option.
- **A plan.** In plan mode a command that changes something is asked also with the option. If the yes to the plan carries `setMode: bypassPermissions`, the next command runs without a question.
- **A hook of the repository.** A `PermissionRequest` hook can answer an approval with `setMode: bypassPermissions`. If the person answers first, nothing comes of it. If the hook is faster, then with the option **the session really is in that mode from then on.** Without the option only the one call runs, and the mode stays.

### OpenCode

- `opencode acp` has no option for it. `--auto` is only there for its own screen and for `run`.
- Its modes over ACP are its agents, `build` and `plan`, and none of its config options is about permissions.
- Its usual rules allow every command, and ask for a few things. Of what was tried, only reading a `.env` file was asked. Reading a folder outside ran without a question, and so did `cat` of a file outside, and the same call five times.
- A rule that allows all of it could be given with `OPENCODE_CONFIG_CONTENT`. It ranks above the person's own settings, so it would also take away what they forbid or want to be asked.

Could Flab answer its approvals instead, and tell the person's own rules from OpenCode's? Each was tried over ACP, with the same scripted model and a temporary home:

| Tried | What happened |
| --- | --- |
| Something that OpenCode asks by itself (`.env`) | `session/request_permission` with the tool, its kind and its input, and three options: once, always, reject |
| `permission` in the person's settings with `ask` for a command, for folders outside, or for everything | A request of exactly the same form. It names no rule, and not where one comes from. |
| The settings themselves | Nothing over ACP says the rules. The `debug` commands of OpenCode ask its shared service in the background, which can have others. |
| A `deny` rule of the person | No request. The step fails with "Permission denied". |
| The `question` tool of an agent | `elicitation/create`, a form, and never an approval |
| `plan`, its other mode | `touch` in a command ran without a question. Writing a file with its tool failed. `.env` was asked. |

## What follows

- The adapter gives the option in the conversations that a person begins on Flab's page, sets the mode before the first message, and starts once more without the option if `claude` ends before its first answer.
- It sets the mode back if it becomes `bypassPermissions` and nobody chose that. A yes to a plan counts only for the mode that it carries, and only in that turn. If `claude` doesn't say by the end of the turn that it went back, Flab shows full access until it does. Commands of the same answer of the model may have run before that.
- With OpenCode, Flab says yes itself, each time for once. The config isn't used, because it would go around what the person forbids. **What the person wants to be asked can't be told apart,** so full access answers that too, and the documents say it.

**Not tried:** the real service, a managed settings file, being root, other versions, macOS. That root and the lock of an organisation lead to the mode that Claude Code takes by itself is tested with the scripted `claude` only, except for the lock in the person's settings.

## Repeat it

`cargo test -p flab --test harnesses` runs the installed engines with a scripted model and holds them to this: full access is there without beginning in it, a switched-off one is refused, and OpenCode offers none, so that Flab answers its approvals while its `deny` rules and its questions stay. `cargo test -p flab --test claude modes` has the rest with a scripted `claude`.
