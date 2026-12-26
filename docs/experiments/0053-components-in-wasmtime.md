# 53. What do components in Wasmtime cost in Lab?

24 December 2026 · `wasmtime` 48.0.12, Rust 1.100, Linux 6.18 on x86-64, 32 threads · For [0075](../decisions/0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache)

## Question

[Experiment 50](0050-connectors-in-typescript.md#webassembly) measured WebAssembly in a prototype: with Wasmtime 52, with compiled copies, and with WASI or without. Lab now runs components with 48, locked in two steps, without WASI and without copies. What does that cost, and is a copy needed?

## Setup

- **The connector** is Tasks, in [Rust](../../crates/flab/tests/tasks/rust) (a component of 76 kB) and in [TypeScript](../../crates/flab/tests/tasks/typescript). For TypeScript, its code without types was handed to the engine, so building it doesn't count.
- **One call** is the process from its start to its end, `lab sandbox` or `lab sandbox wasm` of a release build, with all that Lab says written to its input at once. So the server and Lab's own requests don't count. 500 tickets are 10 answers of 50.
- **Larger components** were generated, only to see what compiling takes. They have little but code.
- Medians of 21 calls, and of 3 for the large ones, in two rounds. The computer was busy with other work, at a load of 9 to 27.

## Result

### One call

| | TypeScript | WebAssembly |
| --- | --- | --- |
| 2 tickets | 5 ms | 110 to 130 ms |
| 500 tickets | 10 to 11 ms | 110 to 125 ms |
| Memory of the process, 500 tickets | 15 MB | 26 MB |

**Nearly all of it is compiling,** on one thread, and it is the same for the first call as for the later ones. Experiment 50 needed 180 to 190 ms for a component of 0.13 MB without a copy, and 6 ms with one. With a server that answers in 100 ms or more, nobody notices it.

### Compiling larger ones

| Component | Time | Peak memory of the process |
| --- | --- | --- |
| 1 MB | 0.5 to 0.6 s | 35 MB |
| 4 MB | 1.9 s | 86 MB |
| 16 MB, the largest that Lab takes | 7 to 8 s | 280 MB |

All are within 30 seconds and the 512 MB of the process. Code that is harder to compile than this generated one could need more. Lab then ends it, and says that it needed more than 512 MB. A test makes this happen under a lower limit.

### Without the optimiser

Cranelift can leave out its optimiser. That made compiling 10 to 20% faster, took 5 MB more for Tasks and 90 MB more for 16 MB, and would make code that computes much slower. Lab keeps the optimiser.

### What Lab grows by

Release builds of `lab` from nothing, with 8 jobs and no cache of the compiler, two rounds each, at a load of 13 to 18.

| | Before | With Wasmtime |
| --- | --- | --- |
| The program | 48.8 MB | 62.0 MB, 13.2 MB more |
| Crates in it | 358 | 409 |
| Clean build | 2:08 to 2:38 | 2:32 to 2:38 |
| Processor time of the build | 890 to 1060 s | 1110 to 1150 s |

In the rounds that ran one after the other, the build took about 25 s longer. Experiment 50 had 14 to 17 MB and 81 s more, with Wasmtime 52 and another build.

The same Tasks, from the same recorded answers, gives the same lines in both languages. `lab check` is in the tests with it.

## What follows

- **No cache.** A tenth of a second for a small connector, each time that it is asked, which is once a minute or less. A cache would be a folder of machine code that Lab has to trust. It can come when large components are used.
- **The size of Lab is what [0072](../decisions/0072-what-an-extension-is-made-of.md) accepted.**

## What had to be done for the lock

- With signals switched off, Wasmtime still gives its thread a stack for signals before the first call. The first run ended with `learning about sigaltstack failed: Operation not permitted`. The lock around a component allows `sigaltstack`.
- Wasmtime reserves much memory by default, and copies the start of a memory from a file in memory. Both are switched off, so that the process keeps its 512 MB and needs no call for files.

## Not tested

- arm64, and macOS.
- Components from Go or other languages.
- Components that are made to be slow to compile.

## Repeat it

The component is built as [its `Cargo.toml`](../../crates/flab/tests/tasks/rust/Cargo.toml) says. The program that measured isn't in this repository: it starts `lab sandbox` with the lines of [0072](../decisions/0072-what-an-extension-is-made-of.md#the-contract) on its input, and asks the system for the time and the largest memory of that process.
