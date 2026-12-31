# 131. What does OpenCode say about its version and sign-in, without a message to a model?

31 December 2026 · OpenCode 2.6.6, Linux · For [0007](../decisions/0007-acp-for-engines.md#a-harness-describes-itself)

## Question

Which commands of the installed `opencode` say its version and whether somebody is signed in? What do they start, and when is the answer sure?

## Setup

- OpenCode 2.6.6 in a container of bubblewrap with a process space, a home folder and data folders of its own, without a network. No sign-in and no real key: where a key was needed, a made-up one stood in a variable.
- Settings of the test's own, each with a plugin and a local MCP server that write a file when they start: in the global settings folder, in `~/.opencode`, and in `.opencode` above the folder of the work.
- `strace -f -e trace=connect` for the connections.

## Result

### The commands

| Command | What it says |
| --- | --- |
| `opencode --version` | `opencode v2.6.6`, and starts no server. It makes its folders and a line in its log, and no database, which a server makes |
| `opencode auth list --standalone --format json` | The services that it has a key or an account for, each with `id`, `name` and `connections`. A key in a variable is `{"type": "env", "name": "OPENAI_API_KEY"}`. |
| `opencode models --standalone` | One line for each model, `provider/model` |

`auth list` has no `--format json` without being asked for it: there it prints a table for people. The exit code is 0 also when nobody is signed in, and then the answer is `[]`.

### What it starts

- **Without `--standalone`, a command starts the background service, which stays.** After the command ended, `opencode serve --service` was still there.
- **With `--standalone`, it starts `opencode serve --stdio` of its own,** which ends with the command. It also ended when the command was killed.
- **That server reads the settings.** It loaded the plugins and started the MCP servers that they name, those above the folder of the work too.
- **With `XDG_CONFIG_HOME` set to an empty folder and `OPENCODE_DISABLE_PROJECT_CONFIG=1`, it did neither.** Keys in variables were still listed. It creates a folder `opencode` in the one that `XDG_CONFIG_HOME` names.
- It writes its database and its log in its data folder.
- It connected only to localhost: its own server, and ports 1234, 8000 and 11434, where local model servers listen.
- Both commands took 0.7 to 0.8 s, and 1.8 s with the plugin and the MCP server.

### What a sign-in is there

| There is | `auth list` | `models` |
| --- | --- | --- |
| Nothing | `[]` | Free models of the provider `opencode` |
| A key in a variable, such as `OPENAI_API_KEY` | The service, with `env` | Its models too |
| `AWS_ACCESS_KEY_ID` and others at once | Not Amazon Bedrock | The models of Amazon Bedrock too |
| A provider with its `apiKey` in the settings | `[]` | Its models too |

So `[]` doesn't mean that nothing can answer. The description of its API has a `status` on a connection, whose only value is `needs_auth`.

### Through Flab

A test has `flab serve` ask the installed OpenCode, with temporary folders and no sign-in, once without a key and once with a made-up one in `OPENAI_API_KEY`.

- Before a press, it had the version in about 0.1 s, the sign-in was unknown and there was no database.
- The try and the two questions about the sign-in took 2.1 s and 2.5 s in all.
- After it, the sign-in was unknown without a key and "signed in" with the made-up one: nothing checks that a key works.
- Nothing that it started still ran, and `strace` saw no write outside the test's folders.

## What follows

- **Flab says "signed in" if a listed service has a connection without a `status` and is a provider in `models`.** Otherwise it doesn't know. It never says "not signed in": free models need nobody, and a key in the settings isn't listed.
- **It asks `auth list` and `models` only after a press,** because each starts a server. The page asks by itself, and then only `--version` runs.
- **It asks them with `--standalone`,** so that nothing stays.
- **It asks them without the settings,** with `XDG_CONFIG_HOME` set to an empty folder of Flab's and `OPENCODE_DISABLE_PROJECT_CONFIG=1`, so that asking starts no plugin and no MCP server of anybody. `OPENCODE_CONFIG`, `OPENCODE_CONFIG_CONTENT`, `OPENCODE_CONFIG_DIR` and `OPENCODE_CLI_CONFIG_CONTENT` are taken out of its environment, `OPENCODE_DISABLE_MODELS_FETCH=1` keeps it from fetching the list of models, and `OPENCODE_DISABLE_AUTOUPDATE=1` from updating itself. What these four and the last two variables do wasn't tried one by one.
- **It asks `--version` with the person's environment as it is,** because a manager of versions that stands before the program can look in the settings folder for which one to run. Such a manager may find none for the other two questions, and the sign-in then stays unknown.
- **Of the answer, only `id`, the type and whether there is a `status` are read.** The names of accounts and keys are neither kept nor passed on.

## Known limit

Flab ends only the program that it started, through its handle, also when that runs out of time or prints too much. A launcher script before `opencode` that doesn't replace itself with it (`exec`) is then what ends. What the script started runs on until it ends by itself: the program, and with `--standalone` its server, which ends with the program.

## Not tested

The test runs the real OpenCode on the computer's own network, so OpenCode can try ports 1234, 8000 and 11434 there and reach a model server that somebody runs. Its two questions get no settings, so the test's settings can't switch that off.

An account or a key that OpenCode keeps itself, so `type: credential` and `needs_auth` are from the description of its API. A sign-in to OpenCode's own service or to a source of settings of an organisation. A network, so also whether it renews a sign-in that has run out. A sign-in of an MCP server. An older or a newer version: one that doesn't know these options answers with an error, which is "unknown". macOS.

## Repeat it

With temporary `HOME` and `XDG_*` folders, outside of your home folder:

```sh
opencode --version
OPENAI_API_KEY=made-up opencode auth list --standalone --format json
OPENAI_API_KEY=made-up opencode models --standalone
opencode --help && opencode auth list --help
```
