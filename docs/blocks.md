# Blocks

**Status:** built, and used for real runs. The names may still change until V1.

Blocks are the pieces that panels and tools are made of. They come with the library `@forkline/flab-tool` and need no framework. They follow the theme, work with the keyboard and a screen reader, and never treat your data as HTML.

**To see them all:** run `pnpm dev:sample` in `ui/`, and choose "Open Blocks" in the commands (Ctrl+K). That page shows every block in every state, with the shortest example of each. Change the theme to see the others.

| Block | Shows | Data |
| --- | --- | --- |
| `table` | Rows with columns, sorting and a selection | Rows |
| `list` | One line and a quiet second line, with a state and up to two actions | Rows |
| `board` | Things in columns, with a count for each | Rows |
| `number` | One value with a label and a comparison | A number, or `{ value, before, note }` |
| `bars` | Values by group, or a share of a limit | Rows |
| `line` | Values over time | Rows |
| `timeline` | Things with a start, an end and a state | Rows |
| `status` | A word with a colour | A word |
| `text` | Markdown | A text |
| `log` | Lines as they arrive | A text, or a list of lines |
| `diff` | Files with added and removed lines | The output of `git diff` |
| `form` | Labelled fields, with what is wrong next to each | The values to start with |
| `stages` | A factory as a drawing, with the state of a run on it | `{ start, stages, visits }`, or the plan of a factory |
| `conversations` | Those that need you, those at work and the earlier ones | Conversations as they are |
| `agents` | Agents as a tree or as lanes over time: who works, who asks you, what failed, and who started whom | A list of agents, each with its `parent` |

## How they work

All of them work the same way. Make a block once, keep it, and give it data whenever there is some.

```ts
import { connect, table } from '@forkline/flab-tool'

const flab = await connect()
const runs = table(document.body, {
  label: 'Runs',
  columns: ['title', { field: 'cost', format: 'money', currency: 'USD' }],
  onSelect: (row) => show(row),
})
runs.show(rows)
```

| Call | When |
| --- | --- |
| `show(data)` | There is data, or newer data. Scroll position, selection and focus stay. An empty list or `undefined` shows the empty state. |
| `loading()` | What was there no longer applies, such as after another selection. The next data starts at the top. Don't call it for a refresh. |
| `fail(what, todo, again?)` | Something went wrong. Say what happened and what to do. Data that was showing stays below the message. `again` adds a "Try again" button. |
| `change(options)` | Some options are different now. The others stay. |
| `remove()` | You don't need it any more |
| `element` | The block's element, inside the place you gave |

A block starts as loading. Two have one call more: `log.add(piece)` for what just arrived, and `diff.goTo(1)` for the next file.

- **Options are plain data.** Only options that start with `on` are functions. So a panel's YAML can hold all the others.
- **A block tells you only what a person did.** `onSelect` runs after a click or a key, never because you called `show` or `change`. To select something yourself, use `change({ selected: id })`.
- **With `onSelect`, things can be selected.** Without it, they can't.
- **Give every block a `label`.** It's the name that a screen reader says. Use the words of the title above it.

## Rows

- **A field** is a name or a path, such as `status` or `metadata.name`.
- **`id`** is the field that tells rows apart, and `id` is also its name if you don't say otherwise. With it, a block finds the same row again after an update. Without it, the position counts.
- **A missing value is unknown**, never zero. `null`, `undefined` and a missing field are all shown as "unknown", and sorted last.
- **States** get their colour from their word. Flab knows its own, such as `waiting` and `failed`. For yours, say what they mean: `tones: { Restarting: 'attention' }`. The meanings are `good`, `attention`, `bad`, `running` and `quiet`.

**`format`** says how a value is written:

