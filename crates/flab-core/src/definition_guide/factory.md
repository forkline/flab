# Factories

A factory says **how** work gets done, as a process of fixed stages. A product says **when** it runs and what "correct" means there, so one factory can serve many products.

A factory is the folder `factories/<name>/` in the Flab repository: `factory.yaml` and a file `workers/<worker>.md` for each worker. `name` has to be the name of the folder.

## factory.yaml

| Field | What it is |
| --- | --- |
| `name` | The name of the folder |
| `limits` | For the whole run: `cost` (such as `10 USD`), `tokens`, `time` (a whole number and `s`, `m`, `h` or `d`), and `visits`, how often each stage may run (3 unless you say otherwise) |
| `start` | The first stage |
| `stages` | By name. Each has one kind of work and `next` |

| Stage | Who decides the outcome |
| --- | --- |
| `worker` with `checks` | The checks: `passed` or `failed` |
| `checks` without a `worker` | The checks: `passed` or `failed` |
| `worker` alone | The worker picks one of the names in `next` |
| `run` (a command) | Its exit code: `passed` or `failed` |
| `ask` (a question) | A person picks one of the names in `next` |

`next` says where each outcome leads: to a stage, to `done` (the run succeeded) or to `stopped` (it failed). There is no expression language. With a single way forward, `next: review` is enough. Every outcome has to lead somewhere, every stage has to be reachable, `done` has to be reachable, and there are no unknown fields. Don't use `foreman`: Flab can't run it yet.

`checks` are names, such as `test` and `lint`. The product says which command each one runs, so every name has to be in the `checks` of each product that uses the factory.

## Workers

A worker is a Markdown file: settings between two lines `---`, then the prompt. `engine` and `model` are required, `mode` is optional. Take `engine` and `model` from a worker that is already in `factories/`, or ask the person. Never make up a model name. With `engine: claude` and no `mode`, a worker writes files without asking, and a command that needs a yes is refused. A reviewer that must not write needs `mode: plan`.

## Good practice

- **Limits on all three: `visits`, `cost` and `time`.** A limit pauses the run and asks the person.
- **A check before a person decides.** A stage that changes code has `checks`, so nobody reads work that doesn't pass.
- **A person decides before anything ships.** Put an `ask` stage before `done`. The result of a run is a branch, and Flab never merges it.
- A reviewer starts fresh and only reads. It isn't the worker that built.
- Small: one stage is enough for a small job, an agent and its checks. Add a stage only for a step that you know.

## An example

<!-- files -->

## Versions

A run uses the factory as it is in a commit, so a factory that is in no commit can't run. The product names the version: `factory: <name>@<at least 7 characters of the commit>`. Don't commit unless the person asks. Say that the factory can run after a commit.

## Check

Run `{program} check .` in the Flab repository. It reads every factory, product, tool and connection, and says what is wrong with its line.
