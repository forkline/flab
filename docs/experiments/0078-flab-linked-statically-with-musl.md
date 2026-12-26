# 78. Can one static `flab` with musl serve every Linux?

26 December 2026 · Rust 1.100.0, cargo-zigbuild 0.24.0, Zig 0.17.1, x86-64 · Linux 6.18 · For [decision 0107](../decisions/0107-distribution-name-and-licence.md)

## Question

A program that is linked statically with musl runs on every distribution. Does all of Flab work then, also [the lock](../decisions/0075-where-typescript-runs.md) of an extension, and is it as fast?

## Setup

- `cargo-zigbuild test --workspace --target x86_64-unknown-linux-musl`, all Rust tests.
- Three release builds: static with musl, against glibc 2.28 with cargo-zigbuild, and the usual `cargo build`.
- Medians of 50 runs of `flab --version`, of 15 starts of `flab serve` until it says its address, and of 5 runs of `flab check` on 32 copies of the example tool Logs and two connectors. A Ryzen 9 5950X that other programs used too, with a load of about 9.

## Result

**It builds, and 4 of 1,369 tests fail, all of the lock.** SQLite, QuickJS, Wasmtime and TLS build with Zig without a change.

- **A process that should end for a reason ends without one.** musl's `raise` and `abort` use `tkill`, and the lock allows only `tgkill`, which glibc uses. A connector that calculates for too long gets `SIGSEGV` in place of `SIGXCPU`, so Flab can't say that it was the limit. Seen with `strace`: `tkill(…, SIGXCPU) = -1 EPERM`.
- **Two tests expect that the system ends a process that tries to start another one.** With musl it is refused earlier, when it opens `/dev/null`, and lives on. Nothing gets through.

| | `--version` | `serve` says its address | `check` |
| --- | --- | --- | --- |
| Static with musl | 2.4 ms | 4 ms | 1,295 ms |
| glibc 2.28 | 3.5 ms | 5 ms | 1,108 ms |
| `cargo build` of this machine | 3.0 ms | 4 ms | 1,088 ms |

Building tools is where musl is slower, by about a sixth. That alone wouldn't decide it, and no other allocator was tried.

## What follows

Flab is shipped against glibc 2.28. Alpine needs a change to the lock first, such as allowing `tkill` for the process itself only, and then a look at the two other tests.

Not tested: arm64 with musl, and another allocator.

## Repeat it

```sh
rustup target add x86_64-unknown-linux-musl
cargo-zigbuild test --workspace --target x86_64-unknown-linux-musl --no-fail-fast
```
