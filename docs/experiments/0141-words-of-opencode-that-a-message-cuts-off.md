# 141. Who loses OpenCode's own words when a message comes?

1 January 2027 · OpenCode 2.6.6 over ACP, a fake model, Linux 6.18

## Question

A test failed once on GitHub (`ubuntu-24.04`, also OpenCode 2.6.6). A subagent of OpenCode had ended, OpenCode said so by itself, and the next message came in the middle of these words. Of "The looker is done." the record had only "The ". Does OpenCode not send the rest, or does Flab lose it?

**Short answer:** OpenCode. It drops the rest of the text when it takes a prompt, and it never writes it to Flab. Flab waits with a message as long as OpenCode says that it works, but OpenCode can say that nothing works before it has written the last words.

## Setup

- A small ACP client without Flab, the real OpenCode with a temporary home folder, and a model that follows a script. The model sent "The " and held the rest back until the test let it go.
- The same conversation through Flab, with everything that OpenCode wrote also copied to a file.
- OpenCode's source at the tag `v2.6.6`, read on 1 January 2027: [`turn.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/acp/turn.ts) and [`translate.ts`](https://github.com/anomalyco/opencode/blob/v2.6.6/packages/cli/src/acp/translate.ts).

## Result

### What was measured

**Without Flab, a message while the rest is held back:**

| | What the client got of the main agent's words |
| --- | --- |
| No message | "I wait.The looker is done." |
| A message while the model holds the rest | "I wait.The Here is your answer." |
| The same session, loaded again | "I wait.The looker is done.Here is your answer." |

So OpenCode has the whole text. Asked while the rest was held, it said that it works.

**When it says that nothing works.** The client let the rest go, asked again and again as Flab does but without pauses, and sent the message at the first "nothing runs". In 14 of 20 tries, only "The " had been written before that answer. In the other 6, all words had. In all 20, the words still arrived, also with the message sent at once.

**Through Flab**, the record had the same words as the copy of what OpenCode wrote, in the same order, in 10 tries of the test. With 2,000 words after the gate, all of them arrived and were kept in 10 of 10 tries.

### What is only concluded

- **Why the words are cut.** A prompt stops the part of OpenCode that passes on what it does by itself, and starts a new one (`open` in `turn.ts`). The new one leaves out all words of the main agent until its own message is taken in (`fold` in `translate.ts`). So what the old one hadn't written yet, and what the model says until then, is never written.
- **What happened on GitHub.** The model there sent all words at once, so Flab had to be told that nothing works while "looker is done." was still on its way, and OpenCode had to take the message before it had written that. Each was measured, but not both in one try. A busy machine makes the second more likely. It wasn't provoked with load.

## What follows

- Nothing changes in how Flab sends. It [keeps a message back](../decisions/0061-a-conversation.md) while OpenCode says that it works, which covers the time in which the model writes. It doesn't cover the moment after that.
- The test now asks of a message during these words only what Flab can promise: the message waits while the model writes, Flab keeps all that OpenCode wrote, in its order, and the answer is whole. A second test has no message in between, and there all words have to arrive.
- The words that are cut are still in OpenCode, which repeats them when the session is loaded. Flab drops what is repeated, so its conversation stays without them.
- **Open:** Flab could also wait until no word has come for a moment. That would make the loss rarer, but not impossible, and delay such messages. How long after its "nothing runs" OpenCode writes the rest on a busy machine wasn't measured.

## Repeat it

`cargo test -p flab-runner --test runner -- opencodes_own_words_arrive nothing_that_arrived_is_lost`. The client without Flab was a throw-away script.

**Not tested:** a real model, other versions of OpenCode, and words that only begin after the message was sent.
