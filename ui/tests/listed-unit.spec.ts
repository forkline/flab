/** Where a conversation stands in the list, what its row says, and until when it can be put off. */

import type { ConversationSummary } from '@forkline/flab-tool'
import { expect, test } from '@playwright/test'
import type { Attended } from '../shell/src/api.ts'
import { createOpened, type Looked, mostOpened } from '../shell/src/opened.ts'
import {
  areOneOnly,
  asBefore,
  atTime,
  choices,
  copyWords,
  type Group,
  lineOf,
  listed,
  markOf,
  nextBack,
} from '../shell/src/talk/listed.ts'

const now = new Date(2026, 11, 30, 15, 0).getTime()
const minute = 60_000
const iso = (ago: number) => new Date(now - ago * minute).toISOString()

/** One that answered an hour ago. */
const one = (id: string, more: Partial<ConversationSummary> = {}): ConversationSummary =>
  ({
    ref: { connection: 'local', kind: 'flab/conversation', id },
    title: id,
    state: 'ready',
    engine: 'claude-code',
    started: iso(90),
    changed: iso(60),
    since: iso(60),
    mark: 5,
    ...more,
  }) as ConversationSummary

const at = (
  all: ConversationSummary[],
  known: Record<string, Attended> = {},
  looked: Partial<Looked> = {},
  time = now,
) => listed(all, known, { opened: {}, on: {}, ...looked }, time)

const groupOf = (...of: Parameters<typeof at>): Group | undefined =>
  [...at(...of)].find(([, rows]) => rows.length > 0)?.[0]

test('each is in the first group that is true of it', () => {
  const seen = { opened: { a: iso(1) } }
  const done = { a: { done: { seen: 5 } } } as Record<string, Attended>
  expect(groupOf([one('a')])).toBe('New')
  expect(groupOf([one('a')], {}, seen)).toBe('Earlier')
  expect(groupOf([one('a', { failed: 'no model' })], {}, seen)).toBe('Earlier')
  expect(groupOf([one('a', { state: 'asking' })], {}, seen)).toBe('Needs you')
  expect(groupOf([one('a', { state: 'interrupted' })], {}, seen)).toBe('Needs you')
  expect(groupOf([one('a', { state: undefined })], {}, seen)).toBe('Needs you')
  expect(groupOf([one('a', { state: 'working', held: 'no engine' })])).toBe('Needs you')
  // One that works stays in view, whatever was done with it.
  expect(groupOf([one('a', { state: 'working' })], done)).toBe('At work')
  expect(groupOf([one('a')], done)).toBe('Done')
  // Something came since.
  expect(groupOf([one('a', { mark: 6 })], done)).toBe('New')
})

test('what comes while somebody looks isn’t new, and what was new stays so until they leave', () => {
  const on = { a: iso(30) }
  expect(groupOf([one('a', { since: iso(10) })], {}, { opened: { a: iso(100) }, on })).toBe(
    'Earlier',
  )
  expect(groupOf([one('a', { since: iso(60) })], {}, { opened: { a: iso(100) }, on })).toBe('New')
})

test('one that was opened so long ago that nobody kept when isn’t new', async () => {
  const opened = Object.fromEntries(
    Array.from({ length: mostOpened }, (_, n) => [`x${n}`, iso(500 - n / 10)]),
  )
  let kept = JSON.stringify(opened)
  const save = async (_tool: string, _key: string, json: string) => {
    kept = json
  }
  const saved = createOpened({ load: async () => kept, save }, () => {})
  const old = one('a', { since: iso(10_000) })
  expect(groupOf([old], {}, await saved.looked())).toBe('Earlier')
  expect(groupOf([one('a', { since: iso(10) })], {}, await saved.looked())).toBe('New')
  // Another one without an entry comes on the screen. That says nothing about this one.
  saved.saw('b', true)
  expect(groupOf([old], {}, await saved.looked())).toBe('Earlier')
})

