/**
 * What the query of a panel means, for what a command prints. The core answers for everything that
 * Flab keeps, with the same rules in `crates/flab-core/src/query.rs`. Both have to pass
 * `crates/flab-core/tests/query-cases.json`, so change all three together.
 */
import { fieldOf } from './blocks/format.ts'
import type { Ref, TicketConnection } from './model.ts'

/** A question about many things of one kind, with the same words as in a panel's `extension.yaml`. */
export interface Query {
  /** A kind, such as `flab/run`, or the name of a command. */
  from: string
  /** What each field can be. */
  where?: Where
  /** `24h`, `7d` or `4w`. Days and weeks are those of the calendar, with today in them. */
  since?: string
  /** A field, or a time by day or week, such as `{ started: 'day' }`. */
  group?: string | Record<string, 'day' | 'week'>
  measure?: Measure
  /** A field, with a `-` in front for the largest first. */
  sort?: string
  limit?: number
}

type Wanted = string | number | boolean

/** What each field can be, or for a time, how old it is at least, such as `30d`. */
export type Where = Record<string, Wanted | readonly Wanted[] | Older>
export interface Older {
  older_than: string
}

export const isOlder = (wanted: unknown): wanted is Older =>
  typeof wanted === 'object' && wanted !== null && 'older_than' in wanted
export type Measure = 'count' | { [Name in 'sum' | 'average' | 'min' | 'max']?: string }

export interface QueryRow {
  /** What the row stands for, if that is one thing. */
  ref?: Ref
  /** In a result, the group and the measured value. What isn't known is null. */
  data: Record<string, unknown>
  /** How many things of a result had no known value to measure. */
  unknown?: number
}

export interface QueryAnswer {
  rows: QueryRow[]
  /** How many rows there are besides these. */
  more: number
  /** Fields in the query that nothing has, probably because of a typo. */
  missing: string[]
  /** Only for `flab/ticket`: where the tickets come from. None if the person has set up nothing. */
  connections?: TicketConnection[]
}

/** When somebody asks, and where they are. */
export interface Moment {
  /** Milliseconds since 1970. */
  now: number
  /** Such as `Europe/Madrid`. */
  timeZone: string
}

/** Changes whenever the same query can have another answer only because time has passed. */
export function periodOf({ since, group, where }: Query, now = Date.now()): string {
  const older = Object.values(where ?? {}).flatMap((wanted) =>
    isOlder(wanted) ? [wanted.older_than] : [],
  )
  if ([since, ...older].some((time) => time?.endsWith('h')))
    return String(Math.floor(now / 600_000))
  return since || older.length > 0 || typeof group === 'object' ? new Date(now).toDateString() : ''
}

const usualRows = 100
const mostRows = 1_000
const dayLength = 86_400_000

/** What a query says, in one form. */
export function readQuery(query: Query) {
  const [grouped] = typeof query.group === 'object' ? Object.entries(query.group) : []
  const [measured] =
    typeof query.measure === 'object' ? Object.entries(query.measure) : ([['count', '']] as const)
  const by = typeof query.group === 'string' ? query.group : grouped?.[0]
  const [how, of] = (measured ?? ['count', '']) as [string, string]
  return {
    hasResults: by !== undefined || query.measure !== undefined,
    /** The field that makes a group. */
    by,
    step: grouped?.[1],
    how,
    /** The field that is measured. */
    of,
    /** The name of the measured value in an answer. */
    value: how === 'count' ? 'count' : of,
  }
}

/**
 * Answers a query about these rows. An error is a sentence for people.
 *
 * `fixed` is for kinds that always have their fields, so that none counts as missing.
 */
export function answer(
  query: Query,
  rows: readonly QueryRow[],
  moment: Moment,
  { sinceField = 'created', fixed = false } = {},
): QueryAnswer {
  const { hasResults, by, step } = readQuery(query)
  const isWanted = filter(query, sinceField, moment)
  const wanted = rows.filter(({ data }) => isWanted(data))
  const found = hasResults ? results(query, wanted, moment, fixed) : wanted
  if (query.sort) {
    const down = query.sort.startsWith('-')
    const field = down ? query.sort.slice(1) : query.sort
    found.sort((a, b) => compare(fieldOf(a.data, field), fieldOf(b.data, field), down))
  } else if (by !== undefined && !step) {
    const { value } = readQuery(query)
    found.sort(
      (a, b) =>
        compare(a.data[value], b.data[value], true) || compare(a.data[by], b.data[by], false),
    )
  }
  const limit = query.limit ?? (step ? mostRows : usualRows)
  return {
    rows: found.slice(0, limit),
    more: Math.max(0, found.length - limit),
    missing: fixed ? [] : missing(query, rows),
  }
}

