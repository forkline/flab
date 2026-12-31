# 109. Why was a message held after Claude Code had ended?

31 December 2026 · Linux · the scripted program in place of `claude`

## Question

The checks on main failed once in [the test that a mode which can't be set again stays the conversation's](../../crates/flab/tests/claude/modes.rs). At its end, the person had chosen another mode, and what waited was to go out. Flab held it instead: "Claude Code ended (exit status: 101) (exit status: 1)". Could a message have gone out in the wider mode, and would a person meet this?

**Short answer:** none went out in the wider mode. The test's script was wrong, and the scripted program panicked. That it showed only now and then was a fault of Flab's: a message that waited could be sent into an engine that had already ended.

## Setup

- The unchanged test, 20 times.
- The same test with its events and the engine's log printed.
- The runner held back for 200 ms between the answer to a turn and what it does with it.

## Result

- 101 is the scripted program's status, after a panic, and 1 is the adapter's.
- A script names its turns, each a list of steps. All 7 tests of modes had a list around each turn too many, so **the scripted program panicked in every turn.** The tests looked only at modes and passed. One test of questions made it panic too: an answer that no step waited for.
- The mode was set before each message went out, and nothing went out while Flab held them. So the protection held in the failed run.
- After a panic, the adapter answers the turn with the error and then ends. The runner could read the answer before it saw the connection close. It then **sent the waiting message into the ended engine**, and recorded "Broken pipe (os error 32)" for it. The test passed, because nothing waited any more. So it did in all 20 runs.
- Where the runner saw the connection closed first, it held the message, as [0061](../decisions/0061-a-conversation.md) says. Held back for 200 ms, it did so every time, with the words of the failed check.
- With Claude Code itself, which wasn't tried: if it ended in the middle of a turn while you had written the next message, that message was most likely shown as interrupted, with "Broken pipe", and never arrived. Flab didn't send it again. Since Flab has had the adapter.

## What follows

- The adapter's answer to a turn carries the code -32050 when `claude` is gone. The runner then treats the engine as ended, whether or not it has seen the connection close: the turn is interrupted, and what waits is held. Before, the turn could also be recorded as ended with an error.
- The tests' scripts are right now. A test of Claude Code fails if its scripted program panicked, whatever else it looks at.

**Still so:** if `claude` ends between two turns, the next message can be written before anybody has seen that. It is then shown as interrupted.

## Repeat it

`cargo test -p flab --test claude what_waits` and `cargo test -p flab-runner --test runner ended`, with and without the change of the runner. Both fail without it.

**Not tested:** Claude Code itself, and another engine that answers a turn with an error as it ends.
