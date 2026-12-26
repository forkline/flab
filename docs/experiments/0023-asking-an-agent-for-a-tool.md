# 23. What does Lab add when an agent makes a tool, and how soon do lines arrive?

24 December 2026 · Chromium 161 from Playwright 1.66.1, Node 26.15, Git 2.56, Linux 6.18, 32 threads

## Question

An agent that makes a tool is a run ([0015](../decisions/0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run)), a command can be followed while it runs ([0016](../decisions/0016-named-commands.md#a-command-that-follows)), and you can point at a part of a tool ([0014](../decisions/0014-isolated-tools.md#the-tools-own-page-says-what-you-point-at)). How long does Lab itself take around the work of the agent? Do lines arrive at once, and does a command end when nobody looks any more? And can a program say whether a tool is what somebody asked for?

## Setup

- `lab` built for release, and the page in Chromium.
- The agent is a program that follows a script. So the times are Lab's own, without a model.
- For the lines: a tool that shows them in the `log` block. One command prints the time every 20 ms, one prints 200,000 lines at once, and one prints nothing and writes the time into a file.
- Eight requests in `ui/tests/requests`, each with one good answer, and ten answers with a mistake.

## Result

**Times,** in the middle of 10 rounds, with the range:

| | |
| --- | --- |
| From "Ask an agent" to the first step of the agent | 142 ms (122 to 411) |
| From its last step to what the tool may do, on the screen. This includes Lab's check. | 183 ms (161 to 285) |
| From "Show the preview" to the tool | 69 ms (54 to 80) |
| From printing a line to the code of the tool | 0.5 ms (0.3 to 40, over 200 lines) |
| 200,000 lines, until the tool has all of them | 0.4 s |
| From "stop" to the last sign of a silent command | 22 ms (22 to 33) |

**The program that judges accepts all eight good answers.** It finds the mistake in each of the ten others, and says which one it is.

**A real model gets the requests right,** after one rule of Lab was changed. A mid-sized model in OpenCode 2.6.6, each request asked once per round:

| | First round | Second round |
| --- | --- | --- |
| Good answers | 6 of 8 | 8 of 8 |
| Rounds of work for each | 1 | 1 |
| Time for each | 29 to 133 s, 93 s on average | 36 to 90 s, 63 s on average |
| Panels, where a panel is enough | 5 of 5 | 5 of 5 |

Both wrong answers had the same mistake. The tool followed a run or saved notes, and `reads` didn't say so. The guide did, but a rule that needs the same kind in two places is easy to get wrong. Now a tool may read what it follows and what it saves ([0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-may-read-what-it-follows-and-what-it-saves)). Nothing else changed for the agent between the rounds.

Looking at all sixteen showed what the program had missed:

- A stage without an agent showed "unknown" as its cost. The request had said that such stages have no cost.
- One tool named its kind after the user of the computer, which it knew from a path. That name would be in every tool that uses the kind.
- A long title of a run made the preview wider than the page. That was Lab's mistake, and is repaired.
- The preview of a tool that follows runs began with the run that made the tool. Now it begins with the newest run about a product.

**What went wrong on the way:**

- **After you allowed a command, Lab refused every action in other tools.** It gave the keyboard back with `frame.focus()`. After that, Chromium goes on naming this frame as the one with the keyboard, even when you click in another one. `frame.contentWindow.focus()` doesn't have this problem. Only the test with three tools next to each other found it.
- **Logs stayed empty if you opened it before Pods.** An input looked for something to follow only when its own tool was opened.
- **Pointing at a row of a table chose the whole table.** The rows are `div`s with a role. The text of its cells also came without spaces, as `NameValueone1two2`.
- **The frame around the chosen part had the same class as the slider of the line chart,** so its style would have moved the slider.
- **The script for a real model had a mistake that no compiler saw.** It read a function before it was there, and lost seven of eight answers. A dry run said nothing, so it now has been tried to the end with an agent that follows a script.
- **In seven of the eight requests, an agent would have found the real `kubectl` of the computer.** Only the request about pods had one that pretends. Now each of them has all of these programs.

## What follows

- **Lab's part is small.** How long a person waits depends on the model.
- **Tools have to be tested together,** and not only one by one. Three of the mistakes above need two tools or two blocks.
- **A script that costs money needs a whole try without money first.**

- **When a model makes a mistake twice, look at the rule first** and at the guide second.
- **The agent never sees its tool run.** Lab's check builds the code and doesn't start it. A mistake that shows only then reaches the person.

**Not tested:** other models, and whether these requests stay right in many rounds: two rounds say little about rare mistakes. The cost is unknown, because the engine didn't tell it. Also changes in several steps, a real cluster, a slow connection, Firefox, Safari and macOS. When Lab itself is killed, a silent command goes on until it prints again. That follows from the design and wasn't tried, because tests here never kill anything.

## Repeat it

In `ui/`, `node tests/core/measure-asks.ts` after `pnpm build:tests`. The top of the file says how to use a release build. It takes half a minute. The requests are judged by `pnpm test --project=core judge`.

For the real model: `pnpm ask-a-model --start`. OpenCode starts all MCP servers of your settings for it. To leave them out, see [what we know about OpenCode](../research/opencode.md).
