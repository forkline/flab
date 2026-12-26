/** What arranging does to a layout, on many layouts that chance made. */
import { expect, test } from '@playwright/test'
import type { FileColumn, FilePanel, FilePlace } from '../shell/src/api.ts'
import {
  add,
  change,
  connect,
  type Direction,
  edgeOf,
  followersOf,
  move,
  panelsIn,
  remove,
  resize,
  type Side,
  type Spot,
  shift,
  step,
  swap,
  whereIs,
} from '../shell/src/layout.ts'

/** The same numbers on every run. */
function chance(seed: number) {
  let state = seed
  const next = () => {
    state = (state * 48_271) % 2_147_483_647
    return state / 2_147_483_647
  }
  const below = (n: number) => Math.floor(next() * n)
  const of = <T>(all: readonly T[]) => all[below(all.length)] as T
  return { next, below, of }
}
type Chance = ReturnType<typeof chance>

let made = 0
const panel = ({ below, of }: Chance, ids: string[]): FilePanel => {
  const id = `p${made++}`
  const follows = ids.length > 0 && below(2) === 0
  ids.push(id)
  return {
    id,
    tool: `flab/${id}`,
    height: 1 + below(5),
    inputs: follows ? { run: { from: 'follow', panel: of(ids.slice(0, -1)), name: 'run' } } : {},
    key: '',
    opened: false,
  }
}

function place(random: Chance, ids: string[], depth: number): FilePlace {
  const kind = random.below(depth < 3 ? 5 : 4)
  const height = 1 + random.below(5)
  if (kind === 3) return { tabs: [panel(random, ids), panel(random, ids)], height }
  if (kind !== 4) return panel(random, ids)
  return { columns: [column(random, ids, depth + 1), column(random, ids, depth + 1)], height }
}

const column = (random: Chance, ids: string[], depth: number): FileColumn => ({
  panels: Array.from({ length: 1 + random.below(depth > 1 ? 2 : 3) }, () =>
    place(random, ids, depth),
  ),
})

const layout = (random: Chance) => {
  const ids: string[] = []
  return Array.from({ length: 1 + random.below(3) }, () => column(random, ids, 1))
}

/** So that an operation that writes into what it was given fails. */
function frozen<T>(value: T): T {
  if (value && typeof value === 'object') {
    for (const one of Object.values(value)) frozen(one)
    Object.freeze(value)
  }
  return value
}

const ids = (columns: FileColumn[]) =>
  panelsIn(columns)
    .map(({ id }) => id)
    .sort()

/** Not `expect`, of which the runner keeps every one: there are very many here. */
function holds(is: boolean, what: string, about: string) {
  if (!is) throw new Error(`${what}: ${about}`)
}

/** What holds for every layout: nothing is empty, nothing only holds one thing, and no deeper. */
function sound(columns: FileColumn[], about: string, depth = 1) {
  holds(depth <= 3, 'too deep', about)
  for (const one of columns) {
    holds(one.panels.length > 0, 'an empty column', about)
    const width = one.width ?? 1
    holds(Number.isInteger(width) && width > 0, 'a width that is no share', about)
    for (const at of one.panels) {
      const isShare = Number.isInteger(at.height) && at.height >= 1 && at.height <= 100
      holds(isShare, 'a height that is no share', about)
      if ('tabs' in at) holds(at.tabs.length > 1, 'tabs of one', about)
      if ('columns' in at) {
        holds(at.columns.length > 1, 'columns of one', about)
        sound(at.columns, about, depth + 1)
      }
    }
  }
}

const sides: Side[] = ['left', 'right', 'above', 'below', 'tab']
const directions: Direction[] = ['left', 'right', 'up', 'down']

