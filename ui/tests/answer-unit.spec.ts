/** The reader of the `flab` blocks in an answer, with the examples of `docs/blocks-in-answers.md`. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect } from '@playwright/test'
import { walk } from '../tool/src/answer/json.ts'
import { asksFor, madeFrom } from '../tool/src/answer/live.ts'
import {
  type Drawable,
  leftOut,
  outline,
  type Reading,
  readBlock,
  readCode,
} from '../tool/src/answer/read.ts'
import { askable } from '../tool/src/answer/table.ts'
import type { QueryAnswer } from '../tool/src/query.ts'
import { replies } from '../tools/conversation/src/replies.ts'
import { test } from './pressing.ts'

const contract = readFileSync(join(import.meta.dirname, '../../docs/blocks-in-answers.md'), 'utf8')
/** The source of each example, by its number. */
const examples = new Map(
  contract
    .split(/^\*\*(?=\d+\. )/m)
    .slice(1)
    .map((part) => {
      const source = /```flab\n([\s\S]*?)(?:\n> ```|\n```|$)/.exec(part)?.[1] ?? ''
      return [Number.parseInt(part, 10), source]
    }),
)
const example = (n: number) => examples.get(n) as string

const block = (reading: Reading) => {
  if ('why' in reading) throw new Error(reading.why)
  return reading as { block: Extract<Drawable, { rows: unknown }>; left: string[] }
}
const asked = (source: string) => {
  const reading = readBlock(source)
  if (!('live' in reading)) throw new Error('why' in reading ? reading.why : 'It has rows.')
  return reading
}
const why = (source: string) => {
  const reading = readBlock(source)
  return 'why' in reading ? reading.why : undefined
}
const json = (value: object) => JSON.stringify(value)
const bars = (row: object, more = {}) =>
  json({ show: 'bars', label: 'Build time', ...more, rows: [row] })

test('the examples that are drawn', () => {
  const table = block(readBlock(example(1))).block
  expect(table).toMatchObject({
    show: 'table',
    sort: 'c1',
    columns: [
      { field: 'c0', title: 'Library' },
      { field: 'c1', title: 'Size' },
      { field: 'c2', title: 'Note' },
    ],
  })
  expect(table.rows[2]).toEqual({ c0: 'Plot', c1: null, c2: 'C:\\new\\temp' })

  const line = block(readBlock(example(2)))
  expect(line.block).toMatchObject({ show: 'line', limit: 15 })
  expect(line.block.rows).toHaveLength(8)
  expect(line.block.rows[2]).toEqual({ time: '2026-11-23', group: 'Linux', value: null })
  expect(line.left).toEqual([])

  const numbers = block(readBlock(example(3))).block
  expect(numbers.rows[1]).toEqual({
    name: 'Cost of the models',
    value: 182.4,
    before: 151.1,
    better: 'lower',
    format: 'money',
    currency: 'USD',
  })
})

test('the examples that are not', () => {
  expect(why(example(7))).toBe(
    "This couldn't be drawn: row 1: `value` is a text, and should be a number.",
  )
  expect(why(example(8))).toBe("This Flab can't draw `gantt`.")
  const nine = block(readBlock(example(9)))
  expect(leftOut(nine.left)).toBe("Flab doesn't know `onSelect` and `height`, and left them out.")
  expect(nine.block).toEqual({
    show: 'bars',
    label: 'Build time',
    rows: [{ name: 'core', value: 74 }],
  })
})

test('one that isn’t complete says what is coming, and at the end that it never came', () => {
  const code = { source: example(10), isWhole: false, index: 0 }
  // The third line isn't whole yet.
  expect(readCode({ ...code, source: example(10) }, true)).toEqual({
    drawing: { label: 'Build time', lines: 2 },
  })
  expect(readCode(code, false)).toEqual({ why: 'It ended before it was complete.' })
  expect(outline('{ "show": "bars", "flab')).toEqual({ label: undefined, lines: 0 })
  // The label of a field of a form isn't that of the block.
  expect(outline('{ "fields": [ { "label": "Folder" } ],\n"label": "Backup",\n').label).toBe(
    'Backup',
  )
})

test('the first thing that is wrong is said with its place', () => {
  expect(why('{ "show": "bars",\n  "label": "A", }')).toBe(
    "This couldn't be drawn: it isn't JSON, at line 2, column 17.",
  )
  expect(why('// no\n{}')).toContain('at line 1, column 1.')
  expect(why('{} {}')).toContain('at line 1, column 4.')
  expect(why('')).toBe("This couldn't be drawn: it is empty.")
  expect(why('[1]')).toBe("This couldn't be drawn: it is a list, and should be one object.")
  expect(why('{}')).toBe("This couldn't be drawn: it has no `show`.")
  expect(why('{"show":"bars"}')).toBe("This couldn't be drawn: it has no `label`.")
  expect(why('{"show":"bars","label":" "}')).toBe("This couldn't be drawn: `label` is empty.")
  expect(why('{"show":"bars","label":"A","rows":[]}')).toContain('`rows` has nothing in it')
  expect(why('{"show":"bars","label":"A","rows":[1]}')).toContain('row 1 is a number')
  expect(why(bars({ name: 'a' }))).toBe("This couldn't be drawn: row 1 has no `value`.")
  expect(why(bars({ name: 'a', value: 1 }, { limit: '2' }))).toContain('`limit` is a text')
  expect(why(bars({ name: 'a', value: 1 }, { format: 'html' }))).toContain('`format` should be')
  expect(why(bars({ name: 'a', value: 1 }, { currency: '<b>' }))).toContain('three letters')
  expect(why('{"show":"bars","label":"A","rows":[{"name":"a","value":1e999}]}')).toContain(
    'too large a number',
  )
  for (const start of ['tomorrow', '2026-02-30', '2026-13-01', '2026-01-01T25:00', 5, null]) {
    expect(why(json({ show: 'timeline', label: 'A', rows: [{ title: 'a', start }] }))).toContain(
      'row 1: `start`',
    )
  }
  expect(
    why(
      json({
        show: 'timeline',
        label: 'A',
        rows: [{ title: 'a', start: '2026-12-24T10:00:00.5+01:00', end: null }],
      }),
    ),
  ).toBeUndefined()
  expect(why(json({ show: 'table', label: 'A', rows: [{ a: { b: 1 } }] }))).toContain(
    '`a` is an object, and a field of a table is one value',
  )
  expect(why(json({ show: 'table', label: 'A', sort: 'x', rows: [{ a: 1 }] }))).toContain(
    '`sort` names `x`',
  )
})

test('a block has limits, and nothing is drawn in part', () => {
  const rows = (show: string, count: number, row: object) =>
    json({ show, label: 'A', rows: Array.from({ length: count }, () => row) })
  const time = '2026-12-24'
  for (const [show, most, row] of [
    ['table', 1_000, { a: 1 }],
    ['bars', 100, { name: 'a', value: 1 }],
    ['line', 1_000, { time, value: 1 }],
    ['numbers', 6, { name: 'a', value: 1 }],
    ['timeline', 100, { title: 'a', start: time }],
  ] as const) {
    expect(why(rows(show, most, row))).toBeUndefined()
    expect(why(rows(show, most + 1, row))).toContain(`at most ${most.toLocaleString('en')}`)
  }
  const wide = Object.fromEntries(Array.from({ length: 13 }, (_, n) => [`f${n}`, n]))
  expect(why(rows('table', 1, wide))).toContain('13 columns')

  expect(why(bars({ name: 'x'.repeat(1_000_000), value: 1 }))).toContain('larger than 64 KB')
  // Bytes, and not letters.
  expect(why(bars({ name: 'ä'.repeat(40_000), value: 1 }))).toContain('larger than 64 KB')
  expect(block(readBlock(bars({ name: 'x'.repeat(60_000), value: 1 }))).block.label).toBe(
    'Build time',
  )

  const code = { source: bars({ name: 'a', value: 1 }), isWhole: true }
  expect(readCode({ ...code, index: 9 }, false)).toHaveProperty('block')
  expect(readCode({ ...code, index: 10 }, false)).toEqual({
    why: "This couldn't be drawn: an answer can have 10 blocks, and this is one more.",
  })
})

test('deep JSON is turned down without running out of stack', () => {
  const deep = `${'['.repeat(32_000)}${']'.repeat(32_000)}`
  expect(why(deep)).toContain('it is a list')
  expect(why(`{"show":"table","label":"A","rows":[{"a":${'['.repeat(30_000)}`)).toContain(
    "isn't JSON",
  )
  expect(walk('['.repeat(60_000))).toBe(60_000)
  expect(why(`{"show":"table","label":"A","rows":[{"a":${deep.slice(2_000, -2_000)}}]}`)).toContain(
    'a field of a table is one value',
  )
})

test('only names that Flab knows reach a block, and what they hold is checked', () => {
  const hostile = `{"show":"table","label":"A","__proto__":{"polluted":1},"constructor":1,
    "onSelect":"alert(1)","onLink":"x","href":"javascript:alert(1)","html":"<img src=x>",
    "columns":[{"field":"__proto__","onClick":"x","link":"http://x"},"constructor","toString","a.b"],
    "rows":[{"__proto__":"one","a":{"b":2}, "a.b": 3}]}`
  expect(why(hostile)).toContain('a field of a table is one value')
  const reading = block(readBlock(hostile.replace('"a":{"b":2}, ', '')))
  expect(reading.left).toEqual(
    ['__proto__', 'constructor', 'onSelect', 'onLink', 'href', 'html', 'onClick', 'link'].map(
      (name) => `\`${name}\``,
    ),
  )
  const table = reading.block
  expect(Object.keys(table).sort()).toEqual(['columns', 'label', 'rows', 'show'])
  if (table.show !== 'table') throw new Error('Not a table')
  // The block gets names of Flab's own, so that none that was written means anything to it.
  expect(table.columns.map((column) => Object.keys(column).sort())).toEqual(
    Array(4).fill(['field', 'title']),
  )
  expect(table.rows[0]).toEqual({ c0: 'one', c1: undefined, c2: undefined, c3: 3 })
  expect(({} as { polluted?: number }).polluted).toBeUndefined()

  // As `JSON.parse` reads it, the last of two names counts, and that one is checked.
  expect(why('{"show":"bars","label":"A","label":{},"rows":[{"name":"a","value":1}]}')).toContain(
    '`label` is an object',
  )
  expect(
    why(bars({ name: 'a', value: 1 }).replace('"value":1', '"value":1,"value":"2"')),
  ).toContain('`value` is a text')
})

test('characters that hide or reorder text are shown', () => {
  const hidden = 'a\u202eb\u200bc\u0007'
  const seen = 'a⟨202E⟩b⟨200B⟩c⟨0007⟩'
  const table = block(
    readBlock(json({ show: 'table', label: hidden, rows: [{ [hidden]: hidden }] })),
  ).block
  expect(table).toMatchObject({
    label: seen,
    columns: [{ title: expect.stringContaining('⟨202E⟩') }],
  })
  expect(table.rows[0]).toEqual({ c0: seen })
  const timeline = block(
    readBlock(
      json({
        show: 'timeline',
        label: '⚠️ ok',
        rows: [{ title: hidden, start: '2026-12-24', state: hidden }],
      }),
    ),
  )
  expect(timeline.block).toMatchObject({ label: '⚠️ ok', rows: [{ title: seen, state: seen }] })
  const numbers = block(
    readBlock(
      json({
        show: 'numbers',
        label: 'A',
        rows: [{ name: hidden, value: 1, note: hidden }],
        [hidden]: 1,
      }),
    ),
  )
  expect(numbers.block.rows[0]).toMatchObject({ name: seen, note: seen })
  expect(numbers.left).toEqual([`\`${seen}\``])
  expect(why(json({ show: hidden, label: 'A' }))).toBe(`This Flab can't draw \`${seen}\`.`)
})

test('the columns of a table are in the order in which they were written', () => {
  const table = block(
    readBlock('{"show":"table","label":"A","rows":[{"name":"x","2025":1,"2024":2},{"more":1}]}'),
  ).block
  if (table.show !== 'table') throw new Error('Not a table')
  expect(table.columns.map((column) => column.title)).toEqual(['Name', '2025', '2024', 'More'])
})

test('one that is cut anywhere is never drawn as if it were whole', () => {
  const source = example(2)
  for (let at = 0; at < source.length; at++) {
    const cut = source.slice(0, at)
    expect(readBlock(cut)).toHaveProperty('why')
    const code = { source: cut, isWhole: false, index: 0 }
    expect(readCode(code, true)).toHaveProperty('drawing')
    expect(readCode(code, false)).toEqual({ why: 'It ended before it was complete.' })
  }
})

const read = (source: string) => {
  const reading = readBlock(source)
  if (!('block' in reading)) throw new Error('why' in reading ? reading.why : 'It asks.')
  return reading
}

test('a plan, a choice and a form of the examples', () => {
  const plan = read(example(4)).block
  if (plan.show !== 'plan') throw new Error(plan.show)
  expect(plan.rows.map(({ next }) => next)).toEqual([[1], [2, 3], [4], [4], [5, 1], []])
  expect(plan.rows[4]).toMatchObject({ title: 'Compare', note: 'A difference leads back' })
  expect(read(example(5)).block).toEqual({
    show: 'choice',
    label: 'What should it be called?',
    several: false,
    options: [
      { title: 'flab chat', note: 'What others call it' },
      { title: 'flab say', note: "Free, but `say` isn't obvious" },
    ],
  })
  expect(read(example(6)).block).toEqual({
    show: 'form',
    label: 'Nightly backup',
    fields: [
      { label: 'Folder', type: 'text', required: true },
      { label: 'Copies to keep', type: 'number', required: false, value: 7 },
      { label: 'Leave out', type: 'long text', required: false, hint: 'Empty if nothing' },
    ],
  })
})

test('what is wrong in a plan, a choice and a form', () => {
  const rows = (...rows: object[]) => json({ show: 'plan', label: 'A', rows })
  const says = (reason: string) => `This couldn't be drawn: ${reason}.`
  expect(why(rows({ title: 'a' }, { title: 'a' }))).toBe(says('row 2: two steps are called `a`'))
  expect(why(rows({ title: 'a', next: 'b' }))).toBe(
    says('row 1: `next` names `b`, and no step has that title'),
  )
  expect(why(rows({ title: 'a', next: ['a'] }))).toBe(says('row 1: `next` names the step itself'))
  expect(why(rows({ title: 'a', next: 2 }))).toContain('should be a title or a list of them')
  expect(why(rows(...Array.from({ length: 31 }, (_, at) => ({ title: `${at}` }))))).toContain(
    'at most 30',
  )
  // Names that mean something to the program are titles like any other.
  const odd = read(rows({ title: '__proto__', next: 'constructor' }, { title: 'constructor' }))
  expect(odd.block).toMatchObject({ rows: [{ next: [1] }, { next: [] }] })

  const choice = (options: object[], more = {}) =>
    json({ show: 'choice', label: 'A', options, ...more })
  expect(why(choice([{ title: ' ' }]))).toBe(says('option 1: `title` is empty'))
  expect(why(choice([{}]))).toBe(says('option 1 has no `title`'))
  expect(why(choice(Array.from({ length: 13 }, () => ({ title: 'a' }))))).toContain('at most 12')
  // What goes into the field is on one line, so no title can look like a second one.
  expect(read(choice([{ title: 'a\n- b' }], { several: true })).block).toMatchObject({
    options: [{ title: 'a - b' }],
  })
  const pressed = read(choice([{ title: 'a', onclick: 'alert(1)' }], { onSelect: 'x' }))
  expect(pressed.left).toEqual(['`onSelect`', '`onclick`'])
  expect(JSON.stringify(pressed.block)).not.toContain('alert')

  const form = (field: object) => json({ show: 'form', label: 'A', fields: [field] })
  expect(why(form({ name: 'a', type: 'password' }))).toContain('`type` should be')
  expect(why(form({ name: 'a', type: 'choice' }))).toBe(says('field 1 has no `options`'))
  expect(why(form({ name: 'a', type: 'choice', options: ['x'], value: 'y' }))).toContain(
    "isn't one of its `options`",
  )
  expect(why(form({ name: 'a', type: 'number', value: '7' }))).toContain('should be a number')
  expect(why(form({ name: 'a', type: 'yes or no', value: 'yes' }))).toContain('`true` or `false`')
  expect(read(form({ name: 'keep_copies', value: 'a\nb', autofocus: true })).block).toMatchObject({
    fields: [{ label: 'Keep copies', value: 'a b' }],
  })
})

test('each answer is told the first message of a person after it, in any order', () => {
  const run = (order: number[]) => {
    const add = replies(new AbortController().signal)
    const told = new Map<number, string>()
    for (const n of order) {
      // 1 and 4 are messages, 6 is what an agent sent, 7 is the person's again.
      const by = n === 6 ? { who: 'agent' } : n === 1 ? { who: 'person' } : undefined
      const isMessage = [1, 4, 6, 7].includes(n)
      const entry = { n, type: isMessage ? 'message' : 'answer', text: `m${n}`, by }
      const drawn = { replied: (reply: string) => told.set(n, reply) }
      add(entry as never, drawn as never)
    }
    return Object.fromEntries(told)
  }
  const expected = { 2: 'm4', 3: 'm4', 5: 'm7' }
  expect(run([1, 2, 3, 4, 5, 6, 7, 8])).toEqual(expected)
  // Older pages of a long conversation come after the newest, from the end backwards.
  expect(run([6, 7, 8, 5, 4, 3, 2, 1])).toEqual(expected)
  expect(run([3, 4, 8, 7, 2, 6, 1, 5])).toEqual(expected)
})

test('numbers and years that no chart could show are refused', () => {
  const says = (reason: string) => `This couldn't be drawn: row 1: ${reason}.`
  const bar = (value: number) => bars({ name: 'a', value })
  expect(why(bar(1e308))).toBe(says('`value` is too large a number'))
  expect(why(bar(-2e15))).toBe(says('`value` is too large a number'))
  expect(why(bar(1e15))).toBeUndefined()
  const line = (time: string) => json({ show: 'line', label: 'L', rows: [{ time, value: 5e-324 }] })
  for (const time of ['0000-01-01', '1899-12-31', '2201-01-01', '9999-12-31']) {
    expect(why(line(time))).toBe(says('`time` should be in the years 1900 to 2200'))
  }
  expect(why(line('1900-01-01'))).toBeUndefined()
})

test('what the contract says of columns and of the options of a field', () => {
  const table = read(
    json({ show: 'table', label: 'A', columns: ['a', 'no'], rows: [{ a: 1 }] }),
  ).block
  expect(table).toMatchObject({ columns: [{ title: 'A' }, { title: 'No' }], rows: [{ c0: 1 }] })
  const form = (options: string[], value?: string) =>
    json({
      show: 'form',
      label: 'A',
      fields: [{ name: 'a', type: 'choice', options, ...(value && { value }) }],
    })
  expect(why(form([]))).toContain('should have 1 to 100 texts')
  expect(why(form(Array.from({ length: 101 }, (_, n) => `${n}`)))).toContain('1 to 100')
  expect(why(form(['x'], 'y'))).toContain("isn't one of its `options`")
})

/** A block with this `query`. */
const asking = (show: string, query: object, more = {}) =>
  json({ show, label: 'Runs', query, ...more })

test('a `query` in place of `rows` is read, and only as far as is needed', () => {
  const failed = asked(
    asking('bars', { from: 'flab/run', where: { state: 'failed' }, since: '7d', group: 'factory' }),
  )
  expect(failed.live.query).toEqual({
    from: 'flab/run',
    where: { state: ['failed'] },
    since: '7d',
    group: 'factory',
  })
  expect(failed.left).toEqual([])
  const cost = asked(
    asking('line', { from: 'flab/run', group: { started: 'day' }, measure: { sum: 'cost' } }),
  )
  expect(cost.live.query).not.toHaveProperty('limit')
  const numbers = asked(asking('numbers', { from: 'flab/work', measure: 'count', limit: 50 }))
  expect(numbers.live.query.limit).toBe(6)
  const table = asked(
    asking(
      'table',
      { from: 'flab/work', where: { look_again: { older_than: '3d' } }, sort: '-changed' },
      { columns: ['title', { field: 'next_step', title: 'Next' }], onSelect: 'x' },
    ),
  )
  expect(table.live.columns).toEqual([{ field: 'title' }, { field: 'next_step', title: 'Next' }])
  expect(table.left).toEqual(['`onSelect`'])
  // A kind without live values leaves the name out, as any other that it doesn't know.
  const plan = json({ show: 'plan', label: 'A', query: {}, rows: [{ title: 'a' }] })
  expect(read(plan).left).toEqual(['`query`'])
})

test('a `query` that asks for more than it may is shown as written, with why', () => {
  const says = (show: string, query: object, more = {}) => why(asking(show, query, more))
  const table = (query: object) => says('table', query)
  for (const from of ['flab/ticket', 'flab/connection', 'flab/conversation', 'flab/note', 'pods']) {
    expect(table({ from }), from).toContain(
      '`from` should be `flab/run`, `flab/work` or `flab/product`',
    )
  }
  expect(table({ from: '__proto__' })).toContain('`from` should be')
  expect(table({ from: 'flab/run', command: 'rm -rf' })).toContain("isn't a part of a query")
  // A condition that was left out would make it say more than was meant.
  expect(table({ from: 'flab/run', where: { stat: 'failed' } })).toContain('have no field `stat`')
  expect(table({ from: 'flab/run', where: { constructor: 'a' } })).toContain('have no field')
  expect(table({ from: 'flab/run', where: { state: { older_than: '3d' } } })).toContain(
    'only a time',
  )
  expect(table({ from: 'flab/run', where: { state: [] } })).toContain('1 to 20 values')
  expect(table({ from: 'flab/run', since: '{period}' })).toContain('hours, days or weeks')
  expect(table({ from: 'flab/product', since: '7d' })).toContain('no time for `since`')
  expect(table({ from: 'flab/run', measure: { sum: 'title' } })).toContain("isn't a number")
  expect(table({ from: 'flab/run', group: { state: 'day' } })).toContain("isn't a time")
  expect(table({ from: 'flab/run', group: 'state', sort: 'title' })).toContain('no `title` to sort')
  expect(says('bars', { from: 'flab/run' })).toContain('needs a `group` or a `measure`')
  expect(says('line', { from: 'flab/run', group: 'state' })).toContain('a `line` needs')
  expect(says('table', { from: 'flab/run' }, { rows: [] })).toContain('both `query` and `rows`')
  expect(says('table', { from: 'flab/run' }, { columns: ['secret'] })).toContain('have no `secret`')
  expect(says('table', { from: 'flab/run', group: 'state' }, { columns: ['title'] })).toContain(
    'have no `title`',
  )
})

test('the fields that a query in an answer can name are those of Flab', () => {
  const rust = readFileSync(
    join(import.meta.dirname, '../../crates/flab-factory/src/query.rs'),
    'utf8',
  )
  for (const [kind, name] of [
    ['flab/run', 'RUN'],
    ['flab/work', 'WORK'],
    ['flab/product', 'PRODUCT'],
  ] as const) {
    const list = new RegExp(`const ${name}: \\[Field; \\d+\\] = \\[([\\s\\S]*?)\\n\\];`).exec(
      rust,
    )?.[1]
    const holds: Record<string, string> = {
      Time: 'time',
      Money: 'money',
      Duration: 'duration',
      Number: 'number',
    }
    const fields = [...(list ?? '').matchAll(/\("(\w+)", (\w+)/g)].map(([, field, held]) => [
      field,
      holds[held as string] ?? 'text',
    ])
    expect(Object.fromEntries(fields), kind).toEqual(askable[kind].fields)
  }
})

const found = (rows: object[], more = 0): QueryAnswer => ({
  rows: rows as QueryAnswer['rows'],
  more,
  missing: [],
})

test('the answer of a query is the block that asked for it', () => {
  const query = { from: 'flab/run', group: 'factory', measure: { sum: 'cost' } }
  const bars = asked(asking('bars', query)).live
  const rows = [
    { data: { factory: 'feature\u202e', cost: { amount: 3.5, currency: 'USD' } }, unknown: 2 },
    { data: { factory: null, cost: null } },
  ]
  expect(madeFrom(bars, found(rows, 1))).toEqual({
    data: {
      show: 'bars',
      label: 'Runs',
      format: 'money',
      currency: 'USD',
      rows: [
        { name: 'feature⟨202E⟩', value: 3.5 },
        { name: 'unknown', value: null },
      ],
    },
    notes: ["1 more isn't shown.", '2 runs with unknown cost.'],
  })
  expect(asksFor(bars)).toBe('Asks Flab for your runs, with the sum of `cost`, for each `factory`.')
  const table = asked(
    asking('table', {
      from: 'flab/run',
      where: { state: ['failed', 'a`b\nc'] },
      since: '1w',
    }),
  ).live
  expect(asksFor(table)).toBe(
    "Asks Flab for your runs, where `state` is `failed` or `a'b c`, of the last 1 week.",
  )
  expect(madeFrom(table, found([])).data).toBeUndefined()
  const made = madeFrom(table, found([{ data: { title: 'Sign-in', state: 'failed', cost: 1 } }]))
  expect(made.data).toMatchObject({
    columns: [
      { field: 'c0', title: 'Title' },
      { field: 'c1', title: 'State', state: true },
    ],
    rows: [{ c0: 'Sign-in', c1: 'failed' }],
  })
})