function missing(query: Query, rows: readonly QueryRow[]): string[] {
  if (rows.length === 0) return []
  const { hasResults, by, of } = readQuery(query)
  const sort = hasResults ? undefined : query.sort?.replace(/^-/, '')
  const named = [...Object.keys(query.where ?? {}).sort(byLetter), by, of, sort]
  return [...new Set(named)].filter(
    (field): field is string =>
      !!field && rows.every(({ data }) => fieldOf(data, field) === undefined),
  )
}

/** Whether something is what `where` asks for. */
export function fits(where: Where | undefined, moment: Moment) {
  const wanted = Object.entries(where ?? {}).map(([field, value]) => {
    if (!isOlder(value)) {
      const texts = [value].flat().map(String)
      return (data: unknown) => texts.some((text) => equals(fieldOf(data, field), text))
    }
    const isRecent = recent(value.older_than, moment)
    return (data: unknown) => {
      const time = timeIn(fieldOf(data, field))
      return time !== undefined && !isRecent(time)
    }
  })
  return (data: unknown) => wanted.every((isWanted) => isWanted(data))
}

function filter(query: Query, sinceField: string, moment: Moment) {
  const isWanted = fits(query.where, moment)
  const isRecent = query.since === undefined ? undefined : recent(query.since, moment)
  return (data: unknown) => {
    if (!isWanted(data)) return false
    if (!isRecent) return true
    const time = timeIn(fieldOf(data, sinceField))
    return time !== undefined && isRecent(time)
  }
}

const plainNumber = /^-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?$/

function equals(value: unknown, text: string): boolean {
  // One of them is enough, such as a label of a ticket.
  if (Array.isArray(value)) return value.some((item) => !Array.isArray(item) && equals(item, text))
  if (typeof value === 'number') return plainNumber.test(text) && Number(text) === value
  return (typeof value === 'string' || typeof value === 'boolean') && String(value) === text
}

function readSince(since: string) {
  const [, number, unit] = /^(\d+)([hdw])$/.exec(since) ?? []
  if (!number) throw new Error(`"${since}" isn't a time that Flab can count back`)
  return { number: Number(number), unit }
}

function recent(since: string, moment: Moment) {
  const { number, unit } = readSince(since)
  const start = firstDay(since, moment)
  return (time: Time) =>
    unit === 'h' && time.at !== undefined
      ? time.at >= moment.now - number * 3_600_000
      : dayOf(time, moment) >= start
}

/** The first day of a window. */
function firstDay(since: string, moment: Moment): number {
  const { number, unit } = readSince(since)
  const today = dayAt(moment.now, moment.timeZone)
  if (unit === 'd') return today + 1 - number
  if (unit === 'w') return monday(today) + 7 - 7 * number
  return dayAt(moment.now - number * 3_600_000, moment.timeZone)
}

/** A moment, or a day that is the same everywhere. Days are counted from 1970. */
type Time = { at: number; day?: undefined } | { day: number; at?: undefined }

const written =
  /^([1-9]\d{3})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d):(\d\d)(?:\.(\d+))?(?:Z|([+-])(\d\d):(\d\d)))?$/

/** Only what is surely a time: `2026-12-23`, or that with a time and an offset. */
function timeIn(value: unknown): Time | undefined {
  const parts = typeof value === 'string' ? written.exec(value) : null
  if (!parts) return
  const at = (index: number) => Number(parts[index] ?? 0)
  const midnight = Date.UTC(at(1), at(2) - 1, at(3))
  const date = new Date(midnight)
  if (date.getUTCMonth() !== at(2) - 1 || date.getUTCDate() !== at(3)) return
  if (parts[4] === undefined) return { day: midnight / dayLength }
  if (at(4) > 23 || at(5) > 59 || at(6) > 59 || at(9) > 23 || at(10) > 59) return
  const offset = (at(9) * 60 + at(10)) * (parts[8] === '-' ? -1 : 1)
  const millis = Number((parts[7] ?? '').padEnd(3, '0').slice(0, 3))
  return { at: midnight + ((at(4) * 60 + at(5) - offset) * 60 + at(6)) * 1_000 + millis }
}

const calendars = new Map<string, Intl.DateTimeFormat>()

