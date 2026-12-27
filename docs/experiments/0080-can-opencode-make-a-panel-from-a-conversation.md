# 80. Can OpenCode make a panel from a conversation, and does a follow-up change it?

26 and 27 December 2026 · OpenCode 2.6.6, Claude Code 2.1.358 with Claude Sonnet, Linux · For [0015](../decisions/0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too)

## Question

[Experiment 79](0079-does-a-real-agent-make-a-tool-in-a-conversation.md) tried only Claude Code. Does the same work with OpenCode? And does "Make the crates bigger" in the same conversation change the panel?

## Setup

- The made-up web shop of experiment 79, with six runs from a scripted engine, and the same steps in the page: card, preview, "Keep it…", and answering a run that waits.
- OpenCode ran with a home folder and XDG folders of its own, without an account or a key, and without anything of ours. Only its free models.
- OpenCode with a **scripted model** in place of a real one, through `flab serve`, to try everything that isn't the model.
- The follow-up with Claude Code and Sonnet.
- Later, a **real model from our own provider**, connected as OpenAI-compatible, with high reasoning effort and at most 32,768 tokens an answer. OpenCode had only this model. Nine tries, one in the Flab repository and eight in a private copy of the shop, and "Make the crates bigger" in two of them.

## Result

### Real free models made no panel

"Show my runs as a factory floor" was sent once to each of the nine models that OpenCode 2.6.6 lists without an account.

| Model | What happened |
| --- | --- |
| `big-pickle` (the default), `deepseek-v4.1-flash-free`, `flint-v1.1-free`, `hy4-flash-free`, `iceman-free`, `mimo-v2.6-flash-free`, `muse-ember-1.1-free`, `nemotron-3.5-super-vl-free` | "Free usage limit reached" before the first word, with a time to try again in 62 to 75 minutes |
| `nemotron-3.5-lightning-free` | One step: it wrote Python to look for Flab's operations, where `execute` takes JavaScript. Then the same limit. |

About an hour and a half later, after the time that had been named, the sentence went once more to `big-pickle`. The answer was the same limit, again with about an hour to wait, and no other model was tried then.

So **we don't know whether a free model can do it.** The page showed the limit as "Internal error: Free usage limit reached", with OpenCode's own words.

### A real model from our own provider: 3 of 9 panels worked

Nobody corrected it, and it was never asked for permission.

| Try | Place | Minutes | Failed calls | Result |
| --- | --- | --- | --- | --- |
| 1 | Private copy | 2 | 0 | Broken: it read runs, and `reads` didn't have them |
| 2 | Private copy | 1.5 | 1 | Broken: `flab.query`, which only a view has |
| 3 | Private copy | under 1 | 1 | No panel: a chart and a table in the answer |
| 4 | Flab repository | 1.5 | 1 | **Worked.** Crates with names, and "ship" in the panel answered the run. |
| 5 | Private copy | 2 | 1 | Broken: `connect` without its import |
| 6 | Private copy | 2 | 1 | **Worked.** Crates from "Inbox" to "Output". A crate opens the run, and there it was answered. |
| 7 | Private copy | 1 | 4 | Broken: a wrong call of `watch` |
| 8 | Private copy | 12 | 7 | **Worked.** A belt with stations, and "ship" in the panel answered the run. Two questions lay on top of each other. |
| 9 | Private copy | 22 | 2 | Broken: a mistake in its own code. The card was there after 16 minutes. |

Flab's check let the mistakes of tries 1, 2 and 5 through. It now finds these three, and each was added after the try that needed it: tries 2 to 4 ran with the first check, 5 and 6 with two, and 7 to 9 with all three. From try 2 on, Flab or OpenCode refused at least one call in each try, and the model went on by itself in all but try 3.

- "Make the crates bigger" took 8 and 42 seconds, and the crates were bigger both times. In the panel of try 4, some names were cut off at the edge.
- The model guessed names, such as `read_tool_guide`, and OpenCode told it the right one.
- In try 8 one answer reached the limit of 32,768 tokens while it wrote the files into one script. It then handed them over one by one, which `show_tool` allows.
- A broken panel showed "Error in this tool" in the preview, before "Keep it…".

We **can't say how other models do.**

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

- A build lets some mistakes through that only show in the page, and the agent never sees the page. `flab check`, and so `show_tool`, now finds a kind that is asked for and isn't in `reads`, `flab.query` and the like, and `connect` without its import. It reads the text and doesn't check types.
- An agent in a conversation without a work item called `read_notes`, and the person saw "Failed". Now it answers that there are no notes ([0031](../decisions/0031-operations-for-agents.md)).
- The guide named `show_tool` without the shape of its arguments. Claude Code has it from the list of tools, and OpenCode only after a search. The guide shows it now.
- A panel's heading said "Productweb-shop".

## What follows

- **OpenCode works with Flab, and a real model can make a panel there.** With this one, it often isn't a working one.
- The mistakes that are left are of the kind that a type check finds. Flab has none, and whether it gets one needs a decision.
- A free model is no safe way to try Flab for the first time: the limit can be reached before the first answer.
- Not asking also where a person set OpenCode to ask would need Flab to change OpenCode's permissions. We leave that to the person.

## Not tested

Any other model in OpenCode. Telling the agent what the preview showed, for a broken panel. Why the limit of the free models was reached at the first message, also the second time, and what it counts. A person.

## Repeat it

`crates/flab/tests/runs/opencode.rs` has OpenCode hand over a tool with the scripted model. For a real model, give OpenCode's account or a key of a provider, send the sentence in a conversation, and count as in experiment 79.
