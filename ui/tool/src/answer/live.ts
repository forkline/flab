/**
 * Blocks of an answer whose rows are asked of Flab: what they ask, in words, what their answer is as
 * a block, and when they ask. See `docs/blocks-in-answers.md#live-values`.
 *
 * A model wrote the query, maybe after reading a stranger's words. The reader let through only what
 * Flab keeps itself, and nothing here goes anywhere but onto the screen.
 */
import { titleOf } from '../blocks/names.ts'
import { periodOf, type Query, type QueryAnswer, type Where } from '../query.ts'
import { type Drawable, type LiveBlock, resultsOf, shown } from './read.ts'
import { askable, type Holds, mostAsking } from './table.ts'

/** What the blocks of one conversation need. */
export interface Source {
  ask(query: Query): Promise<QueryAnswer>
  /** Whether enough answers came after it that it waits for a press. */
  isOld(element: Element): boolean
  /** Opens Flab's form for a panel with this. A reason if it didn't. */
  keep?: ((title: string, query: Query, show: unknown) => Promise<string | undefined>) | undefined
}

/** What one block on the screen is told. */
export interface Watched {
  answered(answer: QueryAnswer, at: Date): void
  failed(why: string): void
  /** It's in sight and doesn't ask: it is old, or as many others ask as may. */
  waits(why: 'old' | 'turn'): void
  asking(): void
}

interface Entry {
  query: Query
  view: Watched
  inSight: boolean
  pressed: boolean
  live: boolean
  /** Counts what was asked. Only the answer to the last one counts. */
  turn: number
  period: string
}

export type Lives = ReturnType<typeof lives>

/** Which blocks ask: only those in sight, and at most `mostAsking` at once. */
export function lives(source: Source) {
  const all = new Map<Element, Entry>()
  let isPlanned = false
  const observer = new IntersectionObserver((changes) => {
    for (const { target, isIntersecting } of changes) {
      const entry = all.get(target)
      if (entry) entry.inSight = isIntersecting
    }
    plan()
  })

  function plan() {
    if (isPlanned) return
    isPlanned = true
    queueMicrotask(() => {
      isPlanned = false
      choose()
    })
  }

  function choose() {
    const inSight = [...all]
      .filter(([element, one]) => one.inSight && element.isConnected && !document.hidden)
      // The newest first, which is the lowest one.
      .sort(([a], [b]) =>
        a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_PRECEDING ? -1 : 1,
      )
    let count = 0
    const now = new Set<Entry>()
    for (const [element, one] of inSight) {
      if (!one.pressed && source.isOld(element)) one.view.waits('old')
      else if (count++ < mostAsking) now.add(one)
      else one.view.waits('turn')
    }
    for (const one of all.values()) {
      const was = one.live
      one.live = now.has(one)
      if (one.live && !was) void ask(one)
    }
  }

  /**
   * An answer can be dropped without a word, when what was read with it is old by then. So nothing
   * waits for one before it asks again.
   */
  async function ask(one: Entry) {
    const turn = ++one.turn
    one.period = periodOf(one.query)
    one.view.asking()
    try {
      const found = await source.ask(one.query)
      if (turn === one.turn) one.view.answered(found, new Date())
    } catch (error) {
      if (turn === one.turn) one.view.failed(error instanceof Error ? error.message : String(error))
    }
  }

  const onVisibility = () => plan()
  document.addEventListener('visibilitychange', onVisibility)
  // Midnight changes what `7d` means, and nothing else says so.
  const timer = setInterval(() => {
    for (const one of all.values()) {
      if (one.live && one.period !== periodOf(one.query)) void ask(one)
    }
  }, 60_000)

  return {
    keep: source.keep,
    watch(element: Element, query: Query, view: Watched) {
      const entry = { query, view, inSight: false, pressed: false, live: false }
      all.set(element, { ...entry, turn: 0, period: '' })
      observer.observe(element)
    },
    /** Somebody pressed "Show how it is now". */
    press(element: Element) {
      const one = all.get(element)
      if (!one) return
      one.pressed = true
      plan()
    },
    /** Something in Flab changed. Those that ask, ask again. */
    changed() {
      for (const one of all.values()) if (one.live) void ask(one)
    },
    stop() {
      observer.disconnect()
      document.removeEventListener('visibilitychange', onVisibility)
      clearInterval(timer)
      all.clear()
    },
  }
}

