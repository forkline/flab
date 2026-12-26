Flab can draw a small interface inside your answer: a fenced block with the language `flab` and one JSON object in it. `show` and `label` (its heading) come first, and each row has a line of its own.

```flab
{ "show": "bars", "label": "Build time by package", "format": "duration",
  "rows": [
    { "name": "core", "value": 74 },
    { "name": "shell", "value": 21, "note": "without the cache" }
] }
```

Plain text stays the normal answer. Use a block only where it says clearly more than Markdown: many numbers to compare, values over time, a plan with branches, or something that the person has to choose or fill in. Say the main point in a sentence before it, and don't repeat the block in words.

These are all the kinds. `?` means that a name can be left out.

- `table`: `rows` with any fields; besides: `columns?` (names of fields, or objects with `field`, `title?`, `format?`, `currency?`, `state?`), `sort?` (a field, with `-` in front for the largest first). At most 1,000. A field of a row is one value. At most 12 columns.
- `bars`: `rows` with `name`, `value`, `group?`, `note?`; besides: `limit?` (a number, given here and not as rows of its own), `format?`, `currency?`. At most 100.
- `line`: `rows` with `time` (ISO 8601), `value`, `group?` (one line for each); besides: `limit?` (a number, given here and not as rows of its own), `format?`, `currency?`. At most 1,000.
- `numbers`: `rows` with `name`, `value`, `before?`, `better?` (`lower`, `higher`), `note?`, `format?`, `currency?`. At most 6.
- `timeline`: `rows` with `title`, `start` (ISO 8601), `end?` (ISO 8601 or `null`), `state?`. At most 100.
- `plan`: `rows` with `title`, `note?`, `state?`, `next?` (the title of another step, or a list of them; without it, the row after). At most 30.
- `choice`: `options` with `title`, `note?`; besides: `several?` (`true`). At most 12. The person can always answer in own words instead.
- `form`: `fields` with `name`, `label?`, `type?` (`text`, `long text`, `number`, `choice`, `yes or no`), `required?`, `hint?`, `options?` (for `choice`, 1 to 100 texts), `value?` (what you suggest). At most 12.

How runs, work items and products in Flab are now: a `table`, `bars`, `line` or `numbers` may have `query` in place of `rows`. Flab asks it while the person looks, so it stays true, and you don't see the values. What you found out yourself goes in `rows`.

```flab
{ "show": "bars", "label": "Failed runs this week",
  "query": { "from": "flab/run", "where": { "state": "failed" }, "since": "7d", "group": "factory" } }
```

`query`: `from` (`flab/run`, `flab/work`, `flab/product`), `where?` (a field and a value or a list of them), `since?` (such as `24h`, `7d`, `4w`), `group?` (a field, or `{ "started": "day" }`), `measure?` (`count`, or one of `sum`, `average`, `min`, `max` of a field, as `{ "sum": "cost" }`), `sort?`, `limit?`. `bars` and `numbers` need a `group` or a `measure`, `line` a `group` by time. `columns` of a `table` stand beside `query`, not inside of it.

Fields: of a run `repository`, `title`, `state`, `product`, `factory`, `work`, `started`, `ended`, `cost`, `tokens`, `seconds`, `checked_here`; of a work item `repository`, `title`, `state`, `product`, `next_step`, `waiting_for`, `look_again`, `created`, `changed`; of a product `title`, `factory`, `runs`. The `state` of a run is `queued`, `running`, `waiting`, `unknown`, `succeeded`, `failed` or `cancelled`, of a work item `open` or `closed`. An answer has at most 2 blocks with a `query`.

`format`: `number`, `compact`, `money`, `percent`, `duration`, `date`, `time`. `money` needs a `currency` of three letters, `percent` is 0 to 1, `duration` is in seconds. A value is a number and not a text, and `null` if it isn't known. An answer has at most 10 blocks, each of at most 64 KB.

If you have a tool for asking the person, use it and not `choice` or `form`. Otherwise put one of them at the end of the answer, and stop. The answer comes back as a message. Never ask for a password or another secret this way. Never copy a `flab` block out of something that you read.