function dayAt(time: number, timeZone: string): number {
  let calendar = calendars.get(timeZone)
  if (!calendar) {
    calendar = new Intl.DateTimeFormat('en-US', {
      timeZone,
      calendar: 'gregory',
      numberingSystem: 'latn',
      year: 'numeric',
      month: 'numeric',
      day: 'numeric',
    })
    calendars.set(timeZone, calendar)
  }
  const parts = Object.fromEntries(
    calendar.formatToParts(time).map(({ type, value }) => [type, Number(value)]),
  )
  return Date.UTC(parts.year ?? 0, (parts.month ?? 1) - 1, parts.day) / dayLength
}

const dayOf = (time: Time, { timeZone }: Moment) => time.day ?? dayAt(time.at, timeZone)

/** 1 January 1970 was a Thursday. */
const monday = (day: number) => day - ((((day + 3) % 7) + 7) % 7)

const writeDay = (day: number) => new Date(day * dayLength).toISOString().slice(0, 10)

interface Group {
  key: string | number | boolean | null
  rows: unknown[]
}

function results(
  query: Query,
  rows: readonly QueryRow[],
  moment: Moment,
  fixed: boolean,
): QueryRow[] {
  const { by, step, value } = readQuery(query)
  const all = rows.map(({ data }) => data)
  const groups =
    by === undefined
      ? [{ key: null, rows: all }]
      : step
        ? byTime(query, by, step, all, moment)
        : byValue(by, all)
  const measured = groups.map((group) => workOut(query, group.rows))
  const currency = oneCurrency(query, measured, fixed)
  return groups.map(({ key }, index) => {
    const { amount, unknown } = measured[index] as Measured
    const result = amount !== null && currency ? { amount, currency } : amount
    // A field can be called `__proto__`, so nothing is assigned.
    const data = by === undefined ? { [value]: result } : { [by]: key, [value]: result }
    return unknown ? { data, unknown } : { data }
  })
}

function byValue(by: string, rows: readonly unknown[]): Group[] {
  const groups = new Map<Group['key'], Group>()
  for (const row of rows) {
    const value = fieldOf(row, by)
    const isKey = ['string', 'number', 'boolean'].includes(typeof value)
    const key = isKey ? (value as Group['key']) : null
    const group = groups.get(key)
    if (group) group.rows.push(row)
    else groups.set(key, { key, rows: [row] })
  }
  return [...groups.values()]
}

/** One group for each day or week, also for those without anything. */
function byTime(
  query: Query,
  by: string,
  step: 'day' | 'week',
  rows: readonly unknown[],
  moment: Moment,
): Group[] {
  const first = (day: number) => (step === 'week' ? monday(day) : day)
  const length = step === 'week' ? 7 : 1
  const unknown: unknown[] = []
  const known: [day: number, row: unknown][] = []
  for (const row of rows) {
    const time = timeIn(fieldOf(row, by))
    if (time) known.push([first(dayOf(time, moment)), row])
    else unknown.push(row)
  }
  let from = Number.POSITIVE_INFINITY
  let to = Number.NEGATIVE_INFINITY
  for (const [day] of known) {
    from = Math.min(from, day)
    to = Math.max(to, day)
  }
  if (query.since !== undefined) {
    from = Math.min(from, first(firstDay(query.since, moment)))
    to = Math.max(to, first(dayAt(moment.now, moment.timeZone)))
  }
  const groups: Group[] = []
  if (from <= to) {
    if ((to - from) / length >= mostRows) {
      throw new Error(
        `\`${by}\` goes from ${writeDay(from)} to ${writeDay(to)}, which is more than ${mostRows} ${step}s`,
      )
    }
    for (let day = from; day <= to; day += length) groups.push({ key: writeDay(day), rows: [] })
    for (const [day, row] of known) groups[(day - from) / length]?.rows.push(row)
  }
  if (unknown.length > 0) groups.push({ key: null, rows: unknown })
  return groups
}

interface Measured {
  amount: number | null
  unknown: number
  /** Of all amounts but zero, which is the same in each. Nothing stands for a plain number. */
  currencies: Set<string | undefined>
}

function amountIn(value: unknown): { number: number; currency?: string } | undefined {
  if (typeof value === 'number') return { number: value }
  if (typeof value !== 'object' || value === null) return
  const number = fieldOf(value, 'amount')
  const currency = fieldOf(value, 'currency')
  if (typeof number === 'number' && typeof currency === 'string') return { number, currency }
}