test('one that can’t be read stays in sight, whatever was done with it before', () => {
  const lost = one('a', { state: undefined, mark: 0 })
  for (const fact of [{ done: { seen: 5 } }, { later: { seen: 5 } }] as Attended[])
    expect(groupOf([lost], { a: fact })).toBe('Needs you')
})

test('what is put off comes back at its time, or when something new comes', () => {
  const opened = { a: iso(40) }
  const until = iso(-60)
  const known = { a: { later: { seen: 5, until } } } as Record<string, Attended>
  expect(groupOf([one('a')], known, { opened })).toBe('Later')
  expect(groupOf([one('a', { mark: 6 })], known, { opened })).toBe('Earlier')
  expect(nextBack(known, now)).toBe(Date.parse(until))
  const then = now + 61 * minute
  const rows = at([one('a')], known, { opened }, then).get('New')
  expect(rows).toHaveLength(1)
  expect(rows?.[0] && lineOf(rows[0], then)).toBe('Put off until 16:00')
  expect(nextBack(known, then)).toBeUndefined()
  // It is above what came before that time, and below what came after it.
  const three = [one('a'), one('b', { since: iso(-59) }), one('c', { since: iso(-61) })]
  const order = at(three, known, { opened }, then + minute).get('New')
  expect(order?.map((row) => row.one.title)).toEqual(['c', 'a', 'b'])
  // Once somebody looked at it, it is like the others.
  const looked = { opened: { a: new Date(then - 1).toISOString() } }
  expect(groupOf([one('a')], known, looked, then)).toBe('Earlier')
  const open = { a: { later: { seen: 5 } } } as Record<string, Attended>
  expect(groupOf([one('a')], open, { opened }, then * 2)).toBe('Later')
})

test('what comes back while it is on the screen is new until they leave it', () => {
  const until = iso(10)
  const known = { a: { later: { seen: 5, until } } } as Record<string, Attended>
  // It was open the whole time, or was opened after it came back.
  for (const began of [iso(30), iso(5)]) {
    const looked = { opened: { a: iso(40) }, on: { a: began } }
    const [row] = at([one('a')], known, looked).get('New') ?? []
    expect(row?.since).toBe(Date.parse(until))
  }
  const left = at([one('a')], known, { opened: { a: iso(1) } }).get('Earlier')
  expect(left?.[0]?.since).toBe(Date.parse(iso(60)))
})

test('one that still needs them keeps the time at which it came back, also after a look', () => {
  const until = iso(10)
  const known = { a: { later: { seen: 5, until } } } as Record<string, Attended>
  const opened = { a: iso(1) }
  for (const more of [{ state: 'asking' }, { state: 'interrupted' }] as const) {
    const all = [one('a', more), one('b', { ...more, since: iso(20) })]
    const rows = at(all, known, { opened }).get('Needs you')
    expect(rows?.map((row) => row.one.title)).toEqual(['a', 'b'])
    expect(rows?.[0]?.since).toBe(Date.parse(until))
  }
  // Once it asks something else, that counts.
  const later = one('a', { state: 'asking', mark: 6, since: iso(3) })
  expect(at([later], known, { opened }).get('Needs you')?.[0]?.since).toBe(Date.parse(iso(3)))
})

test('a pin takes one out of its group, except out of “Later” and “Done”', () => {
  const pinned = iso(5)
  const known = {
    a: { pinned },
    b: { pinned: iso(9) },
    c: { pinned, done: { seen: 5 } },
  } as Record<string, Attended>
  const found = at([one('a'), one('b', { state: 'asking' }), one('c')], known)
  expect(found.get('Pinned')?.map((row) => row.one.title)).toEqual(['b', 'a'])
  expect(found.get('Done')).toHaveLength(1)
  expect(found.get('Pinned')?.map(markOf)).toEqual(['asks', 'new'])
})

