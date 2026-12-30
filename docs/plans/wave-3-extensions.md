# Wave 3: extensions

The heart of V1. Read [Extending Flab](../extensions.md) and decisions [0014](../decisions/0014-isolated-tools.md) to [0017](../decisions/0017-tools-communicate-through-flab.md) first, and [What other tools do](../research/precedents.md) for how others solved the same problems.

**One file describes an extension:** `extension.yaml`, also for Flab's own tools. This was the proposal. [Extending Flab](../extensions.md#extensionyaml) has the fields as they are now:

```yaml
# tools/pods/extension.yaml
kind: tool
title: Pods
inputs: { product: flab/product }       # what it follows or is pinned to
selects: { pod: k8s/pod }               # what others can follow
reads: [flab/product]
commands:
  pods: kubectl get pods -n {namespace} -o json
  restart: kubectl delete pod {name} -n {namespace}
kinds:
  k8s/pod:
    title: Pod
    row: [name, status, restarts]       # how lists show it
    page: pods                          # the tool that shows one in full
actions:
  k8s/pod.restart:
    title: Restart
    run: restart
    confirm: true                       # always asks a person
events: [k8s/pod.restarted]
```

## Step 7. Loading

**Result:** Flab finds tools in your Flab repository and reloads them as you save.

| Part | What |
| --- | --- |
| Finding | `tools/*/extension.yaml` in the Flab repository, plus the tools that come with Flab |
| Checking | `flab check` explains mistakes in extensions as it does for factories: line, problem, suggestion. One reader for all of Flab's YAML. |
| Building | Flab turns `main.ts` into a page. No `npm install` for a simple tool. |
| Reloading | Saving a file reloads only that tool. Its stored data and what it follows stay. |
| Failing | An error in a tool's code shows in its panel, with the file and line |

