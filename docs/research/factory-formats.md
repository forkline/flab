# Factory formats

Read on 23 December 2026 · Led to [0004](../decisions/0004-factories-in-yaml.md), [0004](../decisions/0004-factories-in-yaml.md#fixed-processes-and-no-foreman-stage) and [0021](../decisions/0021-triggers-in-products.md)

## What it means for Lab

| | Good at | Missing for us |
| --- | --- | --- |
| **Open Factory Spec** | Workers, stages, human gates, scorers and benchmarks in readable files | An agent reads prose to choose the next stage. No budgets, loop limits or parallel work. |
| **Forkline routines** | Triggers, filters, overlap rules, revisions, and testing before going live | One prompt per routine, no stages |
| **Forkline foremen** | Delegates to workers, and is woken when one ends | Few limits of its own |

Routines say **when** work starts, the Open Factory Spec says **how** it flows, and a foreman handles **what can't be planned**.

| We took | From |
| --- | --- |
| Stages, workers as Markdown with settings on top, human gates | Open Factory Spec |
| Triggers with filters, overlap rules, pinned revisions | Forkline |
| A named outcome for every stage, Lab choosing the next one, hard limits, checks named by the factory and defined by the product | Our own |

## Open Factory Spec

An open format for software factories as files, published by Warp under the MIT licence and announced on 10 December 2026. Version 0.2.0, with Warp Factories as the only named implementation.

**Files**

| Path | What it is |
| --- | --- |
| `factory.yaml` | Name, repositories, blueprint, defaults for workers, secrets, network policy, MCP servers, hooks |
| `workers/<name>/worker.md` | Settings on top (`workerRole`, `harness`, `runner`), and the prompt as the body |
| `automations/<name>/automation.md` | Triggers with filters, and the prompt as the body. Filters are combined with "and". |
| `stages/`, `skills/`, `runners/`, `webhooks/`, `imports/` | Reusable parts |
| `scorers/<name>/scorer.md` | A rubric for a model that judges, with labels and a passing score |
| `benchmarks/<suite>/suite.yaml` | Tasks pinned to exact commits, and the configurations to compare |

**Process**

- A blueprint is a graph of stages, transitions and gates. The `when` of a transition is prose, and an agent decides whether it applies.
- Going back to an earlier stage is possible. There is no limit on how often.
- Stages with the same worker run in one session. Others run as child runs, with `inputs` and `outputs` described in prose.
- Every factory has one foreman, which is the entry point.
- Unknown keys are rejected, except those that start with `x-`.

**Evaluation**

- Benchmarks compare models and harnesses per worker, not different processes.
- The advice is to repeat trials and change one thing at a time. No statistical method is given.

**Watch out**

- The spec asks for `schemaVersion: "0.2.0"`, while Warp's docs use `v1alpha1`.
- `warp/` components, network presets, managed secrets and cloud settings only work on Warp's platform.
- Budgets and concurrency are described as not covered.

**An importer** could read workers, stages, gates, automations and benchmark tasks. Prose conditions would need a person to turn them into named outcomes.

Sources: [overview](https://www.warp.dev/open-source/open-factory-spec) · [announcement](https://www.warp.dev/blog/introducing-the-open-factory-spec-an-open-specification-for-software-factories) · [repository](https://github.com/warpdotdev/open-factory-spec) and its [SPEC.md](https://github.com/warpdotdev/open-factory-spec/blob/main/SPEC.md), [workers](https://github.com/warpdotdev/open-factory-spec/blob/main/docs/workers.md) and [automations](https://github.com/warpdotdev/open-factory-spec/blob/main/docs/automations.md) · Warp's [factories](https://docs.warp.dev/factories/), [factory as code](https://docs.warp.dev/factories/factory-as-code/), [blueprints](https://docs.warp.dev/factories/blueprints/) and [measuring](https://docs.warp.dev/factories/measure-and-improve/)

Not read: the JSON schemas and the example repository.

## Forkline routines

A routine is one YAML file: what starts it, which repositories it covers and one prompt.

| Field | What it does |
| --- | --- |
| `on` | One of `events` (1 to 8 names), `schedule` (cron with a time zone, or one moment) or `webhook` |
| `repositories` | Include and exclude lists. Exclude always wins. |
| `filters` | Branches, paths, labels, authors, drafts, forks, bots, own changes, commands, and `when`, a [CEL](https://cel.dev) expression |
| `agent` | Prompt template, model, runner size, ref, and a timeout of 1 to 240 minutes |
| `concurrency` | `group`, what to do with a new event while a run is active (`merge` or `skip`), and how many at once |
| `limits.maxAttempts` | Stops chains of runs that trigger each other |

**Worth copying when we build automations**

- **Four steps before going live:** `validate` the file, `backtest` it against the events of recent days, `test` it with one event without writing anything, then publish it as a draft.
- A backtest says honestly when it couldn't check a condition, because old events don't keep all their text.
- New routines start as drafts, and each change makes a revision that runs record.
- `merge` joins a new event with the run that is already working on the same thing.
- Changes made by the system itself are excluded unless you include them. That prevents loops.
- Webhooks have an idempotency key.

Sources: [routines](https://forkline.dev/docs/routines/) · [spec](https://forkline.dev/docs/routines/spec) · [concurrency and limits](https://forkline.dev/docs/routines/concurrency-and-limits) · [events](https://forkline.dev/docs/routines/events) · [testing and activity](https://forkline.dev/docs/routines/testing-and-activity/) · [CLI workflow](https://forkline.dev/docs/routines/cli-workflow/) · [cookbook](https://forkline.dev/docs/routines/cookbook) · [blog](https://forkline.dev/blog/forkline-routines/), which is older than the spec and differs in some names

## Forkline foremen

An agent that starts workers, sleeps, and is woken when one ends.

**Worth copying**

- Waking with a short summary of the result, and joining several wake-ups into one turn.
- Workers don't see the foreman's conversation, so every task has to explain itself.
- Clear states: working, waiting on workers, needs you, finished, stopped, cancelled.
- A person can answer a question, give new directions, or stop one worker.
- Workers can't start tasks, and a foreman can't start another foreman.

**Watch out**

- Forkline documents no number for how many workers a foreman may have, and relies on limits for the routine and the account.
- What a worker reports can influence the foreman. Forkline's docs warn about this.

Lab plans no foreman of its own ([0081](../decisions/0081-every-way-of-working.md)).

Source: [foreman](https://forkline.dev/docs/routines/foreman/)
