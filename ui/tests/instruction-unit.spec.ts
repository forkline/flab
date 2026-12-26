/**
 * What agents are told about `flab` blocks, against the reader that draws them: the names, the limits,
 * the kinds and every example. See `docs/decisions/0028-shape-of-blocks.md#a-block-in-an-answer-is-text`.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { instruction } from '../tool/src/answer/instruction.ts'
import { readBlock } from '../tool/src/answer/read.ts'
import {
  bare,
  fieldTypes,
  formats,
  type Kind,
  kinds,
  mostBlocks,
} from '../tool/src/answer/table.ts'

const folder = join(import.meta.dirname, '../../crates/flab-core/src/blocks')
const told = (name: string) => readFileSync(join(folder, `${name}.md`), 'utf8')
const examples = (text: string) =>
  [...text.matchAll(/```flab\n([\s\S]*?)\n```/g)].map((found) => found[1] as string)

test('the whole instruction is the one that the table of the reader makes', () => {
  if (process.env.FLAB_WRITE_INSTRUCTION) writeFileSync(join(folder, 'whole.md'), instruction())
  expect(told('whole')).toBe(instruction())
})

test('every example that an agent is given is drawn, with no name left out', () => {
  for (const [name, count] of [
    ['whole', 2],
    ['short', 2],
  ] as const) {
    const all = examples(told(name))
    expect(all, name).toHaveLength(count)
    for (const source of all) {
      const reading = readBlock(source)
      expect(reading, `${name}: ${source}`).toMatchObject({ left: [] })
    }
  }
})

/** A value that the reader takes for each name. */
const values: Record<string, unknown> = {
  name: 'core',
  value: 1,
  group: 'a',
  note: 'why',
  limit: 2,
  format: 'money',
  currency: 'USD',
  time: '2026-12-24',
  before: 2,
  better: 'lower',
  title: 'one',
  start: '2026-12-24',
  end: '2026-12-25',
  state: 'done',
  next: [],
  several: true,
  label: 'Folder',
  type: 'choice',
  required: true,
  hint: 'here',
  options: ['1'],
  columns: [{ field: 'name', title: 'Name', format: 'number', currency: 'USD', state: true }],
  sort: '-name',
}

const object = (names: readonly string[]) =>
  Object.fromEntries(bare(names).map((name) => [name, values[name]]))

function full(kind: Kind) {
  const { list, entry, besides } = kinds[kind]
  const row = kind === 'table' ? { name: 'core' } : object(entry)
  return { show: kind, label: 'All of it', ...object(besides), [list]: [row] }
}

const why = (block: object) => {
  const reading = readBlock(JSON.stringify(block))
  return 'why' in reading ? reading.why : reading.left.join()
}

for (const kind of Object.keys(kinds) as Kind[]) {
  test(`the reader has the names and limits of the table for ${kind}`, () => {
    const { list, entry, besides, most } = kinds[kind]
    const block: Record<string, unknown> = full(kind)
    expect(why(block)).toBe('')
    const row = (block[list] as Record<string, unknown>[])[0] as Record<string, unknown>

    // A name with `?` can be left out, and any other one can't.
    const places: [Record<string, unknown>, readonly string[], (less: object) => object][] = [
      [block, ['show', 'label', list, ...besides], (less) => less],
      [row, entry, (less) => ({ ...block, [list]: [less] })],
    ]
    for (const [from, names, whole] of places) {
      for (const marked of names) {
        const [name] = bare([marked]) as [string]
        const { [name]: _, ...less } = from
        // A `choice` needs its texts.
        const needed = !marked.endsWith('?') || (kind === 'form' && name === 'options')
        const refused = 'why' in readBlock(JSON.stringify(whole(less)))
        expect(refused, `${kind}.${name}`).toBe(needed)
      }
      // An unknown field in a row of a table is only a field without a column.
      const unknown = kind === 'table' && from === row ? '' : '`other`'
      expect(why(whole({ ...from, other: 1 }))).toBe(unknown)
    }

    const rows = (count: number) =>
      Array.from({ length: count }, (_, n) => ({ ...row, ...(entry.length && { title: `${n}` }) }))
    const many = (count: number) =>
      why({
        ...block,
        [list]: kind === 'plan' || kind === 'choice' ? rows(count) : Array(count).fill(row),
      })
    expect(many(most)).toBe('')
    expect(many(most + 1)).toContain(`at most ${most.toLocaleString('en')}`)
  })
}

test('the reader takes each format and each type of field that is named', () => {
  for (const format of formats) expect(why({ ...full('bars'), format })).toBe('')
  for (const type of fieldTypes) {
    const field = { name: 'a', type, ...(type === 'choice' && { options: ['1'] }) }
    expect(why({ ...full('form'), fields: [field] })).toBe('')
  }
  expect(instruction()).toContain(`at most ${mostBlocks} blocks`)
})

test('the short texts name nothing that Flab doesn’t know', () => {
  const known = new Set([
    'flab',
    'blocks_in_answers',
    'question',
    ...Object.keys(kinds),
    ...Object.values(kinds).flatMap(({ entry, besides }) => bare([...entry, ...besides])),
  ])
  for (const name of ['few', 'short']) {
    const text = told(name).replace(/```flab\n[\s\S]*?\n```/g, '')
    for (const [, word] of text.matchAll(/`([^`]+)`/g))
      expect(known, `${name}: ${word}`).toContain(word)
  }
})
