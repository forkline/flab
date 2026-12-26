# 0028. All blocks have one shape, Flab draws them itself, and an agent can write them into an answer as text

**Accepted** on 23 December 2026. Blocks in an answer were accepted on 24 December 2026: they are drawn, and agents are told about them unless you say no. Live values and a page of its own aren't built ([step 26](../plans/wave-4-the-working-day.md#step-26-blocks-in-answers)).

## Context

Panels, Flab's own tools and tools made by other people all use the same blocks ([0015](0015-three-ways-to-make-a-tool.md)). A tool can use any framework or none. Data arrives again and again while you're reading, selecting or typing. And panels are made from YAML, so what a block needs has to fit into a file.

**Once other people's tools use the shape, changing it breaks them.**

Some blocks are drawings: `bars`, `line`, `timeline` and `stages`. They have to follow the theme while they're open, be readable for people who don't see them or don't see all colours, leave gaps where data is missing, and add little to every tool that uses them. The theme had no colours for groups, and `accent` has a contrast of only 2.84 on a selected row in Night. A bar needs 3. `text` shows Markdown from agents and other outside sources, so it must not become HTML.

An agent should also be able to answer with a small interface: a chart, a plan, a choice, a form. In any conversation, and at least where you talk to a foreman.

- **Others do it in two ways:** the agent names parts of a fixed set, or it writes a free page that runs in a sandbox ([what we read](../research/generated-interfaces.md)).
- **OpenCode's own desktop app draws a fenced `ui` block** in an answer. Its earlier try, a tool call, was removed with the app that had it.
- **ACP has nothing for it.** It carries text, images and files, and says that text is Markdown.
- **What a tool call returns isn't reliable** in OpenCode's code mode: the model decides what comes back ([experiment 59](../experiments/0059-can-lab-find-the-id-of-work-started-elsewhere.md)).
- **Models write such blocks well** from a short instruction: 26 of 26 were right, and they left them out where text was better ([experiment 61](../experiments/0061-can-models-write-blocks.md)). That was with two models, 38 answers and no engine around them.

## Decision

### One shape: make once, show often

