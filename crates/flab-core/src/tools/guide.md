# Writing a tool for Flab

A tool is a folder with an `extension.yaml`. It's shown in a panel, next to other tools.

| It needs | Write |
| --- | --- |
| Rows, a board, bars, a line or a number from one question | A panel: only `extension.yaml`, with `query` and `show` |
| Several questions, a calculation, buttons, fields, a picture, or lines as they arrive | `extension.yaml` without `query`, and `main.ts` |

`flab check <folder>` finds mistakes in both, with the line and what to write instead. It doesn't check types.

## extension.yaml

| Field | Meaning |
| --- | --- |
| `kind` | Always `tool` |
| `title` | What the person sees |
| `wide` | `true` if it needs room, such as a board. A tool with `selects` is 300 pixels wide without it. |
| `inputs` | What it follows, each with a name and a kind: `{ run: flab/run }` |
| `selects` | What other tools can follow, in the same way |
| `talks` | The input with the conversation that it shows. Then Flab puts the field to write in and the questions of the agents below the tool, so never make your own. Not for a panel. |
| `reads` | Other kinds that the code reads. It can always read those in `inputs` and `writes`, and no others: not those of `selects` or `requests`. A panel doesn’t need it, except `reads: [flab/work]` for what was noted on the work of its tickets. |
| `writes` | Kinds that it saves. Never one of Flab's own. |
| `requests` | Actions that it asks for |
| `kinds` | Kinds that it adds: `acme/note: { title: Note, row: [text] }`. `row` has the fields for a list. |
| `actions` | Actions that it adds: `acme/note.send: { title: Send, run: send, confirm: true }`. `run` is one of its commands. |
| `events`, `listens` | What it publishes, and what it wants to hear, such as `acme/note.sent` |
| `commands` | What it runs on the person's computer |
| `query`, `show` | Only for a panel |

Names that a tool adds have an owner in front, such as `acme/`. `flab/` is for Flab alone. If one of the person's tools already has a name for the same thing, use that one.

## A panel

```yaml
kind: tool
title: Cost by factory
inputs: { product: flab/product }
query:
  from: flab/run
  where: { product: "{product}" }
  since: 7d
  group: factory
  measure: { sum: cost }
show: bars
```

| In `query` | Meaning |
| --- | --- |
| `from` | One kind, or one of the tool's commands |
| `where` | A value for each field, or a list of values: `{ state: [failed, unknown] }`. `"{product}"` is what that input points at. |
| `since` | How far back: `24h`, `7d`, `2w`. Not for commands. |
| `group` | One row for each value of a field: `factory`, or `{ started: day }`, or `week` |
| `measure` | One value for each group, or for everything |
| `sort` | A field. `-started` has the largest first. |
| `limit` | How many rows. 100 if you don't say. |

- `bars` needs `group`. `line` needs `group` by day or week. `number` needs `measure` and no `group`.
- `table`, `list` and `board` show the things themselves. `columns` is a list such as `[title, { field: cost, format: money }]`.
- In a `list`, `title`, `note`, `state` and `id` are names of fields, and `tones` gives a state its colour: `{ Pending: attention }`.
- In a `board`, `columns` is one field, such as `state`, and there is a column for each of its values. `order` names those that are always there: `[open, closed]`. The rest is as in a `list`.
- With `selects`, a row can be selected. If the rows come from a command, `show` needs `id`, the field with the id.
- For a table or a list, write the options below its name: `show: { table: { columns: [title, state] } }`.

<!-- lists -->

## Code

`main.ts` is the start. It can import `.ts`, `.css`, `.json` and images from its own folder, and `@forkline/flab-tool`. Nothing else: no packages, no network, no `localStorage`. To colour code, take `languageOf` and `pieces` from `@forkline/flab-tool/syntax` and `addCodeStyle` and `kindClass` from `@forkline/flab-tool/code`.

```ts
import '@forkline/flab-tool/base.css'
import { connect, table } from '@forkline/flab-tool'

const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const visits = table(document.body, { label: 'Stages', columns: ['stage', 'outcome'] })

flab.watch('run', async (run, view) => {
  if (!run) return visits.show([])
  if (!view.isUpdate) visits.loading()
  visits.show((await view.read(run)).visits)
})
```

`watch` runs again when another thing is selected, and when something that it read has changed. Read only through its `view`. An answer that is late for its selection never arrives.

