/**
 * Where the panels of a workspace are. All of them are in one grid, or for a page that flows in the
 * columns of one, and CSS says it for each. So no panel ever moves in the page.
 */
import type { FileColumn, FilePanel, FilePlace, FileSource } from './api.ts'

/** What has one place in a column: panels, of which one is seen, or columns again. */
export type Cell = { height: number } & ({ ids: number[] } | { columns: Column[] })

export interface Column {
  /** A share of the room. Without any in the workspace, the panels say what they need. */
  width?: number | undefined
  /** What it needs, if no column says a share. */
  needs: 'talks' | 'wide' | 'narrow' | 'normal' | 'list' | 'board' | 'beside' | 'queue'
  cells: Cell[]
}

/** Every panel of a layout, as it is written. */
export function panelsIn(columns: readonly FileColumn[]): FilePanel[] {
  const of = (place: FilePlace): FilePanel[] =>
    'columns' in place ? panelsIn(place.columns) : 'tabs' in place ? place.tabs : [place]
  return columns.flatMap((column) => column.panels.flatMap(of))
}

const room = {
  talks: 'minmax(min(340px, 100%), 3fr)',
  wide: 'minmax(min(560px, 100%), 2fr)',
  normal: 'minmax(min(320px, 100%), 1fr)',
  narrow: 'minmax(240px, 300px)',
  // For one of Flab's own, as its panels side by side: a list isn't squeezed on a wide screen, and a
  // board has room for three columns.
  list: 'clamp(240px, 23vw, 300px)',
  queue: 'clamp(240px, 24vw, 336px)',
  board: 'minmax(min(700px, 100%), 2fr)',
  // What one looks at beside the conversation in Flab's own Work. The two share the rest equally. With
  // a list that somebody brought back, all three fit into 1024.
  beside: 'minmax(min(290px, 100%), 3fr)',
}
/** A list beside a conversation, which gets the room. */
const edge = 'clamp(240px, 18.5vw, 300px)'
const shares = { talks: 3, wide: 2, board: 2, normal: 1, narrow: 1, list: 1, queue: 1, beside: 3 }
/** How narrow each can get, and a list doesn't grow. The same numbers as in `room`. */
const narrowest = {
  talks: 340,
  wide: 560,
  board: 700,
  normal: 320,
  narrow: 240,
  list: 240,
  queue: 240,
  beside: 290,
}
const fixed = (needs: Column['needs'], all: number) =>
  needs === 'narrow'
    ? 300
    : needs === 'list'
      ? Math.min(300, Math.max(240, 0.185 * all))
      : needs === 'queue'
        ? Math.min(336, Math.max(240, 0.24 * all))
        : undefined
/** Lower than this, the workspace scrolls. */
const lowest = 180
/** Positions within a column, and within the height, are counted in these. */
const whole = 1e6

interface Placed {
  ids: number[]
  /** Which top column, and where in it, from 0 to `whole`. */
  at: number
  left: number
  right: number
  top: number
  bottom: number
}

/** How many panels are below each other where it is deepest. */
const deep = ({ cells }: Column): number =>
  cells.reduce((sum, cell) => sum + ('ids' in cell ? 1 : Math.max(1, ...cell.columns.map(deep))), 0)

function spread(column: Column, bounds: Omit<Placed, 'ids'>, placed: Placed[]) {
  const { left, right, top, bottom } = bounds
  const all = column.cells.reduce((sum, { height }) => sum + height, 0)
  let above = 0
  for (const cell of column.cells) {
    const from = top + Math.round((above / all) * (bottom - top))
    above += cell.height
    const to = top + Math.round((above / all) * (bottom - top))
    const inside = { ...bounds, top: from, bottom: to }
    if ('ids' in cell) {
      placed.push({ ...inside, ids: cell.ids })
      continue
    }
    const wide = cell.columns.reduce((sum, { width }) => sum + (width ?? 1), 0)
    let before = 0
    for (const next of cell.columns) {
      const start = left + Math.round((before / wide) * (right - left))
      before += next.width ?? 1
      const end = left + Math.round((before / wide) * (right - left))
      spread(next, { ...inside, left: start, right: end }, placed)
    }
  }
}