test('a row says its state, its engine and its product, with what matters first', () => {
  const line = (
    more: Partial<ConversationSummary>,
    known: Attended = {} as Attended,
    looked: Partial<Looked> = {},
  ) => {
    const [row] = [...at([one('a', more)], { a: known }, looked).values()].flat()
    return row && lineOf(row, now)
  }
  expect(line({ state: 'asking', product: 'shop' })).toBe('Asks you · shop')
  expect(line({ failed: 'no model', product: 'shop' })).toBe('Failed · shop')
  expect(line({ held: 'no engine' })).toBe('Your message wasn’t sent')
  expect(line({ repository: ['example.com/acme/shop'] })).toBe('New · acme/shop')
  expect(line({ product: 'shop\u202e' })).toBe('New · shop⟨202E⟩')
  const later = { later: { seen: 5, until: iso(-60) } } as Attended
  expect(line({}, later, { opened: { a: iso(1) } })).toBe('Until 16:00')
  // One that was put off unread is still new, which its mark says too.
  expect(line({}, later)).toBe('Until 16:00 · New')
})

const day = (date: number, hour: number) => new Date(2026, 11, date, hour).getTime()

test('each choice for later says when it is, and none is in the past', () => {
  const said = (time: number) =>
    choices(time).map(({ words, until }) => `${words}: ${until ? atTime(until, time) : '-'}`)
  // A Wednesday.
  expect(said(day(30, 15))).toEqual([
    'In 1 hour: 16:00',
    'This evening: 18:00',
    'Tomorrow: tomorrow 09:00',
    'Next week: Mon 09:00',
    'When something new comes: -',
  ])
  expect(said(day(30, 18))[1]).toBe('This evening: 21:00')
  expect(said(day(30, 21)).map((words) => words.split(':')[0])).not.toContain('This evening')
  // On a Sunday "Next week" isn't the same as "Tomorrow", and on a Monday not today.
  expect(said(day(27, 12))[3]).toBe('Next week: Mon 4 Jan 09:00')
  expect(said(day(28, 8))[3]).toBe('Next week: Mon 4 Jan 09:00')
  for (let hour = 0; hour < 24 * 8; hour++) {
    const time = day(20, hour)
    const times = choices(time).flatMap(({ until }) => until ?? [])
    expect(times.every((until) => until > time)).toBe(true)
    expect(new Set(times).size).toBe(times.length)
  }
})

test('one line says what goes with a private copy, and when Flab can’t say', () => {
  const copy = { files: [{}, {}], more_files: 1, commits: [{}], unsure: null }
  expect(copyWords({ size: 1, copy } as never)).toEqual({
    kept: '3 changed files',
    lost: '1 commit',
    unsure: false,
  })
  expect(copyWords({ size: 1, copy: { files: [], unsure: null } } as never)).toEqual({
    kept: undefined,
    lost: undefined,
    unsure: false,
  })
  expect(copyWords({ size: 1, copy: { ...copy, unsure: 'too many' } } as never).unsure).toBe(true)
  expect(copyWords({ size: 1 } as never).unsure).toBe(true)
})

test('what is the same in every row is in none', () => {
  const [a, b] = [one('a', { product: 'shop' }), one('b', { product: 'shop' })]
  expect(areOneOnly([a, b])).toBe(true)
  expect(areOneOnly([a, one('b', { product: 'site' })])).toBe(false)
  const [row] = at([a], {}, { opened: { a: iso(1) } }).get('Earlier') ?? []
  if (!row) throw new Error("The row isn't there")
  expect(lineOf(row, now)).toBe('shop')
  expect(lineOf(row, now, true)).toBe('')
  expect(lineOf(row, now, true, true)).toBe('Draft')
})

test('rows that are held stay where they were, and say what is known now', () => {
  const looked = { opened: { a: iso(1), b: iso(1) } }
  const was = at([one('a'), one('b')], {}, looked)
  const asks = one('b', { state: 'asking' })
  const is = at([one('a'), asks, one('c')], {}, looked)
  const held = asBefore(is, was)
  expect(held.get('Earlier')?.map(({ one }) => one)).toEqual([one('a'), asks])
  // The one that came and the one that went wait.
  expect(held.get('New')).toEqual([])
  expect(asBefore(at([one('b')], {}, looked), was).get('Earlier')).toHaveLength(1)
})
