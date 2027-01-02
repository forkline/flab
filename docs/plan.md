# Plan

**Status:** agreed on 23 December 2026. How each step is built is in the [detailed plans](plans/README.md), and why is in the [decisions](decisions/README.md).

| Version | You can | State |
| --- | --- | --- |
| **V1. Daily work** | Do a full day's work in Flab, with tools you made yourself | In progress |
| **V2. Compare and improve** | Find out which factory is better, and promote it | |
| **V3. Unattended work** | Leave factories working while you're away, and use Flab from your phone | |
| **Later** | Share, connect and delegate more | |

Daily work comes before comparing because good comparisons need real cases, and those come from daily use.

# V1

One person, on Linux, in the browser, on their own computer, with OpenCode and Claude Code as engines.

| Workspace | In V1 |
| --- | --- |
| Today | Complete. Reads a daily Markdown file and never changes it. |
| Work | Complete: conversation, work items, notes and decisions, with tools beside them |
| Runs | Complete |
| Tools | Complete: form, agent and code. Add extensions of others, and share yours. |
| Factories | Drawing and YAML side by side. You edit the YAML. |

**Not in V1:** experiments, drawing factories by hand, connectors that keep running, phone access, automations of products on a server, crash recovery. The tickets of step 22 come from commands ([0070](decisions/0070-providers-and-connections.md)) and the agents of step 23 are those of the engine, joined by Forkline's in step 23b, to see them and to talk to a foreman there.

**Changed on 25 December 2026:** your own automations at a time are in V1, such as your end of the day at half past five. They start a conversation on your computer. Automations of a product, on a schedule or an event, stay in V3. Other people's extensions are in V1 too, with step 24. Goals, repositories and what came out elsewhere are new, as steps 28 and 29.

