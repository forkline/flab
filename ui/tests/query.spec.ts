/** The rules of a query, as the page has them. The core runs the same cases. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { answer, periodOf, type Query, rowsIn } from '@forkline/flab-tool/query'
import { expect } from '@playwright/test'
import { test } from './pressing.ts'

interface Case {
  name: string
  rows: Record<string, unknown>[]
  query: Query
  now?: string
  time_zone?: string
  answer?: unknown
  error?: string
}

const file = join(import.meta.dirname, '../../crates/flab-core/tests/query-cases.json')
const cases: Case[] = JSON.parse(readFileSync(file, 'utf8'))

for (const { name, rows, query, error, ...one } of cases) {
  test(`query: ${name}`, () => {
    const moment = {
      now: Date.parse(one.now ?? '2026-12-23T12:00:00Z'),
      timeZone: one.time_zone ?? 'Europe/Madrid',
    }
    const ask = () =>
      answer(
        query,
        rows.map((data) => ({ data })),
        moment,
      )
    if (error) expect(ask).toThrow(new Error(error))
    else expect(ask()).toEqual(one.answer)
  })
}

test('what a command printed', () => {
  const rows = (output: string) => rowsIn(output).map(({ data }) => data)
  expect(rows('[{"a":1},{"a":2}]')).toEqual([{ a: 1 }, { a: 2 }])
  expect(rows('{"kind":"List","items":[{"a":1}]}')).toEqual([{ a: 1 }])
  expect(rows('[]')).toEqual([])
  expect(() => rows('NAME READY\nweb 1/1')).toThrow("isn't JSON")
  expect(() => rows('{"a":[],"b":[]}')).toThrow('printed 2 lists')
  expect(() => rows('{"a":1}')).toThrow('without a list')
  expect(() => rows('null')).toThrow('without a list')
  expect(() => rows('[1,2]')).toThrow('objects with fields')
})

test('an answer gets old at midnight, or after ten minutes', () => {
  const at = (time: string) => new Date(`2026-12-23T${time}`).getTime()
  const [morning, soon, evening] = [at('09:01'), at('09:02'), at('23:59')]
  const midnight = evening + 60_000
  const days = { from: 'flab/run', since: '7d' }
  expect(periodOf(days, morning)).toBe(periodOf(days, evening))
  expect(periodOf(days, midnight)).not.toBe(periodOf(days, evening))
  const hours = { from: 'flab/run', since: '24h' }
  expect(periodOf(hours, morning)).toBe(periodOf(hours, soon))
  expect(periodOf(hours, morning)).not.toBe(periodOf(hours, evening))
  expect(periodOf({ from: 'flab/run' }, morning)).toBe(periodOf({ from: 'flab/run' }, midnight))
})
