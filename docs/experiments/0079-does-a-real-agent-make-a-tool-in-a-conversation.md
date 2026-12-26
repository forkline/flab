# 79. Does a real agent make a tool when somebody asks for one in a conversation?

26 December 2026 · Claude Code 2.1.358 with Claude Sonnet, `flab claude-acp` through `flab serve`, Linux · For [0015](../decisions/0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too)

## Question

Somebody writes "Show my runs as a factory floor" to the agent that they talk to. Do they get a panel that works in their workspace, without helping? And is it a factory floor?

## Setup

A made-up web shop with six runs from a scripted engine: three finished, two that wait with "Ship it?", and one that works. An empty data folder for each try, and a workspace with the list of runs and a conversation. Claude Code ran without personal settings, in the mode that asks before changes. "Product" is a conversation in a private copy of the shop. "Own folder" is one in the Flab repository. No folder had the finished [example](../../examples/tools/factory-floor), and no agent looked for it.

The message was sent with `flab talk`. A script then did in the page what a person does: read the card, "Show the preview", "Keep it…", agree to the plan. Somebody looked at a picture of 1280 by 720 of every result, and in two of them answered a run in the panel.

The guide changed on the way, by what the pictures showed:

- **A,** tries 1 to 3: how a tool answers a run that waits, that runs which make tools are left out, and that a picture is wanted if somebody names one.
- **B,** try 4: the picture fills the panel, has depth, and has the names in it.
- **C,** tries 5 to 8: a view that is wide and low, small labels, and nothing over the picture before a press.
- **D,** tries 9 to 11: Flab tells a tool what is selected when it opens, so that is no press.
- **E,** try 12: what `cost` looks like in the answer of a query.

## Result

Before this, with no words about tools, 0 of 3 conversations made one. They drew something into the answer, or asked for documents.

| Try | Request | Place | Model | Seconds | List price | Result |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Factory floor | Product | `sonnet` | 81 | $0.46 | A row of flat machines. A box about one run cut the floor off. |
| 2 | Factory floor | Own folder | `sonnet` | 78 | $0.49 | Flat, and cut off at the bottom |
| 3 | Factory floor | Product | Default | 63 | $0.35 | Mostly a table with coloured boxes |
| 4 | Factory floor | Own folder | `sonnet` | 102 | $0.45 | A belt and machines with depth, small, half behind a box that opened by itself |
| 5 | Factory floor | Product | `sonnet` | 106 | $0.53 | A factory at a glance. Its preview didn't open at first, because of a mistake in Flab. |
| 6 | Factory floor | Own folder | `sonnet` | 100 | $0.53 | A factory at a glance |
| 7 | Factory floor | Product | Default | 105 | $0.54 | A factory, behind a box that opened by itself |
| 8 | "Show me what waits for me, biggest first" | Product | `sonnet` | 11 | $0.16 | No tool, but two live tables in the answer, each with "Make a panel of it" |
| 9 | Factory floor | Product | `sonnet` | 82 | $0.40 | A factory at a glance |
| 10 | "I want a panel with what waits for me, biggest first" | Product | `sonnet` | 44 | $0.41 | A list to answer in, but "cost not known" at every run, so the order said nothing |
| 11 | "Show what my runs cost as a skyline" | Own folder | `sonnet` | 86 | $0.57 | Houses as high as the cost, with lit windows |
| 12 | As in 10 | Product | `sonnet` | 60 | $0.50 | The list in the right order, with the costs |

The account's default was Sonnet too.

- **All 8 who were asked for a factory floor made one, without a correction and without a question for permission.** All 8 showed the runs once they were kept. We pressed only in tries 5 and 9: "Ship it?" answered the run there, and the crate moved on without a reload.
- **Whether it looks like one depended on the guide.** With A it was a table that uses the words of a factory. With C and D, 4 of 4 were a small factory seen from above.
- **Most tries showed a second version before they ended,** because the agent went through its code again. Three calls in one try were refused, because a text to replace wasn't in the file.
- **The mistake in try 5** was in Flab: the preview of a tool that follows a repository failed. The same tool worked after that was repaired.

## Three more, for the film in the README

On the same day, with the guide as in E: the same sentence, typed into the page, to `sonnet` in "Product". There were seven runs, of which four were open, each at another stage. A script pressed what a person presses, up to the answer of the run that waits, and recorded the page in the dark theme.

| Try | Seconds | List price | Result |
| --- | --- | --- | --- |
| 13 | 116 | $0.53 | A factory at a glance. Its box about a run stayed open over the floor after the answer. |
| 14 | 86 | $0.41 | A factory at a glance |
| 15 | 92 | $0.43 | A factory with a truck, on which the crate lands. It's the one in the film, and [its files](../../examples/tools/factory-floor-one-sentence) are as the agent wrote them. |

All three worked without a correction and without a question for permission, and in all three "Ship it?" answered the run. So that's 11 of 11 for this sentence.

## What follows

- **The two operations stay,** and the guide as in E.
- **What the picture has to do is said in general,** and the guide has no example of a scene. The skyline shows that it isn't about factories.
- **An agent guesses where the guide is silent.** Each of the changes above was one sentence.
- **For a list, an answer with a live table is good enough.** Its button makes the panel.

## Not tested

Another engine than Claude Code, such as OpenCode. A larger or a smaller model. More than one factory at the same time, or more than ten runs. A second message that asks for a change, with a real model. A person: nobody but us looked at the results. With 15 tries, nothing here is a rate.

## Repeat it

Make runs with a scripted engine, open a workspace with a conversation, and send the sentence. The operations and the way to the workspace are tested without a model in `crates/flab/tests/runs/talk_tools.rs` and `ui/tests/core/talk-tools.spec.ts`.