| Call | What it does |
| --- | --- |
| `view.read(ref)` | Reads one thing. `library/src/model.ts` has its fields. |
| `view.list(kind, of)` | Everything of a kind, or what belongs to `of`, such as the runs of a product |
| `view.entries(conversation, { before, limit, agent })` | What was said and done in a `flab/conversation`: the last entries, or those before one. `end` is where `follow` goes on. |
| `view.follow(conversation, { after, agent }, show)` | Everything after that, as it comes: a new entry, all of one that changed, or `{ entry, add }` with more text. Begin it once, when `view.isUpdate` is false. |
| `view.changes(conversation, { turn })` | The files that a turn changed, or all turns without `turn`. `patch` is a `flab/evidence`: `view.read(patch)` has the lines. `whole[path]` is one too, and `view.read` of it gives as `text` all lines that a changed file has after that change. Needs `flab/conversation` and `flab/evidence` in `reads`. |
| `view.picture(conversation, id)` | A picture of a message. Only Flab's own tool gets it, and for yours it fails. An entry has the picture's name, kind and size: show those. |
| `view.history(work)` | Every change of a work item, the oldest first |
| `view.notes(work, before)` | The notes of a goal with their last versions, the newest first. Plain text that agents may have written: show it as text. |
| `view.query(query)` | The same questions as in a panel. Without a `measure`, each of its `rows` is a thing, with `ref` and `data`. A `cost` in there is `{ amount, currency }`. |
| `view.run(command, values, options)` | Runs a command for this selection, and ends it with the selection |
| `flab.watch(input, show)` | See above. Without an input: `flab.watch((_, view) => …)`. |
| `flab.select(name, ref)` | Tells the others what is selected here |
| `flab.choose(input, ref)` | Selects in the tool that this input follows, after a click or a key. `false` if it follows none. |
| `flab.onSelected(name, show)` | Flab, or a tool that follows, selected something in the name of this tool. Also when the panel opens, with what was selected before. So mark that thing, and don't open anything over the panel. |
| `flab.request(action, ref, values)` | Asks for an action. Only after a click or a key. |
| `flab.run(command, values, options)` | Runs a command |
| `flab.create(kind, data, id)`, `flab.change(ref, revision, data)`, `flab.remove(ref, revision)` | Saves things that every tool can read |
| `flab.publish(event, ref, data)` | Tells the tools that listen |
| `flab.on(event, hear)`, `flab.events(event)` | Hears events from now on, and reads the last ones |
| `flab.describe(kind)` | What some tool says about a kind |
| `flab.show(ref)` | Goes to where Flab shows this run, work item or other thing. A `flab/agent` opens the map of the agents of the conversation that your panel shows, next to it. With the conversation that your panel shows and `file`, a path, it opens the change at that file. Only after a click or a key. |
| `flab.newWork(below)` | Opens Flab’s own field for a new work item, and the person decides. With a work item, the new one is below it. Only after a click or a key, such as a button in an empty place. |
| `flab.open(address)` | Opens a link. Flab asks once for each server, and not for the links of a ticket. Only after a click or a key. |
| `flab.store.get(key)`, `flab.store.set(key, value)` | Small things that only this tool reads |
| `flab.onFind(hear)` | The person pressed Ctrl+F or ⌘F beside your tool, or chose it in the menu of its panel. In your tool itself, the key is yours. |
| `flab.onGo(hear)` | The person wants to see an entry of the conversation that your tool shows. `hear` gets its number. |
| `flab.goOn()` | The person is done with what takes keys in your tool, such as after a press that did nothing. Only for Flab’s own tools does Flab then put the keyboard into the field below: what somebody types into yours never goes to an agent. |
| `flab.onSent(hear)` | The person began a conversation from the field below your tool. `hear` gets its id, before or after your input points at it. |
| `flab.onSending(hear)` | A message is on its way from the field below your tool: `hear` gets it as soon as the person sent it, and `null` when none is any more. Take yours away as soon as its entry is there. Only a tool that reads `flab/conversation` hears it. |
| `flab.onFile(hear)` | The person wants to see a file in the change that your tool shows. `hear` gets its path. |
| `flab.onAll(hear)` | The person pressed what counts all changes of the conversation, such as “3 files changed”. If your tool shows only a part of them then, show all. |
| `flab.settings`, `flab.onSettings(hear)` | The values of your `settings` as they are now, and when one changed |

A setting is something that a colleague may want a little different. Declare it in `extension.yaml`: `settings: { period: { title: From the last, choices: [7d, 30d] } }`. It is one line of text, or one of `choices` of which the first is the usual one; the other words are `hint`, `advice` (what to choose and why, in a sentence) and `optional`. Never a secret. The workspace file and the person set values, and `flab.settings.period` is the one that counts. In a panel without code `"{period}"` in `where` and `since` stands for it. A value is never part of a command line.

