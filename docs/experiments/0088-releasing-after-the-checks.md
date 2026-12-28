# 88. Can a release start from the checks, and in how many parts do the page's tests go?

28 December 2026 · npm 12.2.3, Node 26.15.0, Playwright 1.66.1 · For [0107](../decisions/0107-distribution-name-and-licence.md)

## Question

A release is to start when the checks of `main` passed, with `workflow_run`. Does npm take a trusted publish from such a run, and what does its provenance name? And the page's tests take half an hour in one job: what do parts of it save?

## Setup

- `libnpmpublish` of npm, which writes the provenance, read.
- The provenance of public packages that a search of npm's registry gave, read from the registry.
- The log of a "Check" run of 27 December 2026 on `ubuntu-24.04`, with 1,038 tests and 2 workers.
- `playwright test --list`, with and without `--shard`, for 1,092 tests.

## Result

**npm takes it.** Of 529 packages with provenance, 1 had been published with trusted publishing from a `workflow_run` run: `@escape.tech/graphql-armor-types` 0.7.1, on the fourth attempt of its run. Most came from `push` (355) and `workflow_dispatch` (114).

**The provenance names `GITHUB_SHA` and `GITHUB_REF`** of the run. For `workflow_run` they are the head of the default branch when the run started. So a release has to build that commit, or nothing.

**The page's tests,** from the times in the log, which are rough:

| Job | Minutes |
| --- | --- |
| `lint` | 2.5 |
| `window` | 6 |
| `rust` | 9 |
| `ui`, in one job | 34, of which 31 are tests |

| Parts of `ui` | Tests in the slowest part, minutes |
| --- | --- |
| 4 | 10.6 |
| 6 | 8.3 |
| 8 | 6.3 |

Each part needs about 4.5 minutes before its first test, of which the build of the page and the programs is 3.5. Playwright gives the parts the same number of tests, not the same time: the 327 tests of the sample page are quick, so the first part of 6 ends after about 2 minutes.

## What follows

- The release starts with `workflow_run`. A second workflow with `workflow_dispatch` would have the same commit in its provenance, and need the right to start workflows.
- 6 parts, so that "Check" takes about 13 minutes. 8 would save 2 minutes and take 2 more of the 20 jobs that a free account runs at once.
- Each part builds for itself. Building once and passing it on would make the parts wait as long as the build takes.

**Not tried:** a release of Flab from `workflow_run`, the parts on GitHub, the permission for dist-tags, and a cache in "Check".

## Repeat it

`pnpm --dir ui exec playwright test --list --shard=1/6`. The provenance of a version is at `https://registry.npmjs.org/-/npm/v1/attestations/<package>@<version>`; its payload names the event and the commit.
