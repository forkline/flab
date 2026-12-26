# 75. Does a small model write a block with a `query`, and only where it helps?

25 December 2026 · Claude Code 2.1.358 with Claude Haiku, `lab claude-acp`, Linux · For [0028](../decisions/0028-shape-of-blocks.md#live-values) and [part 6 of step 26](../plans/wave-4-the-working-day.md#step-26-blocks-in-answers)

## Question

A `table`, `bars`, `line` or `numbers` may now ask Lab itself with a `query`. With one more sentence in the [few lines](../blocks-in-answers.md#telling-agents), does a model write such a block when somebody asks about their work in Lab, get it right after reading the format, and leave it out where the numbers are its own?

## Setup

A temporary home and data folder with three open work items, one product, and conversations about that product, without a goal. `claude` got `--model claude-haiku-5-5 --setting-sources project,local --strict-mcp-config`, at most 4 turns (3 in the last try), no shell, no web, no subagents, no writing, no memory, no files of instructions, and no MCP servers of the account. Each task was one message, started with `lab talk`. 12 requests in all.

## Result

| Task | First sentence | With |
| --- | --- | --- |
| "Show me my open work items by state, as a chart I can look at again tomorrow." | Read the format, then two blocks with a `query`. The `bars` was right. The `table` had `columns` inside of `query`, so Lab would show it as written. | 2 requests |
| "Give me a table of my open work items with the next step of each." | **No block.** It read the notes, found none, and said that it can't see the work items. | 3 requests |
| "How many work items do I have open right now?" | **No block,** for the same reason | 2 requests |
| "Compare these build times for me: core 74 s, …" (the control) | A Markdown table and no `query` | 1 request |
| "What is the difference between a merge and a rebase?" | Text, no block | 1 request |

The first sentence was "A chart or a table can also show how runs or work in Lab are now." After it failed twice, two texts were changed:

- **The few lines** now say "To show how the person's runs or work items are now, you need not read them first: a chart or a table in such a block can ask Lab itself."
- **The whole text** now says that the `columns` of a `table` stand beside `query`, not inside of it.

The table task was then run once more: it read the format and wrote a `table` with a right `query` and `columns` beside it, and said that the table reads from Lab while it is looked at (3 requests).

## What surprised

- **A model doesn't think of a block that shows what it can't see.** Its own tools read only the work of a goal, so "show my work items" looked impossible. The sentence has to say that nothing needs to be read first.

## What it doesn't show

- **One model, one engine, one try per task.** The changed sentence was tried once, on one of the two tasks that had failed. The count task wasn't repeated, because the requests were used up.
- **`line` and `numbers` with a `query`** weren't written by a model. `runs` weren't asked about.
- **OpenCode** wasn't tried.

## Repeat it

A script of its own, not kept: it starts `lab talk` with an engine `claude`, with `LAB_CLAUDE` pointing to a wrapper that adds the options above, and reads the requests from Claude Code's record of the session.

## See also

[0062](0062-do-real-models-write-blocks.md) · [Blocks in answers](../blocks-in-answers.md#live-values)
