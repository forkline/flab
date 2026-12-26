# 73. Why did a test say that Lab isn't answering?

25 December 2026 · Playwright 1.66.1, Node, on Linux · For [the browser tests](../../ui/README.md)

## Question

The test of the own copy of the run viewer failed once after 90 seconds, on a very busy computer: the page said "Lab isn't answering", and the frames of the tools were empty. Did Lab stop answering?

## Setup

The same test, with `execFileSync('sleep', ['95'])` after its build of the copy.

## Result

The same failure, at the same line and with the same page, while Lab was fine.

- **A synchronous call holds back the test's time limit.** It can only say so when the call has returned, and then it does at whatever line the test has reached by then.
- **The picture of the page is taken after the bench has stopped Lab.** Playwright takes down `create` before the page, so for a test that ran out of time, "Lab isn't answering" says nothing.

So the time most likely went into the one long synchronous call, the build with Vite, which takes under a second on a quiet computer. Why it would take over a minute isn't known. It now runs as a step with a name and a limit of its own, which the next failure would show.

## What follows

A test waits for a long-running program with `execFile`, not `execFileSync`. Not tested: whether the build with Vite can hang, and whether a `lab serve` whose output nobody reads can stop on a full pipe. It writes there only when something goes wrong.

## Repeat it

In `ui/tests/core/edits.spec.ts`, put `execFileSync('sleep', ['95'])` after the step that builds the copy, and run that one test.
