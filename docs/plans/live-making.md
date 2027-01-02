# Making by talking, live, and the queue

**Decided on 28 December 2026,** as what comes after 0.1.0-rc.4. **Of the parts, [the first](#1-a-preview-opens-by-itself), [the third](#3-engine-and-model-in-the-field), steps A and B of [the fourth](#4-one-conversation-for-a-tool-or-a-whole-workspace) and [16](#16-commands-of-this-conversation) are built,** and the times below are aims or estimates unless they say that they were measured. [How the queue works](../decisions/0019-today.md#the-queue-one-after-the-other) was agreed on 30 December 2026, and of it [part 9](#9-what-a-list-says-and-what-you-did-with-it) is built.

**You talk, and what you talk about takes shape beside you:** a tool in Tools, or any workspace, at its place, with your data. And while agents work on other things, one page brings you the next one that needs you. How it looks can be played: [from one tool to a workspace](../design/prototypes/live-making.html), [a tool](../design/prototypes/live-tools.html), [a workspace](../design/prototypes/live-workspace.html), [the queue](../design/prototypes/live-queue.html), [on a phone](../design/prototypes/live-phone.html).

| What | Decided in |
| --- | --- |
| One way to ask an agent, previews that open at once, failures that reach the agent, "Keep" with one press | [0015](../decisions/0015-three-ways-to-make-a-tool.md#making-by-talking-live) |
| A place where the agent has only Flab | [0055](../decisions/0055-where-a-conversation-works.md#only-flab) |
| A workspace that an agent changes | [0099](../decisions/0099-a-workspace-is-a-file.md#with-an-agent) |
| Commands once for a conversation | [0016](../decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) |
| The queue | [0019](../decisions/0019-today.md#the-queue-one-after-the-other), [0057](../decisions/0057-the-field-is-flabs.md#staying-or-one-after-the-other) |
| Another engine in the middle, and what a list says | [0061](../decisions/0061-a-conversation.md#another-engine-in-the-middle) |

What others do is in [Making things by talking](../research/making-by-conversation.md) and [Many conversations](../research/one-after-the-other.md).

**The order changed on 30 December 2026:** once what is built here is merged, milestones 1 and 2 of [a workspace like T3 Code's](workspace-and-harnesses.md) come first and bring parts 9 to 12, the list and the queue. The other parts follow.

## Decided

On 28 December 2026:

- **"Keep" commits with one press,** and the plan is beside the button instead of behind it ([0015](../decisions/0015-three-ways-to-make-a-tool.md#keep-with-one-press)).
- **A yes to commands holds for one conversation,** and "Keep" of a tool is a yes too ([0016](../decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands)).
- **Making comes first, and the queue after it.** It begins with parts 1 and 3, then 4, and part 2 after it.

On 29 December 2026, "one conversation should be enough to prepare my workspace, which includes the tools":

- **A tool and a workspace are made in one conversation.** What was three parts, "Ask an agent", the side of any workspace, and an agent that changes the workspace, is [one](#4-one-conversation-for-a-tool-or-a-whole-workspace). It comes before part 2 and the queue.
- **Nothing asks before the agent begins, nothing warns, and nothing lectures about what a tool may do.** That is behind one quiet press.

What has to be measured is [still open](#measure-first), and a part that needs a measurement waits for it.

## Against the film

[The film in the README](../../README.md) is the measure for how making something should feel: one sentence beside the workspace, a rich panel that appears there, is used at once, and is yours. It is a real recording, with help: 92 seconds of waiting are cut to one, and the camera, the cursor and the captions were added ([experiment 79](../experiments/0079-does-a-real-agent-make-a-tool-in-a-conversation.md#three-more-for-the-film-in-the-readme)). This is where the real thing falls short, and what closes it. [The prototype of a workspace](../design/prototypes/live-workspace.html) plays the same sentence, also in real time.

| In the film | Today | With this plan | Part |
| --- | --- | --- | --- |
| One second of waiting | 63 to 116 s of nothing but names of operations | Something in each stretch of time, [below](#what-you-see-while-you-wait). The whole takes as long as before, or some seconds longer. | 2, 5 |
| The panel is there, large | A card below the conversation, then another page | It grows at its place in the workspace | 4 |
| "Show the preview" | Was a press until part 1 | **Gone.** A preview can't do anything. | 1, built |
| "Keep it…", then the plan, then "Keep it" | Two presses, "Keep" and "Keep it", and the plan to read | **One.** It stays, because it puts code into your repository. The plan is beside the button. | 7 |
| "ship", then "Send this answer" | Two presses | **Both stay.** The first is in a frame that an agent wrote, which can show one thing and ask for another. The second is Flab's, with the true words, and an answer to a run can't be taken back. In a preview it is a line in the panel and no box over the page. | 1 |
| A camera that shows where to look | The eye has to find it | [What moves](#what-moves), one thing at a time | 4, 15 |
| It works at the first try | 11 of 11 with Claude Code and Sonnet, 3 of the last 6 with OpenCode and one other model | The plain version is there whatever happens to the rich one, and [repairs](#models-that-need-more-help) | 2, 6, 13 |
| It starts in a workspace | Tools → "Ask an agent" is the same scene, with the tool large beside the conversation. In a workspace the conversation is still a panel. | From any workspace the same conversation opens at its side. From Tools, one tool becomes a workspace as soon as a second panel comes. | 4 |

**From the sentence to the panel being yours it was 5 presses with "ship", and is 3:** "ship", "Answer it" and "Keep". Without using it first, 3 become 1.

### What you see while you wait

The aims are for Claude Code with Sonnet. **Only the last line of the first column has been measured.** The others are estimates from how long a short answer and a small panel took (11 and 44 seconds in experiment 79), and part 2 measures them.

| After | You see | What makes it so |
| --- | --- | --- |
| Under 1 s | Your sentence, "Claude Code starts", a clock. In Tools and at "Add a panel", the place itself. | Flab knows this without the agent |
| Under 5 s | Its place, with a name and a grey sketch | The agent's first call is `show_tool` with `soon`. The guide in the instructions asks for it before anything is read. |
| Under 20 s | **A plain version that works, with your data:** the runs in a table, by stage | A panel without code, in ten lines of YAML. It needs a tenth of the guide, so the guide is split and this part is read alone. |
| About 60 s | The picture: the floor and the crates | The agent is asked to hand over code as soon as something of it works, and not when all is finished |
| 90 to 120 s | The rest: the truck, the answer on the floor | Small changes with `replace`, each a revision |
| 10 to 40 s for each wish after | The same panel, changed, with its state | Measured: 8, 11, 14 and 42 s |

**You can use each version while the next is written,** and write in between.

**Two numbers go into a record with each change of the guide:** the time to the first thing seen, and the time to the first version that works. Flab has both from its own steps, so they can be read in any conversation, on this computer only.

**What it costs:** the agent writes two or three versions instead of one, which is more tokens and maybe ten seconds. That is a good price for seeing the wrong idea after 20 seconds and not after 90.

### What moves

One thing at a time, and always from something to something, so that the eye follows without a camera:

| When | What moves |
| --- | --- |
| A place appears | The others glide to their new places in 0.45 s, moved by CSS, so nothing loads again. Then the new place comes up in the gap. At the same moment its step in the conversation lights up, and the panel has a soft ring for 2.5 s. |
| It is out of sight | Nothing scrolls. A small button says "New: Factory floor ↓". |
| A new version | It fades in over the old one in 0.35 s, in the same frame of the panel. Data that changes moves in the tool itself: the crate drives, because the tool isn't loaded anew for new data. |
| A step has the pointer or the keyboard | Its panel has the outline, and the other way round |
| It is kept | Nothing changes its place |
| Something is put back | It glides back where it was |

**Who wants less motion** (`prefers-reduced-motion`) gets the same in one step: places change at once, the sketch is still, versions swap without a fade, and the outline and the words say what changed. The guide asks tools to do the same, and the one in the film does.

### Models that need more help

In the 15 tries with OpenCode and one model ([experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md)), 6 worked at once. This is what went wrong in the other 9, and what this plan does about it:

| What went wrong | Tries | What helps |
| --- | --- | --- |
| A kind that isn't in `reads`, `flab.query`, `connect` without its import | 3 | The check has found these since |
| `selects` was missing, which showed only at a press | 2 | One more thing that the check can find by reading the text (part 6), and later the made-up data, where Flab presses each button once |
| A wrong call, or a mistake of its own when the tool starts | 2 | The agent hears of it in the same turn, and repairs it (part 6) |
| A mistake at the start, and after the repair an empty floor without an error | 1 | "It read 6 runs, and shows none of them": the library counts how many of the rows that it handed out have their title on the screen. A number, and no word of a run. |
| No panel at all, a chart in the answer | 1 | A conversation for making says what it is for, and the plain version is easy |

- **It hears when it worked.** One try got worse for six minutes, because the agent couldn't see that its repair had helped. "It works with your runs" ends that.
- **The last version that works stays,** so a later one can't take away what you have.
- **OpenCode's model would have Flab's operations directly** and not from a script that it writes (part 13). That takes away wrong names, and code that a script changes on the way.
- **The plain version is YAML,** which a weaker model gets right more often. That is a guess until it is measured.

**What this doesn't promise:** a number. The same 6 tries are done again after parts 2, 6 and 13, and the README says what comes out.

## Measure first

Each is an experiment with a record, before the part that needs it.

| Question | How | Decides |
| --- | --- | --- |
| Does "Only Flab" hold? With both engines, does a scripted model that calls a shell, a file, the web and another server get nothing, and does OpenCode give Flab's operations directly when `execute` is denied? | The fake model, temporary homes, the versions in use | Part 13. If an engine can't, it isn't offered there. |
| Does Flab's short report of a failure suffice? | The broken tools of [experiment 80](../experiments/0080-can-opencode-make-a-panel-from-a-conversation.md), each repaired once from Flab's words and once from the whole error, with a real model | Part 6, and whether made-up data is worth building |
| Does the page know that a revision has drawn, and does a second frame behind the first one cost too much? | Chromium, and WebKit as in Flab's window, where all frames share a process | Part 15. Otherwise a revision is swapped as now, with a fade. |
| Does Claude Code give the input of an operation in pieces while the model writes it? | One call of `show_tool` with 200 lines, and the time of each piece | Part 5: lines that count, or seconds |
| How long until something is seen, and until something works? Does a plain version first make the end result worse, or slower? | The film's sentence and 4 other wishes, 3 times each, with today's guide and with the new one, with both engines | Part 2 |
| Does going on by itself help? | A day of real work with the queue: how often "Back" and "Stay in it" are pressed right after, and how often it was a question that came at once from the same one | The second that Flab stays after an answer, in part 10 |

## The parts

Sizes are changed lines with tests, estimated. Each can be built, tested and merged alone. The order is what a person gets most from, first, except that part 4 comes before part 2. The numbers 8 and 14 were parts of their own and are in part 4 now.

| Part | Lines | Needs |
| --- | --- | --- |
| 1. [A preview opens by itself](#1-a-preview-opens-by-itself), built | 600 |  |
| 2. [A plain version first](#2-a-plain-version-first) | 200 | 1, a measurement |
| 3. [Engine and model in the field](#3-engine-and-model-in-the-field), built | 300 |  |
| 4. [One conversation, for a tool or a whole workspace](#4-one-conversation-for-a-tool-or-a-whole-workspace), steps A and B built | 3,200 | 1 |
| 5. [Being made](#5-being-made) | 450 | 4, a measurement |
| 6. [What fails reaches the agent](#6-what-fails-reaches-the-agent) | 550 | 1, a measurement |
| 7. [Keep with one press](#7-keep-with-one-press) | 350 | 4 |
| 9. [What a list says, and what you did with it](#9-what-a-list-says-and-what-you-did-with-it) | 400 |  |
| 10. [The queue](#10-the-queue) | 1,000 | 9 |
| 11. [Later, pin, and an empty queue](#11-later-pin-and-an-empty-queue) | 400 | 10 |
| 12. [Both ways, and one list](#12-both-ways-and-one-list) | 550 | 10 |
| 13. [Nothing to ask](#13-nothing-to-ask) | 450 | A measurement |
| 15. [A swap without a flash](#15-a-swap-without-a-flash) | 450 | 1, a measurement |
| 16. [Commands of this conversation](#16-commands-of-this-conversation) | 400 | 13 |
| 17. [Another engine, and the mode](#17-another-engine-and-the-mode) | 500 | 3 |
| 18. [Runs in the queue](#18-runs-in-the-queue) | 300 | 10 |
| 19. [The run goes](#19-the-run-goes) | −700 | 4, and a week of use |

Together about 9,500 lines.

- **After part 4, the film's scene is real,** from the sentence to the panel in the workspace, without its cut and with fewer presses.
- **Parts 9 to 12 are the queue.** They need nothing of 1 to 7, but come after them.
- **Parts 1, 2 and 3 can go into a release by themselves,** each alone, and so can 4 with 5, and 9 to 12 together. The first three are built first.

### 1. A preview opens by itself

**Built on 28 December 2026.** From the shown tool to a kept one it is now 2 presses, "Keep it…" and "Keep it", and was 3. With "ship" and "Answer it" it is 4, and was 5. The other one goes with [part 7](#7-keep-with-one-press).

**A review on 29 December 2026** tried to get past the line, and found ways around it. They are closed, and each is a test ([experiment 92](../experiments/0092-was-it-pressed-in-the-preview.md#what-a-review-tried)). A yes to a command counted for one time then. Since [part 16](#16-commands-of-this-conversation) it counts for the conversation.

**Result:** a tool that an agent showed in a conversation, or in a run, is on the screen without "Show the preview".

- **Page:** a flag "preview" for a slot, and one place in `host.ts` that decides each request: happens, stays inside, waits for a press, or becomes a line. The copy for records and for `save` is in the page's memory. "It may" shows the list that stood before the preview. A question once for each conversation in a browser where a frame isn't fully offline. The note that a revision is being opened, so that one which hangs isn't opened again.
- **Core:** nothing.
- **Tests:** one for each request that a tool can make, from the list in the code, so that a new one without a rule fails. A tool that tries all of them at once and changes nothing outside. A selection without a press reaches nobody. In Firefox, the question.

### 2. A plain version first

**Aim, not measured yet:** something that works, with your data, in a fraction of the time.

- **Core:** the guide in two parts. The first is a panel without code, in a few KB, and the second is all the rest. The words for the agent say the order: a plain version first, then the picture, code as soon as something of it works, small changes with `replace`. Both times in the record of the conversation.
- **Page:** nothing. With part 1, each version shows by itself.
- **Tests:** the measurement with real models, before and after. A scripted model that hands over three versions.

### 3. Engine and model in the field

**Built.** How it behaves is in [0057](../decisions/0057-the-field-is-flabs.md#the-engine-and-the-model-are-in-the-field).

- **Page:** the line "engine, model" of the strip is a menu in the field, with the engines that can be used and the models that each says it has. It works with the keyboard, and shows from which message on another model counts. `Send` waits until both are known.
- **Core:** changing the model, the models that each engine says it has and [the usual one of each](../decisions/0101-shared-and-yours.md#the-model-of-each-engine) were there already. The runner now says when it is the model that holds a message, and records a change of it once.
- **Tests:** a change while a turn works counts for the next message. A model that is gone holds the message, and says so.

### 4. One conversation, for a tool or a whole workspace

**Result:** one conversation is enough to prepare a workspace, with the tools in it. The large side beside it is a workspace in the making, and a single tool is one with a single panel. [The prototype](../design/prototypes/live-making.html) plays all of it: a tool, a list at its left, a board below, one undo, and one "Keep".

Each step can be merged alone:

| Step | What comes |
| --- | --- |
| A, **built** | "Ask an agent" in Tools is a conversation, with one tool beside it |
| B, **built** | A draft of a workspace on the board: previews at their place, "Undo", and one "Keep" for the tools and where they are. A tool becomes a workspace by itself, and nothing that stood there loads again. |
| C | "Change with an agent" at the side of any workspace: next to "Arrange", in the commands and in `⋯` of a panel. "Point" for a panel. |
| D, **begun** | You arrange by hand in the draft, which is a step like any other. Beside "Ask an agent" this works already. At the side of any workspace it comes with C. |

**Open after A and B:** all of C, and D there. Of what [0099](../decisions/0099-a-workspace-is-a-file.md#with-an-agent) says about the page, also "Back to before" at a step in the conversation, "Show mine" on a changed panel, and that a step waits while you drag, press or type in a panel. Three small things too:

- "Keep it" in the plan of a tool doesn't wait half a second yet, as "Allow" [does](../decisions/0016-named-commands.md#the-question-belongs-to-flab).
- The line before "Keep" of a workspace says which tools ask for their commands afterwards. It leaves out a tool of your own that the agent only placed, if you haven't allowed its commands yet.
- "Take it back" of a workspace has a limit that neither [0099](../decisions/0099-a-workspace-is-a-file.md) nor [0015](../decisions/0015-three-ways-to-make-a-tool.md) names: if Flab ends right after it committed the tools, only the workspace goes back, and the tools stay.

**Step A**

- **Page:** the conversation is on the left, and what it makes is on the right, on a phone "Talk" and "Look". The field has the keyboard at once, with three examples. "Ask for a change" opens the same page with the tool on a card. "Point" is in the field. Tools lists the conversations that make something, the newest first, with their state. The list and the search say of each that it makes a tool. If the agent ends without a tool, or its engine isn't there, the page says so and what to do.
- **Core:** a conversation knows what it is for (`makes`, with a tool or nothing), which is [only shown](../decisions/0061-a-conversation.md#what-it-makes). `tool_maker` gives its engine and model.
- **Tests:** a tool from the first word to the commit and back, with the fake model, at 1440 and at 390 pixels, with a reload in the middle. Pointing with the mouse and the keyboard. A conversation that ends without a tool. Requests that were made as a run.

**Steps B to D**

- **Core, built:** the agent reads the workspace and hands over all of it as a file, as it does with a tool, and Flab says what is different. The draft is in the folder of the conversation, with its steps. Nothing of yours is written before "Keep", which is one request for all of it and names the revision of each tool that the page showed.
- **Page:** the draft is on the same board as what you arrange, so a panel that stays keeps its frame, and the others glide. A preview stands at its place. What was taken out stays loaded until you keep the draft.
- **Tests:** no frame loads again when the conversation opens or closes, when a second panel comes, or when something moves. 30 random steps of two sides and as many undos give the first layout, letter by letter. Nothing in the data folder of the workspace changes before "Keep". A tool or an arrangement that is another one by then is not kept, or replaced, unseen. A step under a drag waits. A title with an instruction arrives between marks.

### 5. Being made

- `soon` in `show_tool`, the grey sketch at its place, the clock, and the line that counts, from the adapter for Claude Code. An operation has its name in words, and not `mcp__flab_…__show_tool`.
- **Tests:** a sketch that never becomes a tool goes away with the turn, with a line.

### 6. What fails reaches the agent

- **Page:** says for each revision whether it drew, and which failures from the fixed list it saw.
- **Core:** checks file, line and name against the revision, writes it beside `shown.jsonl`, and `show_tool` waits for it, up to 10 seconds. Counts 3 in a row and 20 for a message.
- **Check:** a kind that is selected and isn't in `selects`. **Library:** how many of the rows that it handed out are on the screen.
- **Tests:** a tool whose errors are a ticket's text: not one word of it is in what the agent gets. The third failure ends it. Two pages that disagree: one that failed counts.

### 7. Keep with one press

- **Page:** the plan is asked for when a revision works, and the bar says it. The dialog opens for the cases in [0015](../decisions/0015-three-ways-to-make-a-tool.md#keep-with-one-press).
- **Core:** nothing. The yes names the plan, as now.
- **Tests:** a file that changes between the bar and the press writes nothing.

## The queue

What it is for, and why it isn't a second kind of conversation, is in [0019](../decisions/0019-today.md#the-queue-one-after-the-other).

### 9. What a list says, and what you did with it

**Built.** [0061](../decisions/0061-a-conversation.md#what-a-list-says-of-each-one) says what each fact is and how the file is read and written.

- **Core:** `since`, `wanted`, `came`, `failed` and `held` in what a list gives of each conversation, for all without opening each record. A small file with what you did: dealt with up to which `mark` (how far the record was when something last came for you), put off until, pinned. Only Flab's page reads and writes it, one fact at a time, so two tabs don't lose anything of each other.
- **Page:** a message of yours that can't be sent is under "Needs you", on Today and in the list of conversations. The rest is shown by [the list beside the conversation](../decisions/0061-a-conversation.md#the-list-beside-the-conversation), which is W2 of [the workspace plan](workspace-and-harnesses.md).
- **Tests:** 1,000 conversations are listed [about as fast as before](../experiments/0150-a-list-that-says-more.md). Deleting one removes its entry. A file that can't be read is put aside, and all are shown again. An agent, a tool and the command line get a no.

### 10. The queue

**Built** on 2 January 2027. Left out: what changed, in the short view, because the panel of changes says it.

**Result:** a workspace "Queue", after Today: one in the middle, the others at the edge, and the next one after your press.

- **Library:** `queue`, the order in words, next to `needsYou` and with its cases, so the two can't disagree. The tool `flab/queue` for the edge.
- **Page:** the conversation tool has a short view with what you wanted, what came and the answers. The strip has "Send and go on", "Skip", "Back" and "Done". The keyboard goes to the heading of the next one.
- **Tests:** an answer that comes while you write changes nothing in the middle, by comparing it letter by letter. A press within half a second after going on does nothing. Text that is typed on after `Enter` arrives nowhere. Going through five with the keyboard alone, and with a screen reader's names. The order for every combination of reasons, in Rust's and the library's cases.

### 11. Later, pin, and an empty queue

- Times in words, from the clock of the person. "Only when something new happens". Back at its place, with "You put this off until 15:00" beside its reason.
- An empty queue with what works, the field for something new, and the first one that comes back opens, unless something was typed.
- **Tests:** a moment that passes while the page is closed. Something new before the moment. A clock that goes back.

### 12. Both ways, and one list

- "Stay in it" and "Back to the queue", "Send and go on" with `Ctrl+Shift+Enter` in every field, and back to the same place in each.
- Rows of "Needs you" that are conversations lead into the queue. `flab/at-work` leaves the list of tools, and the example that uses it changes. The first page of the conversation tool takes the order of the queue.
- On a phone: the row of names, and four buttons below the field.
- **Tests:** one in each way, moved there and back with a draft in its field. With the queue hidden, everything leads to Work.

## Fewer questions

### 13. Nothing to ask

- **Core and runner:** the place `flab_only`. For Claude Code, the adapter's options. For OpenCode, a configuration for the session. The runner ends the turn if a call comes that isn't Flab's.
- **Page:** the line at the place, and "Go on with your files".
- **Tests:** for each engine, a scripted model that tries a command, a file, the web and another server.

### 15. A swap without a flash

- **Page:** a second frame at the same place, out of sight, that takes over when it has drawn. All of [what moves](#what-moves), and what it is without motion. **Library:** `flab.keep`, scroll, fields with a name.
- **Tests:** pictures during a swap have no empty one. An older tool without `keep` works. Two revisions within a second show the last one.

### 16. Commands of this conversation

**Built on 30 December 2026,** in the simpler form of [0016](../decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands): one yes for all tools of the conversation, and "Keep" of a tool is the yes for that one. "Keep" of a workspace [isn't one](../decisions/0099-a-workspace-is-a-file.md#with-an-agent).

### 17. Another engine, and the mode

- **Runner:** a second session in one conversation, and the card with what was said. **Page:** the menu of part 3 has the other engines too, and the mode.
- **Tests:** there and back, with files changed in between. What was allowed has ended.

### 18. Runs in the queue

- The stage that asks, from the run viewer, in the same short view, with its answers.

### 19. The run goes

- "Ask an agent" starts no run any more. The factory for it, its small repositories and its pages go. Old requests are shown from their record.
- After a week in which nobody missed it.

**If the measurement says that Flab's words don't suffice:** a preview with made-up data in a frame that nobody sees. The agent may get all of its errors and an outline of what it drew, because no real word is in it. About 600 lines.

## Not in this plan

- A picture of the preview for the agent.
- An agent that changes a workspace while nobody looks, and automations that do.
- Reviews and tickets in the queue.
- Notifications outside of Flab when something comes back.