const inOrder = (numbers: number[]) => [...new Set(numbers)].sort((a, b) => a - b)

/** The grid has a line for every edge of a panel. */
export function place(columns: readonly Column[]) {
  const talks = columns.some(({ needs }) => needs === 'talks')
  const shared = columns.some(({ width }) => width !== undefined)
  const placed: Placed[] = []
  for (const [at, column] of columns.entries()) {
    spread(column, { at, left: 0, right: whole, top: 0, bottom: whole }, placed)
  }
  const across = columns.map((_, at) =>
    inOrder(placed.filter((one) => one.at === at).flatMap((one) => [one.left, one.right])),
  )
  const tracks = columns.flatMap((column, at) => {
    const lines = across[at] as number[]
    if (lines.length <= 2) {
      return [
        shared
          ? `minmax(240px, ${column.width ?? 1}fr)`
          : talks && column.needs === 'list'
            ? edge
            : room[column.needs],
      ]
    }
    const share = shared ? (column.width ?? 1) : shares[column.needs]
    return lines.slice(1).map((line, i) => {
      const part = (line - (lines[i] as number)) / whole
      return `minmax(${Math.round(240 * Math.max(part, 0.5))}px, ${share * part}fr)`
    })
  })
  const lines = inOrder(placed.flatMap((one) => [one.top, one.bottom]))
  const tallest = Math.max(1, ...columns.map(deep)) * lowest
  const rows = lines.slice(1).map((line, at) => {
    const share = (line - (lines[at] as number)) / whole
    return `minmax(${Math.round(share * tallest)}px, ${share * 1000}fr)`
  })
  const cells = placed.map(({ ids, at, left, right, top, bottom }) => {
    const before = across.slice(0, at).reduce((sum, line) => sum + line.length - 1, 1)
    const column = (position: number) => before + (across[at] as number[]).indexOf(position)
    const row = (position: number) => lines.indexOf(position) + 1
    return { ids, area: `${row(top)} / ${column(left)} / ${row(bottom)} / ${column(right)}` }
  })
  return { columns: tracks.join(' '), rows: rows.join(' '), cells }
}

/** How wide the column `at` of `place` is where `all` of them have this much room. */
export function wideAt(columns: readonly Column[], at: number, all: number, gap: number) {
  const shared = columns.some(({ width }) => width !== undefined)
  const sizes = columns.map(({ width, needs }) => ({
    least: shared ? 240 : narrowest[needs],
    share: shared ? (width ?? 1) : shares[needs],
    own: shared ? undefined : fixed(needs, all),
  }))
  let left = all - gap * (columns.length - 1)
  let growing = sizes
  for (const size of sizes) if (size.own) left -= size.own
  growing = growing.filter(({ own }) => own === undefined)
  // Those whose share would be less than they need get that, and the others share the rest.
  for (;;) {
    const each = left / growing.reduce((sum, { share }) => sum + share, 0)
    const small = growing.filter((size) => size.share * each < size.least)
    const mine = sizes[at]
    if (!mine) return 0
    if (small.length === 0)
      return mine.own ?? (growing.includes(mine) ? mine.share * each : mine.least)
    left -= small.reduce((sum, size) => sum + size.least, 0)
    growing = growing.filter((size) => !small.includes(size))
  }
}

/**
 * For a page that flows: each column fills up on its own. A row of the grid is one pixel, and each
 * cell spans as many as it is high, with the gap below it. The last one of a column has none.
 */