- **Call `request` right after a click or a key,** before anything that takes time. Then it happens at once, and Flab says what was done and how to take it back, so ask nothing yourself. Without a click, the answer is `refused`; only `flab/factory.draft` needs none. Cancelling a run asks the person, an answer with a `message` too, and so does what opens a form of Flab’s.
- `request`, `run`, `create`, `change` and `remove` don't throw when it goes wrong. Look at `result`: only `done` means that it happened, and the others have a `reason` to show.
- **A run that waits for the person can be answered where you show it.** It has `state: 'waiting'` and a `question` with `id`, `text`, `options` and the `stage` that asks. Put a button for each option next to the question: `flab.request('flab/run.answer', run.ref, { question: run.question.id, answer: option })`, with `flab/run.answer` in `requests`. The press sends it, so say on the button what it answers, and `watch` runs again when it was sent. Make it easy to see that something waits.
- `view.list('flab/run')` has the newest first, and says no more than `RunSummary`. Where a run is, is in `await view.read(run.ref)`: `stages` has all stages of its factory in order, and `visits` what happened, with the current one last. Read only those that you show, such as the open ones and the last few that ended. What a run cost is there too, in `usage.cost?.amount`, and for many runs at once in the rows of `view.query({ from: 'flab/run', limit: 100 })`. What is missing isn't known, and isn't 0.
- **When an agent makes a tool in a run, that is a run too,** with `run.tool` and without a product. Leave those out of a view of the person's work: `runs.filter((run) => !run.tool)`.
- `flab/work.create` makes a work item from the thing `ref`: `flab.request('flab/work.create', ref, { text, url })`. The first line of the text is its title, and `url` is the address of the thing, if it has one. Flab shows the person all of it first. If there is one for this thing already, Flab offers to open that. On a ticket, it needs `flab/ticket` in `reads`, and the `url` is that of the ticket.
- **A conversation can be elsewhere,** in a connection: then its `connection` isn't `local`. To read it, a tool needs `flab/conversation` and `flab/connection` in `reads`. To show, select or choose it, or to request something about it, it needs `flab/connection`, or shows it as one of its inputs. In each case a look at that connection has to have listed it, or the person opened it lately. `flab/conversation.draft` and `flab/conversation.stop_agent` need `flab/conversation` in `reads` for every conversation, and an input of that kind puts it there.
- **Let the person comment on what you show** of a conversation, such as a line of a file: `flab.request('flab/conversation.comment', conversation, { key, title, text, comment })`, with that in `requests`. `title` says what it is on, `text` is exactly that, and `comment` is what the person wrote. It waits as a card at the field of the conversation, and only the person sends it. The same `key` changes it, and an empty `comment` removes it. `flab.watchComments('conversation', (comments) => …)` has the `key` and `comment` of those that still wait.
- **Go back to before a message of the person, or go on from there in a second conversation:** `flab.request('flab/conversation.back', conversation, { before: entry.id, text: entry.text })`, and the same with `flab/conversation.aside`, each in `requests`. `{ undo: back.id }` takes back the latest of `conversation.backs`, if it has `can_undo`. `harness.operations.go_back` and `go_aside` say whether it can be done. Flab asks the person, so ask nothing yourself.
- A work item says what it was made from: `work.source` has `kind`, `id` and `url`. So a tool finds the items of its things in `view.list('flab/work')`, and their runs in `view.list('flab/run')`: `run.work.id` is the id of the item.
- Tickets of GitHub and other trackers are `flab/ticket`. Never write a command for them. `view.query({ from: 'flab/ticket', limit: 1000 })` gives `rows`, each with `ref` and `data`: `id`, `title`, `url`, `state`, and what may be missing: `container`, `people`, `labels`, `milestone`, `changed`, `changes`, `type` (`change` is a pull request, which also has `closes`, `branch` and `branch_repository`, and itself in `changes`), of a pull request who made it (`made_by` and `made_by_from`; only a `report` is known; `run_branch` means that Flab made a branch of this name and nobody knows who made the newest commit, a `link` or a `branch` is a claim, so say that), `session`, `commit`, `fork`, who opened it and wrote last (`from`, `last_from`, `answered`, `unanswered_since`), and what was noted on the work item made from it: `work`, `next_step`, `waiting_for`, `look_again`, and of the agents that work on it `agents` (`asking`, `working`, `stopped`) and `worked_by`, and what the product's checks said here about its newest commit: `checked_here` (`passed`, `failed`, `unknown`, or `older` if they only ran for another commit) with `checked_here_run`, all only if `reads` also has `flab/work` (a panel says `reads: [flab/work]`). What is missing isn't known, so say that. `view.read(ref)` has the `text` too. Flab itself shows below the tool where they come from and what is wrong.
- Tickets, work items, conversations, runs and agents have `repository`, a list of addresses such as `github.com/acme/shop`, missing if nobody says it. With `inputs: { repository: flab/repository }` a tool follows the repository that the person chose: the `id` is the address, `null` means all, and `isIn(thing, id)` says whether a thing is there.
- `flab/work.change` changes some fields: `flab.request('flab/work.change', work.ref, { revision: work.revision, next_step: 'Ask Kim' })`. The fields are `text`, `product`, `part_of` (the id of the item that it is below), `next_step`, `waiting_for` with `waiting_type`, and `look_again`. An empty text removes one. A date is `2026-12-24` or words such as `tomorrow at 10`. If `result` is `outdated`, someone changed the same field, and nothing was saved: show both.
- A factory, `flab/factory`, has the `text` of `factory.yaml`, its `plan`, its `problems` and a `draft`. `flab/factory.draft` (`revision`, `text`, `base`) keeps a draft, and `flab/factory.save` (`revision`) asks the person to commit it. No tool writes the file.
- `flab/work.close`, `flab/work.reopen` and `flab/run.start` need only the work item. For the last one, Flab opens its own form.
- `flab/branch.check` takes the `ref` of a ticket that is an open pull request (`isPullRequest(data)` says so) and needs `flab/ticket` in `reads`. Flab opens its own form, which says whose code it is, and only the person can start the run there. `done` means that they did, and nothing else starts one. Show what it said with `checkedHere[data.checked_here]`, such as “Checks passed here”, and keep it apart from the checks on the server. A panel of tickets has the button already.
- `flab/work.link`, `flab/work.attach` and `flab/conversation.start` need only the work item too, and open a form of Flab’s: its links, the notes of products that are put on it, and a new conversation that works on it.
- `flab/note.edit` and `flab/note.confirm` need a `flab/note` as the target: Flab’s form for it, and Flab’s question whether it is still right. Only the person commits.
- `flab/work.notes` needs only the work item too: `flab.request('flab/work.notes', work.ref)`. It opens Flab’s own form for the notes of a goal, where the person changes them. The tool writes nothing. `{ show: 'writers' }` or `{ show: 'versions' }` opens it at who may write them, or at the earlier versions. `patchOf(before, after)` makes the difference between two versions that `diff` shows.
- A work item with others below it has `below: { open, closed }`, and `view.list('flab/work', work.ref)` gives them. `view.list('flab/conversation', work.ref)` gives the conversations that work on it or on one below it, each with `work`.
- `null` or a missing field means that something isn't known. Say so, and never show 0 for it.
- Text from outside goes into `textContent` or a block, never into `innerHTML`.