**Changed on 27 December 2026:** "Get ready" became "Setup", which also shows what Flab found and all that you can add, and Settings became a page ([0102](decisions/0102-first-start-without-a-tour.md#setup-was-get-ready)). A day later Setup became four steps, and all that is changed later went to Settings, with the connections ([why](decisions/0102-first-start-without-a-tour.md#setup-and-settings-share-nothing)). A window of its own on Linux, which was meant for later, is in V1 too ([0108](decisions/0108-the-desktop-app.md)).

**V1 is done when**
- The tasks of milestones 1 and 2 of [the workspace](plans/workspace-and-harnesses.md#the-order-of-work) work in a running Flab, with Claude Code and OpenCode.
- You have made three tools of your own: Pods, Logs and an incident timeline. Together they use selection, shared data, actions and events.
- A failing check sends work back, and limits stop an endless loop and ask you.
- A run leaves its result as a branch, and your checkout is unchanged.
- Large diffs and long conversations feel fast. We measure both.

## Done

| Step | Result |
| --- | --- |
| Skeleton | Rust and Svelte projects that build and test together |
| Factory files | `flab check` reads a factory and explains any mistake in it |
| Runner | One worker does one stage in its own copy. Flab runs the checks and keeps the evidence. |
| Process | Several stages, outcomes, limits, questions, continuing after a restart, results as branches |
| Core | Saved history, a protected local API with live events, and `flab serve`, `run`, `list`, `show`, `answer`, `cancel` and `resume`. Runs go on without it. |
| Current ACP | The current library, the same behaviour, and events that must survive a power cut are synced |
| Who asked, and operations for agents | Flab records who asked for each action. An agent in a run reads its own run over MCP, with a key for one turn. |
| Isolated tools | Every tool in its own frame, and a stuck one can't freeze the rest |
| Themes and shell | Four themes that reach open tools, five workspaces, a movable navigation, commands, and a page that works on a phone. Only Runs and the list of tools have content. |
| Blocks | [Twelve pieces](blocks.md) for panels and tools, with a page that shows all of them. The run list and the run viewer are built from them. |
| Loading | Tools from your Flab repository: checked, built inside Flab, and loaded again as you save. A mistake shows its line, and the last version that worked stays. |
| Join | The page shows real runs, live. You start, answer, cancel and resume them there, and see the whole factory with the way each run took. |

## Wave 1: foundations

[Detailed plan](plans/wave-1-foundations.md)

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 1 | **Core** (done) | Saved history, local API with live events, `flab serve`, `run`, `list`, `show`, `answer`, `cancel` | |
| 2 | **Themes and shell** (done) | Side navigation, workspaces, Paper and Night following the system setting. Ink and Blueprint as optional themes. Works at phone width. | |
| 3 | **Blocks** (done) | Table, list, number, bars, line, timeline, status, text, log, diff, form and stage flow, for tools with or without code | 2 |

**Check:** one page shows every block in every theme, with readable contrast and no sideways scrolling at 390 px.

## Wave 2: a real run on screen

[Detailed plan](plans/wave-2-real-run.md)

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 4 | **Join** (done) | The run viewer and run list show real runs, live, and can answer, cancel and resume | 1 |
| 5 | **Current ACP** (done) | Update the ACP library to its current release | 1 |
| 6 | **First real task** (done) | Flab makes a small change to itself with a real model | 4, 5 |

**Check:** the change is a branch that passes `just lint` and `just test`, and a person accepted it in the viewer.

After this wave we use Flab for its own small changes whenever it's good enough, and write down what's missing.

## Wave 3: extensions

This is the heart of V1. [Detailed plan](plans/wave-3-extensions.md)

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 7 | **Loading** (done) | Flab reads `tools/` in your Flab repository, `flab check` explains mistakes, TypeScript is built by Flab, and saving a file reloads the tool | 1, 3 |
| 8 | **Working together** (done) | Selection, shared data, actions and events, plus new kinds with their own row and page | 7 |
| 9 | **Named commands** (done) | A tool runs only the commands it names. You approve them once, and again if they change. | 7 |
| 10 | **Panels** (done) | A tool that is only a query and a block, in one YAML file | 3, 7 |
| 11 | **Operations for agents** (done for runs) | The API's operations offered over MCP, with the same permission checks | 1 |
| 12 | **Tools workspace** (done) | Your tools, a form with live preview, "ask an agent", undo, "turn into code", and your own copy of Flab's tools | 8 to 11 |

**Check:** the same panel made with the form and by an agent gives the same file. Pods, Logs and the incident timeline work without changing Flab. Removing any of them breaks nothing.

## Wave 4: the working day

[Detailed plan](plans/wave-4-the-working-day.md). Steps 22, 23 and 26 were added on 24 December 2026, so their numbers are higher than their place.

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 13 | **Conversation** | Talk to an engine about a product, a run or nothing in particular. Permission requests, stopping, continuing later, and turning it into a work item or a run. | 1, 3, 5 |
| 14 | **Work items** (done) | Next step, what it waits for and when to look again. One field makes one from anywhere. | 1 |
| 15 | **Notes and decisions** | Linked to the work they came from. Notes are files in Git, and those that somebody chose or whose files the work names reach the agent ([0106](decisions/0106-notes-of-a-product.md)). | 13, 14 |
| 16 | **Today** (done) | What needs you, agenda, now, look again, waiting, finished. A draft of the day at the end. | 10, 14 |
| 17 | **Runs and Factories** | The control room, and a factory drawn from its YAML | 4, 10 |
| 18 | **Arranging** (done) | Move, split, swap and save panels, choose what each one follows, and see the connections as lines | 8 |
| 22 | **Tickets** | Your tickets from GitHub and Forgejo on one board, with the progress of each one. You set up each connection once, and a guide says how to write one for another tracker. A ticket can become a work item, and its card says how the runs do. A `board` block for every panel. | 10, 12, 14 |
| 23 | **Agents** | A live map of the agent that you talk to and all agents that it started, folded in the conversation or next to it | 13 |
| 23b | **Forkline on the map** | What a foreman hands to Forkline shows on the map, and you talk to a foreman there ([0084](decisions/0084-forkline-on-the-map.md)) | 13, 22, 23 |
| 26 | **Blocks in answers** | An agent answers with a plan, a chart or a choice, and Flab draws it. A press writes your answer into the field ([0028](decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text)). | 13, 23b for foremen on Forkline |
| 27 | **Claude Code** | Talk to Claude Code and use it in factories, as with OpenCode, with your own installation and sign-in ([0100](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md), proposed) | 13, 23 |

### Second half: work everywhere

[Detailed plan](plans/wave-4-work-everywhere.md). Added on 25 December 2026. Work can start and run anywhere, and Flab is where you see it together and check it.

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 28 | **A foreman and its goal** | What came out everywhere since you looked, your own checks on any branch, and a goal of some weeks with its items, its agents and its notes ([0104](decisions/0104-a-goal-and-its-notes.md)) | 15, 22 with its part 6, 23b, 27 |
| 29 | **Repositories and automations** | What is going on in one repository ([0103](decisions/0103-a-repository-is-an-address.md)), your own skill at a time, and what everything that starts by itself has left | 18, 28 |

Eleven parts, about 5,800 changed lines. Each can be merged alone.

### For all of wave 4

**Decide first:** the file of a workspace ([0099](decisions/0099-a-workspace-is-a-file.md), proposed). The notes of a product are settled ([0106](decisions/0106-notes-of-a-product.md)). The shape of the daily file is settled ([0019](decisions/0019-today.md#the-daily-file)).

**Check:** a 500-message conversation opens and scrolls smoothly in its isolated frame. A prototype does on a normal computer. With a CPU that is four times slower, it had up to 10% late frames while scrolling fast, and 5% was the limit ([experiment 24](experiments/0024-a-long-conversation-in-its-frame.md)). We keep the isolation and the limit, and measure the real one at the end of step 13. The real one, as part 7 built it, does not meet the limit reliably from the middle of a conversation ([experiment 40](experiments/0040-the-conversation-tool-on-a-slow-computer.md)). Measured at the end, it is smooth on a normal computer with 5,000 messages, and with the slow CPU it keeps the limit with 500 but not reliably with 1,000 ([experiment 77](experiments/0077-the-real-conversation-tool-with-a-long-conversation.md)).

## Wave 5: living in it

[Detailed plan](plans/wave-5-living-in-it.md)

| # | Step | Result | Needs |
| --- | --- | --- | --- |
| 19 | **Recovery screen** | When a tool breaks, you still see your work and can turn the tool off | 7 |
| 20 | **First start** | Install one file, create the Flab repository, add a product and an engine, and start a run by following the screen | all |
| 25 | **Extensions in TypeScript and WebAssembly** | Connectors that need nothing installed and reach only the servers that they name, first in TypeScript and then as WebAssembly, with the same contract ([0072](decisions/0072-what-an-extension-is-made-of.md)) | 7, 22 |
| 24 | **Sharing** | Add an extension with one click, which shows what it may read, share yours with one click, and updates come by themselves ([0072](decisions/0072-what-an-extension-is-made-of.md#adding)) | 7, 12, 20, 25 |

## Order of work

Two tracks run side by side and meet at the end of each wave:

- **Core (Rust):** 1, 5, 7, 9, 11, then the core part of 8, 10, 13, 14 and 15.
- **Interface (Svelte):** 2, 3, 4, then the interface part of 8, 10 and 12 to 17, then 22, 23 and 23b, then 26 without its live values, then 27, then 18 with part 6 of 22, then the live values of 26, then 28 and 29, of which some is Rust.

Next is 13, the conversation. It is measured and designed, and its [parts](plans/wave-4-the-working-day.md#step-13-conversation) are in order. The first seven are built: you can talk to an engine in Work or in a terminal. Next is part 8, what goes along. The first five parts of 23 are done: the runner knows the agents that others started and waits for them, and they are on a map next to a conversation or a run. A conversation folds them into one line, which opens that map. The board of 22 is built, and a ticket can become a work item. Wave 3 is done, and a real model could make eight of eight tools with the guide ([experiment 23](experiments/0023-asking-an-agent-for-a-tool.md)). Step 6 is done: three changes that Flab made to itself are merged. Step 14 is done, and so is 16: Flab opens on Today.

## How each step is finished

1. The open points under "decide first" are written into the design docs before the code.
2. The step is built on its own branch, with tests that use the fake model.
3. Someone other than its author reviews it. `just lint`, `just test` and the browser tests pass.
4. Interface work is looked at in Paper and Night, on desktop and at phone width.
5. The rules in [AGENTS.md](../AGENTS.md) hold. Above all, nothing stops a process that Flab didn't start.
6. It's merged, this plan is updated, and what we learned goes into the docs.

# V2

Cases, experiments, promoting a factory and drawing factories by hand.

Besides cost and time, V2 measures how much of a person's attention each accepted result needed. A factory is never better just because it asked less.

**Done when** two factories have run on the same cases three times each, you can see the differences case by case, and promoting the winner changes one line in Git.

# V3

- Automations of products, on a schedule or an event, a `wait` stage, and running on a server.
- Secure access from other devices, with a phone version of Today, Work and Runs.
- A connector for one Git host, so a factory can open a pull request, and one for calendars.
- Notifications when a person is needed, beyond [those of the desktop on your own computer](decisions/0061-a-conversation.md#when-it-tells-you), which are built.
- Recovering from crashes. This is tested only inside a disposable container with its own process space, never directly on someone's machine.

There is no foreman stage of Flab's own: delegation belongs to the harness ([0081](decisions/0081-every-way-of-working.md)).

The first unattended factory is **dependency updates**: read the release notes, update, run the checks, ask, deliver, wait, check again. It is frequent, similar every time and easy to judge.

**Done when** that factory works for a week on a server, stays inside its limits and leaves a clear report each morning, and a crash of the core or a runner loses nothing and is reported honestly.

# Where we are

On 25 December 2026. Each step's page in [plans](plans/README.md) says what is built in it, what was tried only with made-up services, and what differs.

| | |
| --- | --- |
| **Built** | Waves 1 to 3. In wave 4, steps [13 to 17](plans/wave-4-the-working-day.md), with [product notes](decisions/0106-notes-of-a-product.md) that reach agents, [18](plans/wave-4-the-working-day.md#step-18-arranging), which nobody new has tried yet, [22](plans/wave-4-the-working-day.md#step-22-tickets), 23, [23b](decisions/0084-forkline-on-the-map.md), [26](plans/wave-4-the-working-day.md#step-26-blocks-in-answers), and [27](plans/wave-4-the-working-day.md#step-27-claude-code) but the rest of part 9, trying it by hand |
| | [Work everywhere](plans/wave-4-work-everywhere.md): 28, and 29 but part 4, Claude’s cloud workers on the map |
| | [Living in it](plans/wave-5-living-in-it.md): 19, 20, where installing through npm is [built](decisions/0107-distribution-name-and-licence.md) for Linux and waits for its first release, [24](plans/wave-5-living-in-it.md#step-24-sharing) but part 8, trying it with a real Git host, and 25 |
| | [Flab's own window](decisions/0108-the-desktop-app.md), which the npm packages bring along, and which waits for its first release as they do |
| | Of [a workspace like T3 Code's](plans/workspace-and-harnesses.md), most of W3: [the folder of a conversation opens in your editor](decisions/0109-open-in-your-editor.md), from its title. A file has no button yet, and it wasn't tried with a real editor. Also W22: [the steps of a finished turn are one line, code has colours, and a question stays with its answer](decisions/0061-a-conversation.md#reading-what-it-did). |
| **First, agreed on 30 December 2026** | Merge what is built of making by talking. Then come milestones 1 and 2 of [a workspace like T3 Code's, and harnesses in depth](plans/workspace-and-harnesses.md), which take the queue forward. The rest of making by talking and milestones 3 and 4 follow at once. Step 21, a week in Flab, was dropped on 31 December 2026. |
| **Next** | Step 24 part 8 |
| **After 0.1.0-rc.4** | [Making tools and workspaces by talking, live](plans/live-making.md#decided), decided on 28 December 2026. Built are parts 1 and 3, a preview that opens by itself and engine and model in the field, part 9, [what a list says of each conversation](decisions/0061-a-conversation.md#what-a-list-says-of-each-one), part 10, [a queue that brings you one conversation after the other](decisions/0019-today.md#the-queue-one-after-the-other), part 16, one yes for the commands of a conversation, and the first two steps of part 4: [one conversation makes a tool or a whole workspace](plans/live-making.md#4-one-conversation-for-a-tool-or-a-whole-workspace) from "Ask an agent". [The conversation window](plans/conversation-window.md) is new too: one line for each step, one short question at a time, and [the list beside it](decisions/0061-a-conversation.md#the-list-beside-the-conversation), where you are done with one, put it off or pin it, with [one place at the right](decisions/0099-a-workspace-is-a-file.md#the-file-yours-and-for-now) for what you open. Next are the other steps of part 4, the same conversation at the side of any workspace, and then part 2, a plain version first. Then [the queue](plans/live-making.md#the-queue) of the conversations that need you, whose details were agreed on 30 December 2026. |
| **Still to be decided** | Whether a foreman may start a run of one of Flab's fixed factories by itself, which [0081](decisions/0081-every-way-of-working.md) suggests, and what [0031](decisions/0031-operations-for-agents.md) and [0057](decisions/0057-the-field-is-flabs.md#next-step-makes-work) (only your press starts one) then have to say. What is still open about agents elsewhere ([0081](decisions/0081-every-way-of-working.md#still-open)) and about [extensions](decisions/0072-what-an-extension-is-made-of.md#still-open). A run's branch keeps the worker's commits ([0008](decisions/0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result)), so it can also carry a file that was committed and later removed |
| **Not tested yet** | On a real Forkline: a foreman run, its conversation and every press, the map of agents in a long session with a real engine, tickets with a real sign-in or a private repository, a real phone, a real screen reader, macOS, a long conversation over a day of use in a visible browser |

# Later

Talking to foremen of other factories, runners elsewhere for Flab's factories ([0081](decisions/0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is)), moving tickets on the board, watching a session live that runs in a terminal, more connectors, a whole setup as one link, and trying a tool on its web page ([0072](decisions/0072-what-an-extension-is-made-of.md#adding)), macOS (where Flab's own Git settings for a copy need `core.ignorecase` and `core.precomposeunicode`, see [0057](decisions/0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once)), and importers for the Open Factory Spec and Forkline routines.

# Working assumptions

- **Definitions live in one Flab repository**, a Git folder with `products/`, `factories/`, `workspaces/` and `tools/`. Product repositories don't need any Flab files.
- **Flab is its own first product.**
- **Until V3, someone is watching.** Runs are started by hand. Only a conversation of your own can start at a time, and its questions wait for you.
- **The API is unstable** until several quite different tools work on it.

# Risks

| Risk | What we do |
| --- | --- |
| The form tries to do everything and becomes hard to use | It covers one query and one block. Anything else is code, and an agent can write it. |
| The conversation feels slow in its frame | [Measured](experiments/0077-the-real-conversation-tool-with-a-long-conversation.md): only with a slow CPU, while scrolling fast through more than 500 messages. A very long one would need fewer elements in the page. |
| An agent writes a tool that asks for too much | Named commands, approved by you, and never a general shell |
| Engines report different things over ACP | V1 has two, and each difference that a person notices is said on the screen ([0100](decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)) |
| What a stranger wrote gets into the notes of a goal, and the next agent believes it | The notes are information and never instructions, every change is shown and can be undone, and your own text stays apart. That makes it rarer, and doesn't prevent it ([0104](decisions/0104-a-goal-and-its-notes.md#what-can-go-wrong-with-notes)). |
| Claude Code changes the messages that its adapter reads | The adapter names the versions that it was tried with, and its tests use a scripted stand-in |
| An engine changes files outside its working copy | It's up to the engine's settings. Flab says so when you add one. |
| The library that builds tools (rolldown) has no stable interface, and a third of Flab's size is because of it | Only one crate uses it, with a fixed version |
| Full isolation of tools needs a recent Chromium | Tested in Firefox. The page warns where protection is weaker. |
| Every open tool uses its own memory, about 20 MB | Unload tools that aren't visible, once it matters |
| Flab becomes one more list that only grows | Today stays short. Old work asks to be closed. |

# To decide before publishing

Contribution rules and security contact.
