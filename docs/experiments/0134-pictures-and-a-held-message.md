# 134. Do the real engines hand a picture to the model, and does a held message stay held?

31 December 2026 · Claude Code 2.1.358 and OpenCode 2.6.6, a scripted model, on GitHub's `ubuntu-24.04` runners · For [0061](../decisions/0061-a-conversation.md#pictures-in-a-message)

## Question

A message can have pictures. Does each engine hand one to the model as Flab sent it, also in a later turn? And can sending a message twice, or holding it, lose or double it?

## Setup

- The tests that hold every engine to its description, with a PNG of 16 by 16 pixels in the first message, and a second message after the engine was started anew.
- A test of the API with the scripted engine: a message waits while a turn runs, the engine ends, and the request of the waiting message is sent again.

## Result

### The engines

Both engines passed. The model got the picture's bytes as they were, in the turn of the message and in the one after the restart. The file's name didn't reach it, and Flab's record of what the engine said had no copy of the picture.

### A held message went because its request came twice

The test expected the engine to have been asked nothing, and it had the picture. Pictures had nothing to do with it:

- A runner that holds what waits has nothing left to do, and ends.
- Every message that was written started a runner, also one that had been written before and only came again, as after an answer that got lost.
- A new runner sends what is held. That is meant for something new that was said, another model, or a start that somebody asks for.

So a message that was held, for example because it was written for the end of a turn that was then interrupted, went out on a repeat. Now no runner is started while something is held. A new message ends the hold by being written, so it starts one as before, and so does a repeat of a message that waits without being held.

## What follows

- A request that is only sent again changes nothing that is held. [0061](../decisions/0061-a-conversation.md) says so.

## Not tested

What a person sees when a model refuses a picture, whether the turns after that work, where the engines keep copies, what they do with a large picture, and a real model.

## Repeat it

Run `cargo test -p flab --test harnesses` with both engines installed, and `cargo test -p flab --test runs -- held`.