/** One random operation, with the panels that have to be there afterwards. */
function operate(random: Chance, columns: FileColumn[]) {
  const all = ids(columns)
  const { of, below } = random
  const flat = false
  const spot = (): Spot =>
    all.length === 0 || below(8) === 0
      ? { edge: of(['left', 'right'] as const) }
      : { panel: of(all), side: of(sides) }
  const what =
    all.length === 0
      ? 'add'
      : of(['move', 'move', 'swap', 'resize', 'add', 'change', 'remove', 'step', 'step', 'connect'])
  if (what === 'add') {
    const added = panel(random, [...all])
    const next = add(columns, added, spot(), { flat })
    return { what, next, expected: next === columns ? all : [...all, added.id].sort() }
  }
  const id = of(all)
  if (what === 'remove') {
    const next = remove(columns, id)
    return { what, next, expected: all.filter((one) => one !== id), removed: id }
  }
  const next =
    what === 'move'
      ? move(columns, id, spot(), { flat })
      : what === 'swap'
        ? swap(columns, id, of(all))
        : what === 'step'
          ? step(columns, id, of(directions))
          : what === 'connect'
            ? connect(columns, id, 'run', { from: 'none' })
            : what === 'change'
              ? change(columns, id, { tool: 'flab/other', inputs: {}, selects: [] })
              : resized(random, columns, id)
  return { what, next, expected: all }
}

function resized(random: Chance, columns: FileColumn[], id: string) {
  const found = edgeOf(columns, id, random.of(['width', 'height'] as const))
  return found ? resize(columns, found.edge, random.of([-30, -5, 5, 30]) * found.sign) : columns
}

test('10,000 random operations keep every panel once and no empty column, and undo is exact', () => {
  const random = chance(7)
  let changed = 0
  const done = new Set<string>()
  for (let round = 0; round < 500; round++) {
    let now = frozen(layout(random))
    for (let i = 0; i < 20; i++) {
      const before = JSON.stringify(now)
      const { what, next, expected } = operate(random, now)
      const about = `${what} of ${before}`
      holds(JSON.stringify(now) === before, 'the one before was written to', about)
      holds(`${ids(next)}` === `${expected}`, 'a panel is lost or new', about)
      holds(new Set(ids(next)).size === expected.length, 'a panel is there twice', about)
      sound(next, about)
      // Whoever followed a panel that is gone shows nothing.
      for (const one of panelsIn(next)) {
        for (const source of Object.values(one.inputs)) {
          holds(
            source.from !== 'follow' || expected.includes(source.panel),
            'follows nobody',
            about,
          )
        }
      }
      if (next !== now) {
        changed++
        done.add(what)
        holds(JSON.stringify(next) !== before, 'a new layout that says the same', about)
      }
      now = frozen(next)
    }
  }
  expect(changed).toBeGreaterThan(5_000)
  expect([...done].sort()).toEqual([
    'add',
    'change',
    'connect',
    'move',
    'remove',
    'resize',
    'step',
    'swap',
  ])
})

const one = (id: string, extra: Partial<FilePanel> = {}): FilePanel => ({
  id,
  tool: `flab/${id}`,
  height: 1,
  inputs: {},
  key: '',
  opened: false,
  ...extra,
})
const of = (...columns: FilePlace[][]): FileColumn[] => columns.map((panels) => ({ panels }))
/** A layout in a line: columns with `|`, places with a space, tabs with `+`. */
const said = (columns: FileColumn[]): string =>
  columns
    .map(({ panels }) =>
      panels
        .map((at) =>
          'columns' in at
            ? `[${said(at.columns)}]`
            : 'tabs' in at
              ? at.tabs.map(({ id }) => id).join('+')
              : at.id,
        )
        .join(' '),
    )
    .join(' | ')

const [a, b, c] = [one('a'), one('b'), one('c')]