**Done.** See decisions [35](../decisions/0035-one-file-for-a-tool.md), [36](../decisions/0035-one-file-for-a-tool.md#flab-builds-a-tool-with-rolldown-in-a-process-of-its-own) and [37](../decisions/0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them), and [experiment 17](../experiments/0017-building-typescript-in-rust.md). [Your first tool](../extensions.md#your-first-tool) says how to make one.

**What it leaves for later:**

- An editor doesn't find the types of `@forkline/flab-tool` in a Flab repository, and Flab doesn't check types. So a wrong option of a block stays silent. An agent that makes a tool gets the source of the library since step 12, but nothing checks the types for it either.

**Done when:** you create two files by hand, and the tool appears without restarting anything.

## Step 8. Working together

**Result:** selection, shared data, actions and events between tools that don't know each other.

| Way | To build |
| --- | --- |
| Selection | Exists between two tools. Add: choosing what to follow, pinning, and refusing circles. |
| Shared data | Records of an extension's own kinds, stored by the core, with who wrote them and a revision. A write that is based on an old revision is refused. |
| Actions | A registry by kind. The shell shows an action wherever that kind appears. Flab records it before sending, and the result can be `unknown`. |
| Events | Published to the core's stream, stored, and delivered to tools that asked for them |
| Kinds | A row for lists and a page. A kind that Flab doesn't know shows its name, its id and a plain table. |

**Tests:** two tools by "different authors" that work together without naming each other; removing one leaves a placeholder and all data; an action that a tool didn't declare is refused.

**Built on 23 December 2026.** [New kinds](../extensions.md#new-kinds) and [How tools work together](../extensions.md#how-tools-work-together) say how to use it. The decisions are [0017](../decisions/0017-tools-communicate-through-flab.md#a-tool-adds-kinds-actions-and-events-under-a-name-with-an-owner), [0003](../decisions/0003-definitions-and-records.md#shared-things-are-files-that-only-grow) and [0003](../decisions/0003-definitions-and-records.md#a-journal-before-anything-happens), and [experiment 19](../experiments/0019-tools-together.md) has the times.

**Not built:** the history of a shared thing isn't shown yet, nothing can be deleted for good, and sample data can't be changed. An action that is running can't be stopped, and what it prints isn't kept.

What later steps need to know:

| Step | |
| --- | --- |
| 9, commands | Connected. `perform` in `crates/flab-core/src/actions.rs` is the one place where an action becomes a command. `act` in `tool-commands.svelte.ts` shows the question and asks again. |
| 10, panels | `from` can be a kind that a tool adds. Its things come from `GET /api/records/<owner>/<kind>`, and `row` and `title` from the list of tools. A panel gets actions and `⋯` like any tool. |
| 11, agents | The core refuses an agent that wants an action or writes something. `confirm` needs a question that waits without a page. The journal can hold that question, because it is written before anything happens. |
| 12, Tools workspace | The list of shared things is there. A page for the history of one thing and of the actions is missing. Both can be read: `GET /api/records/<owner>/<kind>/<id>/history` and `GET /api/actions`. |
| 15, notes | Can be records of a kind, but Flab's own kinds can't be written by tools. Decide who owns it. |
| 18, layouts | What each input follows is in `board.svelte.ts`, by the number of a slot, and is gone when the page closes. A saved layout needs a name for each slot. It has to refuse circles too: use `follow`, which does. |

## Step 9. Named commands

**Result:** `flab.run("pods", { namespace })`, with your approval.

- You see the command, the folder it runs in and the tool that asks. You approve it once.
- **Values are separate arguments.** Flab never puts them into a shell line. A command that needs a shell uses a script in the tool's folder.
- An approval is tied to the command's text and the content of any script in the folder that it names. A change asks again, and shows the difference.
- Approvals are private to your computer, and aren't stored in Git.
- Commands have a time limit and a size limit for their output, can be cancelled, and end when their tool closes. Flab stops only the process it started. See [0008](../decisions/0008-one-runner-per-run.md#flab-stops-only-what-it-started).

**Tests:** values with spaces, quotes, `;` and leading dashes; a changed script; a command that never ends; endless output.

**Built on 23 December 2026.** How to use it is in [Extending Flab](../extensions.md#a-tool-that-runs-commands). The decisions are [0016](../decisions/0016-named-commands.md#a-command-is-a-list-of-words), [0016](../decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) and [0016](../decisions/0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits), and [experiment 20](../experiments/0020-ending-a-command-with-its-request.md) measures how soon a command ends.

**Different from the plan:** a command doesn't run in the tool's folder, but in a new one with only the files that you allowed. Otherwise a script could use a neighbour that nobody saw.

What later steps need to know:

| Step | |
| --- | --- |
| 8, actions | Connected. An action goes through `Tools::run` too, in the name of the tool that has the command. |
| 10, panels | A panel is a tool too, so `commands` in its file works the same way. Its page gets text, and has to read the JSON itself. A failed command has a `reason` for the block's error. |
| 11, agents | An agent never allows a command. If it may run one that a person allowed, `may_change` in `run` has to make room for that, and a question has to wait somewhere without a page. |
| 12, Tools workspace | Lines while a command runs, for Logs, need another answer than one JSON at the end. Showing what was allowed, when and by whom is possible: `approvals/<tool>.json` has it. A tool that an agent wrote asks for its commands like any other. |

## Step 10. Panels

**Result:** a tool in one YAML file, without code.

**Settle first: the query.** Proposed, and nothing more than this:

| Field | Meaning |
| --- | --- |
| `from` | A kind, or a named command that prints JSON |
| `where` | Field and value, or a list of values. Combined with "and". |
| `since` | `7d`, `24h` |
| `group` | One field, or one field per day or week |
| `measure` | `count`, or `sum`, `average`, `min` or `max` of a field |
| `sort`, `limit` | |
| `show` | A block, with a few options of its own |

- The core answers queries on Flab's own kinds. Results of commands are filtered in the page.
- A value that is missing counts as unknown and is shown as such, for instance "$3.05, and 2 runs with unknown cost".
- `from`, `where` and `group` can use an input, so that a panel follows a selection.

**Done when:** "Cost by factory" and "Pods" exist as panels, and `flab check` explains a wrong field name.

**Built on 24 December 2026.** [A panel](../extensions.md#a-panel) says how to write one. [0015](../decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields) has the rules, and [experiment 21](../experiments/0021-what-a-panel-costs.md) measures them.

**Different from the plan:** `group` can't use an input, because an input points at a thing and never names a field. `measure` always says what it does with a field, as in `{ sum: cost }`.

What later steps need to know:

| Step | |
| --- | --- |
| 11, agents | `Core::query` answers for everything that Flab keeps, so an operation needs nothing new. |
| 12, form | `read_panel` in `crates/flab-factory/src/query.rs` has every field, option and message, and `fields_of` the fields of each kind. For a preview without a file, the page can call `answer` on what a command printed, and `POST /api/query` for the rest. |
| 12, turn into code | `panel` of `@forkline/flab-tool/panel` takes what is in the file, so a `main.ts` with that one call is the same panel. For a command it also needs `values`, the names of the inputs that the command uses. For the rest, `extension.yaml` then needs `reads`. |
| 14 and later, new kinds of Flab | A new field needs a row in `query.rs` of `flab-factory` and its value in `query/sources.rs` of `flab-core`. |
| 18, layouts | A panel stores nothing. What it follows is stored as for any tool. |

**Not built:** a second group, "not", and a command that runs again by itself or after an action.

## Step 11. Operations for agents

**Built on 23 December 2026:** who asked is recorded ([0027](../decisions/0027-signing-in-a-page.md#who-asked)), and an agent in a run can read its own run over MCP ([0031](../decisions/0031-operations-for-agents.md)).

| Part | State |
| --- | --- |
| `flab mcp`, over stdin and stdout, for engines that Flab starts | Done, with `read_run` and `read_evidence` |
| A key for each turn, and a record of what the agent did | Done |
| Works without `flab serve`, and in a loaded session | Done, tested with the real OpenCode |
| Notes | With [step 15](wave-4-the-working-day.md), when they exist |
| Actions of extensions, and `confirm` that waits for a person | After steps 8 and 9 |
| A conversation outside a run | With step 13. It needs a key that isn't tied to a run. |
| A factory that grants more | Open, until a factory needs it |

**Tests still to come, with actions:** a waiting approval survives a restart; an action that the factory didn't grant isn't in the list.

**Try:** whether real models find the operations. OpenCode hides them behind its tool `execute` ([experiment 14](../experiments/0014-lab-as-an-mcp-server.md)).

## Step 12. Tools workspace

**Result:** make, change and undo tools without leaving Flab.

**The first part is built,** on 24 December 2026: everything by hand. That is the form, undo, "Turn into code", your own copy, and the histories of tools and shared things with the journal. See decisions [0015](../decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first) to [0015](../decisions/0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original) and [experiment 22](../experiments/0022-changing-tools-by-hand.md).

**The second part is built,** on the same day: asking an agent, its guide, "point and change" and the three tools below, which are in [`examples/tools`](../../examples/tools). See decisions [0015](../decisions/0015-three-ways-to-make-a-tool.md#asking-an-agent-for-a-tool-is-a-run) to [0032](../decisions/0032-work-items-in-files.md#what-a-tool-may-do) and [experiment 23](../experiments/0023-asking-an-agent-for-a-tool.md). **Not tried yet: how good the tools of a real model are.**

**What later steps need to know:**

- **Only a signed-in page can ask for a tool, preview it and keep it.** `POST /api/tool-requests` starts the run, and `POST /api/tools/{name}/edit` with `take` keeps what it made. If an agent should ask another one for a tool, that needs a decision of its own.
- **The run of a tool has no product and no work item.** Its `origin.json` has `tool` instead. Whatever counts or lists runs by product has to expect that.
- **The factory for tools is in the code,** in `crates/flab-core/src/tools/asks.rs`, not in the Flab repository. So nobody can change it yet, except its engine and model with `tool_maker` in `settings.json`.
- **`asked/<id>/` in the data folder stays,** because the run can go on from it. Whatever cleans up old runs has to take it along.
- **The guide is `crates/flab-core/src/tools/guide.md`.** Flab fills in the lists from `flab_factory::choices()` and the three tools from `examples/tools`. A new block or a new call of the library needs a line there.
- **Requests for tools are in `ui/tests/requests`,** with a program that judges the answers. `pnpm ask-a-model` in `ui/` asks a real model, and only with `--start`.
- **To give the keyboard to a tool, use `frame.contentWindow.focus()`,** never `frame.focus()`. After the second one, Flab refuses the actions of all other tools.
- **An input that found nothing to follow starts to follow** as soon as a tool opens that selects something of its kind. One that a person pinned stays.
- **A command that follows works only in code,** not in a panel or an action, and a page can have two at once.
- **The pages of the workspace have addresses,** such as `#tools/ask`, `#tools/change/pods`, `#tools/edit/pods`, `#tools/history/pods` and `#tools/journal`. `#tools/ask/<run>` is what an agent makes.
- **A copy on a second computer doesn't take the place of the original.** There is no button for that yet.
- **"Tools" isn't in the navigation on a phone.** It's in the commands there.

| Part | What |
| --- | --- |
| Your tools | A list with where each comes from and what it may do |
| Form | One field per part of the panel file, with a live preview |
| Ask an agent | It edits the same files in a working copy. The preview updates. You keep or discard. |
| Point and change | Choose part of a tool and say what should change |
| Undo | Every accepted change is a commit in your Flab repository |
| Turn into code | Writes `main.ts` that gives the same result as the YAML |
| Your own copy | Editing one of Flab's tools copies it. "Back to the original" removes your copy, after asking. |

**The guide for agents** is part of this step: one short document with the library, the blocks and three complete tools. It decides how good generated tools are, so test it with real requests and keep those requests as tests.

**Done when:** the form and an agent produce the same file for the same panel, and **Pods, Logs and the incident timeline** work without a change in Flab:

| Tool | Uses |
| --- | --- |
| Pods | A named command, a new kind, an action |
| Logs | Follows the selected pod, and shows lines as they arrive |
| Incident timeline | Keeps its own data, listens to events from both, and can turn an entry into a work item |