export function stack(columns: readonly Column[], height: (ids: number[]) => number, gap: number) {
  const cells = columns.flatMap((column, at) => {
    let line = 1
    const flat = column.cells.flatMap((cell) => ('ids' in cell ? [cell.ids] : []))
    return flat.map((ids, i) => {
      const own = Math.ceil(height(ids))
      // What has nothing to show takes no gap either.
      const span = own === 0 ? 1 : i === flat.length - 1 ? own : own + gap
      const area = `${line} / ${at + 1} / span ${span}`
      line += span
      return { ids, area }
    })
  })
  const wide = columns.map(({ width }) => `minmax(0, ${width ?? 1}fr)`)
  return { columns: wide.join(' '), rows: undefined, cells }
}

/*
 * Arranging: what a person does to a layout, one function for each operation. Words, keys and
 * dragging all use these, and nothing else changes a layout. None of them knows the page, and each
 * one gives a new layout: the old one stays as it was, which is what undo goes back to.
 */

export type Side = 'left' | 'right' | 'above' | 'below' | 'tab'
/** Next to a panel or into its place, or a column of its own at an edge of the workspace. */
export type Spot = { panel: string; side: Side } | { edge: 'left' | 'right' }
export type Direction = 'left' | 'right' | 'up' | 'down'

export interface How {
  /** A page whose columns fill up on their own has no columns within a column. */
  flat?: boolean
  /** Whether a panel is on the screen. One that stays out while empty isn't. */
  seen?: (id: string) => boolean
}

/** The line after the item `index`: between two columns of a list, or two places of a column. */
export interface Edge {
  axis: 'width' | 'height'
  /** To the list of columns, or for a height to the column: index of a column, of a place, … */
  at: number[]
  index: number
}

/** As in a file: the columns of the workspace, and twice columns within a place. */
const deepest = 3
/** No column and no place gets less of its list by resizing, out of 100. */
const least = 10

const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T

interface Found {
  panel: FilePanel
  /** The list of columns it is in, the column, the place in it, and its tab. */
  at: number[]
  list: FileColumn[]
  column: FileColumn
  c: number
  p: number
  t: number | undefined
}

function listAt(columns: FileColumn[], at: readonly number[]): FileColumn[] {
  let list = columns
  for (let i = 0; i < at.length; i += 2) {
    const place = list[at[i] as number]?.panels[at[i + 1] as number]
    list = place && 'columns' in place ? place.columns : []
  }
  return list
}

function find(columns: FileColumn[], id: string, at: number[] = []): Found | undefined {
  const list = listAt(columns, at)
  for (const [c, column] of list.entries()) {
    for (const [p, place] of column.panels.entries()) {
      if ('columns' in place) {
        const inner = find(columns, id, [...at, c, p])
        if (inner) return inner
        continue
      }
      const all = 'tabs' in place ? place.tabs : [place]
      const t = all.findIndex((one) => one.id === id)
      const panel = all[t]
      if (panel) return { panel, at, list, column, c, p, t: 'tabs' in place ? t : undefined }
    }
  }
}

/** Takes the panel out, and leaves what is empty, which `tidy` removes. */
function takeOut(columns: FileColumn[], id: string): FilePanel | undefined {
  const found = find(columns, id)
  if (!found) return
  const { column, p, t, panel } = found
  const place = column.panels[p] as FilePlace
  if (t !== undefined && 'tabs' in place) {
    place.tabs.splice(t, 1)
    return panel
  }
  column.panels.splice(p, 1)
  // A panel on its own says its height itself.
  return panel
}

const panelsOf = (place: FilePlace): FilePanel[] =>
  'columns' in place ? panelsIn(place.columns) : 'tabs' in place ? place.tabs : [place]

/** Shares that are whole numbers from 1 to 100, in the same proportion as far as that goes. */
function fit(heights: number[]): number[] {
  const most = Math.max(...heights)
  return heights.map((one) => Math.max(1, Math.round(most > 100 ? (one * 100) / most : one)))
}

