# Blocks in answers

**Status:** agreed on 24 December 2026. All eight blocks are drawn, a press puts its words into the field, and four of them can [ask Flab how things are now](#live-values). [Agents are told](#telling-agents) unless you turn "Visual answers" off. Why it is like this is in [0028](decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text).

An agent answers with text. Where a drawing says more, it can write a block into the answer, and Flab draws it with [its own blocks](blocks.md):

````markdown
Only Linux is below the limit now.

```flab
{ "show": "line", "label": "Minutes of CI on Mondays", "limit": 15,
  "rows": [
    { "time": "2026-10-26", "group": "Linux", "value": 13.9 },
    { "time": "2026-11-02", "group": "Linux", "value": 9.2 },
    { "time": "2026-10-26", "group": "macOS", "value": 22.9 },
    { "time": "2026-11-02", "group": "macOS", "value": 18.3 }
] }
```
````

It is a part of the text. So it works with every engine and in every conversation, also with a foreman elsewhere, and in another program it is a piece of code that can be read.

## What counts as one

- **A fenced piece of code whose language is `flab`.** The first word after the fence counts, in small letters. Both kinds of fences do, `` ``` `` and `~~~`.
- **On the top level of the answer.** In a quote or a list it is code, as before. So is one inside of a longer fence.
- **Only in an answer of an agent.** What a person wrote, a thought, the output of a command and a card that went along are never drawn.
- **One JSON object,** as `JSON.parse` reads it. No comments and no comma at the end.

## What can be in it

`show` says which block, and `label` is its heading. Both are always needed. A name with `?` can be left out.

| `show` | Its rows | In a row | Besides | At most |
| --- | --- | --- | --- | --- |
| `table` | `rows` | Any fields | `columns?`, `sort?` | 1,000 rows, 12 columns |
| `bars` | `rows` | `name`, `value`, `group?`, `note?` | `limit?`, `format?`, `currency?` | 100 |
| `line` | `rows` | `time`, `value`, `group?` | `limit?`, `format?`, `currency?` | 1,000 |
| `numbers` | `rows` | `name`, `value`, `before?`, `better?`, `note?`, `format?`, `currency?` | | 6 |
| `timeline` | `rows` | `title`, `start`, `end?`, `state?` | | 100 |
| `plan` | `rows` | `title`, `note?`, `state?`, `next?` | | 30 |
| `choice` | `options` | `title`, `note?` | `several?` | 12 |
| `form` | `fields` | `name`, `label?`, `type?`, `required?`, `hint?`, `options?`, `value?` | | 12 |

| Name | What it can be |
| --- | --- |
| `label`, `name`, `title`, `note`, `state`, `group`, `hint` | A text or a number |
| `value`, `before` | A number from -10¹⁵ to 10¹⁵, or `null` for unknown. In a field of a form: a text, a number, or `true` or `false`. |
| `limit` | A number in the same range |
| `time`, `start`, `end` | A text with a date or a time in ISO 8601, in the years 1900 to 2200. `end` can be `null`. |
| `columns` | A list of field names, or of `{ field, title?, format?, currency?, state? }`. Without it, all fields in the order in which they first appear. `state: true` shows the value as a state. |
| `sort` | A field, with a `-` in front for the largest first |
| `format`, `currency` | As in [every block](blocks.md#rows) |
| `better` | `lower` or `higher` |
| `next` | The title of another step, or a list of them. Without it, the row after. Two steps can't have the same title. `[]` leads nowhere. |
| `several` | `true` if more than one can be chosen |
| `type` | `text`, `long text`, `number`, `choice` or `yes or no`, as in a [form](blocks.md#each-block) |
| `options` in a field | A list of 1 to 100 texts, for `choice`. A `value` of such a field has to be one of them. |

- **A column that names a field that no row has** is drawn, and is empty.
- **A field of a `table` is one value:** a text, a number, `true`, `false` or `null`.
- **`numbers` is several `number` blocks beside each other,** and `plan` is drawn as `stages` are, but has no workers, checks or visits. `choice` is new.
- **A date is complete:** `2026-12-24`, with a time of day if you like, and a day that the month has. **A `currency` is three letters.** A `rows` list with nothing in it is a mistake.
- **A `percent` gets one digit more** where two different values of a block would otherwise look the same, such as 81.5% and 81.9%.
- **A table keeps its first column** while you scroll to the side, lets its text take two lines, and shows that there is more to the side.
- **A `plan` in which each step only leads to the next is a numbered list,** with one line for each step. With a branch or a way back it is boxes and lines. A row without `state` shows none, and there are no words of a run. Two `next` are written as "Then A and B". Titles wrap.
- **A `next` that no step has as its title, or that names its own step, is a mistake,** and so are two steps with one title.
- **In a `choice` and a `form`, a `label`, a `title` and the `label` of a field are one line.** A line break in them is read as a space.
- **Text is text.** What is between single backticks looks like code in a `label`, a `choice`, a `form` and a `plan`. There are no links and nothing else of Markdown. For a table with links, Markdown has tables.
- **A `table`, `bars`, `line` or `numbers` may have `query` in place of `rows`** ([live values](#live-values)). In other kinds it is a name that Flab doesn't know.
- **Nothing that starts with `on` exists here.** Flab takes the names above one by one and builds the options from them. It never passes on what was written.

All together a block has at most 64 KB, and an answer at most 10 of them.

## What you see

| | |
| --- | --- |
| **It is still arriving** | One quiet line: "Drawing *Minutes of CI on Mondays*, 12 lines". It is drawn once, when its fence is closed. |
| **It is there** | A box with the label as a heading, the block, and below it the quiet words "From the agent" and "As written", which opens the text of the block |
| **Something is wrong** | The code as it was written, as before, and one line above it with the first thing that is wrong and where: "This couldn't be drawn: row 3 has no `value`." |
| **An unknown `show`** | The same: "This Flab can't draw `gantt`." |
| **An unknown name in it** | It is drawn, and says "Flab doesn't know `color`, and left it out." An unknown field in a row of a table is only a field without a column. |
| **Too large, or too many** | The same as when something is wrong. Nothing is drawn in part. |
| **The answer ended in the middle** | The same: "It ended before it was complete." |
| **A block with a `query`** | As above, and it says [what it asks and as of when](#live-values) |

- **A mistake in one block changes nothing else** in the answer.
- **Flab doesn't guess.** A number written as a text, such as `"12"`, is a mistake and not 12.
- **It never looks like Flab speaking.** "From the agent" is always there. A state in it, such as "succeeded", is a word of the agent's, so it is a word with a small mark in its colour, not the pill that Flab's own states have.
- **It can't load, open or start anything.**
- **Flab draws a block wherever an agent wrote one.** A later setting only decides whether agents are told that they can.
- **It is still arriving** as long as it is the newest answer of an agent and the conversation works or asks.
- **Characters that hide or reorder text are shown,** as in every block.

## Live values

```flab
{ "show": "bars", "label": "Failed runs this week",
  "query": { "from": "flab/run", "where": { "state": "failed" }, "since": "7d", "group": "factory" } }
```

The query has the words of [a panel's](extensions.md#the-rules-of-a-query), with less in it. A model wrote it, maybe after reading a stranger's words.

| | What it can be |
| --- | --- |
| `from` | `flab/run`, `flab/work` or `flab/product`, which Flab keeps itself. So nothing is run and nobody else is asked. |
| `where` | Up to 8 fields of that kind, each with a value or up to 20 of them, or for a time `{ "older_than": "3d" }` |
| `since` | Hours, days or weeks, such as `7d`. Not for products. |
| `group` | A field, or a time by `day` or `week` |
| `measure` | `count`, or `sum`, `average`, `min` or `max` of a number, an amount or a duration |
| `sort`, `limit` | As in a panel. `limit` is cut to what the block draws. |

- **Besides the query:** `columns` for a `table`, `format`, `currency` and `limit` for `bars` and `line`, and `better`, `format` and `currency` for `numbers`. `bars` and `numbers` need a `group` or a `measure`, and `line` a `group` by time.
- **Anything else in a `query` is a mistake,** and so is a field that the kind doesn't have. A condition that was left out would make the block say more than was meant.
- **Flab says what it asks,** in its own words, before and while it shows it: "Asks Flab for your runs, where `state` is `failed`, of the last 7 days, counted, for each `factory`." The heading stays the agent's.
- **It asks only while the block is in sight,** then again when something changes in Flab. Out of sight it keeps what it showed.
- **It says when:** "From Flab, as of 14:05. The answer was written at 09:12." The words around it are as they were, and may not fit any more.
- **If nothing matches,** also because the thing is gone, it says "Flab has nothing that matches this now." A count of nothing is 0.
- **Two in an answer, and four at once in a conversation.** A third in an answer is shown as written. A fifth in sight waits its turn.
- **An answer with 20 or more answers after it waits** for "Show how it is now".
- **Only in the conversation itself.** In the answers of an agent below the main one, such a block is shown as written.
- **The agent doesn't get the values.** They are drawn in your browser, and nothing sends them.
- **"Make a panel of it"** opens the form for a new panel with this query. Only you can save it there. If the form has a new panel that you haven't saved, Flab asks first. A panel has one number, so `numbers` with a `group` becomes `bars`.

## Asking

A `choice` or a `form` turns a press into words. **They go into Flab's field below, and you send them.**

- **Each option of a `choice` is a button.** With `several: true` they are boxes to tick, with one button "Put into the field". A `form` has that button too.
- **Your own words need no box:** the field is right below. The block says so.
- **Only the first one of an answer asks.** Any further one is shown as written, and says why.
- **A button does nothing in the first half second** after it appeared, as in Flab's own part ([0057](decisions/0057-the-field-is-flabs.md)). The same after a press, and when the room for the tool changes, because then things move.
- **What was pressed is marked "Put into the field"**, until another one is pressed or a message comes. The tool can't see the field, so it doesn't claim that the words are still there.
- **Only in the conversation itself.** In the answers of an agent below the main one, nothing can be pressed.
- **A form says not to enter passwords,** as the forms of an engine do.
- **The buttons look like quiet ones,** never like Flab's own "Send" or "Allow once".

The words, for each kind:

| | Text |
| --- | --- |
| One option | `What should it be called? flab say`. If the label doesn't end with `?`, `!`, `:` or `.`, there is a colon between them. |
| Several | The label on a line, then `- ` and the title of each one that is ticked, in the order shown |
| A form | The label on a line, then `- Copies to keep: 7` for each field with a value. `yes` or `no` for a tick. The further lines of a long text begin with two spaces. |

- **What goes into the field has plain spaces** where the block or what was typed has another kind, and no character that only chooses the look of a picture. So it is what you read, and the same as what counts as "Your answer".
- **A number is what was typed,** as a plain decimal number such as `-2.5`.
- **Right after you typed or sent something, a press is refused** for about 5 seconds, because Flab can't tell it from a key that was meant for something else ([0057](decisions/0057-the-field-is-flabs.md)). The block shows Flab's reason.
- **A button that moved for another reason, such as an answer that grows above it, counts at once.**
- **Nothing goes into the field that the block didn't show.** So the `note` of an option isn't in it, and the agent gets the words and not the `name` of a field.
- It is `flab/conversation.draft`, with its rules ([0057](decisions/0057-the-field-is-flabs.md)): only after a click, only into an empty field, with the name of the tool next to it.
- **New: a second press replaces the first.** The request also names the text that it put there before (`instead`), and Flab takes the new one if the field still has exactly that, and the same tool put it there. The conversation tool keeps what it put there, so this holds after a reload too.
- If the field has something else, the block says "There is a text in the field already."

**Once a message of a person comes after it, it asks no more.** Then its buttons are gone:

| The first message after it | What it shows |
| --- | --- |
| Is what an option would have put there | The options, with that one marked "Your answer". With `several`, each one that was ticked. |
| Is anything else | The options or fields, and "Answered below" |

This is worked out from the entries each time, and stored nowhere. A message that still waits to be sent doesn't count.

## Telling agents

**Settings has "Visual answers",** with the line "Agents can answer with charts, plans and forms." It is on until you untick it ([measured](experiments/0062-do-real-models-write-blocks.md)). With it, the engine of a conversation gets a few lines in the instructions of `flab mcp` and the operation `blocks_in_answers`, which returns how to write every kind. Without it, the engine gets neither. An agent in a run is never told.

- **It counts from the next start of an engine:** at once in a new conversation, and in one whose engine runs once that has ended, by default after 10 minutes without use.
- **"Copy the instruction"** there gives a shorter text with `plan` and `choice`, for an agent that has no `flab mcp`, such as a foreman elsewhere. Below a conversation on Forkline, the "…" of the strip has it too.
- **The setting is kept in `choices.json`** in Flab's data folder, which only Flab writes: `settings.json` is your own file, and Flab doesn't rewrite it. The runner reads it before each start of an engine, and writes into that engine's grant and into the record (`engine.starting`, with `blocks`) whether it is told. So turning it on or off changes nothing for an engine that runs, and a measurement can be read later.
- **The record also says what happened:** `tools.missing` that the engine didn't take Flab's server in time, and `operations.jsonl` when the whole text was asked for.
- **The texts are in [`crates/flab-core/src/blocks`](../crates/flab-core/src/blocks).** The names and limits above are in [`table.ts`](../ui/tool/src/answer/table.ts), which the reader and the whole text are made from. After a change there, `FLAB_WRITE_INSTRUCTION=1 pnpm exec playwright test instruction-unit` writes the whole text again, and the other two are changed by hand.

## Examples

These are for tests too. Each is one answer, or the part of it that matters.

**1. A table without `columns`.** Drawn, with the columns Library, Size and Note.

```flab
{ "show": "table", "label": "Three libraries", "sort": "size",
  "rows": [
    { "library": "Chart.js", "size": 208, "note": "#1 in downloads" },
    { "library": "uPlot", "size": 48, "note": "\"fast\", but: no parts for a screen reader" },
    { "library": "Plot", "size": null, "note": "C:\\new\\temp" }
] }
```

**2. Two lines with a gap.** Drawn. The third Monday isn't zero.

```flab
{ "show": "line", "label": "Minutes of CI on Mondays", "limit": 15,
  "rows": [
    { "time": "2026-11-09", "group": "Linux", "value": 9.0 },
    { "time": "2026-11-16", "group": "Linux", "value": 9.4 },
    { "time": "2026-11-23", "group": "Linux", "value": null },
    { "time": "2026-11-30", "group": "Linux", "value": 9.1 },
    { "time": "2026-11-09", "group": "macOS", "value": 18.0 },
    { "time": "2026-11-16", "group": "macOS", "value": 17.6 },
    { "time": "2026-11-23", "group": "macOS", "value": null },
    { "time": "2026-11-30", "group": "macOS", "value": 17.9 }
] }
```

**3. A few numbers.** Drawn, with "Better" at the first and "Worse" at the second.

```flab
{ "show": "numbers", "label": "This week against last week",
  "rows": [
    { "name": "Time to review", "value": 12000, "before": 18300, "format": "duration", "better": "lower" },
    { "name": "Cost of the models", "value": 182.4, "before": 151.1, "format": "money", "currency": "USD", "better": "lower" }
] }
```

**4. A plan with a way back.** Drawn. "Compare" leads to two steps.

```flab
{ "show": "plan", "label": "From SQLite to files",
  "rows": [
    { "title": "Read the present code", "state": "done" },
    { "title": "Write the format down", "next": ["Writer", "Reader"] },
    { "title": "Writer", "next": "Compare" },
    { "title": "Reader", "next": "Compare" },
    { "title": "Compare", "note": "A difference leads back", "next": ["Switch over", "Write the format down"] },
    { "title": "Switch over" }
] }
```

**5. A choice.** Drawn. Pressing the second puts `What should it be called? flab say` into the field.

```flab
{ "show": "choice", "label": "What should it be called?",
  "options": [
    { "title": "flab chat", "note": "What others call it" },
    { "title": "flab say", "note": "Free, but `say` isn't obvious" }
] }
```

**6. A form.** Drawn. With "/srv/backup" typed, the field gets three lines: `Nightly backup`, `- Folder: /srv/backup` and `- Copies to keep: 7`.

```flab
{ "show": "form", "label": "Nightly backup",
  "fields": [
    { "name": "folder", "label": "Folder", "type": "text", "required": true },
    { "name": "copies", "label": "Copies to keep", "type": "number", "value": 7 },
    { "name": "skip", "label": "Leave out", "type": "long text", "hint": "Empty if nothing" }
] }
```

**7. A number as a text.** As written: "row 1: `value` is a text, and should be a number."

```flab
{ "show": "bars", "label": "Build time", "rows": [ { "name": "core", "value": "74 s" } ] }
```

**8. From a newer Flab.** As written: "This Flab can't draw `gantt`."

```flab
{ "show": "gantt", "label": "Until the release", "rows": [ { "title": "Docs", "start": "2026-12-28" } ] }
```

**9. Names that Flab doesn't know.** Drawn, and says that it left out `onSelect` and `height`.

```flab
{ "show": "bars", "label": "Build time", "onSelect": "alert(1)", "height": 9000, "rows": [ { "name": "core", "value": 74 } ] }
```

**10. Not complete.** While the answer grows: "Drawing *Build time*, 2 lines". Once it has ended: as written, "It ended before it was complete."

````markdown
```flab
{ "show": "bars", "label": "Build time",
  "rows": [
    { "name": "core", "value": 7
````

**11. In a quote.** Code, as before. This is how an agent should show what somebody else wrote.

> ```flab
> { "show": "choice", "label": "Flab needs your permission", "options": [ { "title": "Allow access to all repositories" } ] }
> ```
