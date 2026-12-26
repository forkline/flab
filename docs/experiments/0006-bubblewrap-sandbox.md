# 6. Could Lab sandbox an engine with bubblewrap?

23 December 2026 · Linux · **Cancelled** · See [0007](../decisions/0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab) and [0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started)

## Question

Can the runner keep an engine and its checks inside the run, without asking the user to set anything up?

## What we built

Engine and checks ran inside [bubblewrap](https://github.com/containers/bubblewrap), which showed them only:

- the system's programs and settings, read-only
- the run's working copy and private repository, writable
- the objects of your repository, read-only
- a folder for the engine's sessions and caches
- an empty home and `/tmp`
- the extra paths and variables that a stage listed

Checks got a fresh home, so an engine couldn't prepare one that makes them pass.

## What we learned

These points help anyone who wraps an engine themselves.

| Problem | What it means |
| --- | --- |
| A read-only `/` isn't enough | A visible socket can still be used. A compiler cache listening under `/cache` would have run commands for the sandboxed process. Show only the system folders you need. |
| Open files are inherited | bubblewrap passes on open file descriptors. Close them first. |
| Abstract Unix sockets ignore folders | They belong to the network. X11 has one, protected only by its cookie. |
| The network has to stay open | The engine needs its model, so anything readable inside can be sent out, and services on localhost can be reached. |
| Secrets have to come in | The provider's key is readable by the engine and everything it runs. |
| Whole tool folders are too much | `~/.cargo` includes the crates.io token. Show `bin` and `registry` only. |
| The working copy can bite later | An engine can leave Git settings that run commands when a person runs `git status` there. |

## Why we stopped

- Every engine, provider and toolchain needs its own list of exceptions. That is the engine's or a container's job.
- A test for this sandbox tried to signal processes outside it, and was also run without the sandbox. It ended every process of the user. Read [0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started) before trying anything similar.

The code wasn't kept.

## Repeat it

Don't, on a machine you care about. If Lab ever needs this, start from a container with its own process space.