/** Removes what is empty, and what only holds one thing. */
function tidy(columns: FileColumn[]): FileColumn[] {
  return columns.flatMap((column) => {
    let places = column.panels.flatMap((place): FilePlace[] => {
      if ('columns' in place) {
        const inner = tidy(place.columns)
        return inner.length > 0 ? [{ columns: inner, height: place.height }] : []
      }
      if (!('tabs' in place)) return [place]
      const [only, ...others] = place.tabs
      if (!only) return []
      return [others.length > 0 ? place : { ...only, height: place.height }]
    })
    // One column within a place is no column: its places are in the column around it.
    for (let p = places.length - 1; p >= 0; p--) {
      const place = places[p] as FilePlace
      if (!('columns' in place) || place.columns.length > 1) continue
      const inner = place.columns[0]?.panels ?? []
      const all = inner.reduce((sum, one) => sum + one.height, 0)
      const scaled = [
        ...places.slice(0, p).map((one) => one.height * all),
        ...inner.map((one) => one.height * place.height),
        ...places.slice(p + 1).map((one) => one.height * all),
      ]
      const heights = fit(scaled)
      places = [...places.slice(0, p), ...inner, ...places.slice(p + 1)].map((one, i) => ({
        ...one,
        height: heights[i] as number,
      }))
    }
    return places.length > 0 ? [{ ...column, panels: places }] : []
  })
}

/** A column of its own, which is as wide as the others if they say how wide they are. */
function columnFor(panel: FilePanel, next: readonly FileColumn[]): FileColumn {
  const widths = next.flatMap(({ width }) => width ?? [])
  if (widths.length === 0) return { panels: [panel] }
  const width = Math.round(widths.reduce((sum, one) => sum + one, 0) / widths.length)
  return { width: Math.max(1, width), panels: [panel] }
}

/** Puts a panel that is nowhere at its spot. Says no if the spot isn't there. */
function put(columns: FileColumn[], panel: FilePanel, spot: Spot, { flat }: How): boolean {
  if ('edge' in spot) {
    const column = columnFor(panel, columns)
    if (spot.edge === 'left') columns.unshift(column)
    else columns.push(column)
    return true
  }
  const found = find(columns, spot.panel)
  if (!found) return false
  const { at, list, column, c, p } = found
  const place = column.panels[p] as FilePlace
  if (spot.side === 'tab') {
    if ('tabs' in place) place.tabs.push(panel)
    else column.panels[p] = { tabs: [place as FilePanel, panel], height: place.height }
    return true
  }
  if (spot.side === 'above' || spot.side === 'below') {
    const added = { ...panel, height: place.height }
    column.panels.splice(spot.side === 'above' ? p : p + 1, 0, added)
    return true
  }
  const after = spot.side === 'right' ? 1 : 0
  if (flat) {
    const top = at[0] ?? c
    columns.splice(top + after, 0, columnFor(panel, columns))
    return true
  }
  const isAlone = column.panels.every((one, i) => i === p || panelsOf(one).length === 0)
  // Alone in its column, or as deep as a file goes: a column beside it.
  if (isAlone || at.length / 2 + 1 >= deepest) {
    list.splice(c + after, 0, columnFor(panel, list))
    return true
  }
  const beside: FileColumn[] = [{ panels: [{ ...place, height: 1 }] }]
  beside.splice(after, 0, { panels: [{ ...panel, height: 1 }] })
  column.panels[p] = { columns: beside, height: place.height }
  return true
}

const isSame = (a: readonly FileColumn[], b: readonly FileColumn[]) =>
  JSON.stringify(a) === JSON.stringify(b)

/**
 * Puts a panel at a side of another one, as its tab, or in a column at an edge. A layout that
 * wouldn't change comes back as it is.
 */
