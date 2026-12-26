# 17. What can build a tool inside one Rust program, and how fast is a save on the screen?

23 December 2026 · rolldown 1.6.0, oxc 0.164.0, swc_bundler 59.0.1 and esbuild 0.28.2, with Rust 1.100, on Linux, on an AMD Ryzen 9 5950X

## Question

A simple tool is an `extension.yaml` and a `main.ts`. Lab has to make a page of it without Node and without `npm install`, inside its one program. Which builder can do that, and what does it cost?

## Setup

- A tool of two files that shows a table with blocks from `@lab/tool`. The library has 26 files and one package, `marked`, which this tool doesn't need.
- A small Rust program for each builder, as a release build, next to one that does nothing.
- What each one says about itself in its documentation and its source, on the same day.

## Result

| | rolldown | oxc | swc_bundler | esbuild |
| --- | --- | --- | --- | --- |
| What it is | Bundler, as a Rust library | Parser, transformer and minifier. rolldown is built on it. | Bundler, as a Rust library | Bundler, as a program written in Go |
| Bundles | Yes | **No** | Yes | Yes |
| Leaves out what isn't used | Yes | Only inside one file | Little | Yes |
| Respects `sideEffects` | Yes | – | **No** | Yes |
| Source maps | Yes | For one file | Yes, written by the caller | Yes |
| The host decides what each import means | Yes | – | Yes | **Not on its command line** |
| The tool as a page | 34 KB | – | **158 KB** | 33 KB |
| Time to build it | 12 ms | – | 27 ms | About 15 ms, with starting it |
| What it adds to a program, stripped | 22 MB | – | 8 MB | 11 MB, as a second program to unpack and run |
| Licences | MIT, and its libraries below | MIT | Apache-2.0 | MIT |
| Its future | Vite builds with it | Active | Its documentation says that bundling will be dropped | Active |

**The licences** of the 182 libraries that rolldown brings: almost all are MIT, Apache-2.0 or both. The others are Unicode-3.0, ISC, BSD, Zlib, BSL-1.0, or let you choose one of these. None of them asks more than to keep its notice.

**Making the program smaller:**

| Setting | The program with rolldown | Time to compile it |
| --- | --- | --- |
| Normal, with the names of functions | 31.2 MB | 75 s, 7.6 minutes of work |
| Without those names (`strip`) | 22.6 MB | The same |
| And thin link-time optimisation | 22.4 MB | At least 5.4 minutes of work |
| And full link-time optimisation | 17.8 MB | At least 4.5 minutes, mostly on one core |
| And optimised for size | 13.4 MB | At least 3 minutes, mostly on one core |

The last three were measured with a compiler cache, so they can take longer without one. All other times are without a cache and with 8 jobs.

**What didn't work:**

- swc's bundler keeps `marked` and most blocks, although nothing uses them. It doesn't read `sideEffects`, and it can't know that calling a function while loading has no effect.
- esbuild as a program reads whatever file an import names, such as `../../../.ssh/config`. Its command line has no way to forbid that.
- rolldown's own way to find files does the same. It also reads every `tsconfig.json` and `package.json` above the tool. So Lab has to answer every import itself, and tell it not to look for settings.
- rolldown doesn't build CSS. Lab turns a style into a few lines that add it to the page.
- rolldown asks for the feature `arbitrary_precision` of `serde_json`, and Cargo then turns it on for the whole program. With it, serde can't read `0.25` inside a type with a `tag`, and the cost of a run became unknown without an error. Two tests of the runner failed. All 40 versions that we looked at ask for it, so Lab has a changed copy of that one library.
- The first build times were wrong. A compiler cache (`sccache`) was on, and a clean build after the change even looked faster than before it. Measure with `RUSTC_WRAPPER=""`.

**`lab` before and after:**

| | Before | After |
| --- | --- | --- |
| The program, without the names of functions | 17.6 MB | 40.0 MB |
| The program as it was released | 23.3 MB | 40.0 MB |
| A clean release build | 61 s, 4.7 minutes of work | 107 s, 12.4 minutes of work |
| A clean debug build | 19 s | 42 s |
| A release build after a change in `lab` itself | – | 8 s |

**From saving to seeing it,** with a release build, 40 saves each, in a page with two open tools. The tool is written, built, announced and loaded into a new frame:

| | Middle | Range |
| --- | --- | --- |
| A tool of a few lines | 211 ms | 191 to 300 ms |
| The same with the diff block | 206 ms | 190 to 304 ms |
| A mistake, until its line is on the page | 778 ms | 776 to 779 ms |

Most of the first two is waiting: up to 100 ms for the next look, and 80 until nothing changes any more. A mistake waits 400 ms, because an editor may be in the middle of saving.

**Looking at the files all the time:** 22 tools with 1,044 files cost 2.9 % of one processor while a page is open, and nothing without one.

**The viewer** (`pnpm bench`), before and after:

| | Before | After |
| --- | --- | --- |
| Open the viewer | 74 ms | 69 ms |
| Show a 50,000-line diff | 33 ms | 30 ms |
| Late frames while scrolling it | 0 of 181 | 0 of 181 |
| Memory of 8 viewers with a small diff | 199 MB | 205 MB |
| Memory of 8 viewers with a 50,000-line diff | 323 MB | 328 MB |

## What follows

- Lab uses rolldown. See [0035](../decisions/0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own).
- Lab looks at the files, and doesn't use the system's file events. See [0035](../decisions/0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them).
- The names of functions are left out of a release. Link-time optimisation isn't worth minutes of building yet.

**Not tested:** macOS, a Lab repository on a network drive, a computer with a slow disk, and a tool that is anywhere near the limits while others are edited.

## Repeat it

`node ui/tests/core/measure-tools.ts` after `pnpm build:tests` in `ui/`, and `pnpm bench`. For the comparison: a program of a few lines for each builder, with the same tool.
