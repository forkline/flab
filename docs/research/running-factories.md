# Factories that run elsewhere

Read on 24 December 2026 · Led to [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)

How a factory describes itself in files is in [Factory formats](factory-formats.md). This page is about factories while they run: what another program can see and do.

## What it means for Lab

- **Two things that look alike are different:** the plan (stages and who may do them) and what happens (agents, states, questions). The Open Factory Spec has only the plan. Forkline's API has only what happens, with the revision of the plan.
- **Forkline can fill all three abilities of [0081](../decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)** with its public API: see, talk, run.
- **Our states were too few.** A foreman that sleeps until its workers end is neither working nor done. And "stopped" can mean that it can be woken again.
- **What you can do comes from the other side,** with the reason if you can't. Forkline already says it like that.
- **"Stop" names the workers that you saw.** If others work by then, nothing is stopped and you are asked again. Lab should do the same.

## Why one isn't a format for the other

The Open Factory Spec describes a factory before it runs. Forkline is a service that runs agents. They overlap only in a few parts:

| Open Factory Spec | Forkline | Fits? |
| --- | --- | --- |
| Automation: trigger, filters and a prompt | Routine: trigger, filters and a prompt | Mostly. The names of events and filters differ. |
| Foreman | Foreman | The word and the role, but Forkline's decides everything from its prompt |
| Worker in a file, with its prompt and harness | The foreman writes each worker's task while it works | Partly |
| Stages, and where each leads | Nothing | No |
| Gate: always waits for a person at this place | A question, when the foreman thinks that it needs one | No, because nothing makes it ask |
| Scorers and benchmarks | Nothing found | No |
| Nothing found | Limits, joining events, waking, revisions | No |

So a routine could become a simple factory in that format. The other way loses the stages and the gates, unless they are put into the foreman's prompt, and then nothing enforces them.

## Forkline

A REST API at `https://api.forkline.dev/v1` with tokens that have scopes, also only for reading.

| | What there is |
| --- | --- |
| **See** | `GET /foreman-runs`, one run, its `turns` and its `workers`. For everything else, `GET /tasks/{id}` and `GET /events`. |
| **States of a foreman** | `working`, `waiting` (for its workers), `needs_you`, `finished`, `stopped`, `cancelled` |
| **States of a worker** | `pending`, `claimed`, `running`, `suspended` (such as without runner time left), `completed`, `failed`, `cancelled` |
| **Who started whom** | A foreman's workers are in its list. `parent_task_id` is something else: the task that this one continues. |
| **What you can do** | `can_answer`, `can_reply`, `can_cancel`, `can_wake`, and a reason if not |
| **Talk** | `reply`, `answer`, `wake`. A repeated message with the same `idempotency_key` is sent once. |
| **Questions** | One at a time, with an id, up to four suggested answers, and which worker it is about. A new one replaces it. |
| **Stop** | One worker, or the run with its workers. It needs the list of open workers that you saw, and answers `409` if that isn't true any more. |
| **Run** | Starting a task or a routine. A task brings back an answer of up to 64 KiB, what changed, and a pull request. |
| **News** | Asking `GET /events` every 5 seconds while something happens, and every 30 otherwise. Or webhooks, which need a public address. No stream. |
| **Cost** | Seconds of runner time and credits. No money and no tokens for a foreman's run. |

**Watch out**

- A worker keeps its identity over several tasks: `first_task_id` stays, `task_id` is the newest.
- When a foreman stops, its workers go on, and their results wait for it.
- A foreman's words come as whole answers, and not word by word. Of a worker you get its answers and the start of what it was asked. We found no form of its tool calls that is described.
- The command line prints JSON for runners, routines and events. Version 0.97.1 has no command for foremen, so seeing them needs the API.
- The documentation doesn't mention the Open Factory Spec, A2A or ACP.

Sources: [API](https://forkline.dev/docs/reference/api-overview) · [endpoints](https://forkline.dev/docs/reference/endpoints) · [its OpenAPI file](https://api.forkline.dev/v1/docs/openapi.json) · [sign-in](https://forkline.dev/docs/reference/authentication) · [foreman](https://forkline.dev/docs/routines/foreman) · [coordinating runners](https://forkline.dev/docs/automation/coordinate-runners) · [command line](https://forkline.dev/docs/reference/cli)

Not tried: any request with a sign-in.

## Open Factory Spec 0.2.0

**It says nothing about a factory that runs:** no records, states, events or API. It does say how the parts belong together, so its words are good names for what is seen:

| Word | Meaning |
| --- | --- |
| Foreman | The worker of the outermost scope. There is exactly one. |
| Stage | A step with a worker, a prompt, and `inputs` and `outputs` in prose |
| Child run | A stage whose worker isn't the one of its scope. It gets the inputs and gives the outputs back. |
| Inline stage | A stage with the same worker. It runs in the same session, so **one agent can go through several stages.** |
| Gate | The stage waits until a person's answer fits its `outputs` |
| Runner | The machine: processors, memory, system, image. It doesn't say where it is. |

- Own fields begin with `x-`, and the advice is one name for each tool, such as `x-lab`.
- There are no levels of conformance, and no implementation is named except Warp's.

**Warp's own API** for running factories lists runs, reads one, sends more words and cancels. We found no states of a factory's run, no child runs and no answering of gates in it. So it could give the ability to see, only roughly.

Sources: [SPEC.md](https://github.com/warpdotdev/open-factory-spec/blob/main/SPEC.md) · [blueprints](https://github.com/warpdotdev/open-factory-spec/blob/main/docs/blueprints.md) · [runners](https://github.com/warpdotdev/open-factory-spec/blob/main/docs/runners.md) · [workers](https://github.com/warpdotdev/open-factory-spec/blob/main/docs/workers.md) · Warp's [factory API](https://docs.warp.dev/factories/factory-api/), [API for runs](https://docs.warp.dev/factories/api-and-sdk/) and [MCP server](https://docs.warp.dev/factories/factory-mcp/)

Not read: the schema for workers, the example repository, and Warp's page about its dashboard.
