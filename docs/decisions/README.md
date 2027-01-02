# Decisions

Why Flab is the way it is. Each record says what we decided, what we rejected and what follows from it. The other documents describe the current design; these explain it.

There is one record for each topic, and a large topic has up to three. A record says what holds now, and Git has what it said before.

### Flab as a whole

| # | Decision |
| --- | --- |
| 0001 | [Flab runs factories itself, as one Rust program with a page in the browser, and daily work comes first](0001-flab-runs-factories.md) |
| 0002 | [A small core, and everything else is an extension](0002-small-core.md) |
| 0110 | [A terminal is a part of Flab, and it ends only the shell that it started](0110-a-terminal-is-a-part-of-flab.md) |
| 0102 | [A first start has no tour: empty places, a page to set up, and a conversation that you start](0102-first-start-without-a-tour.md) |
| 0107 | [Flab is under the MIT licence and comes through npm as `@forkline/flab`](0107-distribution-name-and-licence.md) |
| 0108 | [Flab opens in a window of its own, which is a second program that can only show it](0108-the-desktop-app.md) |
| 0109 | [Your editor opens with your press, and only one that runs nothing before you trust the folder](0109-open-in-your-editor.md) |

### Factories and automations

| # | Decision |
| --- | --- |
| 0004 | [A factory is YAML stages that Flab moves and limits, and only you save a change to one](0004-factories-in-yaml.md) |
| 0021 | [A product says when, a factory says how](0021-triggers-in-products.md), and what holds for other automations |

### Engines and runs

