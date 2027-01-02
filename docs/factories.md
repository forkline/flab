# Factories

**Status:** direction agreed on 23 December 2026. Field names may still change.

A factory says **how** work gets done. A product says **when** it runs and what "correct" means there. That way one factory can serve many products, and trying a new version never triggers anything by accident.

## Fixed stages

A factory is a **process:** fixed stages, with Flab moving the work along. One stage is enough for a small job: an agent and its checks.

Where the steps depend on what is found, a [foreman](#foreman) plans and delegates. It isn't a factory of Flab. Prefer processes where you know the steps: they are cheaper, easier to understand and easier to compare.

## A process

```yaml
# factories/feature/factory.yaml
name: feature
limits: { cost: 10 USD, time: 2h, visits: 3 }
start: build
stages:
  build:
    worker: builder
    checks: [test, lint]
    next: { passed: review, failed: build }
  review:
    worker: reviewer
    next: { approved: ship, changes: build }
  ship:
    ask: Accept this change?
    next: { accept: done, reject: build }
```

**Every stage ends in one named outcome, and `next` says where it leads.** There is no expression language.

| Stage | Who decides the outcome |
| --- | --- |
| `worker` with `checks` | The checks: `passed` or `failed` |
| `checks` without a `worker` | The checks: `passed` or `failed` |
| `worker` alone | The worker picks one of the names in `next` |
| `run` (a command) | Its exit code: `passed` or `failed` |
| `ask` | A person picks one of the names in `next` |

`done` ends the run as succeeded and `stopped` ends it as failed. A run is `cancelled` only when someone cancels it. With a single way forward, `next: review` is enough.

**A stage without a worker** runs the checks on the code as it is, for example before anybody reads it:

```yaml
start: check
stages:
  check: { checks: [test, lint], next: { passed: review, failed: stopped } }
  review: { worker: reviewer, next: { approved: done, changes: stopped } }
```

Nobody is there to look into a check that didn't end by itself. So if one reaches its time limit, is ended by a signal or is interrupted by a restart, it is neither `passed` nor `failed`: the run asks you whether to try again.

`test` and `lint` are names. Each product says which command they run, so the factory isn't tied to a language or a repository.

## In Flab

Factories shows your factories, the drawing of one and its `factory.yaml`. Selecting a stage marks its lines, and the other way round. Mistakes show while you type, from the same checker as `flab check`, and the drawing follows. What you type is kept as a draft until you save it, which is a commit that you see first, or throw it away. In the drawing you can choose one of the last runs, and see where it is and how often it was at each stage. A new factory, and its workers, you make in your editor, or with an agent: "Make a factory with an agent" starts a [conversation in your Flab repository](decisions/0055-where-a-conversation-works.md#your-flab-repository). See [0004](decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it) and [0004](decisions/0004-factories-in-yaml.md#the-editor-is-a-plain-text-field).

The text is in a plain text field of the browser, with line numbers and the marked lines drawn behind it:

- Tab leaves the field, as everywhere else on a page. Enter keeps the indentation.
- A line with a mistake has a `!`, and the words and the line of each mistake stand below.
- Long lines scroll sideways. They aren't wrapped, so that each line keeps its number.
- What you type gets the kind of line break that the file has, so only what you changed is different.
- Completion and colouring are left to your editor. Flab shows a change that you make there.

## Workers

A worker is a Markdown file. The settings are at the top and the prompt is the body.

```markdown
---
engine: opencode
model: provider/model
---
Implement the work item. Add a test that fails without your change.
```

- `mode` is optional. It names one of the engine's own modes, such as `plan`, a read-only one for a reviewer. What a worker may do is up to the engine and its configuration. The [examples](../examples/factories) name `plan` for reviewers and no mode for the others, so they work with OpenCode and Claude Code: change `engine` and `model`.
- **With Claude Code** (`engine: claude`), a worker that names no mode gets `acceptEdits`: it writes without asking. If the mode in your own Claude Code settings does more by itself, `auto` or `bypassPermissions`, the worker has that one, as in your terminal, unless its model doesn't have it. On [a branch from elsewhere](#a-branch-from-elsewhere) it is always `acceptEdits`. A command that needs a yes is refused, because nobody is there to give it, the worker goes on without it, and the run shows it. There is one exception, with any engine: in the run that makes a tool, Flab allows the `flab check` command that the agent was told to run, written exactly so and in its working copy. What runs without one is up to your own Claude Code settings. A reviewer that must not write needs `mode: plan`. Nothing in a prompt of a run counts as a command such as `/name`, whoever wrote it.
- The engine loads its own instructions as usual, such as the repository's `AGENTS.md`. Flab adds the work item, and records what it added. Not built yet: it also adds [notes of the product](decisions/0106-notes-of-a-product.md#which-notes-reach-an-agent), some in full and the others as a list. A rule that holds every time belongs in `AGENTS.md`, and what was learned or decided in a note.
- Stages of one run share a working copy. The next worker receives the work item, the current diff and what the previous stage reported. Of a binary file it only gets the name and the size.
- A worker that changed files, or whose own stage sent the work back, continues the same session with the feedback. Everyone else starts fresh, so a reviewer isn't influenced by the builder's reasoning.
- A worker that picks the outcome ends its answer with a line such as `Outcome: approved`. Flab reminds it once if the line is missing or wrong, and then pauses and asks you.

## Results

A run that ends in `done` leaves its result as a branch in your repository, such as `flab/fix-receipt-rounding`. Flab never merges it or changes your checkout. A run that fails keeps its diff in Flab.

The run works in a private copy: a bare `--shared` clone of your repository without a remote, and a working copy from that clone. Commits that a worker made are kept, and Flab adds one for uncommitted work. Flab never pushes, and never overwrites a branch that exists: if the branch can't be created, the run asks. A successful run without changes leaves no branch. See [0008](decisions/0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result).

If a worker made a repository of its own inside the copy, the branch would only get a link to it. The stage stops there and the run asks you, with the folder where its files still are: see [0008](decisions/0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result).

Opening a pull request changes something outside, so it will be a stage of its own once there is a connector for your Git host.

## A branch from elsewhere

A run can also begin at a branch or pull request of one of the product's repositories, whoever made it. By default its factory is Flab's own `flab/check`: one stage with all checks of the product and no agent. You can choose one of yours instead, such as one where another engine reviews after the checks.

- **You look first.** Flab gets the branch and shows whose it is, what it changes, and the commands that would run. Nothing of it runs until you start it, and then only the commit that you saw. If there is a newer one, you look again.
- **The checks are those of your `product.yaml`,** and never what the branch says. But what they start is up to the branch: `just test` does what its `justfile` says, with your rights. Flab has no sandbox.
- **An engine reads what is in the branch,** such as its `AGENTS.md`, and Claude Code runs its hooks without a question. If the branch is a stranger's, or nobody knows whose, you have to say that you have read those files first.
- **Only you can start one, on Flab's page.** So there is no command for it.
- **The result is about that commit.** It has passed only if every check of the product ran and passed.

See [0008](decisions/0008-one-runner-per-run.md#a-branch-that-somebody-else-may-have-written) for how it gets here, and [0032](decisions/0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item) for what it is. There is no button yet.

## Foreman

A foreman is any conversation whose agent delegates, to the subagents of its harness or to runners elsewhere. The foreman and its harness decide about it, and Flab shows it in the [map of agents](decisions/0081-every-way-of-working.md#one-map-as-a-tool-of-its-own). Flab adds no approval and no limit. See [0081](decisions/0081-every-way-of-working.md).

A foreman as a stage of a factory, with limits that Flab holds, is no longer planned. The checker still accepts a `foreman` stage, and the runner refuses it.

## Who controls what

These are the rules for runs of Flab's factories. What a foreman delegates with its harness's own tools is up to the harness.

- **Flab moves the work, not an agent.** An agent only chooses between the outcomes you listed. This keeps runs comparable and their diagrams true.
- **Flab enforces limits.** `cost`, `tokens` and `time` cover the whole run, and `visits` is how often each stage may run, three times unless you say otherwise. Reaching one pauses the run and asks you what to do.
- **`continue` allows the same amount again.** For `visits` it gives as much again to every stage of the run, so that one round of work asks once. The question says so in plain words, with the real number of more times. A run that was recorded before this keeps its old meaning: as much again only for the stage that was asked about. Waiting for you doesn't count as time.
- **Next to the question you see what happened in the visit that led to it,** in the page and in `flab show`: what the worker said last, and the name and the end of the output of each failed check. It is the last visit that ended, whatever its stage: when a review sends the work back and build reaches its limit, the question is about build, but the reason is what the review said. Hidden characters show as escape codes. Long text is shortened and says where the whole of it is: what a worker said keeps its beginning, and the output of a check keeps its end.
- Engines report cost as they go, so a run can overshoot by the turn in progress. If an engine uses tokens but reports a cost of zero or none, Flab shows the cost as unknown. If cost was the only spending limit, the run pauses and asks you.
- When an engine crashes or doesn't answer, that is an error, not an outcome. Flab reconnects if it can, and otherwise pauses and asks.
- After a restart, finished stages are not repeated.
- An agent can read its own run through Flab: the work item, earlier visits, their evidence and what people answered. It can't answer, start, cancel or resume anything, and a factory can't grant more yet. See [0031](decisions/0031-operations-for-agents.md).

## Products say when

```yaml
# products/billing/product.yaml
name: billing
repositories: [github.com/acme/billing]
prepare: { commands: [pnpm install] }   # in each private copy, once you allowed it
checks: { test: just test, lint: just lint }
factory: feature@4f1c2ab
automations:
  - factory: triage@91be07d
    when: { event: github/issue.opened, labels: [bug] }
    overlap: queue
  - factory: update-dependencies@c03d5e8
    when: { schedule: "0 6 * * 1", timezone: Europe/Madrid }
    overlap: skip
```

You can always start a run by hand. Automations are off until you turn them on, on the Flab that should run them. They come with V3.

What starts elsewhere, such as a routine on Forkline, belongs there. Flab shows it and never copies, starts, pauses or changes it, so nothing starts twice.

If no connection can read one, you can declare it:

```yaml
automations:
  - elsewhere: https://ci.example.com/schedules/dependencies
    title: Update dependencies
    starts: Mondays at 6
    branches: deps/    # optional
```

| Field | What it is | What `flab check` refuses |
| --- | --- | --- |
| `elsewhere` | The page where it can be changed | Anything but `https`, spaces and hidden characters, a user name, a password, or a part of the query that is named like a token or a key |
| `title` | What you call it, up to 60 characters | A line break or a hidden character |
| `starts` | When it starts, in your own words, up to 100 characters. Flab doesn't read them. | More than one line |
| `branches` | The beginning of the names of its branches. Flab counts the pull requests from them. | What a branch name can't begin with |

It starts nothing. It is in the list of what starts by itself, in Runs and on the page of its repository, where Flab says "Declared", and that its starts are "Not seen". Pull requests are counted if a connection shows them, from branches of the product's own repository, and "may include other work". An older Flab refuses a `product.yaml` with such a line. One of your own, such as `eod`, which you run when you finish for the day or have started at a time, needs no product and no factory. See [0021](decisions/0021-triggers-in-products.md).

## Notes of a product

What you learned or decided about a product goes into a note, one Markdown file in your Flab repository:

```
products/billing/product.yaml
products/billing/notes/round-once.md
```

```markdown
---
title: Round once, at the total
about: [src/receipt.rs, 'src/tax/**']
from: [https://github.com/acme/billing/pull/7]
---

Rounding each line loses a cent on long receipts.
```

**Which to use:** write a rule that every agent has to follow every time into the repository's `AGENTS.md`, which the engine reads by itself and takes as instructions. Write what you learned or decided into a note, which is information that a person or an agent weighs.

A plain Markdown file is a note, and any editor can write one. The fields at the top are all optional:

| Field | What it is | At most |
| --- | --- | --- |
| `title` | Without one, the name of the file is the title | 120 characters |
| `about` | The files that it is about: paths or globs in the product's repository. `*` and `?` stay in one folder, `**` goes across folders, and a folder means all below it. With several repositories, begin an entry with one's address and `:` to mean only that one. Quote a pattern that begins with `*` | 20 |
| `from` | Where it came from: `https` addresses, and commits as `github.com/acme/billing@4f1c2ab` | 20 |
| `question`, `options`, `answer` | With a `question` the note is a decision. Without an `answer` it is still open | 10 options |

The name of the file is 1 to 64 letters, digits, `-` and `_`. A note is at most 20 KB, and a product has at most 500.

`flab check` reads every note and names mistakes with their line: a field with a wrong value, a character that can't be seen, or a line that a Git conflict left. A field that Flab doesn't know, such as `tags` from another editor, only gets a remark. So does text that looks like a token or a key, and the path of your home folder. It can't find every secret, and what is committed stays in Git's history.

**Whoever can read your Flab repository can read the notes of every product in it.**

**In Flab** the notes are in Work, below the work items, once there is one, with a search, and on the page of a repository. A note has a page with its text, its fields and its history. What you wrote in an editor is there at once, and says "Not committed" until you commit it.

**From what happened.** "Keep as a note" at a run begins a note with what its last worker said. "Keep as a decision" at an answered question of a run, under "Who decided what", or at a permission that you allowed or refused in a conversation, begins one with the question, its options and your answer. "Keep in the product" at the notes of a goal takes what you selected, or else all. Each opens the same form, and nothing is saved until you commit it there. A `from` is filled in only with an address or a commit that means something outside Flab.

**Still right?** Saving a note from Flab writes into it which commit its files had, in the field `confirmed`, so your whole team sees the same. When files that it is about change on the default branch, as your checkout last saw it (Flab fetches nothing), the note says how many and which, and agents hear how many. "Still right" changes that one line and commits it. A renamed file has "Use the new path". Flab never says that a note is wrong.

**Writing one in Flab.** "New product note" in Commands, "New note" in the list, or "Edit" on a note opens a form. It shows what would change, and then makes one commit of that file and of nothing else. Only you can do that, on Flab's page: no tool, agent or command, and Flab pushes nothing. Fields that the form doesn't have stay in the file. From a conversation, "Next step" with "A note of a product" begins with the engine's last answer, and "Let the engine write it" asks it for a note.

### What agents get

Agents get what is committed, as information and not as instructions.

- **In full** go first the notes that a person put there, and then the notes whose `about` matches a file that the work names: the whole path from the top of the repository, in the title or text of the work item, also in backticks or with a line number. A bare file name doesn't count. In a check of a branch, the files that the branch changes count too. Up to 64 KB, and a note is whole or not there.
- **Put on a work item:** "Put notes on it" on the work item, or "Notes of products on …" in Commands. Up to 10 notes, of any product, and only you can change them. Whatever starts on the item gets them, also when it names no file. One that was renamed or deleted shows as gone.
- **Put on one start:** the form for a run has "Add a note…". A new conversation on the item has a card for each note that is put on it, which you can take off. Any other note can be added as anything that you point at.
- **All others** they get as a list of names, titles and `about`, and they can read any of them.
- **A run** gets them when it starts and keeps them word for word. The form shows what goes along before, and what you take off there is only in the list. If that changed meanwhile, the run doesn't start, and you look again.
- **A conversation** gets them on a card with your first message, which you see and can take off.
- **On a branch that a stranger may have written,** nothing goes along unless you tick it in the form, and the workers can't read any other. That is also so for a run on what came out of such a check, until your default branch has it.
- With the notes, Flab asks the agent to say at the end of its answer what the next one should know. Nothing becomes a note by itself: take it over into one with "Next step".

See [0106](decisions/0106-notes-of-a-product.md#which-notes-reach-an-agent).

## Versions

A version is the content of the factory's folder at a Git commit. A run pins it, so edits only affect new runs. Promoting a factory changes one line in `product.yaml`, and rolling back restores it.

Before a factory can run, Flab checks that every outcome leads somewhere, every stage is reachable, `done` can be reached and there are no unknown fields.

## Relation to other formats

We borrow from the [Open Factory Spec](https://github.com/warpdotdev/open-factory-spec) (stages, workers as Markdown, human gates) and from [Forkline routines](https://forkline.dev/docs/routines/) (triggers, overlap rules, pinned revisions). Flab has its own format because checks, limits and predictable routing are central here, and would only be custom extensions there. Importers for both can come later as extensions.

The Open Factory Spec has no word about running, so it is a second format for the plan, and not a protocol. None of this is built:

1. **Look:** Flab draws the blueprint of a folder in that format, next to its own factories.
2. **Run:** Flab's own runner follows it. In the format, `when` is prose, and the worker of the scope decides. Flab's stages already let a worker pick one of several names, so each `when` can become the explanation of a name. Limits come from Flab, because the format has none. What Flab can't do is refused with its place in the file, and never left out silently.
3. **Elsewhere:** the same folder runs in another factory, and its agents come back to the map through a connection.

Whether an agent of the scope decides about a `when`, or the one that did the stage, is [still open](decisions/0081-every-way-of-working.md#still-open).

## Not yet

Runs in a product with [several repositories](plans/wave-4-work-everywhere.md#open-several-repositories-in-one-product).

A stage that waits for a time or a condition (V3), parallel stages, factories that call other factories, conditions on triggers beyond simple filters, and replaying past events against an automation.