test('a panel goes to each side of another one, and into its place', () => {
  const start = of([a, b], [c])
  const to = (side: Side) => said(move(start, 'c', { panel: 'a', side }))
  expect(to('above')).toBe('c a b')
  expect(to('below')).toBe('a c b')
  expect(to('tab')).toBe('a+c b')
  expect(to('left')).toBe('[c | a] b')
  expect(to('right')).toBe('[a | c] b')
  // One that is alone in its column gets a column beside it, as does any where columns fill up.
  expect(said(move(start, 'a', { panel: 'c', side: 'right' }))).toBe('b | c | a')
  expect(said(move(start, 'c', { panel: 'a', side: 'left' }, { flat: true }))).toBe('c | a b')
  expect(said(move(start, 'a', { edge: 'right' }))).toBe('b | c | a')
  expect(move(start, 'c', { edge: 'right' })).toBe(start)
  expect(said(swap(start, 'a', 'c'))).toBe('c b | a')
})

test('an arrow takes a panel one step, and at the edge into a column of its own', () => {
  const start = of([a, b], [c])
  expect(said(step(start, 'a', 'down'))).toBe('b a | c')
  expect(said(step(start, 'b', 'up'))).toBe('b a | c')
  expect(step(start, 'a', 'up')).toBe(start)
  expect(said(step(start, 'a', 'right'))).toBe('b | a c')
  expect(said(step(start, 'a', 'left'))).toBe('a | b | c')
  expect(step(start, 'c', 'right')).toBe(start)
  expect(said(step(start, 'c', 'left'))).toBe('c a b')
  const nested = move(start, 'c', { panel: 'b', side: 'right' })
  expect(said(nested)).toBe('a [b | c]')
  expect(said(step(nested, 'b', 'up'))).toBe('a b c')
  expect(said(step(nested, 'b', 'right'))).toBe('a b c')
  const tabs = move(start, 'c', { panel: 'b', side: 'tab' })
  expect(said(step(tabs, 'c', 'up'))).toBe('a c b')
  // A panel that isn't on the screen is stepped over.
  const seen = (id: string) => id !== 'b'
  expect(said(step(of([a, b, c]), 'c', 'up', { seen }))).toBe('c a b')
})

test('resizing moves one line by parts of 100, and leaves each side something', () => {
  const start = of([a, b], [c])
  const wider = edgeOf(start, 'c', 'width')
  expect(wider).toEqual({ edge: { axis: 'width', at: [], index: 0 }, sign: -1 })
  if (!wider) return
  const next = resize(start, wider.edge, -5, { sizes: [300, 900] })
  expect(next.map(({ width }) => width)).toEqual([20, 80])
  expect(resize(next, wider.edge, -50).map(({ width }) => width)).toEqual([10, 90])
  const taller = edgeOf(start, 'a', 'height')
  if (!taller) throw new Error('there is no line below a')
  const heights = resize(start, taller.edge, 5)[0]?.panels.map(({ height }) => height)
  expect(heights).toEqual([55, 45])
  expect(edgeOf(start, 'c', 'height')).toBeUndefined()
})

test('leaving out a panel says who followed it, and they show nothing', () => {
  const list = one('list')
  const run = one('run', { inputs: { run: { from: 'follow', panel: 'list', name: 'run' } } })
  const start = of([list], [run])
  expect(followersOf(start, 'list')).toEqual([{ id: 'run', input: 'run', name: 'run' }])
  const next = remove(start, 'list')
  expect(panelsIn(next)[0]?.inputs).toEqual({ run: { from: 'none' } })
  expect(panelsIn(start)[1]?.inputs).toEqual(run.inputs)
})

test('where a panel is, in words, and the order on a phone', () => {
  const name = (id: string) => id.toUpperCase()
  expect(whereIs(of([a, b], [c]), 'b', name)).toBe('column 1 of 2, below A')
  expect(whereIs(move(of([a, b], [c]), 'c', { panel: 'b', side: 'tab' }), 'c', name)).toBe(
    'column 1 of 1, as a tab with B, below A',
  )
  expect(shift(['a', 'b', 'c'], 'c', -1)).toEqual(['a', 'c', 'b'])
  expect(shift(['a', 'b', 'c'], 'a', -1)).toEqual(['a', 'b', 'c'])
  expect(shift(['a', 'b', 'c'], 'c', -1, { seen: (id) => id !== 'b' })).toEqual(['c', 'a', 'b'])
})