| `format` | Value | Example |
| --- | --- | --- |
| `number`, `compact` | A number | 1,234.5 and 1.2K |
| `money` | A number with `currency`, or `{ amount, currency }` | $1.50 |
| `percent` | Between 0 and 1 | 62% |
| `duration` | Seconds | 1 min 14 s and 17 min 36 s, and from an hour on 1 h 5 min. The axis of a chart has round times. |
| `date`, `time` | Milliseconds or ISO 8601 | 23 Dec 2026 |
| `age` | Milliseconds or ISO 8601 | 9 days: how long ago, in whole days of 24 hours, or hours and minutes below one. Only for tools and panels, not for a block in an answer. A panel writes it again as time passes. |

## Each block

Every option has a description in the types, so your editor shows them. This is what isn't obvious.

| Block | Good to know |
| --- | --- |
| `table` | `sort: '-cost'` starts with the largest. Measured with 10,000 rows. An update keeps the row you're reading in place, unless the table is sorted. A click selects only the row that it began on. |
| `list` | `actions: [{ name, title, when, main, quiet }]`. `when` is a field that has to be true. A `quiet` one is only its words, for what every row offers. If `onAction` returns a promise, the buttons of that row wait for it. A button stays the same action after an update, also when another one comes or goes beside it. If the one with the focus goes, the focus goes to the row, and a press that began on it does nothing. `first: 5` shows so many rows, and a button for the others. |
| `board` | `columns` is the field that says where a card is. `order` names the columns that are always there, and any other value gets a column after them. Or `columns` is a list of lines, `{ title, where }`: the first that fits a card counts, as in [a panel](extensions.md#columns-of-your-own). Everything else is as in `list`. It draws the first 100 cards of a column, and says how many more there are. Columns of a field that `order` doesn't name are sorted by name, and "unknown" is the last, so they don't change places with every update. A card doesn't repeat the name of its column, so its state is only shown when the columns come from another field. Without any cards it says so, and shows no columns. Tab goes to one card in each column, and the arrow keys go to the others. The focus stays on a card that moves to another column, and where one column is shown, the board goes there too. In a narrow place you see one column at a time. |
| `number` | `before: 'yesterday'` is the word for the comparison. With `better: 'lower'` it also says "Better" or "Worse". Use `note` for what isn't known, such as "and 2 runs with unknown cost". |
| `bars` | `limit` is a field or one number. Bars then show the share of it. `group` gives colours. |
| `line` | A value that is `null` leaves a gap. The block can't know about a day that isn't in the data, so send a row with `null` for it. Up to eight lines. |
| `timeline` | Without an end, something that is running or waiting goes on until now. Anything else is a moment. |
| `status` | Sits in a line of text |
| `text` | `onCode` draws fenced code on the top level in another way. `drawCode(source, language)` draws all other code, also in a quote or a list, and what `onCode` leaves. HTML is shown as text. Images aren't loaded. A link shows where it leads, unless its words, as they are drawn, already say so. With a name before the host of its address, it also says the host. Without `onLink` they are only text. With `onLink: (address) => flab.open(address)`, Flab shows the full address and asks before it opens it. |
| `log` | Follows the end until you scroll up. Keeps a million lines, or as many as `keep` says. Colours for a terminal are left out. For a few lines without a block, `plain(text)` does the same. With `onLink: (address) => flab.open(address)`, an address of a web page in a line is a link, [unless it may be another one or shortened](decisions/0014-isolated-tools.md#an-address-in-what-a-command-printed). `ended: true` says that nothing more comes, so an address at the very end is whole, and `startsInside: true` that the first line begins in the middle. |
| `diff` | `n` and `p` go to the next and the previous file. `files: false` leaves out the list of files. `short: true` is for one of many on a page: up to 200 lines are all there, so the browser finds them, and nothing is drawn while somebody scrolls. |
| `form` | `fields: [{ name, type, required }]`. The types are `text`, `long text`, `number`, `choice` and `yes or no`. `onSubmit` gives back what is still wrong, by field. An update leaves the fields that somebody changed alone. |
| `stages` | Takes `start` and `stages` as they are in a factory's YAML, or as in the `plan` of `flab/factory`, and `visits` as they are in a run. Each stage says who works, what is checked and where you are asked, and each way back how many visits it has. Ways that lead to the same stage share a line. Where the panel is too narrow for all lines, a way back is only in words. Without `stages` it shows the way that the run took. |

| `agents` | A `flab/agent` as it is, or less: `[{ id, parent, title, state, doing, asks, waits_for, why, place, word, seen, started, ended, cost, kind, spans }]`, with the states `queued`, `starting`, `working`, `waiting`, `asking`, `done`, `failed`, `stopped` and `unknown`. Each state has its own shape and word. A tree for the keyboard and a screen reader: arrows, Home and End. The line above it counts, and pressing a count goes to the next such agent, also into a folded branch. From 30 agents on, what is done or stopped folds by itself, never what asks, failed or is unknown. What a folded line hides it says in words. An agent with a `place` is elsewhere: its mark is a cloud and the place is named after it. Over time, its lane has a broken edge and ends where it was last heard of (`seen`). The one agent without a `parent` isn't counted as one, but it is counted if it asks or failed, and a count goes to the agents that its number is about. Characters that draw nothing are shown, as everywhere in Flab. The order of the list stays, so nothing jumps. A `kind` of `run`, `stage` (an engine works on it) or `step` (none does) makes a branch of a run: it is a diamond and not a circle, a run says "Run" after its name, which a screen reader hears as ", a run", and a line below another says "made from this conversation", "stage of …" or "started by …", and the count says "7 agents, 3 in a run". **Tree \| Time** (`look`, `onLook`) shows the same lines, with the same selection and keys, as lanes on one axis. `spans` are the stretches in which it was `there`, `working`, `waiting` or `asking`, as recorded; without a `there` or `working` one a lane shows `started` to `ended` as well, and an empty list shows none of it. Nothing that isn't known is drawn: an agent elsewhere that asks without a stretch says "since when isn't known", and one without a `parent` says that nobody knows who started it. On a narrow panel, what stands next to a title goes below it before the title gets shorter than about 12 characters. A tool gets the rows of runs from `runRows` and `mapRows` of `@forkline/flab-tool`, and the runs that were made from a conversation from `madeFrom` and `runsFrom`. A long stretch in which nothing worked, such as a night with a question open, is cut out of the axis and says how long it was. Each lane says the same in words. |

- **Amounts in two currencies** have no scale in common. `bars` and `line` say so instead of drawing them.
- **Blocks that scroll** (`table`, `board`, `log`, `diff`) are as high as their content, and never higher than your page. To give one the rest of the height, put it into a flex column.
- **Colours for groups** are in the [theme](design/README.md#the-theme-file). There are six. Further groups are all quiet, because more can't be told apart. The name of a group is always next to its colour.

## In an answer of an agent

An agent can write some of these into its answer, as text. Only a fixed part of the options is allowed there, and never one with `on…`. See [Blocks in answers](blocks-in-answers.md).

A tool that shows answers draws them with one line: `onCode: (code, shown) => answerCode(code, answer, shown)` in the options of `text`, with `answerCode` from `@forkline/flab-tool/answer`. Keep one `answer` for each answer: `arriving` says if more of it can still come, `asking.put(text)` gets a press of a `choice` or a `form` into Flab's field, and `reply` is what the person said after it, which `answered(element, reply)` tells the blocks that are there already. Without `asking`, nothing can be pressed. It is apart from the rest of the library, so that a tool that only shows text doesn't carry all blocks.

## Why like this

[Decision 28](decisions/0028-shape-of-blocks.md) has the reasons for the shape, [decision 29](decisions/0028-shape-of-blocks.md#charts-group-colours-and-markdown) those for charts and colours, and [experiment 12](experiments/0012-blocks-speed.md) and [27](experiments/0027-a-board-with-many-cards.md) how fast they are.
