import { expect, test } from '@playwright/test'
import { build } from 'vite'
import { fieldOf, format, keysOf, timeOf } from '../tool/src/blocks/format.ts'
import { titleOf } from '../tool/src/blocks/names.ts'
import { timeScale, valueScale } from '../tool/src/blocks/scale.ts'
import {
  fromPlan,
  laneRoom,
  orderStages,
  routeArcs,
  type Stage,
} from '../tool/src/blocks/stage-layout.ts'
import { plain, withBreaks } from '../tools/factory-file/src/breaks.ts'
import { type Sending, Sheet } from '../tools/factory-file/src/sheet.ts'
import { Newest } from '../tools/run-viewer/src/newest.ts'

test('values are written so that a missing one never looks like zero', () => {
  expect(format(undefined)).toBe('unknown')
  expect(format(null, { format: 'money', currency: 'USD' })).toBe('unknown')
  expect(format(Number.NaN)).toBe('unknown')
  expect(format(0)).toBe('0')
  expect(format(1234.5)).toBe('1,234.5')
  expect(format(1.5, { format: 'money', currency: 'USD' })).toBe('$1.50')
  expect(format({ amount: 2, currency: 'EUR' }, { currency: 'USD' })).toBe('€2.00')
  expect(format(3, { format: 'money', currency: 'credits' })).toBe('3 credits')
  expect(format(0.615, { format: 'percent' })).toBe('62%')
  expect(format(1_250_000, { format: 'compact' })).toBe('1.3M')
  const times = [8.4, 74, 90, 120, 599.6, 754, 1_056, 3_599.6, 3_700, 200_000]
  expect(times.map((n) => format(n, { format: 'duration' }))).toEqual([
    '8.4 s',
    '1 min 14 s',
    '1 min 30 s',
    '2 min',
    '10 min',
    '12 min 34 s',
    '17 min 36 s',
    '1 h 0 min',
    '1 h 2 min',
    '2 d 7 h',
  ])
  expect(format('2026-12-23', { format: 'date' })).toBe('23 Dec 2026')
  expect(format('tomorrow', { format: 'date' })).toBe('unknown')
  expect(format(['a', { b: 1 }])).toBe('a, {"b":1}')
  expect(format('x'.repeat(5_000))).toHaveLength(1_001)
})

test('an age is how long ago a time was, in whole days of 24 hours', () => {
  const now = Date.parse('2026-12-24T00:01:00Z')
  const real = Date.now
  Date.now = () => now
  try {
    const age = (time: unknown) => format(time, { format: 'age' })
    const before = (minutes: number) => new Date(now - minutes * 60_000).toISOString()
    // A new date isn't a day yet.
    expect(age('2026-12-23T23:59:00Z')).toBe('2 minutes')
    expect([1, 59, 60, 1_439, 1_440, 2_879, 9 * 1_440].map((n) => age(before(n)))).toEqual([
      '1 minute',
      '59 minutes',
      '1 hour',
      '23 hours',
      '1 day',
      '1 day',
      '9 days',
    ])
    expect(age(before(-2))).toBe('0 minutes')
    expect(age(before(-3 * 1_440))).toBe('in 3 days')
    for (const unknown of [undefined, null, '', 'yesterday', '<b>', 'x'.repeat(5_000), {}]) {
      expect(age(unknown)).toBe('unknown')
    }
  } finally {
    Date.now = real
  }
})

test('fields are read by path, and only from the data itself', () => {
  const pod = { metadata: { name: 'api' }, 'a.b': 1 }
  expect(fieldOf(pod, 'metadata.name')).toBe('api')
  expect(fieldOf(pod, 'a.b')).toBe(1)
  for (const path of ['constructor', '__proto__', 'metadata.toString', 'metadata.name.length']) {
    expect(fieldOf(pod, path)).toBeUndefined()
  }
  expect(titleOf('metadata.createdAt')).toBe('Created at')
  // Two rows with the same id don't become one.
  expect(keysOf([{ id: 1 }, { id: 1 }, {}])).toEqual(['1', '1#1', '#2'])
  expect(timeOf('2026-12-23')).toBe(new Date(2026, 11, 23).getTime())
})

