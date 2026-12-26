# 80. Can OpenCode make a panel from a conversation, and does a follow-up change it?

26 December 2026 · OpenCode 2.6.6, Claude Code 2.1.358 with Claude Sonnet, Linux · For [0015](../decisions/0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too)

## Question

[Experiment 79](0079-does-a-real-agent-make-a-tool-in-a-conversation.md) tried only Claude Code. Does the same work with OpenCode? And does "Make the crates bigger" in the same conversation change the panel?

## Setup

- The made-up web shop of experiment 79, with six runs from a scripted engine, and the same steps in the page: card, preview, "Keep it…", and answering a run that waits.
- OpenCode ran with a home folder and XDG folders of its own, without an account or a key, and without anything of ours. Only its free models.
- OpenCode with a **scripted model** in place of a real one, through `flab serve`, to try everything that isn't the model.
- The follow-up with Claude Code and Sonnet.

## Result

### Real free models made no panel

"Show my runs as a factory floor" was sent once to each of the nine models that OpenCode 2.6.6 lists without an account.

| Model | What happened |
| --- | --- |
| `big-pickle` (the default), `deepseek-v4.1-flash-free`, `flint-v1.1-free`, `hy4-flash-free`, `iceman-free`, `mimo-v2.6-flash-free`, `muse-ember-1.1-free`, `nemotron-3.5-super-vl-free` | "Free usage limit reached" before the first word, with a time to try again in 62 to 75 minutes |
| `nemotron-3.5-lightning-free` | One step: it wrote Python to look for Flab's operations, where `execute` takes JavaScript. Then the same limit. |

About an hour and a half later, after the time that had been named, the sentence went once more to `big-pickle`. The answer was the same limit, again with about an hour to wait, and no other model was tried then.

So **we don't know whether a free model can do it.** The page showed the limit as "Internal error: Free usage limit reached", with OpenCode's own words.

### With a scripted model, everything else works

- The model finds Flab's instructions in its system prompt. It doesn't get the operations as tools: it calls them from JavaScript with OpenCode's tool `execute`, and sees their names and arguments only after `search({ namespace: 'flab' })` ([experiment 14](0014-lab-as-an-mcp-server.md)).
- `read_notes`, `tool_guide` and `show_tool` with the four files of [the example](../../examples/tools/factory-floor-one-sentence) worked. The card, the preview, "Keep it…" and "Ship it?" in the panel worked as with Claude Code.
- **`show_tool` asked no question,** in Build and in Plan mode. With OpenCode set to ask before everything (`"permission": {"*": "ask"}`), it asked, and the page offered to allow it once or for the conversation.
- The guide is 34 KB and comes in two parts of at most 30 KB. OpenCode passed on a part whole.
- The conversation shows each call as "execute", without the name of the operation.

### The follow-up, with Claude Code

One conversation, after the panel was kept. The page showed a change that "may do nothing new" each time, and both times "Keep it…" put it in the workspace.

| Message | Seconds | Result |
| --- | --- | --- |
| "Show my runs as a factory floor" | 102 | A factory with a belt for each factory and a crate for each run |
| "Make the crates bigger" | 11 | The crates were somewhat bigger |
| "Still bigger, please" | 14 | Clearly bigger. It also showed fewer crates at each station, and said so. |

No correction and no question for permission. "Ship it?" answered the run. The three together were $0.53 at the list price.

## Found, and repaired

- An agent in a conversation without a work item called `read_notes`, and the person saw "Failed". Now it answers that there are no notes ([0031](../decisions/0031-operations-for-agents.md)).
- The guide named `show_tool` without the shape of its arguments. Claude Code has it from the list of tools, and OpenCode only after a search. The guide shows it now.
- A panel's heading said "Productweb-shop".

## What follows

- **Nothing in Flab is known to stand in the way of OpenCode.** Whether a model does it well is open.
- A free model is no safe way to try Flab for the first time: the limit can be reached before the first answer.
- Not asking also where a person set OpenCode to ask would need Flab to change OpenCode's permissions. We leave that to the person.

## Not tested

Any real model in OpenCode, including a paid one, and so also a follow-up with OpenCode. Whether a model reads the second part of the guide. Why the limit was reached at the first message, also the second time, and what it counts. A person.

## Repeat it

`crates/flab/tests/runs/opencode.rs` has OpenCode hand over a tool with the scripted model. For a real model, give OpenCode's account or a key of a provider, send the sentence in a conversation, and count as in experiment 79.