const code = (text: string) =>
  `\`${shown(text)
    .replaceAll('`', "'")
    .replace(/[\n\t]/g, ' ')}\``

const spans = { h: 'hour', d: 'day', w: 'week' } as const
const inWords = (span: string) => {
  const count = Number(span.slice(0, -1))
  const unit = spans[span.slice(-1) as keyof typeof spans]
  return `${count} ${unit}${count === 1 ? '' : 's'}`
}

const either = (all: string[]) =>
  all.length > 1 ? `${all.slice(0, -1).join(', ')} or ${all.at(-1)}` : (all[0] as string)

function conditions(where: Where) {
  return Object.entries(where).map(([field, wanted]) => {
    if (typeof wanted === 'object' && 'older_than' in wanted) {
      return `${code(field)} more than ${inWords(wanted.older_than)} ago`
    }
    return `${code(field)} is ${either([wanted].flat().map((one) => code(String(one))))}`
  })
}

const howMeasured = { sum: 'sum', average: 'average', min: 'smallest', max: 'largest' } as const

/** The measured value, as a heading. */
function valueTitle({ query }: LiveBlock) {
  const { measure = 'count' } = query
  if (measure === 'count') return titleOf(askable[query.from].many)
  const [[how, field] = ['sum', '']] = Object.entries(measure)
  return `${titleOf(howMeasured[how as keyof typeof howMeasured])} of ${field}`
}

/** What a block asks of Flab, in a sentence of Flab's own, with what was written between backticks. */
export function asksFor({ query }: LiveBlock) {
  const { group, measure, since, where } = query
  const parts = [`your ${askable[query.from].many}`]
  const all = where ? conditions(where) : []
  if (all.length) parts.push(`where ${all.join(' and ')}`)
  if (since) parts.push(`of the last ${inWords(since)}`)
  if (measure && measure !== 'count') {
    const [[how, field] = ['sum', '']] = Object.entries(measure)
    parts.push(
      `with the ${howMeasured[how as keyof typeof howMeasured]} of ${code(field as string)}`,
    )
  } else if (resultsOf(query)) parts.push('counted')
  if (typeof group === 'object') {
    const [[field, step] = ['', 'day']] = Object.entries(group)
    parts.push(`for each ${step} of ${code(field)}`)
  } else if (group) parts.push(`for each ${code(group)}`)
  return `Asks Flab for ${parts.join(', ')}.`
}

const holds = (block: LiveBlock, field: string): Holds | undefined =>
  (askable[block.query.from].fields as Record<string, Holds>)[field]

function formatOf(block: LiveBlock, field: string) {
  const kind = holds(block, field)
  if (kind === 'money' || kind === 'duration') return kind
  if (kind === 'time') return 'date'
  return field === 'tokens' ? 'compact' : undefined
}

const isMoney = (value: unknown): value is { amount: number; currency: string } =>
  typeof value === 'object' && value !== null && 'amount' in value && 'currency' in value

/** A value of a row, as a block takes it: what hides or reorders text is shown. */
function value(one: unknown): unknown {
  if (typeof one === 'string') return shown(one)
  if (Array.isArray(one)) return one.map(value)
  if (isMoney(one)) return { amount: one.amount, currency: shown(one.currency) }
  return typeof one === 'number' || typeof one === 'boolean' ? one : null
}

const word = (one: unknown) =>
  one === null || one === undefined || one === '' ? 'unknown' : shown(String(one))

export interface Made {
  /** Nothing if there are no rows. */
  data: Exclude<Drawable, { show: 'choice' | 'form' }> | undefined
  /** What has to be said besides, so that nobody takes the rows for everything. */
  notes: string[]
}

