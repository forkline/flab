# The earlier design

**Status:** history, written down on 23 December 2026. Nothing here is a requirement. The current design is in [Architecture](../architecture.md), [Shared model](../model.md), [Factories](../factories.md), [Extending Lab](../extensions.md), [Tech stack](../stack.md) and [Plan](../plan.md).

Lab was first designed on paper on 21 and 22 December 2026. This page keeps the ideas, the test results and the mistakes, so nobody has to read the originals. What other tools do is in [What other tools do](precedents.md).

File names below refer to the earlier design repository, commit 3b5a57d. It isn't public.

## What it was

- 50 Markdown files, about 450 KB, with 20 architecture decision records and research notes.
- 17 HTML pages that act out an idea with fictional data, and small programs that test one.
- A **workspace shell**: a host that arranges panels and connects them to a separate conversation tool, factories and issue trackers, each through a plugin. It planned to start with one local job and to leave continuous work to connected factories.

## Why it was replaced

| Problem | What Lab does now |
| --- | --- |
| It described a shell around other tools, and the factory was mostly something to connect to | Lab [runs factories itself](../factories.md). External ones are optional. |
| Nothing talked to a live engine. The riskiest part had the least evidence. | The engine came first. OpenCode 2.6.6 was [interrupted in the middle of a command](../stack.md#runners) before the runner was designed. |
| It was far too much for one engineer: rules for publishers, template updates and plugin replacement before one plugin loaded | A [plan](../plan.md) in small steps, where each one can be used |
| Many examples came from video, games and 3D lighting, so the abstractions did too | Lab is its own first product. The first three tools are Pods, Logs and an incident timeline. |
| No technology was chosen, so no question could be closed by building | The [stack](../stack.md) is agreed |

The effort was honest about its limits: 18 of the 20 records were still proposals at the end.

## How to read the evidence

| Word | Meaning |
| --- | --- |
| **Real** | Real programs ran: Git, Node, SQLite, separate processes |
| **Model** | Functions in memory with made-up data. It shows that the rules agree with each other, not that they work. |
| **Page** | An HTML page with made-up data. Its tests use a stand-in for the browser. |
| **Reading** | Documentation only |

All tests passed again on 23 December 2026: 154 in Node and 47 in Python, with Node 26.15, Python 3.14.10, PyYAML 6.0.5 and Git 2.56.1. The originals ran on Node 24.24.0 and Python 3.12.16. The comparison of two Git versions and the FFmpeg check aren't part of those tests and weren't repeated.

No test used a live engine, a real factory, a real tracker, a real browser or a plugin by another author. Nobody tried the pages in a usability test.

## The 20 decision records

All were proposals, except 0012 (accepted direction) and 0015 (agreed preference). "Useful when" says when a parked idea is worth reading again.

| Record | Idea | Evidence | What became of it |
| --- | --- | --- | --- |
| **0001** Separate contributions, connections and authority | Our own features use the same path as anyone's. An installed package, an account it connects to and an open panel are three different things. Connectors speak JSON-RPC over stdin and stdout. | Real: a Python host read a Node connector. Read-only, two requests. | **Kept**, and eight plugin kinds became [four](../architecture.md#parts). Connectors [still use stdin and stdout](../extensions.md#other-extensions). |
| **0002** One personal service, replaceable clients | One local service per user, with a browser as its first client. Closing a window never stops work. It attaches to the user's running OpenCode server. | Real: processes, SQLite and a killed host. The worker was fake, and messages were files instead of HTTP. | **Changed.** The service, HTTP, server-sent events and SQLite stayed. Each run now has [its own runner](../stack.md#runners), and Lab starts engines over ACP instead of attaching. Useful when Lab should continue conversations started elsewhere. |
| **0003** Stable references and shared views | A reference is a connection, a kind, a scope and an ID. The revision isn't part of the identity. Links record who made them. A plugin maps its own type to a small shared summary, so an old board can show it. | Model: three made-up types on an unchanged board | **Kept** in the [identity rules](../model.md#rules). The shared summary became [a row and a page](../extensions.md#new-kinds) that the extension brings. |
| **0004** Rehearse a routine locally, promote it by reference | One job, one repository, an isolated copy and an independent check. The same routine file can then be offered to a remote factory. | Real: a Git worktree and a separate check, with a scripted worker | **Kept:** [own copy, checks by the core, failed work is saved](../model.md#rules). **Parked:** using another tool's format. Useful when [importers](../plan.md#later) are built. Say per field whether it was run, simulated, only possible elsewhere or unsupported. |
| **0005** Compose a workspace around the work | The work item stays open while the layout changes, like a document in a design tool. Five starting workspaces: Design, Workbench, Factory, Review, Experiment. | Page | **Changed.** The [shared model](../model.md) is the "document" now, and the workspaces are Today, Work, Runs, Tools and Factories. A [studio](../architecture.md#parts) still changes only what you see. |
| **0006** What is a tool | A tool is something you open on your work. The view, the draft, the thing that runs and the right to act have different owners and lifetimes. | Page: two views of one caption | **Kept** in [Architecture](../architecture.md#rules): closing never stops, removing never loses work. The details about late replies are useful in [step 8](../plan.md#wave-3-extensions). |
| **0007** Let a plugin extend another editor | An editor publishes a narrow, versioned question, such as "which of these targets?". A plugin answers it. The editor keeps the input, the rules and the undo. | Model: one preference in two editors, 808 combinations | **Dropped** for V1. Adding [an action to a kind](../extensions.md#how-tools-work-together) covers the simple case. Useful when someone wants to change what happens inside another tool's editor. |
| **0008** Compose new controls over existing edits | A new control only translates a gesture into operations the editor already allows. One gesture is one change and one undo. | Model: a light and an audio fade | **Dropped.** Useful when factories can be [drawn by hand](../plan.md#v2). |
| **0009** Check each operation where it will run | Ask whether this operation works here, not whether a version is installed. Think about who else reads the result. | Real: two Git versions and two FFmpeg encoders | **Simplified.** A run [pins what can affect its result](../model.md#rules). Useful for the [first start](../plan.md#wave-5-living-in-it) screen, a second engine and servers. |
| **0010** What should outlive a tool | Three separate choices: keep a result, save how to get another one, and keep doing it automatically | Page, plus the reader tests of 0011 | **Kept.** They are evidence, a factory and an [automation](../factories.md#products-say-when), which is off until you turn it on. |
| **0011** Replace a plugin one responsibility at a time | "Open with", "make default" and "move the work" are different actions. Looking the same doesn't mean knowing the same. | Real: two readers, two languages, two real test runs | **Simplified.** You can [edit your own copy](../extensions.md#changing-flabs-own-tools) of a tool. "Open with" is parked. Useful when two tools can show the same kind. |
| **0012** Contracts can exist without a plugin (accepted) | A shared format can be published, versioned and used without the tool that invented it | Model: two readers of one format, by the same author | **Parked.** An extension [owns its kinds](../extensions.md#new-kinds) for now. Useful when two independent extensions need the same kind. |
| **0013** How communities maintain contracts | Anyone publishes, communities recommend, users decide. Pin exact content. Never give an abandoned name to someone else. | Model: a lock with a content hash | **Parked.** Lab only keeps [exact versions](../extensions.md#sharing). Useful before a public catalogue of extensions. |
| **0014** Connect tools from the work | Opening shows one thing once. Following a selection is your choice, is visible, never starts work and can't form a loop. | Model and page | **Kept** as [pinned or following](../model.md#tools-and-the-model), with [connections drawn as lines](../plan.md#wave-4-the-working-day). Loops are refused. |
| **0015** Reviewed templates and personal choices (agreed) | A team publishes versions of a workspace. Your own choices stay separate and private, and you review each update. | Real: three Git merges | **Parked** until teams share studios |
| **0016** Review the workspace people will actually get | Remember "always 7 days" separately from "whatever the team uses". Before an update, compare the results, including who would receive which data. | Model: three versions of a workspace | **Parked.** One part comes early: what happens to [your copy of a Lab tool](../extensions.md#changing-flabs-own-tools) when Lab changes the original. |
| **0017** Propose one useful improvement to a team | Share one part, such as a case, a tool or a rule, as an ordinary pull request. Build it from the team's version, never from personal history. | Real: two Git histories with the same final diff. The rest is a page. | **Dropped** as a feature, because definitions are already files in Git. The rule about clean branches is useful when Lab [opens pull requests](../plan.md#v3). |
| **0018** What counts as an improvement | Keep the plan, the trials, the judgement and the decision apart. Compare case by case, and don't let the author's new judge approve the author's change. | Real: one skipped test. The rest is a page. | **Kept** for [V2](../plan.md#v2), as [experiments](../model.md#rules) |
| **0019** What may an extension see and do | Authorise an operation, its data and its receivers, not a package. Results derived from private data stay private. A native program can't be limited by a promise in its manifest. | Real: one file read by a child process, and a tiny WebAssembly function. The rest is a page. | **Simplified:** [isolated tools, named commands, trusted engines](../architecture.md#trust). Following derived data everywhere was dropped, because nothing local can enforce it. |
| **0020** Operating several factories after an interruption | Start with what needs you, why, and how current the picture is. The state of the work, the connection, the history and your last action are four different facts. | Real: four crash tests with SQLite. The rest is a page. | **Changed** into [Today](../extensions.md#the-default-view), plus [recording actions before sending them](../model.md#rules). Showing gaps in the history is parked until there are [connectors](../plan.md#v3). |

### Ideas outside the records

| Idea | File | Now |
| --- | --- | --- |
| Four questions for the core: must it work when the extension is missing, is it only a shared format, does it know one domain, would removing it break correctness or only comfort? | `blueprint.md` | Matches [Parts](../architecture.md#parts). A good test for any proposed core feature. |
| Remove every integration and see what is still readable | `examples/atlas` | Became the [recovery screen](../architecture.md#parts) |
| Measure human attention per accepted result, together with defects. Never reward a factory for not asking. | `experiments.md` | Part of [V2](../plan.md#v2) |
| Count one accepted change once, however many runs it took. Include failed attempts in its cost. Show unknown effort as unknown. | `experiments.md` | As above |
| "Would it have started?", "does it work on old cases?" and "does it work live?" are three different tests | `experiments.md` | As above |
| Start wherever the person comes from: a folder opens a conversation, a link to a run opens the run | `workspace-study.md` | Lab opens on [Today](../extensions.md#the-default-view). A link can still open its target. |

## Prototypes

"Reuse" is our judgement. The code was written to test an idea, so expect to rewrite it. Several pages embed the same functions that the tests use.

### Programs

| Prototype | What it was | What it proved | Reuse |
| --- | --- | --- | --- |
| `extension-spike` | A Python host starts a Node connector and mixes its runs with two other sources. All three have a run 42. | Two languages can talk over newline-separated JSON-RPC, and equal IDs stay apart. Not proved: streaming, cancelling, waiting for negotiation. | The message shape, and "three sources, one ID" as a test |
| `resource-spike` | A YAML file maps a plugin's states to `waiting`, `succeeded` and so on | An old board can show a new type. It needed a workaround, because the board looked rows up by connection and ID only. | Unmapped states become `unknown` |
| `runtime-spike` | A host with a SQLite journal, clients that come and go, and a host that gets killed | Work outlives its client. The same request twice gives one job. State and event are saved together. Work inside the killed host is lost and marked interrupted. | The test scenarios. The last result is the reason for a separate runner. |
| `operations-spike` | Two SQLite databases, one for Lab and one for a made-up owner of the work | See [lost replies](#lost-replies-and-double-answers) | The four scenarios, for actions on outside systems |
| `portable-routine` | A routine file is run once in a real worktree, with a fixed function as the worker | The original checkout stays clean, and an independent check can accept or reject. It accepts only one hard-coded schedule. | The flow, now built into Lab's runner |
| `replacement-spike` | A structured reader and a log reader look for the same failed test | See [equal text](#equal-text-different-result) | The counterexamples |
| `contract-spike`, `contract-study` | A format for a note on a video clip, two readers and a lock file | A second program can use a format from its description. Same author, so not independent. | Pinning a file by its SHA-256 |
| `connection-study` | Rules for pinning and following, with loop detection | The rules are consistent. | The loop check: a short search through the existing connections |
| `workspace-updates` | Team versions, personal pins and private links across three versions | See [clean merges](#clean-merges-that-nobody-wanted). The review itself is a model. | "Pinned", "inherited" and "hidden" as three stored states |
| `propose` | Compares two Git histories, and lets you select parts to share | See [private values](#private-values-in-a-clean-diff). The sharing is a model. | The Git comparison, as a test |
| `trust` | A probe of three ways to run a function, and a model of access that is withdrawn | See [child processes](#a-child-process-can-read-its-neighbours). In the model, an approval can be used once and expires when its scope changes. | The expiry rule, for approving commands |
| `experiment` | One real Node test, passed or skipped | See [skipped tests](#a-skipped-test-looks-like-a-pass) | The case itself |
| `handles`, `snap-preference.mjs` | Controls for a light and a fade, and a snapping rule | A control can be added without changing the editor, if the editor already has the operation. | Only for visual editors |
| `atlas/model.mjs` | What still works with any of 128 combinations of seven plugins | Saved text stays readable with none of them. A reference alone can't bring a draft back. | The question, as a test for the recovery screen |
| `git-compatibility.py` | Compares two installed Git versions | See [Git worktrees](#git-relative-worktrees) | As a check when Lab supports a new Git version |
| `*.yaml` | Three plugins and two workspaces | Nothing loads them. The files say they are illustrations. | None. See [gaps](#contradictions-and-gaps). |

### Pages

| Page | What it shows | Worth keeping |
| --- | --- | --- |
| `lab.html` | The first sketch: workbench, factory floor, decisions, experiments | Replaced by Studio |
| `workspace-study.html` | The same case as a studio, an inbox, a process map and a notebook | An inbox hides how evidence was made. A map hides the one blocked item. A notebook shows old results as current, so an edit must mark them outdated. |
| `studio.html` | Two panels, five workspaces and three projects | Swapping a panel without losing the work |
| `tool-study.html` | Two views of one draft, with their own playheads | A saved check keeps the rule it used, even when the live rule changes |
| `interaction-study.html` | One preference in a timeline and in a 3D view, plus a shared terminal | One writer at a time in a terminal. Old rights stay invalid after control returns. |
| `handle-study.html` | Aiming a light and shaping a fade | Always compute a preview from the starting value, or rounding errors add up |
| `environment-study.html` | One saved rule on four kinds of machine | "Not found" and "couldn't look" are different answers |
| `replacement-study.html` | Two runs with the same visible lines | "Find text" and "confirm failure" as different actions |
| `contract-study.html`, `connection-study.html` | A note that follows a moving clip, and a second tool that follows the note | Pause a follower when its input no longer fits. Don't show the old value as current. |
| `workspace-updates.html` | Updating a customised workspace twice | Undo restores a layout, never a permission |
| `propose.html` | Sharing a tool, a case or a rule separately | Often the failing case is the most useful thing to share |
| `experiment.html` | A rule that scores 4 of 4, then 4 of 5 | Changing the judge raises the score to 5 of 5 without improving anything |
| `trust.html` | Withdrawing access before and after something was sent | What was sent can't be called back, and Lab should say so |
| `operations.html` | A morning after 347 finished and 17 failed attempts | Twelve failures had already been retried and four needed one decision. Only three items needed a person. |
| `atlas.html`, `design-map.html` | The removal exercise, and an index of the studies | See `atlas/model.mjs` |

## Technical findings

These ran real programs on Linux. Commands that start with `examples/` run in the earlier repository.

### Git relative worktrees

Git 2.56.1 can link a worktree with relative paths. That sets `extensions.relativeWorktrees` in the **original** repository, and Git 2.47.3 then refuses to open it, even after the worktree is removed.

| How the worktree was made | Extension set | Git 2.47.3 in the original | After removing the worktree |
| --- | --- | --- | --- |
| 2.56.1, defaults | No | Works | Works |
| 2.47.3, `--relative-paths` | No | The option is refused (exit 129) | |
| 2.56.1, `--relative-paths` | Yes | Fails (exit 128) | Fails (exit 128) |
| 2.56.1, `worktree.useRelativePaths=true` | Yes | Fails (exit 128) | Fails (exit 128) |
| 2.56.1, the same setting and `--no-relative-paths` | No | Works | Works |

```sh
python3 -B examples/git-compatibility.py /path/to/older/git /path/to/newer/git
```

Git documents this for [`git worktree`](https://git-scm.com/docs/git-worktree) and in [its settings](https://git-scm.com/docs/git-config.html). It can come from the user's settings, so a tool has to switch it off itself. Lab's runner passes `-c worktree.useRelativePaths=false` and makes the worktree from a private clone, so the format of your repository doesn't change. The test covers two versions and one option. It says nothing about the Git libraries inside editors.

### Private values in a clean diff

Two branches had the same final diff. One was built on personal history, where a private name was added and later removed. Git 2.56.1.

| Looked at | Personal history | Built on the team's version |
| --- | --- | --- |
| Final diff | Same | Same |
| Lines around the change in its commit | Show the private name | Clean |
| `git log -p base..HEAD` | Shows the private name | Clean |

```sh
node examples/propose/git-probe.mjs
```

**Rule:** build a branch for others from their version, and preview everything that would be sent. That includes commit messages, author and history. It doesn't help if the selected value is itself private.

### Clean merges that nobody wanted

[`git merge-file`](https://git-scm.com/docs/git-merge-file) with `-p own base next` and Git 2.56.1, on formatted JSON:

| Case | Git says | Problem |
| --- | --- | --- |
| Both choose a different viewer | Conflict (exit 1) | None. A person decides. |
| You link a redacted extract to your notebook. The team changes that output to the full log. | Clean (exit 0) | Your notebook now receives the full log. Nobody asked for that. |
| You pin 7 days. The team moves from 24 hours to 7 days, then to 30. | Clean, twice | You end at 30 days. The file can't tell "always 7" from "same as the team". |

```sh
node examples/workspace-updates/merge-probe.mjs
```

**Rule:** store that something is pinned, not only its value. After merging settings that move data, check who receives what.

### A skipped test looks like a pass

Node reports a skipped test as a `test:pass` event with a skip flag. A small reporter that ignored the flag gave the same result for a test that ran and one that didn't. A rule on top of it had scored 4 of 4 before this case was added.

```sh
cd examples/experiment
LAB_VARIANT=skip node --test --test-reporter=./observe.mjs receipt.mjs
```

**Rule:** the information has to be kept where the result is first read. No later step can bring it back. In Lab, [skipped or missing counts as unknown](../model.md#rules).

### Equal text, different result

Two real Node test runs printed the same six lines in a compact display. In the first, the receipt test failed. In the second it passed, and only printed the text of an old failure. Both runs exited with 1, because of another test. A structured reader told them apart. A reader of the text can't, however clever it is.

**Rule:** keep structured results and program output apart. Node [separates test events from reporters](https://nodejs.org/docs/latest-v24.x/api/test.html#test-reporters), and reporter output can change. Searching a log is useful for a person, and isn't a check.

### A child process can read its neighbours

A Node 24.24.0 child with an empty environment and its own working folder read a file in the folder next to it. With `--permission` the same read failed with `ERR_ACCESS_DENIED`.

```sh
node examples/trust/probe.mjs
```

**Rule:** a separate process isn't a sandbox. Node's documentation says that its [permission model](https://nodejs.org/api/permissions.html) doesn't protect against malicious code. This is one read on one machine. A WebAssembly function [without imports](https://developer.mozilla.org/en-US/docs/WebAssembly/Reference/JavaScript_interface/Module/imports_static) also worked, but it only compared two numbers.

### A listed feature can fail

FFmpeg 7.1.6 listed two H.264 encoders, `libx264` and `h264_nvenc`. The first encoded a frame. The second exited with 255, because `libcuda.so.1` was missing.

**Rule:** to know if something works on a machine, try the operation itself once. The same holds for engines, models and Git hosts.

### Lost replies and double answers

Four tests with real process exits, against a made-up owner of the work:

| What went wrong | Result | It depends on |
| --- | --- | --- |
| The caller died after the owner saved the job, before the reply arrived | Lab still says "not confirmed". Sending the same request again finds the same job. | The owner remembers the request key |
| The same key came back with different content | Refused, and the original is unchanged | The owner compares the content |
| Two people answered the same question | One answer counts. The other changes nothing. | The owner checks the revision when it writes |
| A crash between saving events and saving the position | Neither is saved. Events that arrive again aren't counted twice. | Both are saved in one transaction, and each event ID includes its source |

```sh
python3 -B -m unittest discover -v -s examples/operations-spike
```

**Rule:** the first three need help from the other system. Without it, the honest answer is `unknown`.

## Contradictions and gaps

| Found | Where | Lesson, and what Lab does |
| --- | --- | --- |
| Personal layouts are copies in one record and separate changes on top in others | 0005, 0015, 0016 | Mark a record as replaced when a later one changes it |
| Panels follow the selection by themselves, and following must be a choice | 0005 and 0006, 0014 | Following is [always your choice](../model.md#tools-and-the-model) |
| A paused connection needs a new one, and an update can pause connections to resume later | 0014, 0016 | Still open. Decide it in [step 8](../plan.md#wave-3-extensions). |
| "One answer wins", but providers may not support it | 0002, 0020 | Promise only what the other system can guarantee |
| The host owns the worker, or the worker is a separate process that is found again | 0002, 0004 | This decides whether work survives a crash. Settled by a test: [the runner](../stack.md#runners). |
| No new plugin kinds are needed, but "format", "forge" and "executor" plugins appear | 0004, 0006, 0017, 0018 | Four kinds, named after what they do |
| One process per connection, but versions differ per workspace | 0001, 0009 | Two workspaces with different versions of one connector were never thought through. Lab has one set of definitions. |
| Work can start in any folder, but a job needs Git | 0004, 0020 | Settled in the final review: ask anything anywhere, but a change needs a commit to start from |
| Four, five or six workspaces | `workspaces.md`, 0005, `workspace-study.md` | Choose one and use it |
| Three layout formats. `kind` meant a packaging style, a type of data and a type of resource. | The YAML samples, `studio.html` | One format that something actually loads. Samples that nothing reads drift apart. |
| The sample plugins had no entry point, commands or network access, and no version of Lab they work with | The YAML samples | Write the first real extension before the format |
| "Factory" meant a workspace, a plugin kind, a place to run and a product | Throughout | One word, one meaning |

**What was missing**

- **The engine.** The OpenCode API was called experimental, with the advice to pin a version, but no version was named and no session was tried. The Agent Client Protocol wasn't mentioned at all. Lab now uses it.
- **Other people.** Plugins came first in the principles, but no other author tested one. The same person wrote both sides of every "independent" test.
- **A real screen.** No browser tests, no accessibility checks, and no measurements of speed with large diffs or long conversations.
- **An order.** More than ten records ended with their own "first proof". Nobody could tell which came first.
- **The licence.** It's still [to be decided](../plan.md#to-decide-before-publishing).

**In short:** test the riskiest thing first, with the real program. Build one of something before writing rules for many. A passing test of your own model proves little.

## What to pick up, and when

| Step in the [plan](../plan.md) | From here |
| --- | --- |
| 1. Core | Protect the local API: listen only on this machine, check the `Host` and `Origin` of each request, and identify the client (0002). A web page in the same browser can send requests to a local port. Now in [Trust](../architecture.md#trust). |
| 8. Working together | Refuse loops. Ignore replies that belong to an earlier selection. Pause a follower that can't show its input. (0006, 0014) |
| 9. Named commands | An approval belongs to exact content and expires when that changes. Withdrawing access and giving it again doesn't bring an old approval back. (0019) |
| 12. Tools workspace | Remember which settings of your copy you chose yourself, so a later update of the original can be offered (0016) |
| 16. Today | Group by the decision that is needed, not by failure. Leave out failures that a retry solved. (0020) |
| 20. First start | Try each needed program once and explain what doesn't work. Everything else stays usable. (0009) |
| V2 | Keep some cases that the author of a change hasn't seen. Judge both sides with the old and the new judge. Count skipped as unknown. Measure human attention. (0018, `experiments.md`) |
| V3 | Say how current each source is and where history is missing. Remember that opening a pull request can start other automations. Build branches from the shared version. (0017, 0020) |
| Later | Formats shared by independent extensions, team versions of studios, and honest labels on imported factories (0004, 0012, 0013, 0015, 0016) |
