# 163. Where does the time of a page job go, and would a cache help?

2 January 2027 · `ubuntu-24.04`, Rust 1.100.0

## Question

How much of a part of the page's tests goes into installing, compiling Rust, building the page and the tests?

## Setup

The logs of the 12 page jobs of one "Check" of a push to `main`, run 53201355467. No cache.

## Result

Minutes per job:

| What | Chromium, 6 parts | WebKit, 6 parts |
| --- | --- | --- |
| Installing: toolchain, packages of the page, browser | 0.6 to 1.1 | 1.1 to 1.3 |
| Building the page, in one job of each read | 0.1 | 0.2 |
| Compiling Rust | 2.5 to 3.1 | 2.7 to 3.8 |
| The tests | 1.8 to 11.8 | 5.3 to 11.7 |
| The whole job | 5.7 to 15.7 | 9.3 to 16.0 |

**Compiling Rust is about a quarter** of the 152 minutes that the 12 jobs took together. In the two logs that were read for it, the packages of others took 1.5 to 2.1 minutes of it, and Flab's own the rest.

**The parts are uneven:** one of Chromium had its 256 tests done in 1.8 minutes, another 255 in 11.8.

## What follows

A cache of the compiled packages of others, written only by `main`, would save at most 1.5 to 2 minutes of a page job, less what it takes to restore it, and something in `rust` and `window`. The whole run would end that much sooner, of about 16 minutes. It isn't worth building before the parts are evener, which could give more. The release workflow uses no cache either way.

**Not tried:** a cache, so its size and the time to restore it aren't known.

## Repeat it

```sh
gh api repos/forkline/flab/actions/runs/53201355467/jobs?per_page=100
gh api --allow-escape-sequences repos/forkline/flab/actions/jobs/<id>/logs | grep -E 'Compiling flab-|Finished|passed'
```