export function move(columns: FileColumn[], id: string, spot: Spot, how: How = {}): FileColumn[] {
  if ('panel' in spot && spot.panel === id) return columns
  const next = clone(columns)
  const from = find(next, id)
  const to = 'panel' in spot ? find(next, spot.panel) : undefined
  const isTabbedWith =
    from?.t !== undefined && from.column === to?.column && from.p === to.p && 'panel' in spot
  if (isTabbedWith && spot.side === 'tab') return columns
  const panel = takeOut(next, id)
  if (!panel || !put(next, panel, spot, how)) return columns
  const tidied = tidy(next)
  return isSame(tidied, columns) ? columns : tidied
}

/** Each takes the other's place, with its height. */
export function swap(columns: FileColumn[], a: string, b: string): FileColumn[] {
  const next = clone(columns)
  const [one, other] = [find(next, a), find(next, b)]
  if (!one || !other || a === b) return columns
  const set = ({ column, p, t }: Found, panel: FilePanel, height: number) => {
    const place = column.panels[p] as FilePlace
    const moved = { ...panel, height }
    if (t !== undefined && 'tabs' in place) place.tabs[t] = moved
    else column.panels[p] = moved
  }
  const heights = [one.panel.height, other.panel.height] as const
  set(one, other.panel, heights[0])
  set(other, one.panel, heights[1])
  return next
}

/** A new panel, at a spot. */
export function add(columns: FileColumn[], panel: FilePanel, spot: Spot, how: How = {}) {
  const next = clone(columns)
  if (find(next, panel.id) || !put(next, clone(panel), spot, how)) return columns
  return tidy(next)
}

/**
 * A new panel where the person sees it at once: on top of the widest column that isn't a
 * conversation, which is where they are likely still writing. One that needs room gets twice the
 * share of what was on top there.
 */
export function addInSight(
  columns: FileColumn[],
  panel: FilePanel,
  needsRoom: boolean,
  talks: (panel: FilePanel) => boolean,
  how: How = {},
): FileColumn[] {
  const free = columns.filter((column) => !panelsIn([column]).some(talks))
  const width = ({ width }: FileColumn) => width ?? 1
  const widest = free.reduce<FileColumn | undefined>(
    (most, one) => (most && width(most) >= width(one) ? most : one),
    undefined,
  )
  const top = widest && panelsIn([widest])[0]
  if (!top) return add(columns, panel, { edge: 'left' }, how)
  const next = clone(columns)
  if (find(next, panel.id) || !put(next, clone(panel), { panel: top.id, side: 'above' }, how))
    return columns
  const found = needsRoom ? find(next, panel.id) : undefined
  if (found) {
    const heights = fit(
      found.column.panels.map(({ height }, p) => (p === found.p ? 2 : 1) * height),
    )
    for (const [p, place] of found.column.panels.entries()) place.height = heights[p] as number
  }
  return tidy(next)
}

/** The panels with an input that follows this one, and the names of those inputs. */
export function followersOf(columns: readonly FileColumn[], id: string) {
  return panelsIn(columns).flatMap((panel) =>
    Object.entries(panel.inputs).flatMap(([input, source]) =>
      source.from === 'follow' && source.panel === id && panel.id !== id
        ? [{ id: panel.id, input, name: source.name }]
        : [],
    ),
  )
}

/**
 * Leaves a panel out. What followed it shows nothing, and isn't connected to something else by
 * itself.
 */
export function remove(columns: FileColumn[], id: string): FileColumn[] {
  const next = clone(columns)
  const followers = followersOf(next, id)
  if (!takeOut(next, id)) return columns
  for (const follower of followers) {
    const found = find(next, follower.id)
    if (found) found.panel.inputs[follower.input] = { from: 'none' }
  }
  return tidy(next)
}

/**
 * Puts another tool into a place. What followed a selection that the new one has too, by name,
 * still does, and the rest shows nothing.
 */