test('an axis has round numbers, starts at zero and counts days in the calendar', () => {
  expect(valueScale([0.1, 0.3], [174, 10]).ticks).toEqual([0, 0.1, 0.2, 0.3])
  expect(valueScale([-3, 8], [174, 10]).ticks).toEqual([-5, 0, 5, 10])
  expect(valueScale([], [174, 10]).ticks[0]).toBe(0)
  // Round times: minutes, not 500 seconds.
  const durations = (most: number) => valueScale([most], [174, 10], true).ticks
  expect(durations(1_374)).toEqual([0, 600, 1_200, 1_800])
  expect(durations(800)).toEqual([0, 300, 600, 900])
  expect(durations(70)).toEqual([0, 30, 60, 90])
  expect(durations(9_000)).toEqual([0, 3_600, 7_200, 10_800])
  expect(durations(0.3)).toEqual([0, 0.1, 0.2, 0.3])
  expect(durations(500_000)).toEqual([0, 172_800, 345_600, 518_400])
  // Clocks change in this week in many places.
  const [from, to] = [new Date(2026, 9, 20).getTime(), new Date(2026, 9, 30).getTime()]
  for (const time of timeScale(from, to, [0, 900]).ticks) expect(new Date(time).getHours()).toBe(0)
  expect(timeScale(from, from, [0, 900]).place(from)).toBe(450)
})

const factory: Record<string, Stage> = {
  ship: { next: { accept: 'done', reject: 'build' } },
  build: { next: { passed: 'review', failed: 'build' } },
  review: { next: { approved: 'ship', changes: 'build', unclear: 'build' } },
  never: { next: 'build' },
}

test('stages go in the order that work moves', () => {
  const { names, edges } = orderStages(factory, 'build')
  expect(names).toEqual(['build', 'review', 'ship', 'never', 'done'])
  const ways = edges.map(
    ({ from, to, outcomes }) => `${names[from]}>${names[to]} ${outcomes.join('+')}`,
  )
  expect(ways).toEqual([
    'build>review passed',
    'build>build failed',
    'review>ship approved',
    'review>build changes+unclear',
    'ship>done accept',
    'ship>build reject',
    'never>build ',
  ])
  // A name that nothing defines is still shown, because the drawing is where you would see it.
  expect(orderStages({ a: { next: 'b' } }).names).toEqual(['a', 'b'])
  expect(orderStages({}).names).toEqual([])
})

test('no two lines around the stages lie on each other', () => {
  const names = Array.from({ length: 10 }, (_, n) => `s${n}`)
  const every = Object.fromEntries(
    names.map((name) => [name, { next: Object.fromEntries(names.map((to) => [to, to])) }]),
  )
  const { edges } = orderStages(every, 's0')
  const arcs = routeArcs(edges, 'back')
  expect(arcs).toHaveLength(91)
  for (const [at, one] of arcs.entries()) {
    for (const other of arcs.slice(at + 1)) {
      if (one.side !== other.side || one.lane !== other.lane) continue
      const [a, b] = [one, other].map(({ edge }) => [edge.from, edge.to].toSorted((x, y) => x - y))
      const apart = (a?.[1] ?? 0) < (b?.[0] ?? 0) || (b?.[1] ?? 0) < (a?.[0] ?? 0)
      expect(apart, JSON.stringify([one, other])).toBe(true)
    }
  }
})

test('lines to the same stage share a lane, and the rest never lie on each other', () => {
  const names = Array.from({ length: 25 }, (_, n) => `s${n}`)
  const loops = Object.fromEntries(
    names.map((name, at) => [
      name,
      {
        next: {
          on: names[at + 1] ?? 'done',
          back: names[Math.max(0, at - 3)] as string,
          start: 's0',
          out: 'stopped',
        },
      },
    ]),
  )
  const { edges } = orderStages(loops, 's0')
  const arcs = routeArcs(edges, 'back', true)
  const span = ({ edge }: (typeof arcs)[number]) => [edge.from, edge.to].toSorted((x, y) => x - y)
  for (const [at, one] of arcs.entries()) {
    for (const other of arcs.slice(at + 1)) {
      if (one.side !== other.side || one.lane !== other.lane) continue
      if (one.edge.to === other.edge.to && one.edge.from !== one.edge.to) continue
      const [a = [], b = []] = [span(one), span(other)]
      const apart = (a[1] as number) < (b[0] as number) || (b[1] as number) < (a[0] as number)
      expect(apart, JSON.stringify([one, other])).toBe(true)
    }
  }
  // The 25 lines back to the start need one lane, not one each.
  const toStart = arcs.filter(({ edge }) => edge.to === 0)
  expect(new Set(toStart.map(({ lane }) => lane)).size).toBeLessThanOrEqual(2)
  expect(new Set(toStart.map(({ arrives }) => arrives)).size).toBeLessThanOrEqual(2)
  // The same input gives the same lines.
  expect(routeArcs(orderStages(loops, 's0').edges, 'back', true)).toEqual(arcs)
})

