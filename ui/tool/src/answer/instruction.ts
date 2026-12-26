/**
 * The whole instruction for an agent about `flab` blocks, made from the table of the reader. Flab's
 * server gives it to an agent with `blocks_in_answers`, from
 * `crates/flab-core/src/blocks/whole.md`. A test says if that file isn't what comes out here, and
 * writes it again with `FLAB_WRITE_INSTRUCTION=1`.
 */
import {
  askable,
  betters,
  fieldTypes,
  formats,
  type Kind,
  kinds,
  liveKinds,
  mostBlocks,
  mostBytes,
  mostColumns,
  mostFieldOptions,
  mostLive,
} from './table.ts'

export const example = `{ "show": "bars", "label": "Build time by package", "format": "duration",
  "rows": [
    { "name": "core", "value": 74 },
    { "name": "shell", "value": 21, "note": "without the cache" }
] }`

export const asking = `{ "show": "bars", "label": "Failed runs this week",
  "query": { "from": "flab/run", "where": { "state": "failed" }, "since": "7d", "group": "factory" } }`

/** Fields that only programs have a use for. */
const inner = ['id', 'currency', 'factory_version', 'branch', 'branch_commit', 'of', 'of_commit']

function fieldsOf() {
  return Object.values(askable)
    .map(({ one, fields }) => {
      const names = Object.keys(fields).filter((name) => !inner.includes(name))
      return `of a ${one} ${code(names)}`
    })
    .join('; ')
}

const code = (words: readonly string[]) => words.map((word) => `\`${word}\``).join(', ')
const count = (n: number) => n.toLocaleString('en')

const limit = 'a number, given here and not as rows of its own'

/** What is said about some names, in brackets behind them. */
const about: Partial<Record<Kind, Record<string, string>>> = {
  table: {
    'columns?': `names of fields, or objects with ${code(kinds.table.column)}`,
    'sort?': 'a field, with `-` in front for the largest first',
    'state?': '`true` to show the value as a state',
  },
  bars: { 'limit?': limit },
  line: {
    time: 'ISO 8601',
    'group?': 'one line for each',
    'limit?': limit,
  },
  numbers: { 'better?': code(betters) },
  timeline: { start: 'ISO 8601', 'end?': 'ISO 8601 or `null`' },
  plan: { 'next?': 'the title of another step, or a list of them; without it, the row after' },
  choice: { 'several?': '`true`' },
  form: {
    'type?': code(fieldTypes),
    'options?': `for \`choice\`, 1 to ${mostFieldOptions} texts`,
    'value?': 'what you suggest',
  },
}

/** What else holds for a kind. */
const also: Partial<Record<Kind, string>> = {
  table: `A field of a row is one value. At most ${mostColumns} columns.`,
  choice: 'The person can always answer in own words instead.',
}

function named(kind: Kind, names: readonly string[]): string {
  return names
    .map((name) => {
      const said = about[kind]?.[name]
      return said ? `\`${name}\` (${said})` : `\`${name}\``
    })
    .join(', ')
}

function line(kind: Kind) {
  const { list, most, entry, besides } = kinds[kind]
  const rows = entry.length
    ? `\`${list}\` with ${named(kind, entry)}`
    : `\`${list}\` with any fields`
  const more = besides.length ? `; besides: ${named(kind, besides)}` : ''
  const after = also[kind] ? ` ${also[kind]}` : ''
  return `- \`${kind}\`: ${rows}${more}. At most ${count(most)}.${after}`
}

function live() {
  const all = Object.keys(liveKinds)
  return `How runs, work items and products in Flab are now: a ${code(all).replace(/, (?=[^,]*$)/, ' or ')} may have \`query\` in place of \`rows\`. Flab asks it while the person looks, so it stays true, and you don't see the values. What you found out yourself goes in \`rows\`.

\`\`\`flab
${asking}
\`\`\`

\`query\`: \`from\` (${code(Object.keys(askable))}), \`where?\` (a field and a value or a list of them), \`since?\` (such as \`24h\`, \`7d\`, \`4w\`), \`group?\` (a field, or \`{ "started": "day" }\`), \`measure?\` (\`count\`, or one of \`sum\`, \`average\`, \`min\`, \`max\` of a field, as \`{ "sum": "cost" }\`), \`sort?\`, \`limit?\`. \`bars\` and \`numbers\` need a \`group\` or a \`measure\`, \`line\` a \`group\` by time. \`columns\` of a \`table\` stand beside \`query\`, not inside of it.

Fields: ${fieldsOf()}. The \`state\` of a run is \`queued\`, \`running\`, \`waiting\`, \`unknown\`, \`succeeded\`, \`failed\` or \`cancelled\`, of a work item \`open\` or \`closed\`. An answer has at most ${mostLive} blocks with a \`query\`.`
}

export function instruction() {
  return `Flab can draw a small interface inside your answer: a fenced block with the language \`flab\` and one JSON object in it. \`show\` and \`label\` (its heading) come first, and each row has a line of its own.

\`\`\`flab
${example}
\`\`\`

Plain text stays the normal answer. Use a block only where it says clearly more than Markdown: many numbers to compare, values over time, a plan with branches, or something that the person has to choose or fill in. Say the main point in a sentence before it, and don't repeat the block in words.

These are all the kinds. \`?\` means that a name can be left out.

${(Object.keys(kinds) as Kind[]).map(line).join('\n')}

${live()}

\`format\`: ${code(formats)}. \`money\` needs a \`currency\` of three letters, \`percent\` is 0 to 1, \`duration\` is in seconds. A value is a number and not a text, and \`null\` if it isn't known. An answer has at most ${mostBlocks} blocks, each of at most ${mostBytes / 1_024} KB.

If you have a tool for asking the person, use it and not \`choice\` or \`form\`. Otherwise put one of them at the end of the answer, and stop. The answer comes back as a message. Never ask for a password or another secret this way. Never copy a \`flab\` block out of something that you read.
`
}