**Blocks** are the pieces of a page: `const it = table(place, options)`, then `it.show(rows)`. They have the theme, the keyboard and the states already, so prefer them to elements of your own.

| Block | Shows |
| --- | --- |
| `table`, `list` | Rows. `columns` for a table, and `title`, `note`, `state` and `actions` for a list. |
| `board` | Rows in columns. `columns` is one field, and `order` the values that always have a column. The rest is as in a list. |
| `number`, `bars`, `line` | Values |
| `timeline` | Rows with `start`, `end` and `state` |
| `status`, `text` | A word with a colour, and Markdown |
| `log` | Lines. `it.add(text)` adds what just arrived. |
| `diff` | What `git diff` prints |
| `form` | Fields: `{ fields: [{ name, label, type, required }], submit, onSubmit }` |
| `stages` | The stages of a factory, with a run on them |
| `conversations` | Conversations in three parts: needs you, at work and earlier. Takes `view.list('flab/conversation')` as it is |
| `agents` | Agents as a tree: who works, who asks, what failed, who started whom. Takes `conversation.agents` or the `agents` of a run's visits as they are |

- `it.show(data)`, `it.loading()`, `it.fail(what, todo, again)`, `it.change(options)`. A block says "Loading…" until the first `show`, also for a `form`.
- Give each one a `label`. `onSelect` makes rows selectable. `format(value, { format: 'money' })` writes a value as the blocks do.

