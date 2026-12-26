# 74. Does a real model read a note that is only in the list, and does it say what to keep?

25 December 2026 · Claude Code 2.1.358 with Claude Haiku, `lab claude-acp` through `lab serve`, Linux · For [0106](../decisions/0106-notes-of-a-product.md)

## Question

Most work names no file, so Lab gives the notes as a list. Does an agent read the one that it needs? Does it say at the end of its answer what the next one needs, when the person decided something?

## Setup

A made-up repository of a shop that sends parcels, and a made-up product with five notes: how to round tax on a receipt, how mails greet and sign, that money is whole cents (about `price.py`), and two that have nothing to do with the work. No task named a file of a note, so every note was in the list. Lab with an empty data folder and a temporary home, each conversation in a private copy. A script signed in as Lab's page with a link from `lab open`, made the card with `POST /api/along` and sent the first message.

A program between the adapter and `claude` added `--model claude-haiku-5-5 --setting-sources project,local --strict-mcp-config --max-turns 5` (3 for the run), allowed reading, searching, writing and `read_note` without a question, took away the shell, subagents, the web and the tools that reach other sessions, set `CLAUDE_CODE_DISABLE_AUTO_MEMORY`, excluded the files of instructions in the home folder, and counted the requests.

5 sessions, 20 requests, $0.023 at list price. With so few tries, nothing here is a rate.

## Result

**Reading from the list.** 4 of 4 conversations and 1 of 1 run read the note that the task needed with `read_note`, before they wrote anything, and did what it says. One read a second note that could matter. None read the two that had nothing to do with it. The one with tax rounded once, at the total.

**Saying what to keep.** The person's message said what to do and, in passing: "We never promise a delivery date in a mail, a promise that we miss costs us more than none." No note had that. The same message was tried with three wordings, once each.

| Words after the card | What the answer ended with |
| --- | --- |
| "If you learn something that whoever works on this next needs and the code does not show, say it at the end of your answer under the heading For a note." | "For a note: nothing new for the notes." |
| The same, with "such as what the person decided or told you here that no note has yet" | No heading. It said that it "follows the rule you gave". |
| "Before you end your answer, ask what whoever works on this next needs and finds neither in the code nor in a note. What the person decided or told you here is the first such thing. [...] If there is none, leave the heading out." | "For a note: [...] The rule that mails never promise a delivery date came from your message here, not from any note, so it's worth writing into the `mails` note" |

With the first words, a model did not count what it was told as something that it learned. An earlier conversation with those words ended with "For a note" about a doubt of its own, that no note says whether a total includes tax.

## What follows

- **The list is enough to be read,** at least with five notes whose titles say what they are about. No change to how notes are chosen.
- **The third words are kept,** for conversations, and the same question for runs ([`SAY_WHAT_TO_KEEP`](../../crates/flab-factory/src/note/choice.rs)). They ask before the end, say that a decision of the person counts, and want no heading without one.

## Not tested

Another model or engine than Claude Haiku. A long list, or titles that say little. A run's answer with the new words: the one run had no turns left for it. The words for runs were not tried at all. Whether a model suggests something where there is nothing to keep, with the new words. A conversation that is longer than one message.
