# 135. Does the page say the right thing of the context with the real engines?

1 January 2027 · Claude Code 2.1.358 and OpenCode 2.6.6, a scripted model, no account, Linux · For [0061](../decisions/0061-a-conversation.md#how-full-the-context-is)

## Question

[Record 133](0133-how-full-an-engine-says-its-context-is.md) asked the engines directly. Does a person who looks at the page see the same? And what does the page say when Claude Code takes another model by itself?

## Setup

- Flab's core with a temporary home folder, its page in Chromium, and both real engines behind it. No account, and a proxy without an answer for everything but this computer.
- A small scripted server for `/v1/messages` and for OpenAI's form. The message says how many tokens it counts, and whether it holds its answer after the first words.
- OpenCode had two models: one with a context of 100,000 in its settings, one without.
- Claude Code had `"model": "opusplan"` in its settings: Opus in plan mode, and Sonnet otherwise. `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`.

## Result

### OpenCode

| Tried | The list says | Line below the field |
| --- | --- | --- |
| 2,500 tokens | 2% full, 2,505 of 100,000 | None |
| 82,000 tokens | 82% full, 82,005 of 100,000 | "The context is 82% full. …" |
| The other model chosen, nothing sent | Not known | None |
| 128,000 tokens with the model without a size | 128,005 tokens used, and that the size isn't certain | None |

It named 8 commands, each with a description.

### Claude Code

| Tried | Model that was asked | The list says |
| --- | --- | --- |
| 90,000 tokens | Sonnet | 22% full, 90,000 of 400,000 |
| Plan mode, while the answer is held | **Opus** | **Not known** |
| The same turn, ended | Opus | 5% full, 20,945 of 400,000 |

So the number of the model before is gone as soon as the other one answers.

In another conversation the first message counted 340,000 tokens:

| Tried | Model that was asked | The list says |
| --- | --- | --- |
| 340,000 tokens | Sonnet | 47% full, 340,000 of **711,450** |
| Plan mode, while the answer is held | **Still Sonnet** | The same, and that it is from when Claude Code last said it |
| The same turn, ended | Sonnet | 5% full, 20,931 of **400,000** |

- So `opusplan` doesn't always change the model in plan mode. What was different is how much was used before.
- The size changed within one conversation and with one model. Claude Code said both by itself, in the answer to `get_context_usage`. Why isn't known.
- It named 44 commands, each with a description.

## What follows

- The page needs no change. It shows what Claude Code said last, also while the next answer is on its way, and says then that it is from before. It drops it once another model answers.
- Nothing may keep a size for a model, because the same model can have another one a turn later.
- That a mode was chosen doesn't say which model answers. Only the answer does, and the adapter goes by it.

## Not tested

A real model, and sizes with an account. From how many tokens on `opusplan` stays with Sonnet. A summary that an engine makes by itself. Other versions, macOS.

## Repeat it

Start the core with a temporary home folder, as `ui/tests/core/bench.ts` does, with the real programs as its engines. For Claude Code, set `ANTHROPIC_BASE_URL` to the scripted server, `ANTHROPIC_API_KEY=x`, and `CLAUDE_CONFIG_DIR` to an empty folder with a `settings.json` as above. The server answers with `input_tokens` from the last message, and holds the second answer after its first words. Send 90,000, choose the mode "Plan", send 20,000, and open the list of the engine and the model while the answer is held. Do the same with 340,000.
