# 0004. A factory is YAML stages that Flab moves and limits, and only you save a change to one

**Accepted** on 23 December 2026. On 24 December 2026 came how `continue` works for a visits limit, the draft and the editor, and on 25 December 2026 a stage of only checks. Since then a foreman stage of Flab's own is no longer planned ([0081](0081-every-way-of-working.md)).

## Context

A factory has to be easy to read, compare and draw. Our first proposal was factories as code, because loops, conditions and parallel work turn YAML into a bad programming language. That argument falls away when an agent handles the unpredictable part. What remains is a simple process.

Some work can't be planned as fixed stages. An agent that plans and delegates (a foreman) handles it, but costs more and is harder to compare and debug.

A factory can loop. An agent can spend without noticing. Some providers report a cost of zero although they used tokens.

A person changes `factory.yaml`, some tens of lines, in small steps with a drawing next to it. The file has mistakes in between, and somebody may change it in an editor at the same time. A tool is in an isolated frame and can't write files, and writing into the Flab repository is a commit that the person sees first ([0015](0015-three-ways-to-make-a-tool.md)). The text and the drawing also have to agree on which stage is selected, and only one of two tools can follow the other.

## Decision

### The format

- A factory is a YAML file with stages. **Every stage ends in one named outcome, and `next` says where it leads.**
- The outcome comes from checks, a command, a worker or a person. An agent only chooses between the outcomes that the factory lists.
- There is no expression language.
- Workers are Markdown files: settings at the top, prompt in the body.
- Checks are names. Each product says which command they run.
- **A stage can have `checks` and nobody who works.** Then Flab runs them on the code as it is. Every check runs, also after one that fails. What they leave in the working copy is work of nobody, so it is no diff and never becomes a branch. Only an exit code decides: a check that a limit, a signal or a restart ended has said nothing about the code, and no agent is there to look into it, so the run asks a person instead of calling it `failed`. If they run again and nothing else has run in the working copy, Flab makes it again from the commit: what they left there could make them pass.
- `done` ends the run as succeeded and `stopped` as failed. Only a person can cancel.
- The format is our own. It borrows from the Open Factory Spec and Forkline routines, and importers can come later.

### Fixed processes, and no foreman stage

- A factory is a **process** of fixed stages, which can also be a single one. A single stage had a name of its own, "routine". It's gone, because elsewhere that word means something that starts by itself ([0021](0021-triggers-in-products.md)).
- **A foreman stage of Flab's own is no longer planned.** Delegation belongs to the harness: an agent that delegates does it in a conversation, with its harness's own tools, and Flab adds no limit ([0081](0081-every-way-of-working.md)).
- The checker still accepts a `foreman` stage, and the runner refuses it with a clear message.
- What was decided for that stage, should it ever come back: hard limits on cost, on the number of workers and on how many run at once, held by Flab. Workers can't start workers, and a foreman can't start another foreman. Flab records every decision of a foreman, and can propose a path that runs keep taking as a process.

### Limits

