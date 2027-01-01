# 134. Do the real engines hand a picture to the model, and what if it refuses one?

31 December 2026 and 1 January 2027 · Claude Code 2.1.358 and OpenCode 2.6.6, with a scripted model and with real ones · For [0061](../decisions/0061-a-conversation.md#pictures-in-a-message)

## Question

A message can have pictures. Does each engine hand one to the model as Flab sent it, also in a later turn? What happens if the model refuses it? And can sending a message twice, or holding it, lose or double it?

## Setup

- The tests that hold every engine to its description, with a PNG of 16 by 16 pixels in the first message, and a second message after the engine was started anew.
- A test of the API with the scripted engine: a message waits while a turn runs, the engine ends, and the request of the waiting message is sent again.
- Once, by hand: the scripted model refused every request that had a picture, with "Could not process image" or "this model does not support image input", and two more messages followed. Also a PNG of 2,900 by 2,900 pixels, and for OpenCode a model that is set up to take text only.
- Real models, in nine turns, through `flab serve` with a data folder of its own: a PNG with the word "PLUM", and a PNG with a right header and pixels that can't be unpacked. Claude Code used `haiku`. OpenCode had no sign-in, and so only its free models.

## Result

### The engines

Both engines passed. The model got the picture's bytes as they were, in the turn of the message and in the one after the restart. The file's name didn't reach it, and Flab's record of what the engine said had no copy of the picture.

### A held message went because its request came twice

The test expected the engine to have been asked nothing, and it had the picture. Pictures had nothing to do with it:

- A runner that holds what waits has nothing left to do, and ends.
- Every message that was written started a runner, also one that had been written before and only came again, as after an answer that got lost.
- A new runner sends what is held. That is meant for something new that was said, another model, or a start that somebody asks for.

So a message that was held, for example because it was written for the end of a turn that was then interrupted, went out on a repeat. Now no runner is started while something is held. A new message ends the hold by being written, so it starts one as before, and so does a repeat of a message that waits without being held.

A repeated request for a summary did the same, and is repaired the same way.

### A model that refuses the picture

Only tried with the scripted model.

| Engine and words of the refusal | What the person sees | The turns after it |
| --- | --- | --- |
| OpenCode, either | The turn fails with the model's words | **All fail the same way.** The picture goes with each of them |
| Claude Code, "Could not process image" | "an image in the conversation could not be processed and was removed", and then an answer | Work, without the picture |
| Claude Code, "this model does not support image input" | It tries again, also with other models, and the turn fails | Fail too |

For the model that is set up to take text only, OpenCode sent no picture. In its place the model got "ERROR: Cannot read "image" (this model does not support image input). Inform the user.", and the conversation went on.

### A large picture, and copies

- Claude Code handed the model a PNG of 1,932 by 1,932 pixels for the one of 2,900. OpenCode handed it a JPEG.
- Claude Code also wrote the picture to a file under its temporary folder and told the model its path. The file of its session has it too. OpenCode has it in its database.

### Real models

| Engine and model | Picture | What came back |
| --- | --- | --- |
| Claude Code, `haiku` | "PLUM" | "PLUM", and again when asked in the next turn |
| Claude Code, `haiku` | Broken pixels | Flab took it, because it reads no pixels. Claude Code said that it couldn't be processed and was removed, the model asked for it again, and the next turn worked |
| OpenCode, `opencode/big-pickle`, its default | "PLUM" | The model said that it doesn't take images. One turn |
| OpenCode, `opencode/deepseek-v4.1-flash-free` | "PLUM" | "PLUM", and again when asked in the next turn |

## What follows

- A request that is only sent again changes nothing that is held.
- A turn that fails in a session with a picture says after the engine's words that a picture may be the reason, and that a new conversation goes on without it. Flab can't know whether it is. It says nothing of it where the engine's error says in fields that a sign-in or a limit is why, which OpenCode's do (read in 2.6.6).
- Going on without the picture, in a new session of the engine, is for later.

[0061](../decisions/0061-a-conversation.md#pictures-in-a-message) says so.

## Not tested

A real model of OpenCode that refuses a picture, whether another model gets such a conversation going again, and what deleting a conversation leaves of the engines' copies.

## Repeat it

Run `cargo test -p flab --test harnesses` with both engines installed, which also refuses a picture once with each, and `cargo test -p flab --test runs -- held`. The long series of refusals and the turns with real models aren't tests.