**Style:** the page has no padding, so use `var(--flab-space-frame)` at its edges. Colours come from variables such as `--flab-text`, `--flab-text-quiet`, `--flab-panel`, `--flab-line`, `--flab-attention-fill` and `--flab-attention-text`. It has to work 320 pixels wide, with the keyboard, and in a dark theme.

## Something to look at

If the person names a picture, such as a map, a clock or a street, they want to recognise it at a glance, and to see their own things in it. A table with that title isn't it.

- **Let the picture fill the panel, and nothing else.** The panel has its title already, so there's no heading and no row of numbers or filters above the picture: put a number that counts into a free corner of it. What is said about a thing comes only after a press on it: it lies over the picture, small and next to that thing, and `Escape` or a press beside it closes it. Nothing covers the picture before that.
- **Fit it to the room.** The body is as high as the panel, so give it `height: 100%` and `overflow: hidden`. A panel is often 640 by 260 pixels, and can be 320 wide or much larger. Work out how large the whole scene is, draw it as large as it fits, in the middle, and again when a `ResizeObserver` sees another size. If the panel is narrow and high, turn the scene or break its row.
- **Give it depth.** Look at it from above and from the side, so that things stand on a ground. This is enough for that: `const at = (x, y, z = 0) => [x - y * 0.45, x * 0.2 + y * 0.45 - z]` turns a place on the ground and a height into one on the screen. What stands in a row along `x` is then wide and low, as a panel is. Of a box you see three sides: the top, which is lighter, the one towards you (`y`), and the one on the right, which is darker. Draw what is farther away first. Build each thing out of a few such shapes until it's recognised without its name, and put a soft shadow under it.
- **Colours come from the theme.** `--flab-groups-a` to `--flab-groups-f` tell things apart, and a thing keeps its colour. `--flab-accent-fill`, `--flab-good-text`, `--flab-bad-text` and `--flab-attention-text` say how it is. Mix them for lighter and darker sides, as in `color-mix(in oklab, var(--flab-groups-a), black 25%)`. A picture has more than thin outlines in grey.
- **The names are in it.** Write the title of each thing that is at work or waits next to it, so that nobody has to press to know what it is. As HTML over the picture, a name keeps its 12 or 13 pixels when the picture gets smaller. It is a small label above its thing: `base.css` makes each `button` 44 pixels high with 19 at its sides, so set `min-height: 26px; padding: 2px 9px` for these, and let a press on the thing itself count too. Before you place one, look whether it would lie on another, and move it up if so.
- **What changes, moves.** Keep one element for each thing in a `Map` by its `ref.id`, and change it when `watch` runs again. Drawn anew, nothing can move from its old place to its new one. What is at work is seen working, all the time: it turns, glows or shakes a little. What stands still is still. With `matchMedia('(prefers-reduced-motion: reduce)')`, nothing moves by itself.
- **It answers.** Each thing is a `button`, or has one, with its name for a screen reader. A press selects it with `flab.select`, which other panels follow, or goes to it with `flab.show(ref)`. For `flab.select('run', run.ref)`, `extension.yaml` needs `selects: { run: flab/run }`, or the press fails. What waits for the person is the brightest thing in the picture, with its question next to it. It is answered right there.
- **Names overlap easily.** Count on ten things in one place, and on titles of 60 letters: shorten them with `text-overflow: ellipsis`, show what doesn't fit as “+4”, and give the whole title in `title`.
- **With nothing to show, the scene is there and says why it's empty.** The same for what is missing: a thing whose place isn't known is somewhere, and says so.

## Commands

```yaml
commands:
  pods: kubectl get pods --namespace={namespace} -o json
  report: { run: bash report.sh {since}, files: [lib.sh], environment: [KUBECONFIG], seconds: 120 }
  logs: { run: kubectl logs --follow {pod}, follows: true }
```

- There is no shell: no pipes, no variables and no `*`. Put those into a script in the tool's folder, and run it with `bash report.sh`.
- `{name}` is a value that the code gives. It stays one word, and can't begin with a dash, so write `--namespace={namespace}`.
- The person allows the commands of a tool once, all together, and can read them and their scripts. Keep both short.
- It runs in an empty folder with the files that it names. `seconds` is 30 if you don't say, and at most 600. `megabytes` is 5, and at most 16.
- The answer has `output` when it ended. A command with `follows: true` has no limits and ends when the tool is closed or the selection changes. Its output arrives in pieces: `view.run('logs', { pod }, { onText: (text) => lines.add(text) })`.
- In a panel, a command prints JSON: a list, or an object with one list in it. Each input with the name of a value gives it.

## Three complete tools

They are by different people, and work together without knowing each other.

<!-- tools -->