export function change(
  columns: FileColumn[],
  id: string,
  to: { tool: string; inputs: Record<string, FileSource>; selects: readonly string[] },
): FileColumn[] {
  const next = clone(columns)
  const found = find(next, id)
  if (!found) return columns
  for (const follower of followersOf(next, id)) {
    if (to.selects.includes(follower.name)) continue
    const other = find(next, follower.id)
    if (other) other.panel.inputs[follower.input] = { from: 'none' }
  }
  const { panel } = found
  // The title and what a panel without code is belong to what was here.
  delete panel.title
  delete panel.own
  delete panel.mistake
  delete panel.hidden_when_empty
  Object.assign(panel, { tool: to.tool, inputs: clone(to.inputs) })
  return isSame(next, columns) ? columns : next
}

/** Sets what one input of a panel shows. */
export function connect(
  columns: FileColumn[],
  id: string,
  input: string,
  source: FileSource,
): FileColumn[] {
  const next = clone(columns)
  const found = find(next, id)
  if (!found) return columns
  found.panel.inputs[input] = clone(source)
  return isSame(next, columns) ? columns : next
}

const isSeen = (place: FilePlace, seen: How['seen']) =>
  !seen || panelsOf(place).some(({ id }) => seen(id))

/**
 * One step with an arrow key. Up and down go past the next panel, or out of tabs and columns within
 * a place. Left and right go into the column there, and at the edge into a column of its own.
 */
export function step(
  columns: FileColumn[],
  id: string,
  direction: Direction,
  how: How = {},
): FileColumn[] {
  const found = find(columns, id)
  if (!found) return columns
  const { at, list, column, c, p, t } = found
  const { seen } = how
  const next = clone(columns)
  const panel = takeOut(next, id) as FilePanel
  const done = () => {
    const tidied = tidy(next)
    return isSame(tidied, columns) ? columns : tidied
  }
  if (direction === 'up' || direction === 'down') {
    const back = direction === 'up'
    const own = listAt(next, at)[c] as FileColumn
    const others = column.panels.map((place, i) => ({ place, i }))
    const beyond = back
      ? others.slice(0, p).findLast(({ place }) => isSeen(place, seen))
      : others.slice(p + 1).find(({ place }) => isSeen(place, seen))
    if (t !== undefined) {
      own.panels.splice(back ? p : p + 1, 0, panel)
      return done()
    }
    if (beyond) {
      // The places after `p` have moved up by one, so this is past the one below.
      own.panels.splice(beyond.i, 0, panel)
      return done()
    }
    if (at.length === 0) return columns
    const outer = listAt(next, at.slice(0, -2))[at.at(-2) as number] as FileColumn
    const where = at.at(-1) as number
    outer.panels.splice(back ? where : where + 1, 0, panel)
    return done()
  }
  const back = direction === 'left'
  const inColumn = (one: FileColumn) => one.panels.some((place) => isSeen(place, seen))
  // The column beside, in the closest list that has one.
  for (let depth = at.length; depth >= 0; depth -= 2) {
    const here = depth === at.length ? list : listAt(columns, at.slice(0, depth))
    const mine = depth === at.length ? c : (at[depth] as number)
    const others = here.map((one, i) => ({ one, i }))
    const beyond = back
      ? others.slice(0, mine).findLast(({ one }) => inColumn(one))
      : others.slice(mine + 1).find(({ one }) => inColumn(one))
    if (!beyond) continue
    const target = listAt(next, at.slice(0, depth))[beyond.i] as FileColumn
    target.panels.splice(Math.min(p, target.panels.length), 0, panel)
    return done()
  }
  const top = columns[at[0] ?? c] as FileColumn
  const isAlone = panelsIn([top]).every((one) => one.id === id || (seen && !seen(one.id)))
  if (isAlone) return columns
  put(next, panel, { edge: back ? 'left' : 'right' }, how)
  return done()
}

/**
 * The line that resizing this panel moves: of the closest columns, or places, of which there is
 * another one. `sign` is -1 for the last one, which grows when the line before it goes back.
 */
