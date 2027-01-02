# Extending Flab

**Status:** agreed on 23 December 2026. Names may still change.

What shows and changes your work in Flab is a tool, and every tool can be replaced by one of yours. The frame around them belongs to Flab: signing in, the arrangement, the questions that need your answer, and the field where you write to an engine.

## Three ways to make a tool

| Way | What you do | What it writes |
| --- | --- | --- |
| **Form** | Choose the data, how to group it and how to show it, with a live preview | One YAML file |
| **Agent** | Say what you're missing | The same YAML file, or code when that isn't enough |
| **Code** | Write a small web page | TypeScript |

All three work on the same files, so you can go on with one where you stopped with another. When a panel outgrows [its form](#with-the-form), Flab turns it into code that you can edit.

You can also write [the YAML file](#a-panel) and [the code](#your-first-tool) yourself, or [ask an agent](#ask-an-agent).

## Your first tool

Open Flab, and make a folder `tools/run-title` in your Flab repository with two files. You need no Node and no `npm install`.

```yaml
# tools/run-title/extension.yaml
kind: tool
title: Run title
inputs: { run: flab/run }
```

```ts
// tools/run-title/main.ts
import { connect, format } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const line = document.createElement('p')
document.body.append(line)

flab.watch('run', async (ref, view) => {
  if (!ref) {
    line.textContent = 'Select a run.'
    return
  }
  const run = await view.read(ref)
  line.textContent = `${run.title}, started ${format(run.created, { format: 'time' })}`
})
```

Press Ctrl+K and choose "Open Run title". It follows the run that you select in the list. Change a file and save it, and the panel shows the new version.

- **A mistake shows in the panel** with its file and line, and the last version that worked stays. `flab check` says the same in a terminal, and is good before a commit.
- **An error while it runs** shows there too, with the line of your own file.
- **The Tools workspace lists your tools**, where each one is, and what it may read and do.

[The library](../ui/README.md#what-a-tool-can-do) and [the blocks](blocks.md) say what else a tool can do.

### extension.yaml

| Field | Meaning |
| --- | --- |
| `kind` | `tool`. Needed. |
| `title` | What you see in Flab. Needed. One line, at most 60 characters. |
| `wide` | `true` if it needs room, such as a board. Without it, a tool with `selects` that follows no other tool is as narrow as a list. A panel with a `board` is wide without saying so, and `wide: false` takes that away. See [0099](decisions/0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets). |
| `inputs` | What it follows or is pinned to. Each has a name, which the code uses, and a kind. |
| `selects` | What other tools can follow, in the same way |
| `talks` | The input with the conversation that it shows, such as `talks: conversation`. Then Flab puts the field, the questions of the agents and "Stop" below it. A panel can't have it. Another tool's input for a `flab/conversation` can follow the conversation that a person talks in there, as **Agents** does. See [0057](decisions/0057-the-field-is-flabs.md). |
| `reads` | The kinds it may read, besides those in `inputs` and `writes`: `flab/run`, `flab/evidence`, `flab/product`, `flab/work`, `flab/conversation`, `flab/ticket`, `flab/day` ([the daily file](#the-daily-file)), `flab/factory`, `flab/note` ([notes of products](#notes-of-products)), `flab/stage` (only to point at, not to read), and those that tools add. Evidence of a conversation needs both `flab/evidence` and `flab/conversation`. |
| `writes` | The kinds it may create, change and remove. Never Flab's own. |
| `requests` | What it may ask for: `flab/run.answer`, `flab/run.cancel`, `flab/run.resume`, `flab/run.start`, `flab/branch.check` (opens Flab’s form to [check a pull request here](decisions/0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item); only you can start it there), `flab/work.create`, `flab/work.change`, `flab/work.close`, `flab/work.reopen`, `flab/work.link`, `flab/work.attach` (which [notes of products](#notes-of-products) are put on it), `flab/work.notes` and `flab/conversation.start` (each opens a form of Flab’s for a work item), `flab/factory.draft`, `flab/factory.save`, `flab/note.edit` (opens Flab's form for a [note of a product](#notes-of-products), with the id `+<product>` for a new one, which `values` can begin with a `title`, `text`, `question`, `options`, `answer` and `from`; only you can commit there), `flab/note.confirm` (says that a note is still right, and commits that), `flab/panel.make` (opens the form for a new panel with a `query` and a `show` in JSON, of runs, work items or products), `flab/conversation.comment` (puts a comment that the person wrote in your tool at the field, [see below](#comments-at-the-field)), `flab/conversation.back` and `flab/conversation.aside` ([going back and going on aside](#going-back-and-going-on-aside)), `flab/conversation.stop_agent` (stops one agent of a conversation and those that it started, named in `values` as `agent`; Flab asks you first unless it is sure of your press), `flab/conversation.draft`, and the actions that tools add. The last of Flab’s own puts a text into the empty field of an open conversation, or takes the place of the text that the tool put there before, if nobody changed it. Flab says which tool it is from until it is sent or emptied, and nothing sends it: only you can. |
| `kinds`, `actions` | What it adds to Flab. See [New kinds](#new-kinds). |
| `events`, `listens` | What it may publish, and what it wants to hear |
| `commands` | What it may run on your computer. See [below](#a-tool-that-runs-commands). |
| `query`, `show` | Instead of code. See [A panel](#a-panel). |

**A tool has at most 20 `inputs` and 20 `selects`,** and at most 50 of anything else that it lists. `flab check` says so. The page keeps what a tool reads for each input, and a person has to be able to read what a tool may do.

- **What isn't in the file is refused.** A tool can read what it follows and what it saves without saying so in `reads`. Flab still shows you that it does. See [0017](decisions/0017-tools-communicate-through-flab.md#a-tool-may-read-what-it-follows-and-what-it-saves).
- **What somebody presses in your tool happens at once,** and Flab says in its own words what it did. What asks first: cancelling a run, an answer to a run with a `message`, and an address on a server that this tool hasn't opened before. Without a press, the answer is `refused`. Flab names a run, a factory or a product as it knows it, and refuses one that it doesn't know. See [0014](decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens).
- The folder is the tool's name, with letters, digits, `-` and `_`. What a tool stored belongs to that name. See [0035](decisions/0035-one-file-for-a-tool.md) for two tools with one name.

### What Flab reads

- **Your files as they are now**, committed or not. A factory is different: a run uses it from a commit. See [0035](decisions/0035-one-file-for-a-tool.md#flab-reads-tools-as-you-save-them).
- **Only the tool's own folder.** `main.ts` can import other files in it (`.ts`, `.js`, `.css`, `.json`, images and fonts) and [`@forkline/flab-tool`](#what-the-library-has). Anything outside, hidden files, and links that lead out are refused.
- **Flab doesn't check types.** It removes them. An editor knows the types of `@forkline/flab-tool` only if you tell it where the library is.
- **A package, such as `svelte`, is a mistake** that explains [`dist/`](#a-tool-with-a-framework). A `.css` file becomes a style of the page, and an image, `.json` or `.md` becomes part of it.
- **A build has limits:** 10 seconds, 1 GB of memory, 500 files, 5 MB of source and 10 MB of result. A `dist/` that you built may have 1,000 files and 50 MB. `node_modules` and hidden files aren't looked at, and a tool with more than 2,000 other files isn't loaded.

See [0035](decisions/0035-one-file-for-a-tool.md) for why Flab builds this way.

### What the library has

`@forkline/flab-tool` has `connect`, the blocks and `format`. Flab's own tools use these parts of it too, and yours can:

| `@forkline/flab-tool/…` | What it has |
| --- | --- |
| `base.css` | The look of text, buttons, labels and the focus ring |
| `answer` | `answerCode`, which draws the [blocks in an answer](blocks-in-answers.md) |
| `syntax` | `languageOf` a name, `languageOfFile` a path, and the `pieces` of code that have a colour. `colours` is for the lines of a change |
| `code` | `addCodeStyle`, with the colours of the theme for them, `kindClass` for one piece, and `colouredLine` |
| `parse-diff` | `parseDiff`, the files and lines of a patch |
| `writing` | `writing`, which keeps [what somebody writes](#comments-at-the-field) until it is sent |
| `visibly` | `visibly`, which shows characters that would hide or reorder a text, and `untitled` |
| `panel` | `panel`, a whole panel from what its `extension.yaml` would say |
| `theme`, `protocol` | What `connect` does by itself: the theme on the page, and the messages between a tool and Flab |

### From a save to the page

While a page is open, Flab compares the size, the time and the place of each tool's files ten times a second. Without a page it does nothing. Asking for the list of tools looks first, too.

1. Something is different. Flab waits until nothing has changed for a moment, so it never reads half of a save.
2. It builds the tool. If the files changed meanwhile, it starts again.
3. If that worked, the result gets its place in one step, and every page puts it into the open panels. Only that tool is loaded again, in every page that has it.
4. If it didn't work, Flab waits a little longer and looks once more before it says so. The last version that worked stays open, and the panel shows the mistake with its file and line.

- **What stays when a tool is loaded again:** its place on the page, what it follows or is pinned to, what it selected, and what it stored. What it only had in memory is gone.
- **The last version that worked is in Flab's data folder,** with its `extension.yaml`. So it's also there after a restart, and Flab doesn't build everything each time it starts. After an update of Flab, all tools are built again.
- **If the folder is gone while the tool is open,** the panel says so and keeps its place. When the folder comes back, so does the tool. What the tool stored is never deleted.
- **An error in the running code** is reported by the tool's page. The shell shows it as plain text, and the core finds the line of your source with the source map. The tool goes on.
- **A tool whose name can't be used isn't announced.** The page looks for that when you come back to it, or press "Look again".

### A tool with a framework

Build it yourself, into `dist/` next to `extension.yaml`, with an `index.html`. Leave out `main.ts`, and Flab serves what is in `dist/` and loads the tool again after each build. Addresses in the page have to be relative: with Vite that is `base: './'`. Flab never runs your build or anything else from the folder.

## A panel

A tool without code: a question, and how to show the answer. Make a folder with one file in it.

```yaml
# tools/cost/extension.yaml
kind: tool
title: Cost by factory
inputs: { product: flab/product }
query:
  from: flab/run
  where: { product: "{product}" }
  group: factory
  measure: { sum: cost }
show: bars
```

It shows what the runs of each factory cost, for the product that you select. When a run gets further, it updates by itself.

**Repositories.** Tickets, work items, conversations, runs and agents have the fact `repository`, a list of addresses such as `github.com/acme/shop`. `where: { repository: github.com/acme/shop }` takes every way of writing it, and capital letters don't count. A tool with code takes `inputs: { repository: flab/repository }`: the `id` of what it gets is the address, and `isIn(thing, id)` says whether a thing is there. It gets the one that is chosen, and can't list the others. A connector gives `repository` for an agent with the host, or not at all.

**What starts by itself.** A tool with `reads: [flab/automation]` lists where it is read, each with its `automations`: your own, those of connections and the declared ones ([the types](../ui/tool/src/model.ts)). Listing it has Flab ask those connections. A tool that isn't Flab's gets no address, reason or note.

**`query` is the question.** Only `from` is needed.

| Field | Meaning | Example |
| --- | --- | --- |
| `from` | A kind, such as `flab/run`, `flab/conversation`, `flab/work`, `flab/product`, `flab/ticket` or one that a tool adds. Or one of this tool's `commands`. | `flab/run` |
| `where` | Which ones: a value for each field, or a list of values | `{ state: [failed, unknown] }` |
| `since` | How far back: hours, days or weeks. Not for commands. | `7d` |
| `group` | One row for each value of a field, or for each day or week | `factory`, `{ started: day }` |
| `measure` | `count`, or `sum`, `average`, `min` or `max` of a field | `{ sum: cost }` |
| `sort` | A field. With `-` in front, the largest comes first. | `-started` |
| `limit` | How many rows. 100 if you don't say, and at most 1,000. | `10` |

**`show` is the block:** `bars`, `line`, `table`, `list`, `board` or `number`. Each can have a few options:

| Block | Needs | Options |
| --- | --- | --- |
| `bars` | `group` | `format`, `currency`, `limit` (the value of a full bar) |
| `line` | `group` by day or week | `format`, `currency`, `limit` |
| `number` | `measure`, and no `group` | `format`, `currency` |
| `table` | | `columns`, such as `[title, { field: cost, format: money }]` |
| `list` | | `title`, `note` and `state` are fields. `format` and `currency` are for `note`, and `tones` gives a state its colour. |
| `board` | no `group` or `measure` | `columns` is one field, and each of its values gets a column, or [lines of your own](#columns-of-your-own). `order` names the columns of a field that are always there: `[open, closed]`. The rest is as for `list`. |

`empty` works for all of them. It is the text when there is nothing. The `note` of a list or board can also be several fields, each with its own format: `[author, { field: opened, format: age }]`. What isn't known is left out of the line.

**A time is asked for by its age** in `where`: `{ last_at: { older_than: 30d } }`, with the units of `since`. An unknown time never matches, and the panel changes as time passes.

- **A wrong name is explained,** in the panel and by `flab check`: "A `flab/run` has no field `factroy`. Did you mean `factory`?" [Fields of Flab's kinds](#fields-of-flabs-kinds) lists them.
- **What isn't known is never 0.** The panel says "$3.05, and 2 runs with unknown cost".
- **There is no scripting.** If you need a calculation or your own interaction, use [code](#your-first-tool). `view.query` asks the same questions there.
- **A panel is a tool like any other.** `⋯`, actions, following and `selects` work the same way.

### A panel with a command

`from` can be a command that prints JSON: a list of objects, or an object with one list in it.

```yaml
# tools/pods/extension.yaml
kind: tool
title: Pods
inputs: { product: flab/product }
selects: { pod: k8s/pod }
commands:
  pods: kubectl get pods --namespace={product} -o json
query: { from: pods, sort: metadata.name }
show:
  list:
    title: metadata.name
    state: status.phase
    id: metadata.name
```

- **`{product}` in the command is the input with that name.** Until something is selected, the panel says so and nothing runs. If you have only one product, it's always selected.
- **You allow it once,** as [any tool](#what-you-allow), and not again when the file changes.
- **It runs when the panel opens, when you select another product, and when you press "Run again".** Never by itself. The panel says how old its rows are.
- **`id` is the field with the id of what a row stands for.** With it and `selects`, you can select a pod, and other tools follow.
- **A field can be a path,** such as `spec.containers.0.image`. Nobody can check those in the file, so the panel says if no row has one.

See [The rules of a query](#the-rules-of-a-query) for days and weeks, unknown values and all other rules.

### A board

Your work items in columns, by their state:

```yaml
# tools/work/extension.yaml
kind: tool
title: My work
inputs: { product: flab/product }
selects: { work: flab/work }
query:
  from: flab/work
  where: { product: "{product}" }
show:
  board: { columns: state, note: next_step }
```

- **Flab knows the states of runs and work items,** and in which order they come. For anything else, say it with `order`.
- **No card gets lost.** A value that isn't in `order` gets a column at the end, and a missing one is "unknown".
- **A board counts up to 1,000 things,** and not 100 like the others. It draws the first 100 of each column. If there are more than it counts, it says so below.
- **Next to a column with cards, an empty one takes only the room of its name,** so that the cards are in sight.
- **In a narrow place you see one column,** with the names and counts of all of them above it.

#### Columns of your own

Instead of one field, `columns` can be lines that say which card is where:

```yaml
show:
  board:
    columns:
      - { title: New, where: { answered: no } }
      - { title: Close?, where: { last_from: [you, team], last_at: { older_than: 30d } } }
      - { title: Answer them, where: { last_from: outside } }
      - { title: Everything else }
    note: [container, author, { field: unanswered_since, format: age }]
```

- **The first line that fits counts.** `where` means what it means in `query`, but can't follow an input.
- **Lines with the same title are one column,** which is how to say "or".
- **A line without `where` takes the rest.** Without one, the rest is in "Other".
- **In a block,** `columns` takes the same list.

There is no "not" and no calculation. For more, use the block with [code](blocks.md), as the example [`tickets`](../examples/tools/tickets) does.

### The rules of a query

A query has no expressions, no scripts, no joins, no "not" and no second group. Whoever needs those writes code. See [0015](decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields) for why it is this small.

**Two kinds of panel.** With `group` or `measure`, a row is a result. Without them, it is a thing. `table` and `list` show either.

**A panel is built like any tool.** Flab makes a page from its file and the library, so versions, frames, reloading and removing work as they do for code. Its `main.ts` would be one call, `panel({ … })`, with what is in the file. A tool has either `query` or `main.ts`. In a panel, `from` says what it reads, and the fields that only code can use are a mistake.

#### Fields of Flab's kinds

Flab's own kinds have a fixed list of fields, in `crates/flab-factory/src/query.rs`. The core answers with these, and `flab check` compares with them, so it can say which field was probably meant. The list also says what a field holds. So `sum: title` is a mistake, and `seconds` is written as "14 min" without anyone asking for that.

| Kind | Fields |
| --- | --- |
| `flab/run` | `id`, `title`, `state`, `product`, `factory`, `factory_version`, `work`, `started`, `ended`, `cost`, `currency`, `tokens`, `seconds`, `branch`, `branch_commit`, `of`, `of_commit`, `checked_here` |
| `flab/work` | `id`, `title`, `state`, `product`, `next_step`, `waiting_for`, `look_again`, `created`, `changed` |
| `flab/product` | `id`, `title`, `factory`, `factory_version`, `runs` |
| `flab/conversation` | `id`, `title`, `state`, `product`, `engine`, `model`, `started`, `changed`, `answered` (when the latest turn ended with an answer), `files` (how many it edited), `held` (`yes` if a message of yours can't be sent), `work`, `turns`, `tokens`, `cost`, `currency` |
| `flab/ticket` | See [In a tool](#in-a-tool) |

- **`state` of a run is the word in the run list**: `queued`, `running`, `waiting`, `unknown`, `succeeded`, `failed` or `cancelled`. In the API these are two fields, `state` and `result`. In a panel, nobody wants a bar called "finished".
- **`factory` is the name without the commit.** Otherwise each change of a factory would be a bar of its own. `factory_version` has both.
- **`of` is the pull request or branch from elsewhere that a run checks**, `of_commit` its commit, and `checked_here` what all checks of the product say about that commit: `passed`, `failed` or `unknown`.
- **Evidence can't be listed,** so it can't be asked for.
- **Kinds that tools add, and what a command prints, have any fields.** Nobody can check those in the file. So the answer names each field that no row has, and the panel says so: "No row has a field `statsu`". A field is a name or a path, such as `metadata.name` or `spec.containers.0.image`. A shared thing also has `id`, `created` and `changed`, unless its data has a field with that name.

#### Who answers

**The core answers for everything that Flab keeps**: its own kinds and those that tools add. 5,000 runs stay where they are, and the page gets ten bars.

**The page answers for what a command prints.** It already has the output, and can ask again without running the command again: when a selection only changes `where`, and while somebody fills in the form.

So the rules exist twice, in `crates/flab-core/src/query.rs` and `ui/tool/src/query.ts`. One file of cases holds both to the same answers, `crates/flab-core/tests/query-cases.json`, and the tests of both sides run all of it. A change of the rules needs both languages, and a case in the file. The rules are chosen so that two languages can agree:

- **Comparing:** a text equals the same text, a number equals the same number (`0` and `0.0`), and yes or no is `true` or `false`. A list or an object isn't one value, so it's unknown.
- **Order:** numbers, then times, then texts, and unknown last in both directions. Texts are compared without looking at capital letters from A to Z, and then letter by letter. What is equal keeps its order.
- **A name is only a field if the row has it.** `constructor` and `__proto__` mean nothing special.
- **Output of a command** is a JSON list of objects, or an object with exactly one list in it. That is what `kubectl` prints. Anything else is a mistake that the panel explains.

#### What isn't known

A missing value is unknown, and never 0. A measure leaves it out and says how many it left out. If nothing is known, the result is unknown.

- **While a turn of a run is going on or was cut short,** more was used than the engine has said. Its cost, tokens and time are unknown until they are complete. A sum never contains a number that Flab knows to be too low.
- **A run without an engine costs 0.** That is known.
- **A text with digits is a text.** `sum` doesn't read numbers out of it.
- **Amounts in two currencies can't be added up,** so there is no result, only a sentence that says so. `where: { currency: EUR }` chooses one.
- **Without a group's value**, such as runs without a product, there is a group called "unknown".

#### Days and weeks

- **A day is a day where the person is.** The page sends its time zone, as it does for work items. The same panel can show another number in Tokyo.
- **A week begins on Monday**, everywhere (ISO 8601).
- **`7d` is today and the six days before**, from midnight, and `4w` is this week and the three before. Otherwise the first bar would be a part of a day. `24h` is exactly that long.
- **A day without anything is there too.** It has a count and a sum of 0, because Flab knows that nothing happened. The other measures are unknown, and `line` leaves a gap. The days go from the first one with something to the last one, or with `since` from its start to today.
- **More than 1,000 days or weeks** are refused with the two dates. One wrong date from 1970 would do that.

#### Inputs in a query

- **`"{product}"` in `where` is the id of what the input points at.** The quotes can be left out: `{product}` means nothing else there.
- **A command gets its values from the inputs with the same names.** `kubectl get pods --namespace={product}` needs an input `product`. So `query` needs no field for that.
- **`group` can't use an input.** An input points at a thing, and never names a field.
- **Nothing selected:** a product that isn't chosen means all products, as everywhere in Flab, so the condition is left out. For anything else the panel says "Select a run". A command can't leave a value out, so it always waits for a selection.
- **An input that nothing uses is a mistake.** The panel would seem to follow it.
- **A panel can select what a row stands for**, with `selects`. That is the thing itself, or the product or work item of a group. For the output of a command, `id` in `show` is the field with the id, and `selects` says what kind of thing it is.

#### When it asks again

**What Flab keeps:** when something of that kind changes, at most once a second for each question, however many panels ask it. A panel is drawn again only if the answer is different. With `since` or days, also when the day changes, or every ten minutes for hours.

**A command runs:**

| When | |
| --- | --- |
| The panel opens, or its file changed | Yes |
| An input that the command uses points at something else | Yes. One that is still running ends. |
| Another input, or a new day | No. The same output is filtered again. |
| Somebody presses "Run again" | Yes |
| By itself, after some time | Never |

If an answer leaves something out because of `limit` or the 1,000 days, the panel says how much. After an action such as "Restart", a list from a command is old until somebody runs it again.

### Settings

A tool or a panel says what can be set, so that a colleague, or you in another workspace, can have it a little different without copying it:

```yaml
# tools/lately/extension.yaml
kind: tool
title: Runs lately
settings:
  factory: { title: Only this factory, hint: fix, optional: true }
  period: { title: From the last, choices: [7d, 30d] }
query: { from: flab/run, where: { factory: "{factory}" }, since: "{period}" }
show: list
```

- **A setting is one line of text, or one of some `choices`,** of which the first is the usual one. The other words are `title`, `hint` (an example), `advice` (what to choose and why, at most 300 characters) and `optional`. No numbers, no lists, no secrets.
- **The file of a workspace can give a value, for everybody:** `- { id: lately, tool: local/lately, settings: { period: 30d } }`. A panel without code says it where it declares it: `period: { title: From the last, choices: [7d, 30d], value: 30d }`.
- **You set your own in the page,** under `⋯` and "Settings". It counts for that panel in that workspace, on this computer. It doesn't change the file and isn't part of what you arranged. A panel that is only open for now has nowhere to keep it: press "Keep" first.
- **Each value for itself:** yours, else the file's, else the first choice. Where the form shows two, it says so: "Only here. In the file it's “30d”", with "Back to the file".
- **In a panel, `"{factory}"` in `where` stands for the value,** also in the `where` of a column of a board. Without a value the condition is left out. A setting with no `choices` that isn't `optional` has to be said first, and the panel asks for it. `since` takes a setting with choices. A setting never goes into a command: what a command needs comes from an input.
- **A value that isn't one of the choices** costs only that value: the form says so at its field, and the usual one counts. `flab check` says the same of the file.
- **A tool with commands waits for "Open it" again** when the file sets another value for it. What you set yourself doesn't.
- **"Save to the file" can put a value of yours into the file too,** for everybody. It lists what differs from the file, each with a tick, "in the file too", and no tick is there at the beginning. It's in the form, in the commands and in the line about your arrangement. Flab warns about a path of this computer, something that looks like a secret and the name of a person, and if your home folder or your account is in the file anyway. What you ticked stops being yours, because the file says it now.
- **A tool in code** reads them as [`flab.settings`](../ui/README.md#what-a-tool-can-do).

### With the form

The form for making tools can't declare a setting yet. It keeps the `settings` that a file has.

**Tools > Make a panel** has a field for each part of the file, with the panel and the file beside it. "Change" in your list of tools opens a panel that you have, also one that you wrote by hand.

- **It says mistakes in its own words,** at the field that they are about. A line about your work items offers to read them with one press.
- **A board's own lines start small:** for tickets "New", "Answer them", "Waits for them" and "Not known", and for runs "Needs you", "At work", "Failed" and "Everything else". A new line goes before the one that takes the rest.
- **A list from a command asks which field is the title,** and takes a likely one if the command ran in the preview.
- **It's the same file.** The form changes only what you changed. Your comments and your order stay, and if a comment has to go, the form says so before you save.
- **The preview is the real panel,** with your data. A command in it asks you first, and doesn't run again while you change something else.
- **A mistake is at its field,** in the words of `flab check`.
- **What the form has no field for stays as it is:** kinds, actions, and commands with more than one line. Change those in your editor.
- **"Turn into code"** writes a `main.ts` that shows the same. From then on it's a tool with code. In its history you can go back to the panel.

**How the form writes.** It holds the parts of the file, with the names that they have there, and every value is a text, as in the file.

- **Flab reads where each value is in the text,** compares the old and the new parts, and replaces those that differ. A new part goes where people expect it, in the order of this document. Everything else stays, letter by letter.
- **Then it reads the result again.** If that doesn't say exactly what the form says, Flab writes the file anew. So a way of writing that Flab can't change in place can cost comments, but it can't give another meaning.
- **In a list with one entry to a dash, only the entries that differ are touched.** An entry is known by its `id`, also in another list, a column by the panels in it, and others by what they say or by their place. A new entry gets a line for each field if it has more than two, has a list of fields inside, or is longer than a line of 80.
- **A comment goes with its entry:** the ones on its lines, directly above it, indented further below it, and directly below it if an empty line follows. One with an empty line on both sides stays where it is in the list, and one after the last entry stays at the end.
- **A changed list in brackets, or a `{ }` over several lines, is written again as a whole.** Comments inside are named before. A comment above a field that you remove stays, and may talk about something that is gone.
- **A new file looks like one from this document.** Up to two short values share a line, `measure: { sum: cost }`, and more get a line each. Commands always have their own line. Quotes are only there if YAML needs them.
- **The form doesn't open** for a file that isn't valid YAML, that has an alias or the same field twice, or for a tool with code. It says why. A file with other mistakes opens.

**How the preview is made.** Flab builds it like a saved tool, with the same code, and opens it in the same kind of frame with the same rights. Only its place is another one: `previews/` in the data folder.

- **While you type, the last preview stays.** Flab builds a new one when nothing has changed for a moment, and only if the parts have no mistake.
- **A command runs once for the same text and the same values.** The page keeps the output for as long as the form is open. If you change the title, the columns or the sorting, the panel gets the output that is there, with the time it's from. "Run again" in the panel really runs it. While you write the command, nothing runs.
- **The fields to choose from** are those that Flab knows for its own kinds. For others they come from the things that are there, and for a command from its last output.
- **Flab removes previews of the day before** when it makes a new one.

See [0015](decisions/0015-three-ways-to-make-a-tool.md#the-form-changes-only-the-parts-that-you-changed).

### Ask in a conversation

Write it where you are, such as "Show my runs as a factory floor". It doesn't matter whether the conversation is about a product or in your own folder, and which engine you talk to.

1. **The agent writes the tool and hands it to Flab.** It takes a minute or two. It writes no file in the folder that it works in, and Flab gives it back what is wrong until the check passes.
2. **Below the conversation, a preview opens by itself,** with your real data, and a button on its bar opens it large. "It may…" has what the tool may do once you keep it.
3. **"Keep it…" shows the files, and makes one commit.** Then the tool is in the workspace that you came from. "Put it away" ends it, and so does doing nothing.

- **Say what should change** next to the preview, or in the conversation. That is the same. The preview follows, and new rights are named as new. This also works after you kept it.
- **A preview does nothing by itself.** What the tool would do, such as answer a run, is a line in its panel with a button that does it. Its first command [waits for your yes](#what-you-allow), which counts for all that this conversation makes. Where a line has no room for all of it, "Open large" is there instead of the button. What it makes, changes or stores is only in the preview, and gone with it.
- **In a browser that can't keep a tool offline,** such as Firefox, Flab asks once in each conversation whether to show it with your work or with made-up data.
- **A preview that hung,** or that left the page almost no time, isn't opened again by itself. Press "Open it anyway", or ask the agent to fix it.
- **A tool that you have can be changed this way too.** Name it.
- **The agent can't see its tool.** If something fails in the preview, press "Ask the agent to fix it": the error goes into the conversation, and only when you press. For the rest, such as a label that overlaps, tell it.
- **If the agent draws something into its answer instead,** say that you want a tool.

See [0015](decisions/0015-three-ways-to-make-a-tool.md#the-agent-that-you-talk-to-can-make-one-too).

### Ask an agent

**Tools > Ask an agent** opens a conversation, with room for what it makes beside it. Write what you are missing in your own words, such as "what each factory cost last week", or press one of the examples. For a tool that you have, use "Ask for a change" in the list of tools or under `⋯` in its panel.

1. **You see what the agent says and does while it works,** and can write in between.
2. **The tool appears at the right as soon as there is one,** with your real data, and follows each version. The preview [does nothing by itself](#ask-in-a-conversation). In a narrow window, "Talk" and "Look" are one behind the other, and "Look" says when there is something new.
3. **Say what should change, keep it, or put it away.** Nothing gets into your Flab repository before you agree to the plan, as with the form. Then you can take it back, or put the tool into a workspace.
4. **It can become a workspace.** Ask for something beside it, such as "put the runs at its left", and the right side is a workspace in the making. You can arrange it too, change its title and undo each step, whoever made it. "Keep" keeps the workspace and its new tools in one press, and "Take it back" takes back both. A tool that runs commands asks for them [once](decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands) after that.

- **"Files" and "It may"** have the files as they would change yours, and what the tool may do once you keep it, such as read your runs or run a command. In a narrow window they are behind `•••`.
- **Point at what you mean.** "Point" in the field marks the part under the pointer. With the keyboard, Tab or the arrow keys move on, Enter chooses and Escape stops. It goes along on a card, which you see and can remove.
- **What the agent gets about the part:** the name of the block, its label, up to 1,000 characters of its text, and the line that made it. A block remembers the stack from when it was made, and Flab finds the line with the source map, as for an error. For a panel it is `show` in `extension.yaml`. For an element that isn't a block, Flab doesn't know the line.
- **You can change the tool yourself meanwhile.** Flab puts both together. If you and the agent changed the same file, you see both and choose.
- **If you removed the tool meanwhile,** nothing is put together, and you can have all of the agent's files.
- **If something fails in the preview,** "Ask the agent to fix it" sends the error to the agent. It can't see the tool itself.
- **What you asked for is in Tools,** so you can leave and go on later.
- **Requests from before this was a conversation** were runs. They are in the same list, and can still be kept or changed.

Flab uses OpenCode, or Claude Code if that is the one that you have, with the model that it uses anyway. A new conversation begins with the engine, the model and the effort of the one that you began last, and in the mode that you chose last. Before you choose one, it has full access if the engine offers that. An agent that makes tools keeps the mode of the engine's own settings. To change the rest, open Settings, or write `settings.json` in Flab’s data folder. `tool_maker` says who makes tools, `conversation` is the same for the conversations that you begin, and `models` has the usual model of each engine, as that engine calls it. An installed `claude` is an engine without any setting. `keys` has [the keys of Flab's actions](decisions/0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change) that you changed. `"task_lists": false` keeps Flab from switching on the [lists of tasks](decisions/0007-acp-for-engines.md#a-harness-describes-itself) of engines. Each of these can be left out:

```json
{ "tool_maker": { "engine": "opencode" },
  "conversation": { "engine": "claude" },
  "models": { "opencode": "provider/model", "claude": "opus" } }
```

What these settings name goes first. You can choose another engine and [model](decisions/0101-shared-and-yours.md#the-model-of-each-engine) in the field. Older files with a `model` in `tool_maker` or `conversation` work as before: it is for the engine beside it, or for OpenCode without one, while `models` says nothing of that engine.

See [0015](decisions/0015-three-ways-to-make-a-tool.md#making-by-talking-live) and [0015](decisions/0015-three-ways-to-make-a-tool.md#you-see-what-an-agents-tool-may-do-and-what-changes-before-you-keep-it).

#### What the agent works in

This is about requests from before “Ask an agent” was a conversation, which were runs. Each has a small repository of its own, which Flab makes in `asked/` in its data folder:

| Folder | What |
| --- | --- |
| `GUIDE.md` | How to write a tool |
| `library/` | The source of `@forkline/flab-tool`, with its types |
| `others/` | The `extension.yaml` of your other tools, so that names fit together |
| `tools/<name>/` | The tool as it is now, also what you didn't commit. Only this folder comes back. |

The run has no work item and no product. It says which tool it is about instead, and the list of runs shows it as "A tool for Flab".

When you keep the result, Flab makes the commit first and then answers the run. If Flab stops in between, the run still waits. Keeping it again finds nothing to change, and then ends the run. A result can also be kept after its run has ended.

### Every change can be undone

What you do in the Tools workspace becomes a commit in your Flab repository. Flab first shows what it will write or remove. The commit has only the files of that tool, and whatever else you changed or staged stays as it is. Flab never pushes.

- **"History" shows the commits of a tool.** Going back to one makes a new commit, so nothing gets lost. A tool that you removed is still in the list, with its history.
- **If you changed the file in your editor meanwhile,** Flab doesn't write over it. You see both, and choose.
- **If you have changes that aren't committed,** Flab commits those first, so that you can go back to them too.
- **Flab doesn't run the hooks of your repository and doesn't sign.** It says so if you have any.

See [0015](decisions/0015-three-ways-to-make-a-tool.md#every-change-from-the-page-is-a-commit-of-one-tool-and-you-see-it-first) for when Flab refuses, such as in the middle of a merge.

#### How a change is written

1. Flab takes `index.lock`, as every Git command does. So no other commit can happen in between.
2. It checks that nothing is in the way, and that the plan is still the one that you agreed to.
3. It writes the objects and the commits. Nothing points at them yet.
4. It writes the files, each in one step.
5. It moves the branch, if it is still where it was. If that fails, the files go back.
6. It puts the new index in its place and gives back the lock.

Flab builds the commit with an index of its own, and then updates only these files in yours. A crash between 4 and 6 leaves the new files uncommitted. What was there before is in Git's objects. A crash can also leave `index.lock` behind, as with Git itself. Flab names the file and doesn't remove it.

## A tool that runs commands

A tool can run programs on your computer: the ones it names under `commands`, after you have seen and allowed them.

```yaml
# tools/pods/extension.yaml
kind: tool
title: Pods
inputs: { product: flab/product }
commands:
  pods: kubectl get pods --namespace={namespace} -o json
```

```ts
// tools/pods/main.ts
import { connect, table } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { product: 'flab/product' } }>()
const pods = table(document.body, {
  label: 'Pods',
  columns: ['metadata.name', { field: 'status.phase', title: 'Status', state: true }],
})

flab.watch('product', async (product, view) => {
  if (!product) return pods.show([])
  pods.loading()
  const answer = await view.run('pods', { namespace: product.id })
  if (answer.result !== 'done') return pods.fail('The pods aren’t here.', answer.reason)
  pods.show(JSON.parse(answer.output).items)
})
```

- **`flab.run(name, values)` gives back how it ended.** `view.run` does the same for one input: when you select another product, the command ends and its answer is dropped. [The library](../ui/README.md#running-a-command) has all results.
- **Flab starts the program without a shell.** The text is cut at its spaces, and `{namespace}` stays one word, whatever is in it. For pipes, variables or `*`, write a script: `bash report.sh {name}`. See [0016](decisions/0016-named-commands.md#a-command-is-a-list-of-words).
- **A value can't begin with a dash,** because it could be an option. Write `--namespace={namespace}`, or put `--` before it.
- **Characters that only a shell understands are a mistake in the text:** quotes, `|`, `&`, `;`, `<`, `>`, `$`, `*` and so on. In a list they are plain characters. `sh -c` and its relatives are a mistake in both.
- **The program can't be a value.** The tool gives every value of the command and no others, each as text or a number. Otherwise `run` is refused.
- **A script gets the values as `$1`, `$2`,** and has to quote them itself, as in `"$1"`.

### What you allow

**You allow a tool once, with all its commands.** Its panel says that it wants to run something, and the button there shows you what. The scripts in full and what the tool can choose are behind "Details". Three things count as the yes already, and then nothing asks: you kept the tool from its preview, you allowed the commands of the conversation that is making it, or you added it as an extension.

- **There is no sandbox. A command that you allow can do whatever you can:** read and change your files, use your sign-ins, and send things away. Allow only what you understand.
- **It holds for every value, and for what the tool becomes.** Flab doesn't ask again when a command or a script changes, also not after a `git pull` or when an agent changed it. Look at such changes as you look at those of your products.
- **Flab doesn't notice changes elsewhere,** such as a new version of `kubectl`, or a script that your script downloads.
- **A file belongs to the command** if a word of it names the file, such as `bash report.sh` or `--config=pods.yaml`, or if it's in `files`.
- **`flab check` refuses a file that Flab can't stand behind:** a link that leads out of the tool's folder, `../`, a full path into the folder, a hidden file, a file that isn't there, or more than 5 MB together.
- **A command belongs to a version of the tool,** together with its files. Saving a script makes a new version, so the panel loads again. While the newest files have a mistake, the last version that worked goes on with its own commands and scripts.
- **After a "no", the tool gets no for that command** until it's opened or loaded again, or the command changes.
- **What you allowed stays on this computer,** in `approvals/<tool>.json` in Flab's data folder, with when and by whom. What you allowed for a conversation is in `approvals/made-in/`, and goes with it. The Tools workspace shows it, and takes it back. That doesn't end a command that is running.

See [0016](decisions/0016-named-commands.md#you-allow-a-tool-once-with-all-its-commands).

### More about a command

```yaml
commands:
  report:
    run: bash report.sh {since}
    files: [lib.sh]
    environment: [KUBECONFIG]
    seconds: 120
    megabytes: 10
```

| Field | Meaning |
| --- | --- |
| `run` | The command as text, or as a list if a word has spaces: `[grep, -c, "two words", notes.txt]` |
| `files` | More files of the tool that it uses. A file that `run` names doesn't have to be here. |
| `environment` | Variables that it gets from the environment of the running Flab, besides the usual ones such as `HOME` and `PATH` |
| `follows` | `true` if its output should appear while it runs. See [below](#a-command-that-follows). |
| `seconds` | Flab ends it after this time. 30 if you don't say, and at most 600. |
| `megabytes` | Flab ends it when it prints more. 5 if you don't say, and at most 16. |

- **It runs in a new, empty folder** with copies of its files, which goes away afterwards. A script doesn't find files that you didn't name.
- **It ends when nobody waits for it:** when you press "Stop", close the tool or the page, or Flab ends.
- **Flab ends only the program it started.** What that one started itself can go on. In a script, start the last program with `exec`, and Flab ends that one.
- **After it has ended, Flab waits up to 0.3 seconds for the rest of its output.** Something that it left in the background can hold the output open for ever.
- **The usual variables are** `HOME`, `USER`, `LOGNAME`, `SHELL`, `PATH`, `TMPDIR`, `TZ`, `LANG`, `LANGUAGE`, and those that begin with `LC_` or `XDG_`. A command gets no others unless `environment` names them. It also gets `FLAB_IN_TOOL`: with it, `flab` doesn't do what only a person may do, such as writing in a conversation.
- **Three commands of a page run at once,** and the others wait. A tool can have ten that aren't finished.
- **It has no input and no terminal,** and it can't tidy up when Flab ends it. What it keeps for the next time needs a place outside its folder.

See [0016](decisions/0016-named-commands.md#a-command-runs-in-a-new-folder-and-ends-when-nobody-waits).

### A command that follows

Some commands never end by themselves, such as `kubectl logs --follow`. With `follows: true`, the tool gets what it prints right away:

```yaml
commands:
  logs: { run: "kubectl logs --follow {pod}", follows: true }
```

```ts
flab.watch('pod', async (pod, view) => {
  if (pod) await view.run('logs', { pod: pod.id }, { onText: lines.add })
})
```

- **It has no limits,** and ends when you select something else, press "Stop", or close the tool.
- **No line gets lost.** If the command prints faster than the tool can show, it waits.
- **Two at once for each page.** Your browser has no room for more. A third is refused with a reason.
- **`seconds` and `megabytes` are mistakes here.** Without `onText` the command is refused, and so is `onText` for a command that doesn't follow. A panel and an action can't use a command that follows.
- **How many lines stay on the screen is up to the tool.** `log` has `keep`.
- **Of its errors, Flab keeps the last 16 KB.** After a reload, a log starts again with what the command prints first.

See [0016](decisions/0016-named-commands.md#a-command-that-follows).

### Three tools that work together

[`examples/tools`](../examples/tools) has Pods, Logs and an incident timeline. Copy the folders that you want into `tools/` in your Flab repository. Select a pod, and Logs follows it. What you notice there appears in the timeline, and an entry can become a work item. Each of them also works without the others.

### Your runs as a factory floor

[`examples/tools/factory-floor`](../examples/tools/factory-floor) draws the factory of your newest run, with a machine for each stage and a parcel for each run. A run that is sent back takes the other belt. Press a parcel to select its run, or an answer to a question. It is one page of code without a framework.

[`examples/tools/factory-floor-one-sentence`](../examples/tools/factory-floor-one-sentence) is the panel in the README. Claude Code wrote it after “Show my runs as a factory floor”, and nobody changed a line of it.

### Tickets on a board

[`examples/tools/tickets`](../examples/tools/tickets) shows the tickets of all your [connections](#connect-your-tracker) in columns, and changes nothing there. Copy the folder into `tools/` in your Flab repository, and open "Tickets". If there is no connection yet, Flab offers to set one up.

- **The columns are the progress of each ticket,** and each card says why it's there: "Checks failed: #299". You can also have a column for each label with a prefix, milestone, person or repository.
- **You choose which tickets with the connection,** in the words of its tracker. On the board you can show only one connection, or only tickets with some words in them.
- **What a tracker doesn't say is "not known".** Flab never guesses it.
- **The status in a GitHub Project** needs one more right than `gh` usually has. Say `yes` to it in the connection, and Flab tells you how to give the right.
- **Pull requests can be tickets too.** Set `give` in the connection to `pull requests` or `both`. Each then has its branch, its review, its checks and, as far as the tracker says it, the issues that it closes. A board can sort them by these: `where: { type: change, asks_me: true }`.
- **A ticket can become a work item.** After that, the card says how the runs of the item do: a run that asks something puts it in "Needs you". See [0032](decisions/0032-work-items-in-files.md#what-it-was-made-from).
- **Other tools can follow the selected ticket.** Its kind is `flab/ticket`. The map of agents does with `inputs: { thing: { follow: <panel>.ticket } }`, and shows all that works on it.

See [0070](decisions/0070-providers-and-connections.md#a-board-is-a-block-and-the-tickets-tool-an-example).

### What others ask of you

[`examples/workspaces/requests.yaml`](../examples/workspaces/requests.yaml) is a finished dashboard for whoever maintains a repository: the issues and pull requests that others opened, in columns by whose turn it is, those of bots apart, and a conversation next to them. To try it:

1. Copy it into `workspaces/`, and [its connection](../examples/connections/requests.yaml) into `connections/` of your Flab repository. Sign in with `gh auth login`.
2. Open "Requests" and press "Set it up". Write your filter, such as `is:open archived:false user:NAME -author:@me`, or `org:NAME` for an organization.
3. Allow the command, and go back to "Requests".
4. Select a card, and in the conversation press "Add" to send it to an agent. It moves to "Agents at work", or to "An agent asks".
5. The order of the lines in the file is the order of the columns. Change `accepted` to your own label.

## Connect your tracker

A connection says which tickets Flab gets, and from where. Every tool with `flab/ticket` in its `reads` shows them, and doesn't know where they come from. Two come with Flab:

| Tracker | What it needs | Which tickets |
| --- | --- | --- |
| GitHub | [`gh`](https://cli.github.com), signed in with `gh auth login` | A filter in GitHub's own words |
| Forgejo, such as Codeberg | Nothing. For public repositories not even a token. | A repository or an owner, and labels or a person if you want |

For what isn't public on Forgejo, make a token there that can only read issues and repositories. Put it into a file outside of your Flab repository, run `chmod 600` on that file, and write its path in the connection. **Flab reads that file and adds the token to the requests. The connector never sees it.** It is only sent over `https`, or to this computer: to a server at home with `http://`, Flab refuses and says so. With the right to read the user, the board also knows which pull requests are yours.

**Forkline** comes with Flab too, and gives agents instead of tickets: the foreman runs with their workers, the tasks that an agent or a program started, and the runners that work on a prompt ([0084](decisions/0084-forkline-on-the-map.md)). You find them on the map of agents, which the command "Agents on Forkline" (with the title of your connection) opens, and you answer, write to, wake or cancel one in the strip below its conversation. With OpenCode, a task that an agent starts hangs below that agent only if Forkline's MCP server has `codemode: false`, and the setting `mcp_server` names that server if it isn't called `forkline`. Make an [API token](https://forkline.dev/docs/reference/authentication) with the scope `runners:read`, put it into a file as above, and name the file in the connection:

```yaml
# connections/forkline.yaml
uses: forkline
title: Forkline
settings: { token: "~/.config/flab/forkline-token" }
```

To answer a foreman there, write to it, wake it up or cancel it, the token needs `runners:write` too. That one could also start and stop runners, so Flab's core holds it to these four requests, each for one press of yours on Flab's page. While Flab looks, it sends nothing but `GET` and `HEAD`. If you'd rather not have it used for looking, name a second file with a read-only token as `read_token`.

Set one up in Settings, under "Connections", or write the file yourself:

```yaml
# connections/work.yaml
uses: github
title: Work
settings: { filter: "is:open assignee:@me org:acme" }
```

- **Setting a connection up on Flab's page is your yes to it.** For one that came another way, such as with a `git pull`, Flab asks before it does more than read one server: when it runs a command or a program, gets a token, changes things, or could pass on what it reads at home to another server. It says which, and asks again only if it can get at more, not for another version of its code. Only you can allow it, on Flab's page. A connection to Forgejo without a token needs no yes. As soon as a value of your own is used where the shared file or a connector of the repository can say where it goes, it needs one too. **A command or a program can do whatever you can,** so read what you allow.
- **Sharing a connection:** the file in your Flab repository is a suggestion. What you set in the page is kept in a file of your own in Flab's data folder, over it value by value, and "Share with your team" makes it the default for everybody. A token's file is never written there by the page. A colleague is asked only for what is missing, with "Set it up" ([0101](decisions/0101-shared-and-yours.md)).
- **Below each tool that shows tickets,** Flab says how many each connection gave and how old they are, or what is wrong and what to do.
- **Flab asks the trackers only while you look,** every minute, or less often if there are many tickets. It keeps the answers in memory, and forgets them two minutes after you looked the last time.
- **No secret belongs into this file,** because it is in Git.

### In a tool

A panel says `from: flab/ticket`, and its filter works for every tracker:

```yaml
query: { from: flab/ticket, where: { state: open, labels: bug } }
```

**Tickets also carry facts,** for filters, sorting and cards. What a tracker or Flab doesn't know is missing, and matches no `where`.

| Fact | What it says | From |
| --- | --- | --- |
| `type` | `issue`, or `change` for a pull request | Tracker |
| `closes`, `branch`, `branch_repository` | Of a pull request: the tickets that it closes, its branch and where that is | Tracker |
| `commit`, `fork`, `session` | Of a pull request: its newest commit, whether its branch is in another repository, and the address of a session of Claude that its text or newest commit names | Tracker |
| `made_by`, `made_by_from` | Who made a pull request: `flab`, `forkline` or `claude`. From a `report`: a run of yours made the newest commit of the branch, or Forkline named this address. `run_branch`: a run of yours left a branch of this name, and the newest commit is another one or isn't said, so a page says "Flab made a branch of this name". From a `link` to a session, or only from the `branch`'s name, `claude/…`. **The last two are claims,** because anybody can write them, and a page says whose they are, such as "The branch says Claude". | Flab |
| `made_by_run` | The run of yours that left the branch of a pull request: the one that left its newest commit, or else the newest one | Flab |
| `author`, `opened` | Who opened it, and when | Tracker |
| `from` | `you`, `team`, `outside` or `bot` | Tracker |
| `last_from`, `last_by`, `last_at` | Who wrote the last comment that wasn't a bot's, and when | Tracker |
| `answered` | `yes` or `no`: has anyone of the team, you included, ever commented | Tracker |
| `unanswered_since` | The first word, the opening included, after the last one of you or the team | Tracker |
| `draft`, `checks`, `review`, `asks_me` | Each value that an open pull request of the ticket has, so `checks: failed` means "one of them failed" | Flab |
| `work`, `next_step`, `waiting_for`, `look_again` | Of the work item made from the ticket: `open` or `closed`, and your notes. An open item goes before a closed one. Only with `reads: [flab/work]`. | Flab |
| `agents`, `worked_by` | What [works on](decisions/0089-dashboards-are-configured.md#3-one-relation-works-on) it: of `asking`, `working` and `stopped`, those that something is, and the engines and factories. That is what you sent the ticket or its work item to, and the runs of that work item. Only with `reads: [flab/work]`. | Flab |
| `checked_here`, `checked_here_run` | What your product's checks said about its newest commit when [you ran them here](decisions/0032-work-items-in-files.md#a-check-of-a-branch-has-no-work-item), and the run: `passed`, `failed`, `unknown` if one of them has no result or the product has other checks now, or `older` if they only ran for another commit. Missing if they never did. Only with `reads: [flab/work]`. | Flab |

- **The team** is, on GitHub, owners, members and collaborators, and the names in the connection's "team". A membership on GitHub is private unless someone publishes it. By what others report, not by GitHub's documentation, such a member can look like `outside` to an account that may not see the membership, so add those names. **Forgejo says nothing about it,** so there only the names count. Without a token, put your own name there too. If Flab can't tell who you are and the list is empty, `from`, `last_from`, `answered: no` and `unanswered_since` are not known, and the connection says so.
- **Your notes stay yours.** A panel or tool gets `work`, `next_step`, `waiting_for`, `look_again`, `agents`, `worked_by`, `checked_here` and `checked_here_run` only if it says `reads: [flab/work]`, and asking for one of them without it is refused:

```yaml
reads: [flab/work]
query: { from: flab/ticket, where: { waiting_for: close } }
show: { list: { note: next_step } }
```
- **Only the last 10 comments are looked at.** With more, `answered` is `yes` or not known, and `unanswered_since` can be later than the truth. On Forgejo, comments are known for the first 100 tickets, from a page of each one's history. A longer history says nothing about its last comments.
- **A time is written as an age** with `format: age`, such as "9 days":

```yaml
query: { from: flab/ticket, where: { state: open, from: [outside, bot], answered: no }, sort: opened }
show: { list: { note: opened, format: age } }
```

In `where`, a time is asked for [by its age](#a-panel): `{ unanswered_since: { older_than: 1w } }`.

**Each row and card of a list or board of tickets can be made a work item,** in any such panel, also one in a workspace file. Flab shows you the whole text first. A panel that reads `flab/work` offers it only where there is none yet.

In code, `view.query({ from: 'flab/ticket' })` gives the tickets, and `connections` with the state of each one. `view.read(ref)` gives one ticket with its text. [`model.ts`](../ui/tool/src/model.ts) has all fields.

### Write a connector

A connector is a folder with an `extension.yaml`, a few lines of TypeScript or Rust and recorded answers. Flab runs the code in a process that can't open files or connections: it asks Flab, and Flab asks only the servers that the file names.

`flab new connector <name>` makes one that passes `flab check` at once, and [Make a connector](connectors.md) is the guide: the code, the tickets, settings, tokens, recorded answers, connecting it, and what needs a yes ([0075](decisions/0075-where-typescript-runs.md#what-needs-a-yes)). The rest of this page says more than the guide.

#### What extension.yaml can also say

`provides: { flab/ticket: { main: main.ts, seconds: 120, megabytes: 16, minutes: 5 } }` gives it more than the 30 seconds and 16 MB that it has, and `minutes` has Flab ask less often.

#### Packages from npm

A connector isn't Node, and not a browser, but it has parts of both, so much of npm works: what only computes, such as `date-fns`, `zod` or `fast-xml-parser`, and clients that only use `fetch`, such as `octokit`. What opens connections itself or runs native code doesn't. [Node and browser functions in extensions](node-in-extensions.md) lists what is there and what to use instead. A connector's own files can import those modules of Node, such as `node:buffer`.

Flab installs nothing. Bundle a package yourself into one file under `dist/`, and name that file in `provides`, as for [a tool with a framework](#a-tool-with-a-framework). Build it for a browser, with the conditions `worker` and `browser`, with `process.env.NODE_ENV` defined as `"production"`, and leave `@forkline/flab-connector` and the modules of Node as imports.

### In WebAssembly

A connector can be a component of WebAssembly instead, from Rust or another language that makes them: `provides: { flab/ticket: main.wasm }`. The rest of `extension.yaml` is the same, and so are the limits, the servers, the token, `runs`, what needs a yes and `recorded.json`. For Rust there is a library, [`flab-connector`](../crates/flab-connector/src/lib.rs), which the [guide](connectors.md) uses.

Another language has to do what it does: the component gets two functions and has one, [as the contract says](#who-speaks-it), and reads and writes the lines of the contract. It has **no WASI**: no files, clock, random numbers or environment. In Rust that means the target `wasm32-unknown-unknown` and not `wasm32-wasip2`.

- **Flab runs the `.wasm` as it is,** and builds nothing. Build it before, and keep your build folder hidden or outside of the connector's folder: all of the folder may have 16 MB.
- **`flab check` compiles it,** also without `recorded.json`, and says if Flab can't run it.
- **It is compiled each time it is asked,** so a large one is slow to start.
- **Nobody can read it,** and where a yes is needed, Flab says so, with its size and a hash. Keep its source next to it.
- **It has no log of its own.** What it wants the person to know is a `note` or a `problem`.

### A program that prints

Any language works too. The connector's command prints one JSON object on each line:

```yaml
# connectors/tasks/extension.yaml
kind: connector
title: Tasks
provides:
  flab/ticket:
    run: [python3, tickets.py, "server={server}", "project={project}"]
    files: [tickets.py]
settings:
  server: { title: Server, hint: "https://tasks.example" }
  project: { title: Project, hint: shop }
```

```json
{"ticket": {"id": "shop#7", "title": "Receipts are off", "url": "https://tasks.example/7", "state": "open"}}
```

These four fields have to be there. [All the others](decisions/0070-providers-and-connections.md#the-format) can be missing, and then Flab shows them as not known. There are also lines for how many tickets there are (`{"count": 12}`), for a note, and for a problem with what to do about it.

**Check what it prints** before you connect it. This tells you which lines don't fit, and which fields Flab doesn't know:

```sh
python3 tickets.py server=https://tasks.example project=shop | flab check --output flab/ticket
```

- **It is a command, so it has to be allowed,** with its exact words. Setting it up on Flab's page does that. It can do whatever you can.
- **Keep what a person typed a value.** Give each setting a name in front, as in `"project={project}"`, so that it can't become an option of your program.
- **Only the files under `files` are there** when it runs, in a new, empty folder.
- **It has 30 seconds and 5 MB.** `seconds: 120` and `megabytes: 16` next to `run` give it more, and `minutes: 5` has Flab ask less often. Flab takes up to 500 tickets.
- **A program can ask Flab instead of doing it itself,** with `contract: 1` at the top of `extension.yaml`: then it reads and writes the lines of [0072](decisions/0072-what-an-extension-is-made-of.md#the-contract), and can have Flab fetch and add a token.

The ones that come with Flab are in [`connectors`](../connectors): copy one. A folder with the same name in your Flab repository goes before it. See [0070](decisions/0070-providers-and-connections.md).

### The lines of the contract

Whatever runs without a page talks with Flab in lines of JSON. In TypeScript and with the Rust library you see none of them. A program with `contract: 1`, or a component in another language, reads and writes them itself. This is version 1, and [0072](decisions/0072-what-an-extension-is-made-of.md#the-contract) says why it is like this and what can never change.

Flab writes to the standard input of the extension, and the extension writes to its standard output. Each line is one object, in UTF-8.

```
 Flab                                                         the extension
 {"flab": 1, "give": "flab/ticket", "settings": {…}, …}  ──▶
                                        ◀──  {"ask": 1, "fetch": {"url": "https://tasks.example/api"}}
 {"answer": 1, "fetch": {"status": 200, "text": "…"}}    ──▶
                                        ◀──  {"ticket": {"id": "SHOP-1", …}}
                                        ◀──  {"note": "Two projects didn't answer."}
                                             ends with 0
```

**Neither side ever writes a name twice,** on top or inside of a question: two readers could understand that differently. Flab leaves such a line out like one that isn't JSON, and treats a question like one with an unknown field, or like one without a number if `ask` is there twice.

#### What Flab writes

**The first line says what is wanted,** and it is the only one that comes without a question:

| Name | Meaning |
| --- | --- |
| `flab` | The version of the contract, `1` |
| `give` | The kind of thing that is asked for, such as `flab/ticket` |
| `change` | Instead of `give`: what a person pressed a button for. It has `what` (`answer`, `reply`, `wake` or `cancel`), the `id` of the thing, and `text`, `question` and `open` where they belong to it. |
| `settings` | What the person wrote into the connection: a text for each name. A setting that is a secret isn't in it. |
| `secrets` | The names of the secrets that Flab has and adds to requests. Never their values. |
| `limits` | What it has to get by with: `seconds` for all of it, `megabytes` and `lines` for what it writes, `line` for the bytes of one line, and `at_once` for how many questions Flab works on at the same time. It's there to plan with, and Flab keeps watch itself. |

**After that come only answers,** each with the number of its question, in any order. A line of Flab has at most 32 MB, which is 32,000,000 bytes. If an answer would be longer, Flab says `large`.

#### What the extension writes

| Line | Meaning |
| --- | --- |
| `{"ticket": {…}}` | One thing of the kind. The name is the last part of the kind, so `flab/ticket` is `ticket`. |
| `{"count": 1200}` | How many there are, if that is more than it gives |
| `{"note": "…"}` | What isn't here and why |
| `{"problem": "…", "todo": "…"}` | Why there is nothing, and what the person can do |
| `{"ask": 1, …}` | A question to Flab |
| `{"changed": {…}}` | Only after `change`: how it ended. See [`send`](#questions-to-flab). |

- **A kind can't be called `count`, `note`, `problem`, `todo` or `ask`.**
- **A line has at most 1 MB,** which is 1,000,000 bytes without its end, and `line` in the first line says what it is. A longer one ends the extension, with a sentence.
- **It ends by itself,** with 0 if it gave all there is, and with another code if it didn't. Nobody has to say "done".
- **What it writes to its standard error is for its author.** Flab keeps the end of it, and shows it when something is wrong.
- **Send each question at once.** Most languages keep what a program writes to a pipe until there is more of it, so it needs a `flush` after the line. Without that Flab never sees the question, and both sides wait until the time is over. Then Flab ends the extension, and says that it wasn't ready in time.

#### Questions to Flab

`ask` is a whole number that no other open question has. The other name says what is asked:

| Question | What Flab does | Answer |
| --- | --- | --- |
| `{"fetch": {…}}` | Makes a request to a server that the extension names | `{"fetch": {"status", "url", "headers", "text" or "base64"}}` |
| `{"run": {"program": "gh", "args": […]}}` | Starts a program that the file of the extension names under `runs` | `{"run": {"code", "text" or "base64", "errors"}}` |
| `{"send": {}}` | Sends the one request that a person pressed a button for | `{"send": {…}}`, as for `fetch` |

**`fetch`:**

```json
{"ask": 7, "fetch": {"url": "https://tasks.example/api/issues", "method": "POST",
  "headers": [["content-type", "application/json"]], "text": "{}", "redirect": "manual"}}
{"answer": 7, "fetch": {"status": 200, "url": "https://tasks.example/api/issues",
  "headers": [["content-type", "application/json"]], "text": "[]"}}
{"answer": 7, "failed": {"why": "refused", "message": "“https://other.example” isn’t one of its servers."}}
```

- **Only `url` is needed.** Without the others it is a `GET` that follows redirects.
- **What is sent and what comes back is `text`,** or `base64` where it isn't UTF-8 or would be longer as a text. An extension has to read both.
- **An answer isn't always byte for byte what the server sent.** Flab unpacks it, leaves out cookies, and puts `•••` where a secret would be. So a length or a checksum from the server may not fit.
- **Any status is an answer,** also 404. `failed` means that there is none.

**`run`:**

```json
{"ask": 8, "run": {"program": "gh", "args": ["api", "user"]}}
{"answer": 8, "run": {"code": 0, "text": "{…}", "errors": ""}}
```

- **Only a program that the file names,** and a person has allowed it.
- **The arguments are a list,** and Flab puts no shell between.
- **It starts in a folder with the files of the extension,** with no input and the variables that a command of a tool gets.
- **`code` is how it ended,** or `null` if a signal ended it. Any code is an answer. `errors` is the end of what it wrote for a person.
- **Limits:** 100 programs, 1,000 arguments of 100 kB together, 16 MB of output, four at a time, and the time of the whole extension. What a program leaves running isn't ended.

**`send`,** when the first line has `change` instead of `give`. The extension then gives one line, `changed`:

```json
{"flab": 1, "change": {"what": "reply", "id": "r1", "text": "Go on"}, "settings": {}, "secrets": ["token"], "limits": {…}}
{"ask": 1, "send": {}}
{"answer": 1, "send": {"status": 200, "url": "…", "headers": […], "text": "{…}"}}
{"changed": {"result": "done", "when": "next"}}
```

- **`send` is empty.** Flab makes the request, from [`writes`](connectors.md#when-a-person-answers-writes-wakes-or-cancels) in the file of the extension and from what the person saw and wrote. A field in it is answered with `unknown`.
- **Once.** A second `send` is `refused`, also after one that failed. So is every `send` in a run that has `give`.
- **Everything else only reads,** whatever the file says, and no redirect is followed in such a run.
- **`changed` has `result`,** `done` or `refused`, and can have `reason`, `when`, `task`, `stopped` and `now`.

**`failed` has a `why`,** which is one of these. An extension that meets another one treats it like `network`.

| `why` | |
| --- | --- |
| `unknown` | This Flab doesn't know the question, or something in it |
| `refused` | The extension may not do that |
| `late` | No answer in time |
| `large` | The answer is larger than allowed |
| `network` | The server can't be reached, or what it says can't be read |

#### When the two sides don't know the same

| What | What happens |
| --- | --- |
| Flab gets a line that it doesn't know, or that isn't JSON | It leaves the line out, counts it and says so |
| Flab gets a question that it doesn't know, or one with a name or a field that doesn't belong there, also `problem` and `todo` | It answers `failed` with `unknown`. Leaving the field out could do something else than was asked. |
| Flab gets a question without a number, or with one that is still open | It ends the extension and says why, because no answer would find its way |
| The extension gets a field that it doesn't know | It leaves it alone |
| A new Flab, an old extension | Nothing changes. Flab goes on speaking every version. |
| A new extension, an old Flab | Its new questions are answered with `unknown`, and it can do without or say what is missing |
| The file of an extension names a version that this Flab doesn't have | Flab doesn't start it, and says that it needs a newer Flab |

#### Who speaks it

| | How |
| --- | --- |
| **TypeScript** | The author sees none of this: a function gets `settings` and `fetch`, and yields tickets. Flab's own process for it speaks the contract. |
| **WebAssembly** | The same lines, over two functions. See below. |
| **A program or a script, with questions** | It has `contract: 1` in its file. Flab then writes to its input. |
| **A program or a script that only prints** | It never asks. Without `contract` in the file, Flab writes nothing: the input is empty, so a program in a script that reads its input doesn't wait. The settings stay in the words of the command. |

**As a component of WebAssembly,** the interface is this, and nothing else:

```wit
package flab:extension@1.0.0;

world extension {
  /// Hands exactly one line to Flab, without its end.
  import say: func(line: string);
  /// Waits for the next line from Flab, also without its end. Nothing comes any more if there is none.
  import hear: func() -> option<string>;
  /// Flab calls this once. An error is what another exit code than 0 is for a program.
  export run: func() -> result;
}
```

- **`say` takes one line.** A line break anywhere in it, also as the last character, ends the extension, with a sentence: it would be two lines, and the second one could be anything. An empty text is a line that Flab doesn't know, so it is left out and counted. The lines of Flab's own process, [below](#between-flab-and-its-own-process), end it too.
- **A component that asks for more is refused,** and Flab says what it asks for.
- **It has no standard error.** What is kept for its author is what the engine says about where it stopped.

#### Between Flab and its own process

For TypeScript and WebAssembly there are three more lines, which aren't part of the contract, because both sides are always the same program. The process says first that it's locked, and Flab sends nothing before that. Then the code of the extension comes, before the first line. After a mistake in it comes the reason, with its place. See [0075](decisions/0075-where-typescript-runs.md).

## Other extensions

| Kind | What you write |
| --- | --- |
| Engine | A few lines of YAML with the command that starts it over ACP |
| Checker | A command, or a worker's prompt |
| Connector | A few lines of TypeScript, a component of WebAssembly, or a command, that gets things from elsewhere, such as tickets. See [Make a connector](connectors.md). |

## New kinds

A tool can save things of a kind of its own, and every other tool can use them. This one keeps notes about a run:

```yaml
# tools/run-notes/extension.yaml
kind: tool
title: Run notes
inputs: { run: flab/run }
writes: [acme/note]
kinds:
  acme/note: { title: Note, row: [text] }
```

```ts
// tools/run-notes/main.ts
import { connect, list } from '@forkline/flab-tool'
import '@forkline/flab-tool/base.css'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const field = document.createElement('input')
field.setAttribute('aria-label', 'New note')
document.body.append(field)
const notes = list(document.body, { label: 'Notes' })

flab.watch('run', async (run, view) => {
  field.disabled = !run
  field.onchange = async () => {
    if (run) await flab.create('acme/note', { text: field.value, run: run.id })
    field.value = ''
  }
  const all = await view.list('acme/note')
  const mine = all.filter(({ data }) => data.run === run?.id)
  notes.show(mine.map(({ ref, data }) => ({ id: ref.id, title: data.text })))
})
```

Every name has an owner in front, which is a word that you choose. `flab/` is for Flab alone.

```yaml
kinds:
  acme/note:
    title: Note
    row: [text, mood]     # what a list shows. The first field is the name of the thing.
    page: note            # the tool in the folder next to this one that shows one in full
actions:
  acme/note.send: { title: Send, run: send }
  acme/run.explain: { title: Explain, run: explain, on: flab/run, confirm: true }
commands:
  send: bash send.sh {id} {text}
  explain: bash explain.sh {id}
```

- **A kind doesn't need a description.** Without one, Flab shows its name, its id and a plain table. So removing a tool never hides what it saved.
- **Two tools that describe the same name:** the first one by name counts, and Flab says so in the Tools workspace.
- **An action appears wherever its kind does:** under `⋯` in a panel, in the list of shared things, and in the commands.
- **`run` names a [command](#a-tool-that-runs-commands) of the same tool,** such as `send: bash send.sh {id} {text}`. The values are fields of the thing, its `id`, and what the tool that asks adds.
- **The tool has to be allowed too,** [once for all its commands](#what-you-allow). Flab asks when it is needed for the first time.
- **`confirm: true` always asks a person.** Without it, Flab only asks when another tool wants the action.
- **A name that nobody describes is no mistake,** because the tool that does may not be installed. Only a name that looks like a mistyped one of Flab's is.
- **A tool that asks can't replace a value that the thing has,** and can't add one that the command doesn't know. If the command needs more than the thing has, the action works only for a tool that adds it. From Flab's own button it's refused, with the name of what is missing.
- **What the command prints isn't kept.** If it fails, its last line is the reason.

See [0017](decisions/0017-tools-communicate-through-flab.md#a-tool-adds-kinds-actions-and-events-under-a-name-with-an-owner).

## Changing Flab's own tools

**Tools > From Flab > Make your own copy** puts the run list, the run viewer or a part of Today into your Flab repository, where you can change everything. Your copy takes the place of the original in the workspaces.

- **The run list and the parts of Today** are `main.ts` and `style.css`. Save, and Flab shows it.
- **The run viewer** is written with Svelte. It works at once. To change it, run `pnpm install` and `pnpm build` in its folder. Its `README.md` says more.
- **A newer version of Flab doesn't change your copy.** The list of tools says when there is a newer original.
- **"Back to the original"** removes your copy, after showing what goes. You can bring it back in its history. Files that Git doesn't have, such as `node_modules`, stay where they are, and Flab names them. What the tool stored stays too.
- **Blocks has no copy.** It shows what the library can do.

On another computer, your copy is next to the original and doesn't take its place. See [0015](decisions/0015-three-ways-to-make-a-tool.md#your-copy-of-a-flab-tool-is-your-tool-and-takes-the-place-of-the-original).

## Workspaces

A workspace is a file, `workspaces/<name>.yaml` in your Flab repository. Ten lines put your tools side by side, and following each other:

```yaml
title: Requests
layout:
  columns:
    - panels:
        - { id: list, tool: flab/run-list }
    - width: 2
      panels:
        - { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }
        - { id: pods, tool: local/pods, inputs: { product: { pin: billing } } }
```

It appears in the navigation, and its name is its address. Save the file, and the page shows it without a reload. A tool that stays isn't loaded again. A mistake costs only what it is about, and `flab check` says the same as the page. A tool with `commands` doesn't start by itself: its place says what it runs and what it is given, with "Open it".

A panel can also be in the file itself, without a tool: `query` and `show` as in the `extension.yaml` of a panel, and each input with its `kind`. It runs no commands, so for those it gets a folder in `tools/`.

```yaml
        - id: waiting
          inputs: { product: { kind: flab/product, follow: workspace.product } }
          selects: { run: flab/run }
          query: { from: flab/run, where: { state: waiting, product: "{product}" } }
          show: list
```

A panel of a tool can set its [settings](#settings) for everybody: `- { id: lately, tool: local/lately, settings: { period: 30d } }`.

**You can make one in the page,** with "New workspace" in the commands or in "Workspaces": empty, as a copy, or from an example that Flab brings, with a name and an icon. The example "What others ask of you" needs a connection called `requests`, which Flab adds if you have none, and "Set it up" on the board asks what of it you want. It is yours, on your computer, until "Save to the file". Its "Add a panel" adds a tool that there is, or makes a new panel with the [form](#three-ways-to-make-a-tool): a panel without a command goes into the workspace, and one with a command becomes a tool in `tools/`. "Workspaces" also changes the order, which decides what Flab opens on, hides one, copies one and removes one.

You can also arrange a workspace in the page, with "Arrange". What you arrange there is yours, and doesn't change the file. It goes into the file with "Save to the file": one commit, which you see first, without pins to what only your computer has, with the [settings](#settings) that you tick, and never a push. See [0099](decisions/0099-a-workspace-is-a-file.md) for why it is like this.

### The workspace file

```yaml
# workspaces/requests.yaml
title: Requests
note: What others ask of my repositories.
layout:
  columns:
    - width: 2
      panels:
        - id: requests
          title: External requests
          selects: { ticket: flab/ticket }
          query: { from: flab/ticket, where: { state: open } }
          show: { board: { columns: container } }
    - width: 1
      panels:
        - { id: pods, tool: local/pods, height: 2, inputs: { product: { pin: billing } } }
        - tabs:
            - { id: runs, tool: flab/run-list }
            - { id: run, tool: flab/run-viewer, inputs: { run: { follow: runs.run } } }
phone: [requests, runs, run, pods]
```

The name of the file is the name of the workspace and its address: `#requests`. It follows the rules for the folder of a tool, and `tools`, `repository`, `setup`, `settings` and `ready` are taken.

**Flab's own** are files of the same kind: `today`, `work`, `runs` and `factories`, in [`crates/flab-core/src/workspaces`](../crates/flab-core/src/workspaces). Copy one of them into your `workspaces/` to change it. A file with such a name takes the place of Flab's only after you pressed "Use the file" there, on this computer, and "Show Flab's own" goes back.

| Field | Meaning |
| --- | --- |
| `title` | Needed. One line, at most 60 characters. |
| `note` | One line below it, at most 120 |
| `icon` | One of `board`, `chart`, `chat`, `check`, `flag`, `list`, `people`, `star`. Without it, the first letter of the title. |
| `layout: { columns: [ … ] }` | Needed. From left to right, each with `panels` from top to bottom. |
| `flows: true` | The page scrolls, each column fills up on its own, and panels are [as high as what they show](#how-high-a-panel-is). Its columns can have no `columns` within them. |
| `joined: true` | For a workspace that one works in all day: the panels reach the edges and have a line between them in place of a frame each, and there is no row with the title above them. What that row has is then in the menus of the panels, under "This workspace", and in the commands. Not with `flows`. A phone shows it as every other one. |
| `phone` | The order on a phone. Panels that it leaves out come after it. Without it, the order of the file. |
| `width`, `height` | A share of the room, from 1 to 100. If no column has a `width`, the tools say how much they need (`wide` and `selects`, [above](#extensionyaml)). Without a `height`, it counts as 1. |

An entry of `panels` is one of these:

| Entry | |
| --- | --- |
| A tool | `id` and `tool`: `flab/…` for Flab's own, `local/…` for one of the repository |
| A panel without code | `id`, `query`, `show`, `selects`, `inputs` and `title`, as in [a panel](#a-panel) of its own. The `id` is the title if it has none. One of `flab/ticket` that names a note of your work item may read `flab/work` too. |
| `tabs: [ … ]` | Tools and panels in one place. The first one is in front. What you select brings the tab that shows it to the front, and a tab says if its panel asks for something or has a mistake. |
| `columns: [ … ]` | Columns again, up to three deep. So a wide panel can be above two narrow ones. |

`title` can also be given to a tool, for when there are two of the same. `height` can also be given to `tabs` and `columns`. `flab/automations`, `flab/conversations`, `flab/notes`, `flab/work-list` and `flab/work-item` can have `when_empty: hidden`: the panel stays out while there is nothing to show.

What an input shows is said by the name that the tool gives it:

| Value | It shows |
| --- | --- |
| `{ follow: requests.ticket }` | What the panel `requests` selects as `ticket`. For a conversation that somebody talks in, the name is the input that `talks` names. |
| `{ follow: workspace.product }` | The product chosen at the top. So no panel can have the id `workspace`. |
| `{ follow: workspace.repository }` | The [repository](decisions/0103-a-repository-is-an-address.md) chosen at the top. Only for an input of the kind `flab/repository`. Without a choice, it is all of them. |
| `{ pin: billing }` | Always this one. `{ pin: "acme/shop#318", connection: mine }` for a thing of a connection. |
| `none` | Nothing, until you choose. In a panel without code, `follow: none`. |
| Not in the file | What a tool does when you open it: it follows the first panel that selects such a thing |

In a panel without code, an input also says its `kind`, beside what it shows: `{ kind: flab/ticket, follow: requests.ticket }`.

**At most** 20 panels, 20 inputs in a panel and 100 KB. Columns are never narrower than 240 pixels, and panels at least 180 high: with less room, the workspace scrolls.

| What is wrong | What you see |
| --- | --- |
| It isn't YAML, or has no `layout` that can be read | The last one that worked, and a line with the mistake. A new file is in the navigation with its mistakes. |
| A panel names a tool that isn't there, or has a wrong `query` | Its place says so. Everything else works. A mistake in a panel without code costs the whole panel, and its place stays. |
| An input follows nothing that is there, or goes round in a circle | It shows nothing, and says why |
| A field that Flab doesn't know | A line that says so, and which one was probably meant. It stays in the file whenever Flab changes something else. |

- `flab check` says an unknown panel and a circle. Whether an input's name is one of the tool's, and whether what it follows selects such a thing, only the page says.
- Links aren't read, also not ones that stay in the folder.
- A file with a name that can't be used says so on Today.
- An address that names no workspace is corrected to Today, and the page says so.
- What Flab keeps of workspaces that are gone is for at most 100 of them.

### How high a panel is

In a workspace that flows, such as Today, a tool says how high it is. The library does that by itself if the first message has `flows: true`, and says it again whenever it changes. The first time, it waits until what the tool asked Flab is answered, for up to 12 seconds. A page that doesn't use the library sends `{ type: 'height', height }`. A panel gets at most 560 pixels, and longer ones scroll inside.

So that nothing moves while such a page loads, a panel is seen once it and those before it have said their height. After a second, one that was on this computer before is seen as high as it was then, and holds up nobody. After 6 seconds all are seen.

## How tools work together

Tools never call each other. Everything goes through Flab:

| Way | Example |
| --- | --- |
| **Selection** | You click a run in the list, and every tool that follows the list shows it. A tool that follows can choose there too, with `flab.choose(input, ref)`. See [0004](decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it). |
| **Shared data** | One tool saves a note, and the others that read it hear that they should read again. See [0017](decisions/0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again). |
| **Actions** | An extension adds "Restart" to pods. It appears wherever a pod is shown, and agents can use it too, with your approval. |
| **Events** | A tool says "checked" about a run, and each tool that listens hears it. Nothing starts by itself yet. |

**What the person presses in your tool happens at once.** Flab's page says what was done. Two things ask first, in Flab's own words: cancelling a run, and opening an address that your tool put together, once for each server. An address that is in a ticket, exactly as the tool got it, opens without a question. See [0014](decisions/0014-isolated-tools.md#what-you-press-in-a-tool-happens).

**Flab does it only right after a click or a key in your tool.** Otherwise the answer is no: `refused` for an action, and `false` for a link. Questions come at most twice in three seconds, and opening the commands with Ctrl+K counts as one of them. About one that comes too soon, Flab's page tells the person itself, so your tool needs no words for it. A link has to be `http` or `https`, and opens in a new tab that doesn't know where it came from.

**What a panel shows is your choice.** It starts with the first tool that selects something of the right kind, whichever of them you open first. `⋯` in its bar lists everything that it could follow, or keeps what it shows now. Flab refuses connections that go round in a circle, and says which ones those are. It also drops answers that belong to an earlier selection.

**A tool that shows a conversation can ask for the map of its agents.** It calls `flab.show` with a `flab/agent`, after a click or a key. Flab opens its own Agents tool in a panel directly after the asking one, for the conversation that this panel shows, and uses the same panel again the next time. The tool can't choose another tool, a conversation, a place or a size. See [0081](decisions/0081-every-way-of-working.md#the-folded-line-asks-flab-for-the-map).

**A factory is changed as a draft.** `flab/factory` has the `text` of `factory.yaml`, the `plan` that Flab reads from it and its `problems`, and the same for a `draft`. `flab.request('flab/factory.draft', ref, { revision, text, base })` keeps a draft, or throws it away without `text`. `base` is what you read, and `outdated` means that someone else changed the draft. `flab.request('flab/factory.save', ref, { revision })` asks the person to commit it. See [0004](decisions/0004-factories-in-yaml.md#a-tool-keeps-a-draft-and-only-you-save-it).

**Shared things are files,** with their whole history and who wrote each change. A change names the revision that the tool saw. If somebody was faster, the tool gets `outdated`, and nothing is lost. See [0003](decisions/0003-definitions-and-records.md#shared-things-are-files-that-only-grow).

**A work item is made and changed through Flab.** `flab/work.create` asks for one with a text and maybe a product, and Flab shows you all of it first. `flab/work.change`, `flab/work.close` and `flab/work.reopen` name the revision that the tool saw, and `flab/work.change` answers `outdated` if the same field changed since, with the `revision` that the item was at then. Read it until it is at least there before you say what changed, because the news of a change can come later than the answer. A date can be in words, such as `tomorrow at 10`. `flab/run.start` opens Flab's own form, where you choose the product and the factory. `flab/branch.check` opens the one for a pull request, which first says whose code would run on your computer. A panel of tickets has a “Check it here” button on each open pull request of GitHub or Forgejo, and its line ends with what that said, such as “Checks passed here”, if the panel reads `flab/work`. `isPullRequest` and `checkedHere` are for a tool of your own. Two more calls change nothing: `flab.show(ref)` goes to where Flab shows a thing, a run in Runs and a work item in Work, only after a click or a key, like everything that moves you. `view.history(work)` reads every change of a work item that the tool may read, and `view.notes(work)` the [notes of a goal](decisions/0104-a-goal-and-its-notes.md#3-notes) with their versions: plain text that agents may have written, so show it as text. No tool can change them. `flab/work.notes` opens Flab's form, where you do, and `patchOf(before, after)` makes the difference that `diff` shows. See [0032](decisions/0032-work-items-in-files.md#what-a-tool-may-do).

**Actions and events are in a journal.** Flab writes an action down before it starts. If nobody saw how it ended, Flab says `unknown`, and doesn't try again by itself. See [0003](decisions/0003-definitions-and-records.md#a-journal-before-anything-happens).

So any tool can be removed or replaced without breaking the others.

### Notes of products

A tool with `reads: [flab/note]` lists the [notes](factories.md#notes-of-a-product) of all products, by product and name, and reads one with the id `<product>/<name>`: its text, its fields, what is wrong with it and the commits that changed it. They are the files as they are now, so one can be `uncommitted`. `files_changed` says how many files that a note is about changed since somebody confirmed it, and `flab/note` is a source of [queries](decisions/0089-dashboards-are-configured.md). `view.list('flab/note', { connection: 'local', kind: 'flab/search', id: words })` gives those that have all of the words somewhere. See [the types](../ui/tool/src/model.ts).

### Where it is kept

All of it is in Flab's data folder, as plain JSON. SQLite has an index, which reads only what was added since the last time. If a file got shorter or disappeared, all of them are read again. See [0003](decisions/0003-definitions-and-records.md).

**A shared thing is `records/<owner>/<kind>/<id>.jsonl`,** with a line for each change. Each line has all of the data, and the revision is the number of lines:

```json
{"at":"...","type":"record.created","by":{"who":"tool","claimed_name":"local/notes","through":"page"},"data":{"text":"Traffic doubled"}}
{"at":"...","type":"record.changed","by":{"who":"person","through":"page"},"data":{"text":"Traffic tripled"}}
```

- An id can be the tool's own, such as `shop/web-7`. In the name of the file, everything but letters, digits, `-` and `_` is written as `%2F`, so no id can lead out of the folder.
- Data is a JSON object of at most 256 KB. Numbers keep every digit: Flab uses `float_roundtrip` of `serde_json`. Without it, reading `0.30000000000000004` could give a number that is not quite the same, and a tool would hear of a change that nobody made.

**What a tool keeps for itself is one file,** `stored/flab/run-list.json` or `stored/local/notes.json`, of up to 5 MB. When a tool asks for a key that the core doesn't have, and the browser does, the page gives it to the core. The core takes it only if there is still nothing. The page deletes its own copy after the core said that it has the same value. If the core has another one, the browser's copy stays there, unused.

**The journal is a file for each month,** `journal/2026-12.jsonl`:

```json
{"type":"event","id":"k3v9...","at":"...","by":{...},"event":"acme/run.checked","about":{...},"data":{...}}
{"type":"action.asked","id":"p2x7...","at":"...","by":{...},"action":"acme/note.send","title":"Send","from":"local/notes","on":{...},"values":{...}}
{"type":"action.ended","id":"p2x7...","at":"...","result":"done"}
```

- What you change through a connection has `change.asked` and `change.ended`, and a table of its own in the index.
- An event has up to 16 KB of data. A tool gets those in its `listens` from the moment it is opened, and asks for earlier ones with `flab.events()`.
- Flab's stream says `event.published`, `action.changed` and `change.changed`. A client that doesn't know them can ignore them.

### How a tool hears of changes

A tool hears "read it again", and nothing else: `watch` runs again with the same reference and `view.isUpdate` set to `true`. [The library](../ui/README.md#showing-what-changes) says how to use it.

**A tool can read 500 different things at once,** over all its inputs, and wait for 1,000 answers. More are refused with a sentence, because Flab reads all of them again when something changes. A list or a query has many things in one. Flab works on 20 requests of a tool at a time, and the others wait for their turn. After a change it reads again what is open, 4 at a time for all tools together, and what Flab itself shows doesn't wait for them. A tool can follow 20 conversations at once.

- **The message doesn't say what changed.** In the protocol it is the message for a new input, with the same reference and a new number. So an answer to an older question is dropped. A tool is told once, until it reads again. A hidden tool is told too, and can wait until it's visible. Blocks keep your place when they get new data.
- **The shell knows what each tool has read.** It keeps every record and list that is on the page, once for all tools. After an event, it reads the ones that the event could be about again, and tells only the tools whose answer is different now.
- **All tabs share one stream of events.** The tab that holds a lock (the browser's Web Locks) reads the events and passes them on over a `BroadcastChannel`. When it closes, another tab gets the lock and goes on after the last event.
- **After losing the connection,** the page tries again after 0.25, 0.5, 1 and then every 2 seconds, and goes on after the last event. If the core doesn't know that event any more it sends `reset`, and the page reads everything again. The page also counts 40 seconds of silence as a lost connection, because the core says something every 15.
- **Products and factories have no events,** because you change their files with your own editor. The page reads them again when you come back to it.
- **Evidence isn't kept in the page.** It is large, and it doesn't change once its stage is over.

See [0017](decisions/0017-tools-communicate-through-flab.md#when-something-a-tool-has-read-is-different-its-watch-runs-again).

### Following something that grows

`view.entries` reads a page of a conversation, and `view.follow` gives only what is new after that. [The library](../ui/README.md#following-a-conversation) has both calls.

- **An entry is what a person sees as one thing:** your message, an answer, a tool call, a request, or a note from Flab. Its number is unique in the conversation, and it says which agent it belongs to. The core makes the entries from the record and keeps them in a database of their own. It can be made again from the files, with the same numbers.
- **Long content isn't in an entry.** The entry of a changed file has its path and the number of lines. The change itself is `flab/evidence`, as in a run, and is read when somebody opens it. A tool needs both `flab/evidence` and `flab/conversation` for that.
- **So is the change of a whole turn and of the conversation,** from [the trees that the runner keeps](decisions/0061-a-conversation.md#the-change-of-each-turn). A tool lists them with `view.changes(conversation, { turn })`: the files of one turn, or of all without `turn`, and in `patch` the reference of their lines. `missing` says why there is nothing, such as for a turn that still works. It needs both kinds too.
- **A picture in a message is only named there,** with its kind, size and name. Flab's own tool gets the picture itself with `view.picture`. For any other tool that is refused ([0057](decisions/0057-the-field-is-flabs.md#pictures)).
- **`entries` gives the newest first,** and its `end` says how far the record went at that moment. `follow` goes on from there, until the input points at something else or the tool closes.
- **There is no connection for each conversation.** While a conversation is working and a page follows it, the core looks at the size of that one file every 25 ms. If it grew, the page's stream says `conversation.grew` with the id, and the page asks for the parts after the last one that it has: `GET /api/conversations/{id}/entries?since=…`.
- **After a new start of the core or a lost connection,** the page asks again from the last part that it has.
- **`read` gives a conversation's title, state, place and agents,** and not its entries. A tool of your own gets [the fields below](#what-read-gives-of-a-conversation), without `wanted` and `came`, and only `yes` for `failed`. `watch` runs again when one of these changes.
- **A list says of each one** since when it is in its state (`since`), that the latest turn ended without an answer (`failed`), that a message of yours can't be sent (`held`), your last message (`wanted`), what came back (`came`), and a number that grows when something comes for you (`mark`). See [what each one is](decisions/0061-a-conversation.md#what-a-list-says-of-each-one). In a list, a tool of your own gets [the same fields as with `read`](#what-read-gives-of-a-conversation), as far as a list has them. In a list and a query, it gets no `wanted` and no `came`, and only `yes` for `failed` and `held`.

See [0017](decisions/0017-tools-communicate-through-flab.md#a-tool-can-follow-something-that-grows-and-gets-only-what-is-new).

### What `read` gives of a conversation

This is all that a tool that isn't Flab's own gets, also in a list. A field that isn't here isn't given, also when it is new, and also inside of another one.

| About | Fields |
| --- | --- |
| What it is | `ref`, `title`, `product`, `repository`, `folder`, `work`, `works_on`, `makes` with `tool`, `workspace` with `name`, `turn`, `set_by` and `kept`, `tools`: of each one `name`, `title`, `revision`, `new`, `at`, `decided` and `commit` |
| Its engine | `engine`, `model`, `mode` with `mode`, `name`, `asks` and `paid`, `runner`, `opened` with `at` and `mode` |
| Its state | `state`, `reason`, `turn`, `turns`, `started`, `started_by`, `changed`, `since`, `closing`, `held`, `failed` with only `yes`, `mark`, `unread`, `answered`, `problems`, `unsure` |
| Its place | `place` with `type`, `repository`, `commit`, `path` and `flab`, `copy`, `copy_removed` with `at` and `files`, `branches`: of each one `id`, `name`, `commit` and `failed`, `files`, `size` |
| Its agents | `agents`: of each one the same as [of an agent of a connection](#what-a-tool-gets-of-an-agent), `started_elsewhere`: of each one `agent`, `server` and `task`, `there`, `usage` with `tokens`, `cost` and `without_agents` |
| Messages that wait | `waiting`: of each one `id`, `at` and `by` |
| Open requests | `open`: of each one `id`, `at`, `agent` and `kind` |

- **Of what a request asks for, `agents` has one line:** `asks` is up to 300 characters of it. All of it is in `entries`, and the text of a change is evidence, which needs `flab/evidence` too.
- **`doing` of an agent is its latest tool call,** until that ends.
- **What a message says is in `entries`** as soon as it is sent.
- **In the types, `text` of a message that waits and `request` and `only_skip` of an open request can be missing,** because only Flab's own tools get them. So a strict type check wants you to handle that.
- **To point at a conversation elsewhere, a tool needs `flab/connection` in `reads`,** and a look at that connection has to have listed it, or you opened it. That counts for `flab.show`, `flab.select`, `flab.choose` and every request about it. For what it shows as one of its inputs, a tool needs no `flab/connection`, for as long as it shows it. It still has to be listed, or opened lately. `flab/work.create` on a ticket needs `flab/ticket` in the same way. Whether the right or the look is missing, the answer is the same: `show` and `choose` give `false`, and the others one sentence that names both. If Flab needs a press for it and there was none, it says that first.
- **`flab/conversation.draft`, `.comment`, `.back`, `.aside` and `.stop_agent` need `flab/conversation` in `reads`,** which an input of that kind puts there. Without it, the request is refused for every conversation in the same words.
- **`flab/branch.check` needs `flab/ticket` in `reads`.** Without it, the answer is the same as for something that isn't an open pull request.
- `there` is only in a conversation elsewhere, and has `service`, `container`, `seen`, `word` and `can`.
- **`folder` and `place` have whole paths** on this computer. Neither names a file: which ones went along into the copy or weren't committed is only for Flab's own tools, and `files` is how many there are.
- **Who did something** (`started_by`, and `by` of a message that waits) has `who`, `through`, `claimed_name`, `run`, `stage`, `visit`, `attempt` and `conversation`, as far as they are known.

### Going back and going on aside

A tool can offer to go back to before a message of the person, or to go on from there in a second conversation ([0061](decisions/0061-a-conversation.md#going-back-and-going-on-aside)):

```ts
// Before this message, in the same conversation. Flab puts `text` into the field.
await flab.request('flab/conversation.back', conversation, { before: entry.id, text: entry.text })
// Until the next message: takes the latest one back.
await flab.request('flab/conversation.back', conversation, { undo: back.id })
// A second conversation from before this message, in the same panel.
await flab.request('flab/conversation.aside', conversation, { before: entry.id, text: entry.text })
// Without `before`: from now, in a panel beside this one, as for a question on the side.
await flab.request('flab/conversation.aside', conversation, {})
```

- It needs a press, and the conversation has to be open. For a tool that isn't Flab's own, Flab then asks the person.
- `harness.operations.go_back` and `go_aside` of the conversation say whether the engine can do it, and why not.
- `done` of going back means that it began. `backs` has each one, with `state` (`going`, `done` or `failed`), `left` (files that stayed, and why), `also` (files that had changed outside of the turns) and `can_undo`. `aside_of` says where a conversation came from, and `limits` what neither of them does.
- The entries that were left stay there. The note `went_back` has in `since` the number of the first of them, and `undone` names in `undoes` what counts again.

### Comments at the field

A tool that shows something which an agent made can let the person comment on it. The comment waits as a card at the field of the conversation, and goes with the next message:

```ts
await flab.request('flab/conversation.comment', conversation, {
  key: 'notes.md 12',
  title: 'notes.md, line 12',
  text: '+Round each line',
  comment: 'Only the total',
})
flab.watchComments('conversation', (comments) => draw(comments))
```

- **`key` is yours,** of at most 500 signs. The same key again changes that comment, and an empty `comment` removes it.
- **`title` says what it is on, `text` is exactly that,** and the agent gets all three. A `title` has at most 200 signs, and `text` and `comment` at most 20 KB each.
- **It needs a press in the tool,** such as on a button or `Enter`, and the conversation has to be open at the field. Otherwise it is `refused`, with a `reason`.
- **Words that nobody added yet are yours to keep.** `writing(flab.store, 'writes')` from `@forkline/flab-tool/writing` does it, for each conversation.
- **`watchComments` has those of your tool that still wait,** each with its `key` and `comment`. Not those of other tools, and nothing else of the field. Once the message is sent, they are gone.
- At most 50 wait at one field. Nothing sends them but the person.
- **Without `comment`, it is a passage that the person chose,** such as from an answer, and one of the 10 cards of a message.
- **`at` is a number that means a place to your tool.** A press on the card calls what you gave to `flab.onGo`, with that number, if your tool still shows the conversation above its field.

### Showing the change at a file

`flab.show({ ...conversation, file: 'src/receipt.ts' })` opens the change of the conversation that your tool shows, beside it, at this file. It needs a press in the tool, as every `show`. A tool that shows a change itself hears of it with `flab.onFile((path) => …)`. That can come before its inputs, and the path is only a wish: look it up in what changed. With `flab.onAll(() => …)` it hears that the person pressed what counts all changes, such as "3 files changed": show all of them then, if it shows a part.

A tool that shows a conversation can show a message before Flab has it: `flab.onSending((message) => …)` gives its `conversation` (`null` for the first one of a new conversation), `at`, `text` and the titles of its cards as soon as the person sent it, and `null` once it arrived or went back into the field. Show it so that nobody takes it for one that was sent, and take it away when its entry is there.

### Finding words in your tool

```ts
flab.onFind(() => openMyBar())
```

Then the menu of the panel has "Find in it", and Flab's keys for finding call this: in your tool, in its panel and in its field. They are `Ctrl+F` unless the person [chose others](decisions/0014-isolated-tools.md#the-keys-of-flab-are-a-list-that-you-can-change). Flab takes them in your page, so you don't watch for any key. Without `onFind`, the browser's search opens.

## Themes

See [Design](design/README.md) for the prototypes and the values of each theme.

Every workspace has the layout that suits its work, and all of them share one theme. A theme is a YAML file with colours, type, spacing and shapes. Flab passes it to every tool, also when it changes while the tool is open, so extensions match without extra work. In CSS a tool uses variables such as `--flab-text` and `--flab-kinds-run`. The typefaces come with the theme, so a tool needs no network for them.

- **Paper** (light) and **Night** (dark) are the default. They are one design and follow the system setting.
- **Ink** and **Blueprint** are optional.
- Each kind of thing, such as a run or a product, has its own colour in every theme.
- Where the navigation sits (narrow bar, side, top or dock) is a separate setting. The default is the narrow bar.

## The default view

Flab opens on **Today**. It answers "what needs me, and what do I do next?", and it's an ordinary workspace made of ordinary panels. You can close each one, make your own copy of it and change that.

| Order | Panel | Comes from |
| --- | --- | --- |
| 1 | **Needs you:** questions of runs and conversations, reviews, what stopped, and what to look at again | Flab, your trackers |
| 2 | **Agenda:** appointments and tasks | [Your daily file](#the-daily-file). A calendar connector later. |
| 3 | **Now:** the work item that you chose, and its next step | Flab |
| 4 | **Look again today:** what comes back today, and old work as one count, once a week | Flab |
| 5 | **[Since you looked](#since-you-looked):** what came out, and what Flab couldn’t see | Flab, your trackers, your connections |
| 6 | **Waiting:** on someone, or on a deployment | Flab |
| 7 | **End of the day:** a draft of what was done and what carries over, to correct and copy | Flab |

- It shows a few items, most urgent first, and never a wall of warnings. [0019](decisions/0019-today.md#what-needs-you) has the rules.
- A row leads to where you act: a run, a work item, or a pull request in your browser.
- If something couldn't be read, it says what.
- A panel here is as high as what it shows. Your own tools get that without doing anything. See [0099](decisions/0099-a-workspace-is-a-file.md#how-much-room-a-panel-gets).

### What needs you

One set of rules decides it, for Today and for the column "Needs you" of [a board](#tickets-on-a-board). Whatever is in that column is on Today too. Today has more, because runs without a ticket, conversations and work items can need you as well. The most urgent is first, and each row says why it's there:

| Order | Why | Leads to |
| --- | --- | --- |
| 1 | A run asks something, an engine in a conversation does, or an agent of a connection does | The run, the conversation |
| 2 | Your review is wanted | The pull request |
| 3 | A run, a conversation or a foreman elsewhere stopped half way, or a message of yours can't be sent | The run, the conversation |
| 4 | A work item is to look at again, or the date that it waited for is there | The work item |
| 5 | The checks of your pull request failed | The pull request |

Within 1 and 2, whoever waits longest is first. In the others, the newest is.

- **Nothing twice.** A ticket, the work item that was made from it and the runs of that item are one row, with the most urgent reason. The row names the others behind it: "Also: ...".
- **One thing differs from the board.** When a ticket is closed while its run still asks you something, the board says "Done" and Today still has the run.
- **Five rows,** and a button for the others. Only the ones where somebody waits for your answer have a colour.
- **A conversation or a foreman elsewhere that stopped half way counts for a week.** After that it's only old.
- **A message of yours that can't be sent counts however old it is,** because it still waits.
- **A day without anything says "Nothing needs you."** If a source couldn't be read, a sentence names what is missing, and it says "Flab knows of nothing that needs you."
- **You read a question here, and answer it where it is.**

"Look again" of a work item can be a day or a moment:

| "Look again" says | It's under "Look again today" | It's under "Needs you" |
| --- | --- | --- |
| A day | All that day, because you choose when | After midnight, if you didn't |
| A moment | From midnight | From that moment on |

The other panels follow the same way, and nothing is in two of them:

| Panel | What is in it |
| --- | --- |
| **Now** | The work item that you chose. Without one, it offers up to three that can go on. |
| **Look again today** | What comes back today. Also the old work: open items that nothing happened to for four weeks, and that have no date. That is one count, on one day a week, and "Not this week" ends it earlier. |
| **Since you looked** | What came out, below |
| **Waiting** | Open items that wait for someone or something, the soonest first |
| **End of the day** | A draft in Markdown of what Flab knows: items closed today, runs that ended, conversations, new items, what carries over and what is for tomorrow. It's there from 16:00 on, and earlier with a button. Once you change it, Flab doesn't touch it any more, until you ask for a new one. You copy it to where you keep it. The next day it's gone. |

Your own takes the draft's place in that panel once you set it: a message that you run when you finish for the day, with `eod` in Commands or `flab eod` ([0021](decisions/0021-triggers-in-products.md#one-of-your-own)). Flab draws it, and no tool can read it.

**In your own tool,** the rules are functions of `@forkline/flab-tool`: `readFacts`, `needsYou`, `sinceYouLooked`, `asksOf`, `comesBack`, `isDue`, `isForgotten`, `waitsFor` and `asTimePasses`. `queue` puts conversations in the order of the workspace "Queue", with the reason of each, from what you give it. Leave out what the person did with them (`done`, `later`, `pinned`), which no tool learns, and the order is still right. What you chose, the last look and the draft are in the small storage of each tool, so all your browsers share them.

`readFacts` with `flab/connection` in the kinds has Flab ask the connections that give agents, at most every five minutes, and only while your tool is on the screen. `view.list('flab/connection', { connection: 'local', kind: 'flab/within', id: '300' })` is the same without the rest: every connection with its agents, where an answer that isn't older than so many seconds is good enough. Less than 60 counts as 60. With a conversation in its place, it is the agents that this conversation started there, and your tool needs `flab/conversation` in `reads` too. A tool that isn't Flab's own gets no addresses and no reports of those agents, so it can't join them to pull requests.

#### What a tool gets of an agent

This is all that a tool that isn't Flab's own gets of each one, of a conversation and of a connection: `ref`, `parent`, `id`, `title`, `state`, `kind`, `started`, `ended`, `since`, `seconds`, `repository`, `container`, `place`, `role`, `stage`, `word`, `doing`, `asks`, `asked`, `waits_for`, `spans` with `state`, `from` and `to`, `tokens` with `input`, `output` and `total`, `cost` with `amount` and `currency`, `folded`, `seen`, `can` and `cannot`. `session` and `task` say to which conversation it belongs, so they are there only if `flab/conversation` is in `reads` too.

### Since you looked

What came out since your last look on an earlier day, the newest first. It stays all day, so a reload doesn't take it away.

| A row for | If | It says |
| --- | --- | --- |
| A run | It ended | How, its branch, and "Flab's checks passed" if every stage with checks passed them |
| A conversation | A turn ended, and you haven't had it on the screen since | "Answered", and how many files that turn edited, as far as the engine showed it. What only a command changed isn't counted. |
| A pull request | It was opened, merged or closed | Who made it, and "Checks passed on GitHub" or where it is |
| An agent of a connection | A run or task of its own ended | "Forkline says", and what it left |

- **What needs you isn't here,** and nothing is in both lists.
- **One thing is one row.** A pull request, the agent that reported it, the run and the work item are one, joined by addresses and by the links that Flab has, never by a title. An agent that reported several pull requests is a row of its own.
- **What left nothing is one line with a number,** which opens: a run that succeeded without a branch or was cancelled, and an agent that ended without a pull request or an answer.
- **Ten rows,** and a button for the others.
- **What Flab couldn't see is said below the rows:** a source that didn't answer, and since when; one that asked to be left alone; Forkline, which is read only 2 days back; a connection that gives only open pull requests; and Claude's cloud, of which Flab sees only what reached a pull request. That last line you can close for good. With any of these, an empty list says "Flab knows of nothing that came out", not "Nothing came out".

If you made your own copy of **Finished**, it stays as it is, with runs only. The tool is still called `flab/finished`, so a workspace that names it needs no change. "Back to the original" gives you the new one.

### The daily file

If you keep a Markdown file for each day, Flab can show its agenda and its tasks. Choose the file in Settings under “Your day”, or write one line in `settings.json`, which is in Flab's data folder:

```json
{ "daily_file": "~/notes/{year}/{month}/{day}.md" }
```

Flab reads two sections and ignores everything else:

```markdown
# Agenda
09:30-09:45 Standup
15:30 Call the printer

# Tasks
- [ ] Ask Kim about the invoice
- [x] Order paper
```

- **Flab never changes the file,** and keeps nothing of it.
- **A task can become a work item.** Choose it, and Flab shows you the words first. The file stays as it is.
- **Other headings:** `{ "path": "...", "agenda": "Termine", "tasks": "Aufgaben" }`.
- **A tool of yours** gets these lines with `reads: [flab/day]` and `view.read({ connection: 'local', kind: 'flab/day', id: 'today' })`. It never gets the path or the rest of the file.

**What Flab reads, exactly:**

- **The line begins with `/` or `~/`.** `{year}`, `{month}` and `{day}` are filled in, with two digits for the last two. Nothing else in braces works, and neither does `..`.
- **A section is below any heading that says "Agenda" or "Tasks".** Their order, their level and capital letters don't matter. It ends at the next heading of the same level or a higher one.
- **Only today's file.** Today begins at midnight where you are, which the page says. The times of the agenda are moments there.
- **While somebody looks, the page asks every five seconds.** The core reads the file for each question.
- **The same task on another day is another thing,** because some come back every day. The agenda shows if there is an open work item with the same words.

| Section | What counts | Examples |
| --- | --- | --- |
| Agenda | A line that begins with a time, and maybe an end | `10:00 Standup`, `- 9:30-10:15 Review`, `4:30 pm: Call Kim` |
| Tasks | A line of a list with a checkbox | `- [ ] Fix the rounding`, `- [x] Done` |

Everything else is ignored: other lines, blocks of code, times that don't exist, and signs that mean something only to you, such as `[>]`.

| The file | Flab |
| --- | --- |
| Isn't there | Says so, and also if the folder is gone |
| Is reached by a link | Reads it, and says where it really is |
| Is larger than 1 MB, a folder, a pipe, or not UTF-8 | Doesn't use it, and says why |
| Changes while Flab reads it | Reads it again, up to five times |
| Has thousands of lines | Takes 200 for the agenda and 500 tasks, 300 characters of each, and counts the others |

Flab shows you below the tool which file it is and what is wrong with it. Why it is like this is in [0019](decisions/0019-today.md#the-daily-file).

## Sharing

An extension is a folder in Git, and one that isn't open does nothing in the background. You can add tools, panels and connectors that somebody else wrote:

On Flab's page, open "Tools", then "Add or change them" under "From others", and write an address or a folder into the field. In a terminal:

```sh
flab add https://code.example/acme/tasks         # the newest commit
flab add https://code.example/acme/tasks@v1.2.0  # a tag, or a whole commit
flab add ./tasks                                 # a folder on this computer
```

Flab gets one commit, runs nothing of it, and asks you once. First comes what it can do on your computer, above all the commands that it runs, then what each part reads and changes, and the line that Flab writes into `extensions.yaml` of your Flab repository. Nothing counts before you press "Add", or type `y`. **Nobody checked it,** and a command of it can do whatever you can, so read what it runs.

**After a `git pull`** that brought extensions of a colleague, Today and Tools say how many wait for your yes. Nothing is fetched before you press that.

| | |
| --- | --- |
| `flab extensions` | What you have, and whether something waits for your yes |
| `flab add` | One question for all that others added to your Flab repository, such as after a `git pull` |
| `flab extensions update acme/tasks` | Shows what changed, and uses it after your yes. Until then the old one goes on. The page does it at once if the new one can do nothing more, and says what changed. |
| `flab extensions remove acme/tasks` | Takes it out, with what its tools stored |
| `flab extensions copy acme/tasks` | Copies it into your Flab repository, so that you can change it. The first line of each `extension.yaml` says where it is from. |

- **Its tools are called `acme/tasks.board`,** and yours stay `local/board`. A workspace names it like that, and a connection says `uses: acme/tasks.forge`.
- **Factories and skills can't be added,** because they lead an agent that has your rights. The question names them.
- **To turn one off** without removing it, use the recovery screen at `/recovery`. `flab serve --safe` starts without any.
- **To let others add yours,** put it into a Git repository that they can read. If it is one tool, its `extension.yaml` can be at the top. Several go into `tools/` and `connectors/`, as in a Flab repository. Try it with `flab add ./folder` first.

The page has "Update", "Remove" and "Make it mine", which is `flab extensions copy`. "Update" happens at once if the new version can do no more than before. The page says then which commands start something else, shows the difference, and has a button for the version from before. Otherwise it asks first.

### Giving yours away

```sh
flab share                                       # what there is to share
flab share tools/board connectors/forge --licence MIT
```

Flab makes a new folder next to your Flab repository, or where `--to` says, with only what you chose, a README and a Git repository of one commit. **It sends nothing anywhere.** It says what to type to push it, and `flab add ./board-shared` tries it first.

Before it writes anything, it shows you:

- **every file** that becomes public, and what stays out, such as links, hidden files and what Git ignores,
- **each place to look at,** by file and line: what looks like a token or a key, your values from connections and panels, their servers, home folders, your name and address. Flab says what kind of thing it is and never repeats it. **The search can't find everything,** so read the files too,
- **who the commit is by.** The e-mail address becomes public. Choose another for it with `--author "Ada <ada@example.com>"`.

**If Flab ends in the middle of this,** the next Share removes the folders that it was working in: its own in Flab's data folder, and the half-made one next to where yours goes, which Flab had written down. While another Share of the same data folder is at work, it removes nothing. It follows no link. A half-made folder stays if Flab's data folder is gone or another, or if the way to it has become a link: it is hidden, its name starts with `.flab-share-`, and you can delete it.

It passes `flab check` first, and a tool that needs the kind of another one has to go with it. Without `--licence`, and `--licence-file` for its text, others may look but in general not copy it. Factories and skills can't be shared this way yet.

**On Flab's page** it is "Share" next to your own tools in Tools, next to your connectors under "Connections" there, and at the top of a workspace of yours.

- **What belongs together is ticked for you,** such as a workspace with the tools it shows, or a tool with your connector for what it shows. Leave out what you like: it says what others miss then.
- **The places come before the files.** A line with several private things is one place, which names them all. Each shows the lines around it, with what looks private hidden until you press. "Make the folder" works only after you ticked "I looked at it" for each one. Nothing is ticked for you, and Flab chooses no licence.
- **A file that changes meanwhile** is shown again, and it says which. Your ticks for that file are gone.
- **At the end** you have the folder, the commands to push it, each with "Copy", and what somebody else types to add it.

A list isn't built yet. How all of it works is in [0072](decisions/0072-what-an-extension-is-made-of.md#adding).
