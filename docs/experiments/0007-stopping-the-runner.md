# 7. Is the record honest when the runner is stopped at any moment?

23 December 2026 · Linux · See [0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started) and [0012](../decisions/0012-record-before-acting.md)

## Question

If the runner is stopped halfway through a stage, does the record claim anything that didn't happen, and can the run continue?

## Result

The runner was stopped 120 times at random moments. Every record was honest, and every run could be resumed.

Two more findings:

- OpenCode starts its server, its terminal service and each command in **separate process groups**. Ending the engine doesn't end them.
- A file lock can outlive its owner for a moment, because a child that was just started still holds a copy. Code that asks "is somebody working on this?" can't rely on the lock alone.

## What follows

- Writing "about to do" before, and "seen" after, each action works.
- These tests, the search for leftover processes and the signals to process groups were removed on the same day, after [the incident](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started).
- What replaced them is safe: tests cut the record after every event and check that Lab claims nothing extra.
- A process that an engine leaves behind is an open problem for V3.

## Repeat it

**Not on your machine.** Real crash tests return in V3, in a disposable container. The safe version is `a_record_cut_after_any_event_claims_nothing_extra` in `crates/lab-runner/tests/runner/run.rs`.