export function edgeOf(
  columns: FileColumn[],
  id: string,
  axis: Edge['axis'],
  { seen }: How = {},
): { edge: Edge; sign: 1 | -1 } | undefined {
  const found = find(columns, id)
  if (!found) return
  for (let depth = found.at.length; depth >= 0; depth -= 2) {
    const here = depth === found.at.length
    const c = here ? found.c : (found.at[depth] as number)
    const p = here ? found.p : (found.at[depth + 1] as number)
    const list = listAt(columns, found.at.slice(0, depth))
    const at = axis === 'width' ? found.at.slice(0, depth) : [...found.at.slice(0, depth), c]
    const shown =
      axis === 'width'
        ? list.map((one) => one.panels.some((place) => isSeen(place, seen)))
        : (list[c] as FileColumn).panels.map((place) => isSeen(place, seen))
    const own = axis === 'width' ? c : p
    if (shown.indexOf(true, own + 1) >= 0) return { edge: { axis, at, index: own }, sign: 1 }
    const before = shown.lastIndexOf(true, own - 1)
    if (own > 0 && before >= 0) return { edge: { axis, at, index: before }, sign: -1 }
  }
}

/** Whole numbers that add up to 100, none below 1. */
function inHundredths(sizes: readonly number[]): number[] {
  const all = sizes.reduce((sum, one) => sum + one, 0)
  const exact = sizes.map((one) => (one * 100) / all)
  const whole = exact.map((one) => Math.max(1, Math.floor(one)))
  const byRest = [...exact.keys()].sort(
    (a, b) => ((exact[b] as number) % 1) - ((exact[a] as number) % 1),
  )
  for (let left = 100 - whole.reduce((sum, one) => sum + one, 0), i = 0; left > 0; left--, i++) {
    const at = byRest[i % byRest.length] as number
    whole[at] = (whole[at] as number) + 1
  }
  return whole
}

/** How much of its list the item before this line has, and the one after it, out of 100. */
export function sharesAt(columns: FileColumn[], { axis, at, index }: Edge, sizes?: number[]) {
  const items =
    axis === 'width'
      ? listAt(columns, at).map(({ width }) => width)
      : (listAt(columns, at.slice(0, -1))[at.at(-1) as number]?.panels ?? []).map(
          (one) => one.height,
        )
  const known = items.every((one) => one !== undefined)
  const all = inHundredths(sizes ?? (known ? (items as number[]) : items.map((one) => one ?? 1)))
  return { all, next: all.findIndex((_, i) => i > index) }
}

/**
 * Moves a line by so many parts of 100: the item before it grows by what the next one gives.
 * `sizes` are what they are on the screen, for columns that don't say a width.
 */
export function resize(
  columns: FileColumn[],
  edge: Edge,
  by: number,
  { sizes, seen }: How & { sizes?: number[] | undefined } = {},
): FileColumn[] {
  const next = clone(columns)
  const { axis, at, index } = edge
  const list = axis === 'width' ? listAt(next, at) : []
  const column = axis === 'height' ? listAt(next, at.slice(0, -1))[at.at(-1) as number] : undefined
  const count = axis === 'width' ? list.length : (column?.panels.length ?? 0)
  const isShown = (i: number) =>
    axis === 'width'
      ? (list[i] as FileColumn).panels.some((place) => isSeen(place, seen))
      : isSeen(column?.panels[i] as FilePlace, seen)
  let other = index + 1
  while (other < count && !isShown(other)) other++
  if (index < 0 || other >= count) return columns
  const known = axis === 'height' || list.every(({ width }) => width !== undefined)
  const { all } = sharesAt(next, edge, known ? undefined : sizes)
  const [first, second] = [all[index] as number, all[other] as number]
  // What is below the least already may stay so, and doesn't get smaller.
  const moved = Math.max(
    Math.min(by, second - Math.min(least, second)),
    Math.min(least, first) - first,
  )
  if (moved === 0) return columns
  all[index] = first + moved
  all[other] = second - moved
  for (const [i, share] of all.entries()) {
    if (axis === 'width') (list[i] as FileColumn).width = share
    else (column?.panels[i] as FilePlace).height = share
  }
  return next
}