test('lanes get only the room that leaves the boxes readable', () => {
  expect(laneRoom(900, 3, 4)).toEqual({ lane: 13, most: { skip: 3, back: 4 } })
  const { lane, most } = laneRoom(340, 1, 40)
  expect(lane).toBeGreaterThanOrEqual(7)
  expect(most.skip).toBe(1)
  expect((most.skip + most.back) * lane).toBeLessThanOrEqual(340 - 220)
})

test('the plan of a factory becomes what its YAML says', () => {
  const stages = fromPlan([
    {
      name: 'build',
      does: 'work',
      roles: ['builder'],
      gates: ['test'],
      visits: 3,
      next: [
        { on: 'passed', to: 'split' },
        { on: 'failed', to: 'build' },
      ],
    },
    { name: 'split', does: 'foreman', roles: ['lead', 'ui', 'core'], visits: 2, next: [] },
  ])
  expect(stages.build).toMatchObject({
    worker: 'builder',
    checks: ['test'],
    limits: { visits: 3 },
    next: { passed: 'split', failed: 'build' },
  })
  expect(stages.split).toMatchObject({ foreman: 'lead', workers: ['ui', 'core'] })
})

test('a tool that uses one block gets only that block', async () => {
  const size = async (code: string) => {
    const result = await build({
      configFile: false,
      logLevel: 'silent',
      root: import.meta.dirname,
      build: { write: false, lib: { entry: 'entry', formats: ['es'] } },
      plugins: [
        {
          name: 'entry',
          resolveId: (id) => (id.endsWith('entry') ? `${import.meta.dirname}/entry.ts` : undefined),
          load: (id) => (id.endsWith('/tests/entry.ts') ? code : undefined),
        },
      ],
    })
    const [output] = Array.isArray(result) ? result : [result]
    if (!output || !('output' in output)) throw new Error('Nothing was built')
    return output.output.map((file) => ('code' in file ? file.code : '')).join('')
  }
  const one = await size(
    "import { number } from '@forkline/flab-tool'; number(document.body).show(1)",
  )
  const all = await size("import * as flab from '@forkline/flab-tool'; window.flab = flab")
  for (const [part, words] of [
    ['table', '.flab-table'],
    ['diff', '.flab-diff'],
    ['form', '.flab-form'],
    ['marked', 'blockquote'],
  ]) {
    expect(all, part).toContain(words)
    expect(one, part).not.toContain(words)
  }
  expect(one).toContain('.flab-number')
  test.info().annotations.push({
    type: 'size',
    description: `number: ${one.length} bytes, everything: ${all.length} bytes`,
  })
  expect(one.length).toBeLessThan(all.length / 5)
})

/** A log of `lines`, read in parts of `part` characters, which are bytes here. */
function growing(part: number) {
  const log = { text: '', asked: [] as number[] }
  const view = {
    async read(_: unknown, offset = 0) {
      log.asked.push(offset)
      const text = log.text.slice(offset, offset + part)
      const end = offset + text.length
      const next = end < log.text.length ? end : undefined
      return { type: 'log', name: 'engine', text, offset, size: log.text.length, next }
    },
  }
  return { log, view: view as never }
}

test('a long log that grows is read from its newest part on, and only once', async () => {
  const { log, view } = growing(10)
  const newest = new Newest({ type: 'log' } as never, 30)
  log.text = 'old old old old old old old new new new '
  await newest.read(view)
  expect(newest.isCut).toBe(true)
  expect(newest.pieces.join('')).toBe(log.text.slice(-30))
  log.asked.length = 0
  log.text += 'and more\uFFFD'
  await Promise.all([newest.read(view), newest.read(view)])
  expect(Math.min(...log.asked)).toBe(40)
  // Nothing twice, and the oldest went.
  expect(newest.pieces.join('').endsWith('new new and more')).toBe(true)
  expect(newest.dropped).toBeGreaterThan(0)
  // Half of a character was there, so it's read again.
  expect(newest.end).toBe(log.text.length - 1)
})

test('what is typed gets the line breaks of the file', () => {
  const file = 'a\r\nb\r\nc\r\n'
  expect(plain(file)).toBe('a\nb\nc\n')
  expect(withBreaks('a\nbx\nc\n', file)).toBe('a\r\nbx\r\nc\r\n')
  expect(withBreaks('a\nnew\nb\nc\n', file)).toBe('a\r\nnew\r\nb\r\nc\r\n')
  // Lines that weren't touched keep theirs, also where the file has two kinds.
  const mixed = 'a\nb\r\nc\r\nd\n'
  expect(withBreaks(plain(mixed), mixed)).toBe(mixed)
  expect(withBreaks('a\nbx\nc\nd\n', mixed)).toBe('a\nbx\r\nc\r\nd\n')
  expect(withBreaks('a\nb\nnew\nc\nd\n', mixed)).toBe('a\nb\r\nnew\nc\r\nd\n')
})