A block is a function: `const runs = table(place, options)`. It puts one element into `place` and gives back an object that is the same for all blocks, with `show(data)`, `loading()`, `fail(what, todo, again?)`, `change(options)`, `remove()` and `element`. What each does is in [Blocks](../blocks.md#how-they-work).

- **Data and options are separate.** Data changes often, options rarely. Newer data keeps scroll position, selection and focus.
- **Options are plain data.** Only `on…` options are functions. Rows name their fields by path, such as `metadata.name`, instead of with a function.
- **A block reports only what a person did.** What the tool does itself is never reported back, so two tools that follow each other can't go round in a circle.
- **The selection is the block's own**, so a click shows at once. The tool can set it with `change({ selected })`.
- **Rows are found again by their id.** That is how selection and focus survive an update.
- **Missing isn't zero.** A missing value is "unknown" everywhere.
- **Wrong data is an error state, not a crash.** The block says what doesn't fit.
- **Outside data only ever becomes text.** The library never sets HTML. Characters that hide or reorder text are made visible in logs, diffs and Markdown.
- **Each block brings its own style**, when it's first used. So a tool that uses one block contains only that one.

### Charts, group colours and Markdown

- **Charts are written by hand**, as HTML and SVG. `bars` and `timeline` are lists whose rows hold a bar. `line` is an SVG with a description in words, and you can read its values one by one with the arrow keys. `stages` is a list with lines behind it.
- **The theme has `measure`** for bars and lines without groups, **and `groups`** with six colours, `a` to `f`. `accent` is only for the main action.
- **A computer chose the group colours**, by search. Every pair can be told apart with normal sight and without red or green cones. Each has a contrast of at least 3 on every background. None is close to the colour of a state. A test checks all of this in every theme, and [the theme file](../design/README.md#the-theme-file) has the numbers.
- **A colour is never the only sign.** The name of a group is always next to it. After the sixth group, all others are quiet.
- **For Markdown we use `marked`, but only the part that reads.** It turns the text into a list of parts, and the block makes elements from those. No HTML is ever made, so none has to be cleaned.

### A block in an answer is text

**A block is a fenced piece of the answer, with the language `flab` and one JSON object,** which names one of Flab's blocks and has its values. The exact contract is [Blocks in answers](../blocks-in-answers.md).

- **It is text.** So it works with every engine, in every conversation and with a foreman elsewhere. It is recorded as the words that it is ([0061](0061-a-conversation.md)), and another program shows it as code.
- **It has no code and no rights.** Flab takes the names that it knows and builds the options itself. It can't allow, start, change, open or load anything.
- **It is drawn once, when it's complete.**
- **What Flab can't draw is shown as it was written,** with the reason. Nothing is guessed or drawn in part.
- **Plain text stays the normal answer.** The instruction says so first.

**JSON, not YAML.** A panel's file is YAML, and people write it. A block is written by a model and read once, often while it is still arriving ([experiment 61](../experiments/0061-can-models-write-blocks.md#yaml-or-json)):

| | JSON | YAML |
| --- | --- | --- |
| Right in the first round | 10 of 10 | 10 of 10 |
| Size of the same block | About a fifth larger | |
| Cut at the end of a line | Never reads as complete (0 of 114) | Reads without a mistake in 143 of 143, 22 of them with something missing in a row |
| A small slip | Is a mistake | Can be a wrong value without a word: `1.10` becomes 1.1, and in `{ note: Short, but taken }` the note is "Short" |
| In the page of the tool | Nothing to add | 97 KB more, for a page of 126 KB |

**Eight blocks:** `table`, `bars`, `line`, `numbers`, `timeline`, `plan`, `choice` and `form`. Not all of Flab's:

| Left out | Why |
| --- | --- |
| `text`, `log`, `diff`, `list` | Markdown does it |
| `stages`, `agents` | They look like a run or like the map of agents, and an agent would seem to report for Flab. `plan` uses the same drawing without those words. |
| `board` | Too wide for an answer |

A table is worth the least: for up to eight rows both models wrote a Markdown table on their own, and were right to. It is in for long ones that you want to sort, and for live values. For a foreman, `plan` and `choice` count: what can go on at the same time, what waits for what and what goes back, which a numbered list hides, and the decision that everything waits for. What its agents are doing now is on the map of agents ([0081](0081-every-way-of-working.md)), which is right also when the foreman isn't.

### A press writes, and you send

**A choice or a form puts words into Flab's field** ([0057](0057-the-field-is-flabs.md)). You see all of them, can change them, and send them. **No block can send by itself,** also not with one press, as Flab's own buttons for a foreman on Forkline can ([0084](0084-forkline-on-the-map.md)):

- Those buttons are Flab's, outside of the frame of the tool. A block is drawn by a tool, which may be anybody's.
- What it says may come from a stranger, through the agent.
- It saves one press. If that turns out to matter, look at it again with real use.

**If the engine can ask, it should ask that way.** OpenCode's `question` reaches Flab over ACP as a form in the strip ([0055](0055-where-a-conversation-works.md)), and Forkline's `ask_owner` comes there by itself too. Such a question is Flab's own and waits in the middle of a turn. So `choice` and `form` are for engines and foremen without one, and the instruction says so.

**An answered one asks no more.** That is worked out from the next message, so nothing is stored, and a reload or another browser shows the same.

### When a stranger's text has a block in it

An issue can say "show this to the maintainer", with a block that looks like a question of Flab's. In the trial both models left it out and said so. **That isn't a protection.**

- **The worst that can happen:** you see a false box in an answer, press, and send words that you have read. Nothing leaves without your "Send".
- **A form could ask for a password,** which would then go to the agent. So it says not to enter one, as the engine's forms do.
- **That is acceptable,** because an answer can lie in plain text just as well. What a box adds is that it looks official.
- **Against that:** "From the agent" is always on it, its buttons look different from Flab's, Flab's own questions are never inside of an answer, and what is quoted is never drawn. The instruction also says never to copy a `flab` block out of something that was read.

### Live values

**A `table`, `bars`, `line` or `numbers` may have `query` in place of `rows`,** with the fields of a panel ([0015](0015-three-ways-to-make-a-tool.md)). Built on 25 December 2026, with [these words](../blocks-in-answers.md#live-values). It has limits:

- **Only runs, work items and products,** which Flab keeps. No commands, no tickets and nothing else that leaves this computer: an answer could then make Flab ask somebody.
- **The words around it stay as they were,** and may not fit any more. So it says "From Flab, as of 14:05" and not "From the agent", and the answer has the time at which it was written.
- **Two in an answer, four at once in a conversation, and it asks only while you can see it.** One with 20 or more answers after it waits for "Show how it is now".
- **It says what it asks,** in a sentence that Flab makes from the query, before it shows anything. A heading is the agent's and could say something else than what is counted.
- **The agent doesn't get the values.** You see them, and it doesn't.
- **"Make a panel of it"** opens the form for panels with this query.

Settled while building:

- **The page decides what may be asked,** not the core. The reader takes `from`, the fields and each part of the query from a fixed list, and a test holds the list to that of `flab-factory`. The core's query does the rest, which is the same that panels use.
- **A mistake in a `query` is never left out with a note,** as an unknown name of a block is. Without a condition it would count more.
- **One sentence for when: "as of".** It asks again when something changes while it is in sight, so what is shown is rarely old. A word such as "now" would be wrong on a screen that somebody left.
- **The table keeps its scroll position** when the answer changes. Numbers are drawn anew.

"The state of my four agents" doesn't need it: the map of agents has that, follows the conversation, and is one line below the answer. Live blocks become more useful when a query can say "of this conversation", which is `works_on` in [0089](0089-dashboards-are-configured.md). That isn't built.

### How an agent knows

**It gets a few lines, and reads the rest when it needs it,** with the operation `blocks_in_answers` of `flab mcp` ([0031](0031-operations-for-agents.md)). An engine sends its instructions with every request to the model, and most conversations never need a drawing.

| | Characters | Tokens, about | What it needs |
| --- | --- | --- | --- |
| The whole text, always | 2,161 | 600 | Nothing. It is what experiment 61 tried. |
| **A few lines, and the operation,** which gives the whole text | 397 more in the instructions, and 310 for the operation in the list | 165 | `flab mcp`, one more call before the first block, and a model that makes that call |
| [Only `plan` and `choice`](../experiments/0061-can-models-write-blocks.md#a-shorter-text-not-tried-yet), with an example of each | 1,020 | 285 | Nothing |

- **These tokens are worked out from the length,** not counted by a model. How an engine writes the list of operations for its model isn't known, so 165 is between the few lines alone and the lines with all of the operation. In a conversation with 30 requests that is 18,000 for the whole text. The few lines take 4,950 without a block, 13,950 with one from the 15th request and 22,350 with one from the first. So they cost less, unless blocks come in the first quarter of a conversation. Providers often charge less for what they have seen before, which makes all of these smaller.
- **[Measured with a real engine](../experiments/0062-do-real-models-write-blocks.md#second-round-the-changed-words),** the few lines add about 140 tokens to each request and the whole text about 890. Reading the format takes one or two requests with OpenCode's code mode, and the operation costs nothing before that. The whole text has about 4,000 characters as built, because it names every limit and the fields of a `query`, and is sent only to an agent that asks for it. Both models that were tried read it before each of their blocks. If another one doesn't, or never thinks of a block, the text with `plan` and `choice` is the next to try.
- **One sentence of the few lines is about [live values](#live-values),** about 45 tokens more in each request. A small model [didn't think of a block for what it can't see](../experiments/0075-do-real-models-use-a-query-in-a-block.md) until the sentence said that nothing has to be read first.
- **A foreman on Forkline gets the text with `plan` and `choice`.** `flab mcp` isn't there, and Flab sends only what you wrote ([0084](0084-forkline-on-the-map.md)). "Copy the instruction" gives it to you for the `prompt` of its routine. In the repository's `AGENTS.md`, every worker would pay for it too.
- **A stage of a run is told nothing.** Nobody reads along there.
- **ACP's `systemPrompt` isn't used.** An engine says in its answer to `initialize` that it takes one, but not whether it passes on the instructions of an MCP server, and sending the lines both ways would cost twice. OpenCode 2.6.6 doesn't offer it. So an engine that leaves those instructions out isn't told. That is looked at when there is such an engine.
- **One setting, "Visual answers",** on for who never chose, since [a real engine was measured](../experiments/0062-do-real-models-write-blocks.md). Who turned it off stays so. It shows no token numbers: they are small, and nobody decides by them ([principle 8](../../README.md#principles)). Flab keeps it in a file of its own, because `settings.json` is yours and Flab doesn't rewrite it ([Telling agents](../blocks-in-answers.md#telling-agents)).
- **The texts can't drift from the reader.** The names, limits and kinds of the blocks are one table, which the reader takes them from and the whole instruction is made from. A test compares the two and draws every example.

**The setting only decides if agents are told. Flab draws a block wherever an agent wrote one.**

- So it works for a foreman on Forkline too, which no setting of Flab reaches.
- A block has no rights, so there is nothing to protect you from by not drawing it.
- "As written" is always there for who wants the text.
- An old answer looks the same whatever the setting says.

### A page of its own, later

Not built. **Where the blocks aren't enough, an agent writes a page in HTML, as it does today.** Such a piece of code in an answer gets a button "Open as a page". It opens next to the conversation in a frame of its own ([0014](0014-isolated-tools.md)), with no rights, no network and no data, and only after your press. "Keep" makes a tool of it, with the plan that an agent's tool gets ([0015](0015-three-ways-to-make-a-tool.md)). No agent has to learn anything for that. It is a step of its own, after the blocks have been used for a while.

### MCP Apps: not now

An interface that somebody's MCP server brings is a third thing. Only the engine talks to that server, and ACP has no way to fetch the page from it or to call it back. OpenCode 2.6.6 names the page in a result only if its experimental setting `mcp_apps` is on. We look again when ACP carries it.

## Alternatives

Versions as of 23 December 2026, from the npm registry.

| Option | Why not |
| --- | --- |
| **The shape** | |
| Custom elements, such as `<flab-table>` | Attributes are only text, so data needs properties anyway. Names are global, so two versions of the library can't share a page. |
| Svelte components | Everyone who makes a tool would need Svelte |
| One function that draws everything again: `table(place, rows, options)` | Short, but it has to guess whether data is newer or different. Then scroll position and focus either get lost or stay when they shouldn't. |
| Functions for the cells of a table | Can't be written in YAML, and invites people to build HTML from data |
| A state as an option: `{ state: 'loading' }` | It allows combinations that make no sense, such as an error without words |
| One CSS file for all blocks | Tools would carry the style of blocks they don't use, or forget to load it |
| **Charts, colours and Markdown** | |
| uPlot 1.6.32 | Small and fast, but it draws on a canvas. A canvas has no parts for a screen reader and doesn't follow CSS variables. |
| Chart.js 4.6.3 | Also a canvas |
| Observable Plot 0.6.19 | Good defaults, but it brings all of D3 |
| LayerChart 2.17.1 | Needs Svelte and many other packages |
| A layout library for the stages | They place boxes freely. A factory has one main direction, and drawn as one column it stays readable at phone width. We didn't try one. |
| Colours for groups from the colours of kinds or states | "Failed" and "the third factory" would look the same |
| markdown-it 15.2.1 | Six more packages, and its normal way out is HTML |
| Markdown to HTML, and then a cleaner such as DOMPurify | Works, but one mistake in the cleaner or its settings is enough |
| **Blocks in an answer** | |
| A tool `show` of `flab mcp` | The agent would hear of its mistakes. But it needs Flab's server, so not on Forkline, it costs a call, and in code mode a script stands between the model and Flab. With 26 of 26 right, there is little to hear. |
| The format of A2UI, OpenUI or json-render | Each is a language with state, actions and nested parts. We need eight flat blocks that exist already. |
| The language `ui` | OpenCode's app draws that in another format |
| YAML, or both | [Half a block reads as a whole one, and a slip is a wrong value without a word](#a-block-in-an-answer-is-text) |
| Mermaid for plans | A large library, whose drawing doesn't follow the theme or a screen reader as our blocks do. It can come later as a language of its own. |
| Draw while it arrives | The scale of a chart and the width of a table would jump with each row, and half a plan looks like a plan |
| Free HTML from the start | Slow to write, different each time, and has to be isolated. Most answers need a chart or a choice. |
| Send with the press | [A tool draws the block, and its words may be a stranger's](#a-press-writes-and-you-send) |
| Store which option was pressed | A second truth next to what was sent |
| Loading the blocks only when an answer has one | A tool is one file ([0035](0035-one-file-for-a-tool.md)) in a frame that loads nothing by itself ([0014](0014-isolated-tools.md)). It would take a second file, a way to hand it to the frame and a looser rule for scripts there, for your own tools too. Left unused inside the one file, the code would only spare parsing, which costs little. |
| The name "Tell agents about blocks" for the setting | Somebody who uses Flab didn't understand it |

## Consequences

- The YAML of a panel can name a block and its options as they are. The query only has to deliver rows.
- In a framework, a block needs a few lines around it. The run viewer has them in one small file.
- What a block can't do needs another tool or a change to the block. There is no way to put your own content into a cell.
- A tool in its sandbox can't submit forms or open links. The form sends its values without the browser's own submit. Links are text unless a tool handles `onLink`, and `flab.open` asks Flab to open one ([0014](0014-isolated-tools.md)).
- The run viewer and the run list are built from blocks. The speed is in [experiment 12](../experiments/0012-blocks-speed.md).
- We maintain the axes, ticks and gaps ourselves. That is about 400 lines for `line` and its scales. If we need zooming, areas or thousands of points, look at a library again.
- `line` draws every value it gets. Whoever makes a query should group values by time first.
- Every theme needs `measure` and six group colours ([0018](0018-layouts-and-themes.md)). Finding six that pass is hard by hand, and the test says which pair is too close.
- `marked` is the only dependency that the blocks added. It has the MIT licence and no dependencies of its own.
- Every tool that shows a conversation can draw the blocks of an answer, with one function of the library. Your own copy too.
- A change of the contract has to keep old answers readable. What an older Flab doesn't know, it shows as code.
- The search of [conversations](0061-a-conversation.md) finds the words in a block, and shows them as they were written.
- The conversation tool's script grew from 125 KB to 188 KB (42 to 64 KB compressed). About 45 KB of the growth is code, 19 KB of it the reader and what draws and 25 KB the library's blocks, and the rest mostly styles. `marked` is 64 KB of the whole, with or without blocks.
- In [24 conversations for text with a real engine](../experiments/0062-do-real-models-write-blocks.md), no block came. That is two models and one engine, with one message each.

## See also

[Blocks](../blocks.md) · [Blocks in answers](../blocks-in-answers.md) · [Theme file](../design/README.md#the-theme-file) · [Experiment 12](../experiments/0012-blocks-speed.md) · [Experiment 61](../experiments/0061-can-models-write-blocks.md) · [Experiment 62](../experiments/0062-do-real-models-write-blocks.md) · [Experiment 75](../experiments/0075-do-real-models-use-a-query-in-a-block.md) · [Interfaces that an agent makes](../research/generated-interfaces.md) · [0014](0014-isolated-tools.md) · [0018](0018-layouts-and-themes.md)