/** The answer of a query as the block that asked for it. */
export function madeFrom(block: LiveBlock, { rows, more }: QueryAnswer): Made {
  const { query, label } = block
  const { group } = query
  const by = typeof group === 'object' ? Object.keys(group)[0] : group
  const results = resultsOf(query)
  const measured = results?.at(-1)
  const notes: string[] = []
  if (more > 0) notes.push(`${more} more ${more === 1 ? "isn't" : "aren't"} shown.`)
  const unknown = rows.reduce((sum, row) => sum + (row.unknown ?? 0), 0)
  if (unknown > 0) {
    const noun = askable[query.from][unknown === 1 ? 'one' : 'many']
    notes.push(`${unknown} ${noun} with unknown ${measured}.`)
  }
  if (rows.length === 0) return { data: undefined, notes }

  const name = (data: Record<string, unknown>) =>
    by === undefined ? valueTitle(block) : word(data[by])
  /** An amount of money is a number here, with its currency apart. */
  const amounts = () => {
    let currency = block.currency
    const all = rows.map((row) => {
      const found = row.data[measured as string]
      if (!isMoney(found)) return typeof found === 'number' ? found : null
      currency ??= shown(found.currency)
      return found.amount
    })
    const format = block.format ?? (currency ? 'money' : formatOf(block, measured as string))
    return { all, written: { ...(format && { format }), ...(currency && { currency }) } }
  }

  if (block.show === 'table') {
    const columns =
      block.columns ??
      (results ?? askable[query.from].columns).map((field) => ({ field }) as { field: string })
    return {
      data: {
        show: 'table',
        label,
        // The block gets names of Flab's own, so no name of a field is a path or means anything.
        rows: rows.map((row) =>
          Object.fromEntries(
            columns.map(({ field }, index) => [`c${index}`, value(row.data[field])]),
          ),
        ),
        columns: columns.map((column, index) => {
          const { field, title, state, format, currency } = column as NonNullable<
            LiveBlock['columns']
          >[number]
          const written =
            format ??
            (field === by && group && typeof group === 'object' ? 'date' : formatOf(block, field))
          return {
            field: `c${index}`,
            title: title ?? (field === measured ? valueTitle(block) : titleOf(field)),
            ...(written && { format: written }),
            ...(currency && { currency }),
            ...((state ?? field === 'state') && { state: true }),
          }
        }),
      },
      notes,
    }
  }
  const { all, written } = amounts()
  const common = { label, ...written, ...(block.limit !== undefined && { limit: block.limit }) }
  if (block.show === 'bars') {
    const made = rows.map((row, index) => ({ name: name(row.data), value: all[index] ?? null }))
    return { data: { ...common, show: 'bars', rows: made }, notes }
  }
  if (block.show === 'line') {
    const made = rows.flatMap((row, index) => {
      const time = row.data[by as string]
      return typeof time === 'string' ? [{ time, value: all[index] ?? null }] : []
    })
    if (made.length < rows.length) notes.push("What has no known time isn't shown.")
    return { data: made.length ? { ...common, show: 'line', rows: made } : undefined, notes }
  }
  const made = rows.map((row, index) => ({
    name: name(row.data),
    value: all[index] ?? null,
    ...written,
    ...(block.better && { better: block.better }),
  }))
  return { data: { show: 'numbers', label, rows: made }, notes }
}

/** How "Make a panel of it" writes what the block shows. */
export function panelShow(block: LiveBlock): unknown {
  const written = {
    ...(block.format && { format: block.format }),
    ...(block.currency && { currency: block.currency }),
  }
  if (block.show === 'table') {
    const names = block.columns?.map(({ field, title }) => (title ? { field, title } : field))
    const results = resultsOf(block.query)
    return { table: { columns: names ?? results ?? askable[block.query.from].columns } }
  }
  if (block.show === 'numbers') {
    // A panel has one number. Several are shown as bars.
    const show = block.query.group ? 'bars' : 'number'
    return Object.keys(written).length ? { [show]: written } : show
  }
  const options = { ...written, ...(block.limit !== undefined && { limit: block.limit }) }
  return Object.keys(options).length ? { [block.show]: options } : block.show
}