test('a part with invalid bytes is not counted in bytes, and a shorter log is read anew', async () => {
  // Bytes that are not text arrive as U+FFFD, which takes three bytes when encoded again.
  const parts = [{ text: '\uFFFD ok \uFFFD', offset: 0, size: 6 }]
  const view = {
    async read() {
      return { type: 'log', name: 'engine', ...parts[0] }
    },
  } as never
  const newest = new Newest({ type: 'log' } as never)
  await newest.read(view)
  expect(newest.end).toBe(6)

  parts[0] = { text: 'new', offset: 3, size: 3 }
  const short = growing(10)
  const again = new Newest({ type: 'log' } as never)
  short.log.text = 'the first log'
  await again.read(short.view)
  short.log.text = 'second'
  await again.read(short.view)
  expect(again.pieces.join('')).toBe('second')
  expect(again.restarts).toBe(1)
})

test('a change somewhere else is over once it is taken back there', async () => {
  const sent: string[] = []
  const flab: Sending = {
    async draft(_, { text }) {
      sent.push(text as string)
      return { result: 'done' } as never
    },
    read: () => new Promise(() => {}),
    changed() {},
  }
  const factory = (revision: number, text: string) =>
    ({ ref: {}, revision, base: 'b', text: 'file', draft: { base: 'b', text } }) as never
  const sheet = new Sheet(factory(1, 'one'), flab)
  sheet.text = 'mine'
  sheet.saw(factory(2, 'theirs'))
  expect(sheet.theirs).toBe('theirs')
  sheet.saw(factory(3, 'one'))
  await sheet.flush()
  expect(sheet.theirs).toBeUndefined()
  expect(sent).toEqual(['mine'])

  // What didn't get there before a reload is still a question, however often it is read.
  const restored = new Sheet(factory(5, 'theirs'), flab)
  restored.restore('mine', 'one')
  restored.saw(factory(5, 'theirs'))
  expect(restored.theirs).toBe('theirs')
  expect(sent).toEqual(['mine'])
})

/** The same numbers every time, so that a failure can be looked at. */
function random(seed: number) {
  let state = seed
  return () => {
    state = (state * 48_271) % 2_147_483_647
    return state / 2_147_483_647
  }
}

test('the axis of a chart takes any numbers and any times, and is made at once', () => {
  const next = random(7)
  const pick = <T>(list: readonly T[]) => list[Math.floor(next() * list.length)] as T
  const values = [0, 1, -1, 0.1, 5e-324, -5e-324, 1e-300, 1e15, 1e308, -1e308]
  const largest = Number.MAX_VALUE
  const any = () =>
    next() < 0.5
      ? pick([...values, largest, -largest, Number.NaN, Number.POSITIVE_INFINITY])
      : (next() - 0.5) * 10 ** Math.floor(next() * 616 - 308)
  const moments = [0, 8.64e15, -8.64e15, Date.parse('0000-01-01'), Date.parse('9999-12-31')]
  const anyTime = () => (next() < 0.5 ? pick(moments) : (next() - 0.5) * 2 * 8.64e15)
  const sizes = [0, 1, 200, 4_000, 1e9, -500, Number.POSITIVE_INFINITY, Number.NaN]

  const started = Date.now()
  const wrong: unknown[] = []
  for (let n = 0; n < 4_000; n++) {
    const given = [any(), any()]
    const up = valueScale(given, [pick(sizes), 10])
    const isSound = up.ticks.length > 0 && up.ticks.length <= 20 && up.ticks.every(Number.isFinite)
    const [from, to] = [anyTime(), anyTime()].sort((a, b) => a - b) as [number, number]
    const across = timeScale(from, to, [0, pick(sizes)])
    const isTimely =
      across.ticks.length > 0 &&
      across.ticks.length <= 22 &&
      across.ticks.every((time) => Math.abs(time) <= 8.64e15)
    if (!isSound || !isTimely) wrong.push({ given, from, to, up: up.ticks, across: across.ticks })
  }
  expect(wrong.slice(0, 3)).toEqual([])
  expect(Date.now() - started).toBeLessThan(1_000)
  // Places of the values that are there stay numbers on the chart.
  for (const pair of [[1e308, -1e308], [5e-324, 0], [largest], [1e15, -1e15]]) {
    const up = valueScale(pair, [174, 10])
    for (const value of pair) {
      expect(up.place(value)).toBeGreaterThanOrEqual(0)
      expect(up.place(value)).toBeLessThanOrEqual(190)
    }
  }
  expect(valueScale([0.1, 0.3], [174, 10]).ticks).toEqual([0, 0.1, 0.2, 0.3])
})
