# T3 Code

Read on 30 December 2026 at commit [`35ab401`](https://github.com/pingdotgg/t3code/tree/35ab401), version 0.1.18, with Flab at `c0f37a9` · Led to the plan [A workspace like T3 Code's, and harnesses in depth](../plans/workspace-and-harnesses.md)

**We read its code, its documentation, some of its issues and a few outside reports. We installed and ran nothing.** So this page says what is there, and not how well it works. Both were used side by side a day later: [record 151](../experiments/0151-a-walk-through-t3-code-and-flab.md).

## What it means for Flab

- **What a person does in a day with it is known well enough to measure Flab against.** Of [80 things](#the-80-rows) that a desktop user meets, Flab has 20, has 24 in part, and lacks 36.
- **Most of what is missing is around the conversation, not in it:** the list, the review of a change, the way to a pull request, a terminal, notifications.
- **Four things that both engines may offer are lost in Flab itself,** and ACP already has them: the agent's list of tasks, how full the context is, pictures, and what a command does.
- **ACP stays the only way into Flab's runner.** T3 Code shows what the other way costs, and what it gives: [the comparison](#the-two-ways).
- **Work in several stages with a person's approval no longer sets Flab apart.** Tools that people make themselves do, and factories that are declared, checked before they run, pinned to a commit and limited.

## What it is

T3 Code is an app for coding agents that a person already has: Codex, Claude Code, OpenCode and others. T3 Tools Inc. makes it, under the [MIT licence](https://github.com/pingdotgg/t3code/blob/35ab401/LICENSE), which covers the code and [not the name or the logo](https://github.com/pingdotgg/t3code/blob/35ab401/TRADEMARK.md). One server on your computer starts the agents. You reach it from a desktop app, the web, a phone or a command.

It is an inbox of threads, one for each task. The list at the side shows which need you, and folds away what works, sleeps or is finished.

## What matters for Flab

### Worth taking

| What it does | For Flab |
| --- | --- |
| Threads are [settled, snoozed or archived](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/thread-sidebar.md#settle-snooze-and-archive). A snoozed one comes back early for a question, an error or a message. | The same three as pin, later and done, in the list and in [the queue](../decisions/0019-today.md#the-queue-one-after-the-other) |
| Comments on lines [collect in the field](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/diffs.md#inline-review-comments) and go as one message | As cards, which Flab has already |
| A thread [watches its pull request](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/source-control.md#linked-pull-requests-and-watching) and wakes the agent for a failed check or a comment. It stops after 10 wakes in a row that were only comments. | The limit is as good as the idea |
| A notification that a thread is finished [waits five seconds](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/ThreadNotificationCoordinator.logic.ts#L21-L22), in case the agent goes on by itself | The same, because Claude Code and OpenCode go on by themselves too |
| [Recorded sessions](https://github.com/pingdotgg/t3code/blob/35ab401/docs/internals/03_providers.md#cross-provider-traps-and-testing) of real agents, played again in tests, because messages written by hand guess | Our own recordings, each with the true version. Theirs for Claude have [a fixed one](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.testkit.ts#L2469). |
| [One set of tests](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-testing/src/adapterContract.ts#L88) for adapters. One that can't do a case has to say why. | The same for both engines |
| [Ratings for ranges of versions](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/provider/model-manifest.json) of each agent's program. A `broken` one [isn't started](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/ProviderAdapterRegistry.ts#L85). | A file in the repository, never fetched |

### Not for Flab

| What it does | Why not |
| --- | --- |
| A thread is settled by itself when its pull request is merged, [as the default](https://github.com/pingdotgg/t3code/blob/35ab401/packages/contracts/src/settings.ts#L1710) | It can hide a question. [One person counted](https://github.com/pingdotgg/t3code/issues/27052#issuecomment-7580073855) 238 threads that were settled so and not opened since the last answer: 27% of them needed something. |
| New threads have [full access](https://github.com/pingdotgg/t3code/blob/35ab401/packages/contracts/src/providerPolicy.ts#L32) as the default | The same since 2 January 2027, if the engine has such a mode, for conversations that you begin. It remembers the mode that you chose last ([0057](../decisions/0057-the-field-is-flabs.md#the-mode-has-a-button-of-its-own)). Runs go by the settings of the engine |
| It answers requests of ACP agents [according to the mode](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/providers-acp.md#permissions-and-terminals), although its own rule says [never to imitate one](https://github.com/pingdotgg/t3code/blob/35ab401/docs/internals/03_providers.md#L47) | Flab never imitates a mode |
| It starts Claude in [a process group and ends all of it](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts#L577) | Flab ends only its own direct child ([0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started)) |
| For one feature it [reads the token of Claude's sign-in](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/provider/claudeResetCredits.ts#L196) | Flab never touches a sign-in ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)) |
| The server holds the agents. After a restart it [starts active threads again](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/updating.md#continue-threads-after-restarts), and an open request [has expired](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/ProviderRuntimeRecoveryService.ts#L893). | A runner of its own for each conversation goes on without the core, with its open request |

### Where the two overlap

- **[Workflows](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/workflows.md)** came [on 25 November 2026](https://github.com/pingdotgg/t3code/releases/tag/v0.1.12): scripts in TypeScript with agents, steps of code, questions to a person, schedules and webhooks. They go on after a restart, and are off until you turn them on. They have no checks of their own: a test is a step that the author writes. We found no limit for cost, tokens or repeats.
- **Tools of your own:** none. An answer can have [HTML in a sandbox](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/html-renders.md), and the desktop app can load [your own build of the whole page](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/custom-frontends.md). [A system of plugins](https://github.com/pingdotgg/t3code/pull/40222) is open as an experiment, marked "DO NOT MERGE".

## How harnesses are connected

### In T3 Code

A driver for each one, eleven in [the list](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/provider/builtInDrivers.ts#L33-L45), and most speak the agent's own protocol:

| Agent | Way |
| --- | --- |
| Codex | [`codex app-server`](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/provider/codexLaunchArgs.ts#L27) |
| Claude Code | The Claude Agent SDK, over [the program that the person installed](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts#L3302) |
| OpenCode | The HTTP API of `opencode serve`, with [one adapter for 1.x](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/adapter.ts) and [one for 2.x](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/adapter.ts) |
| Others | SDKs of their makers, a protocol of their own, or ACP |
| Any other | [ACP](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/providers-acp.md), from its registry or a command. It [asks for version 2](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-acp/src/server/AcpSessionRuntime.ts#L991) and accepts 1. |

- **All are behind [one interface](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-core/src/server/ProviderAdapter.ts#L919)** with dozens of optional members, in the process of the server.
- **Each says [what it can do](https://github.com/pingdotgg/t3code/blob/35ab401/packages/contracts/src/orchestrationV2.ts#L514).** That includes [who enforces the permission mode](https://github.com/pingdotgg/t3code/blob/35ab401/packages/contracts/src/orchestrationV2.ts#L501): the agent, or only the client. For ACP in general it is the client.
- **An operation that one says it can't do [has to be refused](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-testing/src/adapterContract.ts#L259),** and a test checks it.
- **Its rule against [special cases for single ACP agents](https://github.com/pingdotgg/t3code/blob/35ab401/docs/internals/03_providers.md#L14) didn't hold:** the adapter for the registry [has some](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-acp-registry/src/server/adapter.ts#L217). Such cases come, and need one place.
- **The size:** [the file for Claude](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts) has 20,663 lines, that for ACP 14,949, that for Codex 12,018.

### In Flab

```
core → runner, one for each run or conversation → engine, its only direct child
         ACP version 1 over stdin and stdout
           opencode acp
           flab claude-acp → claude -p, with stream-json
```

- **The runner speaks only ACP** ([0007](../decisions/0007-acp-for-engines.md)). Claude Code has an adapter of Flab's own, `crates/flab-claude`, with 3,771 lines ([0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md)).
- **The record is made of the engine's messages as they came.** State, entries, agents and use are read from them.
- **What ACP lacks travels in `_meta`** under Flab's name, such as `flab/asks` and `flab/settled`.
- **What is special about one engine is in many places:** in `crates/flab-runner/src/engine.rs`, `agents.rs`, `talk/started.rs` and `talk/same.rs`, in `crates/flab-core/src/conversations.rs` and `ready/`, in the terminal's commands and in about twenty files of the page. The core guesses from the command which engine it is.
- **OpenCode's tests need OpenCode, and are skipped where it isn't installed.** The checks on GitHub don't install it. Claude Code is played by a program written by hand, and one version was tried.

### The two ways

| | Everything speaks ACP to the runner | A driver for each in the runner, with ACP as one of them |
| --- | --- | --- |
| Who | Flab | T3 Code |
| The record | One form, as it is | A second form, or drivers that make up ACP messages |
| A fault in what belongs to one engine | Stays in the adapter's process | Is in the process that keeps the record |
| Testing it | Over stdin and stdout, without the runner | Needs the runner or a double of it |
| Steering, forks, stopping one agent | Extensions of ACP, looked at while running | Typed |
| What it costs | One more process and one more translation | The runner knows every engine |
| Another ACP agent | A command in the settings | The same |

**We conclude:** the first way fits Flab, because its record is ACP and one runner holds one engine. It would be wrong for an engine whose work can't be said in ACP without loss. Nothing in the next table is of that kind.

### What the two engines can do, and what reaches Flab

"T3 Code uses it" shows that the engine can do it. What `opencode acp` and `claude -p` really do was tried afterwards: [experiment 96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md) for OpenCode, [experiment 97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md) for Claude Code. The table says what reached Flab before that.

| | Claude Code | OpenCode | ACP, schema 1.26.1 |
| --- | --- | --- | --- |
| Start, go on, stop a turn | Yes | Yes. Subagents go on, so Flab ends the engine. | Yes |
| Add to a turn that runs | Yes, since 2 January 2027. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts#L18794). | Yes, since 2 January 2027, over ACP with `_session/steering` ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/adapter.ts#L3292) over HTTP. | No |
| Fork | Not yet. It can, from any message ([97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md)). | Not yet. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/adapter.ts#L7572) over HTTP. Over ACP only the whole session, in the same folder ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). | Unstable |
| Go back to a message | Not yet. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts#L1370). | Not yet. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/adapter.ts#L5617) over HTTP. ACP can't ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). | Unstable |
| Stop one subagent | Not yet. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/apps/server/src/orchestration-v2/Adapters/ClaudeAdapter.ts#L2592). | Not yet. T3 Code [uses it](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/adapter.ts#L6272) over HTTP. Over ACP `session/close` does it ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). | Only if the agent says so |
| Permission modes | Shown | Shown, as its agents | Yes |
| Model | Yes | Yes | Yes |
| Effort | The adapter offers it, and the runner doesn't pass it on | Not looked at | Yes, as an option |
| The agent's list of tasks | An ordinary tool call, off by default ([97](../experiments/0097-what-claude-code-can-do-beyond-a-turn.md)) | OpenCode never sends `plan`. Its list is off by default, and then an ordinary tool call ([96](../experiments/0096-what-opencode-can-do-beyond-a-turn.md)). | `plan` |
| How full the context is | **Dropped** by the runner | **Dropped** by the runner | `usage_update` |
| Limits of the account | **Dropped** by the adapter | T3 Code [reads them](https://github.com/pingdotgg/t3code/blob/35ab401/packages/provider-opencode/src/server/v2/usageLimits.ts#L79) from an experimental address | Unstable |
| That the history was summarized | Dropped | Not looked at | `compaction_update`, if the client asks for it |
| Pictures in a message | **Dropped** by the adapter | Not sent | Yes |
| What a command does | **Dropped**, only names are kept | **Dropped**, only names are kept | Yes |
| Version and sign-in | Both | The version isn't rated, the sign-in isn't asked | In part |

## The 80 rows

**Compared by reading both, at `35ab401` and `c0f37a9`.** "Lacks" means that a search of Flab's code found nothing like it. **No row had been tried in a running Flab then,** also not the 20 that say "Has". They were only read. [The walk of 31 December](../experiments/0151-a-walk-through-t3-code-and-flab.md) met several of them, and each is still tried at [the milestone that it belongs to](../plans/workspace-and-harnesses.md#the-rows-at-each-milestone). When this page was written, all rows that said "Has" and about 30 others were looked up again. Two changed: row 63 from "lacks" to "in part", and row 80 from "has" to "in part".

What T3 Code and Flab do stays here as it was at these commits. **"Value" is our judgement** of what a row is worth to a person who builds on their own computer. **"Part"** is where [the plan](../plans/workspace-and-harnesses.md#the-parts) has it, and changes when a row is finished or the plan moves it:

| Part | Means |
| --- | --- |
| W2, H5 and so on, 0b | The part of the plan that brings it. 0b are the branches that are open. |
| Has | It's there in the code. Nobody has tried it yet, and what is tried says so here. |
| Otherwise | Flab reaches the same in another way |
| No | We don't want it, or not for now. Why is in the plan or in the decision that the row names. |
| Later | In no part. Where no version is named, nobody has decided more: they are all of low value. |

"Otherwise", "No" and "Later" are [proposals](../plans/workspace-and-harnesses.md#rows-of-medium-value-without-a-part), and are looked at again at each milestone.

### Projects

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 1 | Add a folder, clone a repository or make one ([source-control](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/source-control.md)) | **In part**: a folder that is there, `ui/shell/src/setup/AddProduct.svelte`. It clones and makes none. | Low: rare | Later |
| 2 | A thread without a project ([thread-sidebar](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/thread-sidebar.md)) | **Has**: in an empty folder, `ui/shell/src/talk/NewTalk.svelte` | Low | Has |
| 3 | Several repositories in one project ([multi-repo-projects](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/multi-repo-projects.md)) | **In part**: a product lists several, a conversation works in one | Medium: only for code that is split | No |
| 4 | Filter threads by project | **Has**: the product chosen at the top, `ui/shell/src/Where.svelte`. Those of others show too while they ask something. | High | Has |
| 5 | Pin and archive projects, and give them icons ([project-settings](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/project-settings.md)) | **Lacks** | Low: few products | Later |
| 6 | Import repositories and old conversations of agents ([welcome-page](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/welcome-page.md)) | **Lacks**: an engine's own history isn't read, [0061](../decisions/0061-a-conversation.md) | Low: once | No |

### Conversations and the list of them

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 7 | A sidebar with all threads, always there ([Sidebar.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/Sidebar.tsx)) | **In part**: a list in the conversation tool while none is open, `ui/tools/at-work`, `ui/tools/needs-you` and `ui/shell/src/talk/Finder.svelte`. None stays beside the conversation. | High: at every switch | 0b, W2, W19 |
| 8 | Sections: pinned, active, working, snoozed, settled | **Lacks**: pins are proposed with the queue, [0019](../decisions/0019-today.md) | High | W1, W2 |
| 9 | A state in each row: approval, needs you, working, limited, failed, completed and not seen ([Sidebar.logic.ts](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/Sidebar.logic.ts#L1267)) | **In part**: asks you, works, your turn, interrupted. Not failed, limited or new. | High: says where to go | W1, W2, H7 |
| 10 | Snooze until a time or an event | **Lacks**: "Later" is proposed, [0019](../decisions/0019-today.md) | High | W1, W2, W7 |
| 11 | Settle by hand, after 7 days or when the pull request is merged | **Lacks**: "Done" is proposed, [0019](../decisions/0019-today.md) | High: keeps the list short | W1, W2, by hand only |
| 12 | Search titles and the text of messages | **Has**: `ui/shell/src/talk/Finder.svelte`, `crates/flab-core/src/search.rs`. Not from the palette, see row 71. | High | Has |
| 13 | Rename | **In part**: the API takes a title, `crates/flab-core/src/conversations.rs`. The page has no control for it. | Medium | W18 |
| 14 | Titles that a model writes ([text-generation](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/text-generation.md)) | **Lacks**: the first words are the title | Medium: for scanning | W18 |
| 15 | Archive, delete | **In part**: delete, or remove only the copy, `ui/shell/src/talk/Finder.svelte`. No archive. Deleting is final, [0088](../decisions/0088-finding-and-deleting.md). | Medium | W2 |
| 16 | Groups of threads (beta) | **In part**: a conversation belongs to a work item or a goal, [0104](../decisions/0104-a-goal-and-its-notes.md) | Low | Otherwise |
| 17 | A side chat that doesn't disturb the thread | **Has**: "Ask on the side", [0061](../decisions/0061-a-conversation.md#going-back-and-going-on-aside) | Medium | H12 |
| 18 | A thread in a window of its own (beta) | **In part**: one window for each folder, `crates/flab-app/src/window.rs` | Medium: a second screen | No |
| 19 | Several machines in one sidebar ([remote-access](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/remote-access.md)) | **Lacks**: only the agents of connections are listed | Low for one desktop | Later: V3 |

### The field

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 20 | Pictures and files by paste, drop or picker ([composer](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/composer.md)) | **Lacks**: a prompt is one text, `crates/flab-runner/src/engine.rs` | High: screenshots | H9, and W17 for files |
| 21 | A menu at `@` for files and threads | **In part**: a typed `@path` goes to the engine. No menu. | High | W17 |
| 22 | A menu at `/` for commands and at `$` for skills | **In part**: they run, and an unknown one gets a note, `ui/shell/src/talk/Strip.svelte`. No menu. | High: names are hard to remember | W17, H5 |
| 23 | Context as chips in the text | **Has**: as cards above the field, `ui/shell/src/talk/Along.svelte`, at most 10, [0057](../decisions/0057-the-field-is-flabs.md) | High | Has |
| 24 | Choose the model | **Has**: `ui/shell/src/talk/EngineModel.svelte`, from the next message on | High | Has |
| 25 | Choose the effort | **Lacks**: the adapter for Claude Code offers it, `crates/flab-claude/src/options.rs`. The runner and the page don't pass it on. | High | H8 |
| 26 | Choose the permission mode ([permission-modes](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/permission-modes.md)) | **In part**: it is shown and can't be changed. It never becomes an engine's "always", [0055](../decisions/0055-where-a-conversation-works.md). | High | 0b, H8, H15 |
| 27 | Queue a message while the agent works, edit it, remove it | **Has**: it waits, and "Take back" puts it into the field again, `ui/shell/src/talk/Strip.svelte` | High | Has |
| 28 | Steer the turn that runs, which is the default | **In part**: Flab and its API can, [0061](../decisions/0061-a-conversation.md#a-message-for-the-turn-that-works), and the page doesn't offer it yet. "Stop and send" is there. **Since 2 January 2027** the page offers it too: `Enter` adds the message to the turn, and `Ctrl+Enter` lets it wait ([0057](../decisions/0057-the-field-is-flabs.md#while-it-works)). | Medium: "Stop and send" covers much | H10, built |
| 29 | A draft for each thread | **Has**: `ui/shell/src/talk/drafts.svelte.ts`, in the browser | High | Has |
| 30 | One prompt to several models, each in its own worktree ([thread-sidebar](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/thread-sidebar.md#start-in-the-background-and-multi-model-runs)) | **Lacks**: they can be started one by one | Medium: for comparing | W16 |
| 31 | Formatted text, earlier prompts with `ArrowUp`, a stash, voice, reading aloud ([composer](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/composer.md), [voice-input](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/voice-input.md)) | **Lacks**: a plain field. The window has no microphone, [0108](../decisions/0108-the-desktop-app.md). | Low | Later |
| 32 | Send, and go to the next thread | **Lacks**: proposed in [0057](../decisions/0057-the-field-is-flabs.md) | High with many conversations | W7 |

### Reading a conversation

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 33 | Text as it arrives, and following the end | **Has**: `ui/tools/conversation/src/main.ts` | High | Has |
| 34 | Folded tool calls and thinking | **Has**: `ui/tools/conversation/src/entry.ts`, with output, exit code and time | High | Has |
| 35 | Show all calls, hide those that worked, hide all, or only your prompt and the last reply ([activity-log](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/activity-log.md)) | **In part**: the steps of a finished turn are one line, `ui/tools/conversation/src/folding.ts`. There is no setting for it. | Medium: for long turns | W22, built |
| 36 | Subagents ([subagents](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/subagents.md)) | **Has**: they unfold in the conversation, and `ui/tools/agents` draws a map | High | Has |
| 37 | A plan as a card to accept ([ProposedPlanCard.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/chat/ProposedPlanCard.tsx)) | **Has**: with Claude Code, as a request with the plan in it: `crates/flab-claude/src/ask.rs` | Medium | Has |
| 38 | The agent's list of tasks, live ([ThreadDetailsTasks.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/chat/ThreadDetailsTasks.tsx)) | **Lacks**: `crates/flab-runner/src/talk/entries.rs` reads text, thoughts and tool calls, and no plan | Medium | H5 |
| 39 | Questions with choices | **Has**: `ui/shell/src/talk/AskForm.svelte`, without files | High | Has |
| 40 | Approvals | **Has**, stricter: once, or the same thing in this conversation, `ui/shell/src/talk/AskCard.svelte`, [0055](../decisions/0055-where-a-conversation-works.md) | High | Has |
| 41 | Drawings and pages in an answer ([html-renders](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/html-renders.md)) | **In part**: blocks, `ui/tool/src/answer/`, and whole tools. No free HTML and no MCP Apps, [0014](../decisions/0014-isolated-tools.md), [0028](../decisions/0028-shape-of-blocks.md). | Medium | Otherwise |
| 42 | Find in the thread ([ThreadFindBar.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/chat/ThreadFindBar.tsx)) | **Has**: `ui/tools/conversation/src/find.ts`, also in folded steps, in parts that aren't loaded and in other agents, [0061](../decisions/0061-a-conversation.md#finding-words-in-it) | Medium | W15, built |
| 43 | How full the context is | **Lacks**: the adapter sends it, `crates/flab-claude/src/adapter.rs`, and the runner keeps only tokens and cost | High: explains worse answers | H5 |
| 44 | Cost and tokens | **Has**: in the head of the conversation | Medium | Has |
| 45 | Coloured code, pictures, maths | **In part**: code, `ui/tool/src/syntax.ts`. Pictures aren't loaded, on purpose: `ui/tool/src/blocks/text.ts` | Medium: for reading code | W22 for code, built. The rest: No |
| 46 | Copy or cite a passage | **Has**: `ui/tools/conversation/src/passage.ts`, as a card at the field, [0061](../decisions/0061-a-conversation.md#a-passage-for-the-next-message) | Medium | W15, built |

### Changes and review

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 47 | The diff of each change to a file | **Has**: `ui/tools/conversation/src/entry.ts` with `ui/tool/src/blocks/diff.ts` | High | Has |
| 48 | The whole uncommitted change or the branch in a panel ([diffs](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/diffs.md)) | **In part**: only in "Next step", cut at 100,000 bytes and 200 files, `crates/flab-runner/src/talk/copy.rs`. A run has it in `ui/tools/run-viewer`. | High: the main check | W5, W6 |
| 49 | The diff of one turn, or of one commit | **Lacks**: nothing keeps the files of each turn | High | W5, W6 |
| 50 | Two columns, hiding white space, find | **Lacks**: one column, whose rows are drawn as you scroll | Medium | W6 |
| 51 | Comments on lines, which collect in the field | **Lacks**: [0057](../decisions/0057-the-field-is-flabs.md) foresees a card for lines | High: says it at the place | W8 |
| 52 | A guide through a change, and files that you have seen ([source-control](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/source-control.md#review-guides-beta)) | **Lacks** | Medium: for large changes | W8 for files seen. The guide: No |

### Going back, and going on elsewhere

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 53 | "Edit from here", with or without the files ([composer](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/composer.md)) | **Has**: "Go back to here", with the files and "Undo", [0061](../decisions/0061-a-conversation.md#going-back-and-going-on-aside). Not in "my folder". | High: after a wrong turn | W14, built |
| 54 | Fork a thread | **Has**: "Go on from here in a new conversation", [0061](../decisions/0061-a-conversation.md#going-back-and-going-on-aside) | Medium | H12, built |
| 55 | Another agent in the middle ([portable-handoffs](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/portable-handoffs.md)) | **Lacks**: accepted in [0061](../decisions/0061-a-conversation.md), not built | Medium: at a limit | H14 |
| 56 | Go on elsewhere with a summary | **Has**: "Next step" makes a run, a work item, a note or a branch, `ui/shell/src/talk/NextStep.svelte` | High | Has |

### Worktrees, Git and pull requests

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 57 | A worktree or the checkout | **Has**: a private copy by default, or your folder, [0055](../decisions/0055-where-a-conversation-works.md) | High | Has |
| 58 | Choose the branch to start from ([BranchToolbar.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/BranchToolbar.tsx)) | **Lacks**: always the commit of your checkout, [0055](../decisions/0055-where-a-conversation-works.md) | Medium | W9 |
| 59 | Commands that prepare a worktree, and other actions of a project ([t3-json](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/t3-json.md)) | **In part**: only files that `.worktreeinclude` names. Commands need a decision, [0055](../decisions/0055-where-a-conversation-works.md). | High: a copy without packages can't run tests | W9. Other actions: Otherwise |
| 60 | Clean up when a thread is settled | **In part**: by hand, "Remove the copy" | Medium | W2 |
| 61 | Commit, push, open a pull request | **Has**: one button with the next step, and one press for all of them, [0055](../decisions/0055-where-a-conversation-works.md#one-button-and-one-press). It never pushes to the default branch. | High: the end of most work | Has |
| 62 | Pull requests with their checks | **In part**: `connectors/github` and `connectors/forgejo` read them with checks and review. "Check it here" runs your own checks, `ui/shell/src/CheckHere.svelte`. | High | W10 |
| 63 | A page for a pull request: diff, comments, merging, stacks | **In part**: "Check it here" shows its files and its diff, cut when it is long. No comments, and Flab never merges, [0055](../decisions/0055-where-a-conversation-works.md). | Medium: the website does it | W10 for comments. Merging and stacks: No |
| 64 | Watch a pull request and wake the agent | **Lacks**: a connection is asked about once a minute, only while a tool that shows it is in sight, and wakes nobody ([connectors](../connectors.md)) | Medium | W10: you send it on with a press. By itself: Later, V3 |

### Terminal, browser and files

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 65 | Terminals that stay, passages of them in the field, a list of servers ([terminal](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/terminal.md)) | **Lacks**: a tool gets no shell, [0016](../decisions/0016-named-commands.md). Named commands and a log that follows are there. | High: tests, servers | W12 |
| 66 | A browser where you point at elements, and that the agent can use ([browser](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/browser.md)) | **Lacks**: a tool has no network, [0014](../decisions/0014-isolated-tools.md). A link in an answer opens in the system's browser, [0108](../decisions/0108-the-desktop-app.md). An address in what a command printed is only text. | High for work on the web, else low | W13, W24, W25, W26 |
| 67 | A tree of files, to read and edit ([diffs](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/diffs.md#workspace-files)) | **Lacks** | Medium: an editor is near | Otherwise, with W3 |
| 68 | Open in an editor ([OpenInPicker.tsx](https://github.com/pingdotgg/t3code/blob/35ab401/apps/web/src/components/chat/OpenInPicker.tsx)) | **Lacks** | High: small, and stands in for row 67 | W3 |

### Layout, keys and notifications

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 69 | A panel at the right with tabs, and its width | **Has**, and more: workspaces as files, and your own tools. `ui/shell/src/Arrange.svelte`, `ui/shell/src/layout.ts` | High | Has |
| 70 | Panels that follow the open thread | **In part**: `ui/tools/agents` does. There is nothing else to follow before rows 48 and 65. | High | W6, W12 |
| 71 | A palette over threads, branches and messages ([keybindings](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/keybindings.md)) | **In part**: `ui/shell/src/Commands.svelte` has commands and the conversations that ask. Not old ones, and not their text. | High | W21 |
| 72 | Keys that you can change, and one for each of the first nine threads | **Lacks**: only `Ctrl+K` and `Ctrl+I`, `ui/tool/src/protocol.ts`. Each needs a message of its own from a tool, [0014](../decisions/0014-isolated-tools.md). | High | W11 |
| 73 | Notifications of the desktop | **Lacks**: planned for V3. The window gives a page none, [0108](../decisions/0108-the-desktop-app.md). | High: else you keep looking | W4 |

### Settings and the window

| # | T3 Code | Flab at `c0f37a9` | Value | Part |
| --- | --- | --- | --- | --- |
| 74 | Themes, your own CSS, settings for each project ([appearance](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/appearance.md)) | **In part**: four themes, `ui/shell/src/themes.ts`, settings, and checks and a factory for each product | Low | Later |
| 75 | A desktop window | **Has**: `crates/flab-app` | High | Has |
| 76 | Start with the computer, and updates from inside ([background-service](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/background-service.md), [updating](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/updating.md)) | **Lacks**: no hidden process after the last window: who wants that runs `flab serve`, [0108](../decisions/0108-the-desktop-app.md) | Low: see row 77 | Otherwise |
| 77 | Work goes on without the window | **Has**: a process for each conversation and run, [0008](../decisions/0008-one-runner-per-run.md) | High | Has |
| 78 | A page of use, limits, and "Resume" ([usage](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/usage.md)) | **Lacks**: a panel can add up cost and tokens. Limits don't arrive. | Medium | H7, and otherwise |
| 79 | Messages on a schedule and from outside ([project-settings](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/project-settings.md#scheduled-tasks-and-webhooks)) | **In part**: your own end of the day starts a conversation at a time. Automations of a product come with V3, [0021](../decisions/0021-triggers-in-products.md). | Medium | Later: V3 |
| 80 | A first start that installs an agent and signs you in ([welcome-page](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/welcome-page.md)) | **In part**: finds engines, says where to get one and tries it, `ui/shell/src/setup/EngineStep.svelte`. You install it and sign in yourself: Flab never touches a sign-in, [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md). | Low: once | H4, and otherwise |

**Flab has what these rows don't show,** because T3 Code lacks it: factories, your own checks on a pull request, Today, and tools and workspaces that you or an agent make.

## What we couldn't establish

- **How well any of it works in use:** speed, looks, and which of the reported faults still happen at this commit.
- Whether Anthropic approved T3 Code's use of Claude subscriptions, or was asked. Its [FAQ](https://github.com/pingdotgg/t3code/blob/35ab401/docs/user/faq.md#will-i-get-banned-for-using-my-subscription) says that it stays within the terms, and gives no source. What Anthropic says is in [0100](../decisions/0100-claude-code-through-an-adapter-of-flabs-own.md#context).
- Whether its checks run with real agents. A quick search of its workflows showed none.
- Whether plugins come, and when Workflows leave their trial.
- Which agents really speak version 2 of ACP.
- What OpenCode offers over ACP and only over HTTP, for steering, forks, going back and limits.

**Not read:** most of the largest adapters, the phone apps, and what people say on X, Discord, Reddit and in videos.

## Sources

T3 Code [repository](https://github.com/pingdotgg/t3code/tree/35ab401), its [user guide](https://github.com/pingdotgg/t3code/tree/35ab401/docs/user) and [notes for its developers](https://github.com/pingdotgg/t3code/tree/35ab401/docs/internals), [releases](https://github.com/pingdotgg/t3code/releases), and the issues and pull requests linked above · Flab at [`c0f37a9`](https://github.com/forkline/flab/tree/c0f37a9) · ACP as in [our page about it](acp.md)
