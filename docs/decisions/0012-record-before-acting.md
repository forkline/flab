# 0012. Flab records before it acts and never guesses, and what is on disk is the truth

**Accepted** on 23 December 2026

## Context

Commands, engines and networks fail halfway. After a restart, Flab has to know what finished, what didn't and what it can't know.

A run outlives the core ([0008](0008-one-runner-per-run.md)), and its runner writes everything to the run's folder. So the folder can change while no core is running, or while several programs look at it: `flab serve`, and `flab run` in a terminal.

Writing an event protects it when the runner dies, but not when the computer loses power. A lost event can do harm: Flab would forget an answer, or repeat a command that already deployed something. An engine sends hundreds of messages per turn, and one sync takes 2 to 5 ms on our drive ([experiment 11](../experiments/0011-syncing-the-record.md)).

## Decision

### Record before acting, and never guess

- The record is an append-only file, one event per line. The runner writes what it is about to do, does it, and writes what it saw.
- When the end of an action was never seen, its result is **unknown**. Flab doesn't turn that into a success or a failure.
- An interrupted `run` command is never repeated without asking, because it may have changed something outside.
- An agent saying "done" isn't success. Flab runs the checks itself.
- Failed runs keep their diff and evidence. Trying again creates a new run.
- A skipped check or a missing result is unknown, never a pass.

### The core keeps no state in memory

A run's folder is the truth about it. SQLite is an index of the runs and can be rebuilt.

- Every operation is a function of the core. HTTP, the commands and MCP are thin layers over the same functions.
- The commands call those functions directly. They work without `flab serve`.
- Before anything is read, the core compares the run folders with the index and reads the ones that changed.
- Events say **what** changed, not how. A client then reads it again.
- Paths of this computer are in Flab's data folder, never in the Flab repository.
- `flab` without a command starts Flab behind its [window](0108-the-desktop-app.md), and stops it with the last one. So what runs can be seen.
- Nothing starts by itself. A run without a runner stays as it is until someone resumes it.

How this is built is in [Architecture](../architecture.md#one-core-and-many-programs).

### What is synced to the device

The runner waits for the device after these events:

| Event | Why |
| --- | --- |
| A stage or an attempt ended | Finished work and used tokens aren't forgotten |
| A question was asked or answered | A person's answer isn't lost, and the number of a question isn't used twice |
| The run has its result | It stays ended |
| A command is about to start | An interrupted command is never repeated without asking |
| A branch is about to be created | A second one isn't created after a restart |

- A sync covers all events before it, so the record can only lose its end.
- A new file or a moved folder must not be lost together with its synced content. [Runners](../stack.md#runners) says what else is synced for that.
- If a sync fails, the runner stops, as it does when it can't write.

## Alternatives

| Option | Why not |
| --- | --- |
| **The record** | |
| Trust the engine's own history | After a reload, OpenCode still listed a dead command as running ([experiment 1](../experiments/0001-interrupting-an-engine.md)). |
| Retry automatically | It could deploy, send or delete twice. |
| Only a database | A plain file is easier to append safely, inspect and copy. |
| **The core** | |
| The commands talk to `flab serve` | Nothing would work without a server, and starting one in the background hides a process from the person. |
| The core remembers the runs and is told about changes | What it remembers goes wrong as soon as a folder changes without it. |
| Events that carry the new state | Two ways to learn the same thing, which can disagree. |
| Watching the folders with the system's file events | Faster to notice, but events can be lost, so comparing is needed anyway. Now it looks every 200 ms while a client listens. |
| **Syncing** | |
| Sync every event | A run with 1,000 messages took 4.7 s instead of 0.1 s. |
| Sync on a timer | Loses exactly the events that matter, if they are the last ones. |
| Sync only at the end of a stage | An interrupted command could be repeated. |
| Never sync | A power cut could undo an answer. |

## Consequences

- Each run folder explains itself without Flab running.
- Any number of programs can use the same data folder, and none has to be first.
- Every read looks at all run folders. That's cheap for hundreds of runs. Measure it with thousands.
- Ctrl-C in the terminal doesn't reach a runner, and Flab never signals a runner's process group ([0008](0008-one-runner-per-run.md)). This was checked by looking at the group, not by pressing Ctrl-C.
- Work items have a file each too ([0032](0032-work-items-in-files.md)).
- With syncing, a whole run takes about 70 ms longer on our drive.
- What the engine said since the last sync can be lost. The session is the engine's own, and Flab asks it to continue.
- **Open:** as a systemd service, stopping Flab would by default stop its runners too. V3 has to set that up.
- **Open:** Flab doesn't sync evidence, the working copy or Git's objects, nor the core's own files about a run. After a power cut, the record can name a diff that is empty or missing.
- **Not tested:** a power cut. That needs a virtual machine, not someone's computer.

## See also

[Shared model, rules](../model.md#rules) · [Architecture](../architecture.md#one-core-and-many-programs) · [Tech stack, runners](../stack.md#runners) · [Experiment 1](../experiments/0001-interrupting-an-engine.md) · [Experiment 11](../experiments/0011-syncing-the-record.md)