/** Where a panel is, in words that a screen reader can say. */
export function whereIs(
  columns: FileColumn[],
  id: string,
  name: (id: string) => string,
  { seen }: How = {},
): string {
  const found = find(columns, id)
  if (!found) return ''
  const { at, column, c, p, t } = found
  const shown = columns.filter((one) => one.panels.some((place) => isSeen(place, seen)))
  const number = shown.indexOf(columns[at[0] ?? c] as FileColumn) + 1
  const names = (place: FilePlace) =>
    panelsOf(place)
      .filter((one) => !seen || seen(one.id))
      .map((one) => name(one.id))
      .join(' and ')
  const words = [`column ${number} of ${shown.length}`]
  if (t !== undefined) {
    const others = panelsOf(column.panels[p] as FilePlace)
      .filter((one) => one.id !== id && (!seen || seen(one.id)))
      .map((one) => name(one.id))
    if (others.length > 0) words.push(`as a tab with ${others.join(' and ')}`)
  }
  const above = column.panels.slice(0, p).findLast((place) => isSeen(place, seen))
  const below = column.panels.slice(p + 1).find((place) => isSeen(place, seen))
  if (above) words.push(`below ${names(above)}`)
  if (below) words.push(`above ${names(below)}`)
  if (at.length > 0) {
    const list = listAt(columns, at)
    const left = list[c - 1]
    const right = list[c + 1]
    if (left) words.push(`right of ${left.panels.map(names).join(' and ')}`)
    if (right) words.push(`left of ${right.panels.map(names).join(' and ')}`)
  }
  return words.join(', ')
}

/** On a phone the panels are a list, and one goes up or down in it, past those that are seen. */
export function shift(
  order: readonly string[],
  id: string,
  by: -1 | 1,
  { seen }: How = {},
): string[] {
  const from = order.indexOf(id)
  if (from < 0) return [...order]
  let to = from + by
  while (order[to] !== undefined && seen && !seen(order[to] as string)) to += by
  if (order[to] === undefined) return [...order]
  const next = order.filter((one) => one !== id)
  next.splice(to, 0, id)
  return next
}

/** The panels in each item of the list that a line is in. */
export function itemsAt(columns: FileColumn[], { axis, at }: Edge): string[][] {
  const ids = (all: FilePanel[]) => all.map(({ id }) => id)
  if (axis === 'width') return listAt(columns, at).map((column) => ids(panelsIn([column])))
  const column = listAt(columns, at.slice(0, -1))[at.at(-1) as number]
  return (column?.panels ?? []).map((place) => ids(panelsOf(place)))
}

/** Every line that can be moved: between two things that are both on the screen. */
export function edges(columns: FileColumn[], { seen }: How = {}, at: number[] = []): Edge[] {
  const list = listAt(columns, at)
  const between = (axis: Edge['axis'], where: number[], places: boolean[]) =>
    places.flatMap((shown, index) =>
      shown && places.indexOf(true, index + 1) >= 0 ? [{ axis, at: where, index }] : [],
    )
  const widths = list.map((one) => one.panels.some((place) => isSeen(place, seen)))
  return [
    ...between('width', at, widths),
    ...list.flatMap((column, c) => [
      ...between(
        'height',
        [...at, c],
        column.panels.map((place) => isSeen(place, seen)),
      ),
      ...column.panels.flatMap((place, p) =>
        'columns' in place ? edges(columns, { ...(seen && { seen }) }, [...at, c, p]) : [],
      ),
    ]),
  ]
}
