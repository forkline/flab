# 94. What does an engine offer to remember?

29 December 2026 · Claude Code 2.1.358, OpenCode 2.6.6, on Linux · For [0055](../decisions/0055-where-a-conversation-works.md#what-allow-here-is-for)

## Question

"Allow in this conversation" counted only for the same command or file, so people were asked much more often than in the engine's own terminal. How far does "don't ask again" go there, and how wide can Flab's be without going further than the engine?

**Short answer:** both engines mostly offer commands that begin with the same words. For programs that run whatever they are given, Claude Code offers only the exact command, and OpenCode offers all commands of the program. For files, both offer all files of the folder, for a web page its whole server.

## Setup

- Both engines with a model that answers from a script, in a temporary home without an account. Every request was refused, so none of the commands ran.
- Claude Code: `permission_suggestions` of each `can_use_tool` request on stdin and stdout, in the mode `default`.
- OpenCode: `opencode serve` with `"permission": {"*": "ask"}`, and the field `save` of the open requests of a session. That is what "Always allow" stores.

## Result

### Commands

| Command | Claude Code | OpenCode |
| --- | --- | --- |
| `cargo test -p a` | `cargo test *` | `cargo test *` |
| `git commit -m x`, `git push` | `git commit *`, `git push *` | `git commit *` |
| `npm run build` | `npm run *` | `npm run build *` |
| `go test ./...`, `docker run a`, `kubectl delete a` | The first two words | The first two words |
| `make test`, `just lint` | `make test *`, `just lint *` | `make test *`, `just *` |
| `cargo test && cargo fmt` | Both of them | Both of them |
| `cargo test > a`, `cargo test \| cat` | `cargo test *`, with a redirect the folder too | One for each command |
| `git -c a=b log` | The exact command | `git -c *` |
| `rm -rf target` | The exact command | `rm *` |
| `python3 x.py`, `python3 -c x`, `bash -c x`, `sh x.sh`, `env x`, `sudo x`, `node x.js`, `pytest a.py`, `curl x` | The exact command | All commands of the program, where it was tried: `python3 *`, `bash *`, `env *`, `sudo *`, `node *`, `pytest *`, `curl *` |
| `xargs rm`, `sed -i x`, `A=1 cargo test` | The exact command | The last one: `cargo test *`. The others weren't tried. |
| `echo $(touch a)` | Nothing | `echo *` and `touch *` |
| `find . -delete` | Nothing | `find *` |

### Files and web pages

| Request | Claude Code | OpenCode |
| --- | --- | --- |
| Changing a file in the folder | The mode `acceptEdits` for the session | All files, `*` |
| The same for `.env`, and in `.git/hooks` or `.claude` | The same offer | `*` for `.env`. The others weren't tried. |
| Reading in the folder | Doesn't ask | `*`, if it was set to ask |
| Outside of the folder | The folder of that file | The folder of that file, with everything below |
| A web page | Its host | `https://example.com/*` |

### How long it lasts

- **Claude Code:** rules go into the project's local settings and stay. The mode and folders are for the session.
- **OpenCode:** it stays for later sessions, as [seen before](../research/acp.md#permissions).

## What follows

- Flab takes the narrower of the two for each kind, and exactly the same command where one of them does: so `npm run lint` and not `npm run`, and only the same command of `python3`.
- `make` and `just` stay with exactly the same command, although both engines go further. An argument of `make` can replace each program that it starts, and one of `just` can name another recipe.
- A command that is more than one program with its words stays with exactly the same one, although both engines go further.
- Hidden files stay with exactly the same file, although both engines go further. They can hold secrets, or say what Git, shells and engines run.
- Flab goes on remembering it itself, for the conversation only.

**Not tested:** other versions, Windows and macOS, rules that a person or an organisation has already set, and Claude Code's mode `auto`.

## Repeat it

Start `claude` with `--input-format stream-json --output-format stream-json --permission-prompt-tool stdio`, with `ANTHROPIC_BASE_URL` on a server that answers with one tool call after the other, each message with an id of its own. Print the `permission_suggestions` of each request and answer it with `deny`. For OpenCode, name such a server as a provider in the configuration, and read the open permission requests of the session from its HTTP API. Both with a new `HOME` and in an empty folder.