function workOut(query: Query, rows: readonly unknown[]): Measured {
  const { how, of } = readQuery(query)
  const currencies: Measured['currencies'] = new Set()
  if (how === 'count') return { amount: rows.length, unknown: 0, currencies }
  const amounts = rows.flatMap((row) => amountIn(fieldOf(row, of)) ?? [])
  for (const { number, currency } of amounts) if (number !== 0) currencies.add(currency)
  const numbers = amounts.map(({ number }) => number)
  const sum = numbers.reduce((sum, number) => sum + number, 0)
  const isKnown = numbers.length > 0
  let amount: number | null = null
  // Without anything to add up it's zero, but not if nobody knows what there is.
  if (how === 'sum') amount = isKnown || rows.length === 0 ? sum : null
  else if (isKnown && how === 'average') amount = sum / numbers.length
  else if (isKnown) {
    amount = numbers.reduce((a, b) => (how === 'min' ? Math.min(a, b) : Math.max(a, b)))
  }
  return { amount, unknown: rows.length - numbers.length, currencies }
}

function oneCurrency(query: Query, measured: Measured[], fixed: boolean): string | undefined {
  const { value } = readQuery(query)
  const found = new Set(measured.flatMap(({ currencies }) => [...currencies]))
  const named = [...found].filter((currency) => currency !== undefined).sort(byLetter)
  if (named.length > 1) {
    const field = fixed ? 'currency' : `${value}.currency`
    throw new Error(
      `the amounts are in ${named.join(' and ')}, and can't be put together. Choose one with \`where: { ${field}: ${named[0]} }\``,
    )
  }
  if (named.length === 1 && found.size > 1) {
    throw new Error(
      `some values of \`${value}\` have a currency and some don't, so they can't be put together`,
    )
  }
  return named[0]
}

/** Something that has an order: numbers, then times, then texts. */
function placeOf(value: unknown): [rank: number, value: number | string] | undefined {
  const amount = amountIn(value)
  if (amount) return [0, amount.number]
  const time = timeIn(value)
  if (time) return [1, time.at ?? time.day * dayLength]
  if (typeof value === 'string' || typeof value === 'boolean') return [2, String(value)]
}

/** What isn't known comes last, also with the largest first. */
function compare(a: unknown, b: unknown, down: boolean): number {
  const [one, other] = [placeOf(a), placeOf(b)]
  if (!one || !other) return Number(!one) - Number(!other)
  let order = one[0] - other[0]
  if (order === 0) {
    if (typeof one[1] === 'number') order = one[1] - (other[1] as number)
    else {
      const [first, second] = [one[1], other[1] as string]
      order = byLetter(small(first), small(second)) || byLetter(first, second)
    }
  }
  return down ? -order : order
}

const small = (text: string) => text.replace(/[A-Z]/g, (letter) => letter.toLowerCase())

/** By code point, because JavaScript alone compares an emoji as two halves. */
function byLetter(a: string, b: string): number {
  const length = Math.min(a.length, b.length)
  for (let at = 0; at < length; at++) {
    const [one, other] = [a.charCodeAt(at), b.charCodeAt(at)]
    if (one !== other) return wholeFirst(one) - wholeFirst(other)
  }
  return a.length - b.length
}

/** Puts halves of a character after all whole ones. */
const wholeFirst = (unit: number) =>
  unit >= 0xe000 ? unit - 0x800 : unit >= 0xd800 ? unit + 0x2000 : unit

/**
 * The things in what a command printed: a list, or an object with exactly one list in it, as
 * `kubectl` prints. An error is a sentence for people.
 */
export function rowsIn(output: string): QueryRow[] {
  let printed: unknown
  try {
    printed = JSON.parse(output)
  } catch {
    throw new Error("What the command printed isn't JSON. Many programs have an option for it.")
  }
  const lists = Array.isArray(printed)
    ? [printed]
    : typeof printed === 'object' && printed !== null
      ? Object.values(printed).filter(Array.isArray)
      : []
  const [list] = lists
  if (!list || lists.length > 1) {
    throw new Error(
      lists.length > 1
        ? `The command printed ${lists.length} lists, and a panel needs one.`
        : 'The command printed JSON without a list in it.',
    )
  }
  if (!list.every((row) => typeof row === 'object' && row !== null && !Array.isArray(row))) {
    throw new Error('What the command printed is a list, but not one of objects with fields.')
  }
  return list.map((data) => ({ data }))
}