- `cost`, `tokens` and `time` cover the whole run. `visits` is how often each stage may run, and is **three** unless the factory says otherwise.
- **Reaching a limit pauses the run and asks a person.** `continue` allows the same amount again. For a visits limit it gives as much again to **every** stage of the run, so that one round of work asks once. A stage that a person hasn't been asked about never gets fewer visits than before.
- The question says in plain words what `continue` does, and shows what happened in the visit that led to it. That text comes from a worker or a check, so hidden characters are shown as escape codes. See [Factories](../factories.md#who-controls-what).
- Waiting for a person doesn't count as time.
- If an engine used tokens but reported no cost or a cost of zero, the cost is **unknown**, not free. If no spending limit can be measured, the run pauses and asks.
- When an engine crashes or doesn't answer, that is an error, not an outcome.
- **Limits for one run** can be set by whoever may start a run from outside of a run: you, or a program with your token, which stands for you. A tool in the page can't pass any.

### A tool keeps a draft, and only you save it

**The core keeps one draft for each factory,** in its data folder, and `flab/factory.draft` changes it. So a draft survives a reload, every tool shows the same one, and the core reads the plan and the problems from it. Nothing in the Flab repository changes. The requests are in [Extending Flab](../extensions.md#how-tools-work-together).

**`flab/factory.save` is a question to the person.** Flab shows the plan of the commit, and does it only after they agree. A tool or an agent that asks the core directly is refused, and so is a command or an account.

- It's refused while `factory.yaml` has mistakes, with the same check as `flab check`.
- If the file changed since the draft began, you see both and choose. Nothing is lost: what was in the file and not in a commit gets a commit of its own first.
- Only `factory.yaml` is committed.

**A tool can select in the tool that it follows,** with `flab.choose(input, ref)`. So a click in the drawing selects the stage in the text. It works only after a click or a key in that tool, and only for an input that follows a selection. Every tool can use it, not only Flab's own.

### The editor is a plain text field

**The editor is the browser's text field,** with line numbers and marked lines drawn behind it. There is no editor library. It has to work with a keyboard, a screen reader and a phone, inside an isolated tool.

Tab leaves the field, as everywhere else on a page. A mark is never only a colour. Completion and colouring are left to your editor. How the field behaves is in [Factories](../factories.md#in-flab).

## Alternatives

| Option | Why not |
| --- | --- |
| **The format** | |
| Factories as code | Harder to read, compare and draw, and Flab would need rules to replay code safely after a restart. |
| Adopt the Open Factory Spec | Version 0.2, two weeks old, one implementation. An agent reads prose to choose the next stage. It has no budgets or loop limits. Our checks, limits and routing would all be custom extensions, so the files would be portable in name only. |
| One prompt per file, like Forkline routines | No stages, so no fixed process to improve. |
| A stage kind `check:` of its own | Two words for the same list. Without a worker it is clear already. |
| A `run` stage with the same command | The factory would only fit one product, and it says one result for all checks. |
| An agent chooses the next stage | Adds cost and randomness, and makes it impossible to tell which factory is better. |
| **Processes and foremen** | |
| Start with a foreman | Without fixed processes there is nothing to compare it with, and limits aren't proven yet. |
| Limits written in the foreman's prompt | A prompt isn't a limit. |
| **Limits** | |
| No default for visits | A factory without it could loop forever. |
| Stop the run at the limit | It throws away work that a person might want to continue. |
| Cost as the only limit | It fails with every provider that doesn't report it. |
| Each stage gets its own `continue` | One round of work would ask several times, once per stage. |
| **The draft** | |
| The draft in the tool's own store | Another tool couldn't show it, and the plan would be read in two places. |
| The tool writes the file | A tool would have access to your repository. |
| Tools that follow each other | Flab refuses circles, for good reasons. |
| An event that the other tool listens to | Each tool would have to know the others. |
| **The editor** | |
| CodeMirror | Much code for a short file, and its own keyboard and screen reader behaviour to check. |
| Monaco | Larger still, and poor on a phone. |
| Only show the file | A small correction would need another program. |

## Consequences

- Runs of the same factory are comparable, and its diagram is true.
- A YAML file can't express a new kind of step. That needs a command or a change in Flab.
- Flab can check a factory before it runs: every outcome leads somewhere, every stage is reachable and `done` can be reached.
- A factory has no parallel work. An agent that delegates does that with its harness.
- Engines report usage as they go, so a run can overshoot by the turn in progress.
- A factory whose only spending limit is cost pauses after its first stage with an engine that doesn't report cost. Factories should also set `tokens`.
- A run that was recorded before `continue` gave visits to every stage still opens and resumes, with its old meaning: `continue` gives as much again only to the stage that was asked about.
- A tool that asks to draft can change the draft without a question. It can't get it into a factory: you see the text before the commit.
- A draft that nobody saves stays until somebody throws it away.
- A new factory is still made by hand.
- `flab.choose` lets a tool change what you look at, after you used that tool.
- Long lines in the editor aren't wrapped, so that each line keeps its number. A much larger file, or a wish for completion, would be a reason to look again at the editor.

## See also

[Factories](../factories.md) · [Extending Flab](../extensions.md) · [Factory formats](../research/factory-formats.md) · [0081](0081-every-way-of-working.md) · [0015](0015-three-ways-to-make-a-tool.md) · [0017](0017-tools-communicate-through-flab.md) · [0021](0021-triggers-in-products.md)