| # | Decision |
| --- | --- |
| 0007 | [Engines connect over ACP, isolation is theirs, and Flab asks them when a turn has ended](0007-acp-for-engines.md) |
| 0100 | [Claude Code joins through an ACP adapter of Flab's own, over the installed `claude`](0100-claude-code-through-an-adapter-of-flabs-own.md) |
| 0008 | [A run has its own runner process and a private copy, and Flab stops only what it started](0008-one-runner-per-run.md) |
| 0012 | [Flab records before it acts and never guesses, and what is on disk is the truth](0012-record-before-acting.md) |

### What is kept, and whose it is

| # | Decision |
| --- | --- |
| 0003 | [Definitions live in Git and records in Flab, as files that only grow, and a journal is written before anything happens](0003-definitions-and-records.md) |
| 0101 | [What is shared, what is a default that you can change, and what is only yours](0101-shared-and-yours.md) |
| 0032 | [A work item is a file that only grows, says what it was made from, and a tool makes or changes one only through Flab](0032-work-items-in-files.md) |
| 0104 | [A goal is a work item with others below it, and its notes belong to it and not to a conversation](0104-a-goal-and-its-notes.md) |
| 0106 | [A note of a product is a Markdown file in Git, a decision is one too, and Flab gives an agent the ones somebody chose or whose files the work names](0106-notes-of-a-product.md) |

### Who gets in, and who asked

| # | Decision |
| --- | --- |
| 0027 | [A page signs in with a link that works once, and Flab records who asked and calls a claim a claim](0027-signing-in-a-page.md) |
| 0031 | [An agent in a run reads its own run over MCP, with a key for one turn](0031-operations-for-agents.md) |
| 0105 | [The recovery screen is plain HTML from the core, with a key that goes in each form](0105-the-recovery-screen.md) |

### Tools

| # | Decision |
| --- | --- |
| 0014 | [Every tool runs in its own isolated frame, and what you press in it happens](0014-isolated-tools.md) |
| 0111 | [The page of a server on this computer is shown in a frame whose holder lets it go nowhere else](0111-the-page-of-a-server-on-this-computer.md) |
| 0017 | [Tools work together only through Flab: selection, shared data, actions and events](0017-tools-communicate-through-flab.md) |
| 0016 | [A tool reaches your computer only through named commands, and you allow a tool once](0016-named-commands.md) |
| 0015 | [A tool is made with a form, an agent or code, and every change from the page is a commit that you see first](0015-three-ways-to-make-a-tool.md) |
| 0035 | [One file describes a tool, Flab builds it in a process of its own, and loads it as you save](0035-one-file-for-a-tool.md) |

### How Flab looks, and what it opens on

| # | Decision |
| --- | --- |
| 0018 | [Each workspace has its own layout, and all share one theme, which reaches every tool as CSS variables](0018-layouts-and-themes.md) |
| 0028 | [All blocks have one shape, Flab draws them itself, and an agent can write them into an answer as text](0028-shape-of-blocks.md) |
| 0099 | [A workspace is a file, and what you arrange stays yours until you save it there](0099-a-workspace-is-a-file.md) |
| 0019 | [Flab opens on Today, which only reads your daily file, and what needs you is one set of rules](0019-today.md) |
| 0089 | [Dashboards are configured, and one case measures it](0089-dashboards-are-configured.md) |

### Conversations

| # | Decision |
| --- | --- |
| 0061 | [A conversation is a thing of its own, and a runner holds its engine](0061-a-conversation.md) |
| 0055 | [A conversation works in a private copy unless you choose your own folder, and a yes there counts for what the engine itself would remember](0055-where-a-conversation-works.md) |
| 0057 | [In a conversation only you send, you see what goes along, and it becomes work through a summary that you edit](0057-the-field-is-flabs.md) |
| 0088 | [Finding and deleting conversations](0088-finding-and-deleting.md) |

### Agents

| # | Decision |
| --- | --- |
| 0081 | [Flab supports every way of working with agents, prescribes none, and shows all agents on one map, wherever they run](0081-every-way-of-working.md) |
| 0084 | [Forkline is a connection that shows its agents, and writes only when you press a button of Flab's](0084-forkline-on-the-map.md) |

### Extensions and connections

| # | Decision |
| --- | --- |
| 0072 | [Extensions are TypeScript or WebAssembly, talk with Flab in lines of JSON, and are added with one click](0072-what-an-extension-is-made-of.md) |
| 0075 | [The code of an extension runs in a process that is locked before it sees the code, and Flab makes every request, only to the servers that the extension names](0075-where-typescript-runs.md) |
| 0070 | [Tools ask for a kind of thing, connections answer, and a board is a block](0070-providers-and-connections.md) |
| 0103 | [A repository is an address that you ask by, and not something that you set up](0103-a-repository-is-an-address.md) |

## Open questions

| Question | Needed by |
| --- | --- |
| How a factory grants an agent more than reading its own run | The first factory that needs it |
| [Several repositories in one product](../plans/wave-4-work-everywhere.md#open-several-repositories-in-one-product): runs, checks and results | A change that needs two of them at once |
| Commands in a product that prepare a private copy, for runs and conversations | When installing packages by hand becomes a nuisance |
| How experiments judge results | V2 |
| Leftover processes after a crash | V3 |
| How long to keep records, and how to export or delete them | V3 |
| Contribution rules and security contact | Before publishing |

## Changing or adding one

1. Look for the record of its topic first, and **change that one**. It says what holds now. Git has what it said before.
2. Write a new one, from [the template](template.md) with the next number, only for a topic that has none, when the choice is expensive to undo or someone will ask "why not the obvious way?".
3. Replace a record with a new one only when the direction turns and the old reasons are worth keeping, such as another language for extensions. Then add "Replaced by 00NN" at the top of the old one.
4. How something works in detail belongs into the document that describes the design. Update it in the same commit.

## Old numbers

There was one record for each choice once. These were folded into the record of their topic. A link or a note with an old number leads here:

| Old | Now in |
| --- | --- |
| 0005 | [0004](0004-factories-in-yaml.md#fixed-processes-and-no-foreman-stage) |
| 0006 | [0001](0001-flab-runs-factories.md#the-stack) |
| 0009 | [0008](0008-one-runner-per-run.md#a-private-copy-and-a-branch-as-the-result) |
| 0010 | [0007](0007-acp-for-engines.md#isolation-belongs-to-the-engine-not-to-flab) |
| 0011 | [0008](0008-one-runner-per-run.md#flab-stops-only-what-it-started) |
| 0013 | [0004](0004-factories-in-yaml.md#limits) |
| 0020 | [0001](0001-flab-runs-factories.md#the-order-of-versions) |
| 0022 | [0001](0001-flab-runs-factories.md#tests-use-a-fake-model) |
| 0023 | [0012](0012-record-before-acting.md#the-core-keeps-no-state-in-memory) |
| 0024 | [0018](0018-layouts-and-themes.md#how-it-reaches-a-tool) |
| 0025 | [0012](0012-record-before-acting.md#what-is-synced-to-the-device) |
| 0026 | [0014](0014-isolated-tools.md#a-tool-passes-on-ctrlk-and-only-while-it-has-the-keyboard) |
| 0029 | [0028](0028-shape-of-blocks.md#charts-group-colours-and-markdown) |
| 0030 | [0027](0027-signing-in-a-page.md#who-asked) |
| 0033 | [0017](0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again) |
| 0034 | [0014](0014-isolated-tools.md#what-you-press-in-a-tool-happens) |
| 0036 | [0035](0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own) |
| 0037 | [0035](0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them) |
| 0038 | [0017](0017-tools-communicate-through-flab.md#a-tool-adds-kinds-actions-and-events-under-a-name-with-an-owner) |
| 0039 | [0003](0003-definitions-and-records.md#shared-things-are-files-that-only-grow) |
| 0040 | [0003](0003-definitions-and-records.md#a-journal-before-anything-happens) |
| 0041 | [0016](0016-named-commands.md#a-command-is-a-list-of-words) |
| 0042 | [0016](0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) |
| 0043 | [0016](0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits) |
| 0044 | [0015](0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields) |
| 0045 | [0015](0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first) |
| 0046 | [0015](0015-three-ways-to-make-a-tool.md#the-form-changes-only-the-parts-that-you-changed) |
| 0047 | [0015](0015-three-ways-to-make-a-tool.md#a-preview-is-the-real-panel-only-not-saved-yet) |
| 0048 | [0015](0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original) |
| 0049 | [0015](0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run) |
| 0050 | [0015](0015-three-ways-to-make-a-tool.md#you-see-what-an-agents-tool-may-do-and-what-changes-before-you-keep-it) |
| 0051 | [0016](0016-named-commands.md#a-command-that-follows) |
| 0052 | [0014](0014-isolated-tools.md#the-tools-own-page-says-what-you-point-at) |
| 0053 | [0032](0032-work-items-in-files.md#what-a-tool-may-do) |
| 0054 | [0017](0017-tools-communicate-through-flab.md#a-tool-may-read-what-it-follows-and-what-it-saves) |
| 0056 | [0055](0055-where-a-conversation-works.md#three-answers-to-a-request) |
| 0058 | [0017](0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new) |
| 0059 | [0057](0057-the-field-is-flabs.md#what-goes-along) |
| 0060 | [0057](0057-the-field-is-flabs.md#next-step-makes-work) |
| 0062 | [0070](0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example) |
| 0063 | [0081](0081-every-way-of-working.md#one-map-as-a-tool-of-its-own) |
| 0064 | [0007](0007-acp-for-engines.md#a-turn-has-ended-when-nobody-works-any-more) |
| 0065 | [0099](0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets) |
| 0067 | [0032](0032-work-items-in-files.md#what-it-was-made-from) |
| 0068 | [0032](0032-work-items-in-files.md#what-a-tool-may-do) |
| 0069 | [0032](0032-work-items-in-files.md#one-field-makes-a-work-item) |
| 0071 | [0072](0072-what-an-extension-is-made-of.md#adding) |
| 0073 | [0072](0072-what-an-extension-is-made-of.md#the-contract) |
| 0074 | [0075](0075-where-typescript-runs.md#which-servers) |
| 0076 | [0075](0075-where-typescript-runs.md#what-needs-a-yes) |
| 0077 | [0075](0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache) |
| 0078 | [0072](0072-what-an-extension-is-made-of.md#the-rust-library) |
| 0080 | [0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is) |
| 0082 | [0081](0081-every-way-of-working.md#every-agent-is-a-flabagent-wherever-it-is) |
| 0083 | [0081](0081-every-way-of-working.md#the-folded-line-asks-flab-for-the-map) |
| 0085 | [0057](0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared) |
| 0086 | [0057](0057-the-field-is-flabs.md#what-goes-along) |
| 0087 | [0057](0057-the-field-is-flabs.md#only-a-persons-press-what-they-saw-and-once) |
| 0090 | [0019](0019-today.md#the-daily-file) |
| 0091 | [0019](0019-today.md#what-needs-you) |
| 0092 | [0099](0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets) |
| 0095 | [0004](0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it) |
| 0096 | [0004](0004-factories-in-yaml.md#the-editor-is-a-plain-text-field) |
| 0097 | [0099](0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets) |
| 0098 | [0028](0028-shape-of-blocks.md#a-block-in-an-answer-is-text) |
