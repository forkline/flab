/**
 * Reads a `flab` block in an answer of an agent. See `docs/blocks-in-answers.md`.
 *
 * What an agent writes may come from a stranger. So every name is taken one by one and checked, and
 * what a block gets is built here. Nothing that was written is passed on as it is.
 */

import { timeOf } from '../blocks/format.ts'
import { titleOf } from '../blocks/names.ts'
import type { Column } from '../blocks/table.ts'
import type { Measure, Query, Where } from '../query.ts'
import { visibly } from '../visibly.ts'
import { walk } from './json.ts'
import {
  type Askable,
  askable,
  bare,
  betters,
  fieldTypes,
  formats,
  type Holds,
  type Kind,
  kinds,
  type LiveKind,
  liveKinds,
  mostBlocks,
  mostBytes,
  mostColumns,
  mostFieldOptions,
} from './table.ts'

/** As far from zero as a number of a block can be. */
const largest = 1e15

type Format = (typeof formats)[number]
/** How values are written. */
export interface Written {
  format?: Format
  currency?: string
}

export interface NumberRow extends Written {
  name: string
  value: number | null
  before?: number | null
  better?: 'lower' | 'higher'
  note?: string
}

export type Drawable = { label: string } & (
  | { show: 'table'; rows: Record<string, unknown>[]; columns: Column[]; sort?: string }
  | ({
      show: 'bars'
      rows: { name: string; value: number | null; group?: string; note?: string }[]
      limit?: number
    } & Written)
  | ({
      show: 'line'
      rows: { time: string; value: number | null; group?: string }[]
      limit?: number
    } & Written)
  | { show: 'numbers'; rows: NumberRow[] }
  | {
      show: 'timeline'
      rows: { title: string; start: string; end?: string | null; state?: string }[]
    }
  | { show: 'plan'; rows: PlanRow[] }
  | { show: 'choice'; options: Option[]; several: boolean }
  | { show: 'form'; fields: AskedField[] }
)

export interface PlanRow {
  title: string
  note?: string
  state?: string
  /** The places of the steps that come next. */
  next: number[]
}

export interface Option {
  title: string
  note?: string
}

export interface AskedField {
  label: string
  type: (typeof fieldTypes)[number]
  required: boolean
  hint?: string
  options?: string[]
  value?: string | number | boolean
}

export interface LiveColumn extends Written {
  field: string
  title?: string
  state?: boolean
}

/** A block whose rows are asked of Flab while somebody looks. */
export interface LiveBlock extends Written {
  show: LiveKind
  label: string
  query: Query & { from: Askable }
  columns?: LiveColumn[]
  limit?: number
  better?: 'lower' | 'higher'
}

/** A block to draw with the names that Flab left out, or the first thing that is wrong. */
export type Reading =
  { block: Drawable; left: string[] } | { live: LiveBlock; left: string[] } | { why: string }

class Mistake extends Error {}
const wrong = (what: string): never => {
  throw new Mistake(`This couldn't be drawn: ${what}.`)
}

type Fields = Record<string, unknown>

/** Text from outside with everything visible that would hide or reorder it. */
export function shown(text: string) {
  // A picture such as ⚠️ has an invisible character that only chooses its look.
  return text
    .split(/(?<=\p{Extended_Pictographic})\ufe0f/u)
    .map(visibly)
    .join('\ufe0f')
}

/** A name that was written, short, for a sentence that puts it between backticks. */
function quoted(name: string) {
  const clean = shown(name.length > 40 ? `${name.slice(0, 40)}…` : name)
  return `\`${clean.replaceAll('`', "'").replace(/[\n\t]/g, ' ')}\``
}

function kindOf(value: unknown) {
  if (value === null) return '`null`'
  if (typeof value === 'boolean') return `\`${value}\``
  if (typeof value === 'number') return 'a number'
  if (typeof value === 'string') return 'a text'
  return Array.isArray(value) ? 'a list' : 'an object'
}

const isObject = (value: unknown): value is Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

const has = (object: Fields, name: string) => Object.hasOwn(object, name)

/** One object of the block, with where it is for the sentence about what is wrong. */
function part(object: Fields, where: string, left: Set<string>) {
  const at = where ? `${where}: ` : ''
  const get = (name: string) => (has(object, name) ? object[name] : undefined)
  const need = (name: string) => {
    if (!has(object, name)) wrong(`${where || 'it'} has no \`${name}\``)
    return object[name]
  }
  const isNot = (name: string, value: unknown, should: string) =>
    wrong(`${at}\`${name}\` is ${kindOf(value)}, and should be ${should}`)

  function number(name: string, value: unknown): number {
    if (typeof value !== 'number') return isNot(name, value, 'a number')
    if (!Number.isFinite(value) || Math.abs(value) > largest) {
      wrong(`${at}\`${name}\` is too large a number`)
    }
    return value
  }
  function words(name: string, value: unknown): string {
    if (typeof value === 'string') return shown(value)
    if (typeof value === 'number') return String(number(name, value))
    return isNot(name, value, 'a text')
  }
  function time(name: string, value: unknown): string {
    if (typeof value !== 'string') return isNot(name, value, 'a date or a time in ISO 8601')
    if (!isTime(value)) wrong(`${at}\`${name}\` isn't a date or a time in ISO 8601`)
    const year = Number(value.slice(0, 4))
    if (year < 1900 || year > 2200) wrong(`${at}\`${name}\` should be in the years 1900 to 2200`)
    return value
  }
  function oneOf<T extends string>(name: string, value: unknown, all: readonly string[]): T {
    if (typeof value === 'string' && all.includes(value)) return value as T
    const list = all.map((one) => `\`${one}\``)
    return wrong(`${at}\`${name}\` should be ${list.slice(0, -1).join(', ')} or ${list.at(-1)}`)
  }
  const optional = <T>(name: string, read: (name: string, value: unknown) => T): T | undefined => {
    const value = get(name)
    return value === undefined ? undefined : read(name, value)
  }

  return {
    /** Notes the names that Flab doesn't know. */
    only(...known: string[]) {
      for (const name of Object.keys(object)) if (!known.includes(name)) left.add(name)
    },
    words: (name: string) => words(name, need(name)),
    time: (name: string) => time(name, need(name)),
    /** A number, or `null` for unknown. */
    value: (name: string) => {
      const value = need(name)
      return value === null ? null : number(name, value)
    },
    maybeWords: (name: string) => optional(name, words),
    maybeNumber: (name: string) => optional(name, number),
    maybeValue: (name: string) => {
      const value = get(name)
      return value === undefined || value === null ? value : number(name, value)
    },
    maybeEnd: (name: string) => {
      const value = get(name)
      return value === undefined || value === null ? value : time(name, value)
    },
    maybeFlag: (name: string) =>
      optional(name, (name, value) =>
        typeof value === 'boolean' ? value : isNot(name, value, '`true` or `false`'),
      ),
    maybeOne: <T extends string>(name: string, all: readonly string[]) =>
      optional(name, (name, value) => oneOf<T>(name, value, all)),
    written(): Written {
      const format = optional('format', (name, value) => oneOf<Format>(name, value, formats))
      const currency = optional('currency', (name, value) => {
        if (typeof value === 'string' && /^[A-Za-z]{3}$/.test(value)) return value
        return wrong(`${at}\`${name}\` should be three letters, such as \`USD\``)
      })
      return { ...(format && { format }), ...(currency && { currency }) }
    },
    get,
    need,
  }
}

/** `2026-12-24`, and with a time of day. A day that the month doesn't have isn't one. */
function isTime(text: string) {
  const match =
    /^(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.\d+)?)?(?:Z|[+-]\d\d(?::?\d\d)?)?)?$/.exec(
      text,
    )
  if (!match) return false
  const [, year, month, day, hour = '0', minute = '0', second = '0'] = match
  const last = new Date(Date.UTC(Number(year), Number(month), 0)).getUTCDate()
  return (
    Number(month) >= 1 &&
    Number(month) <= 12 &&
    Number(day) >= 1 &&
    Number(day) <= last &&
    Number(hour) < 24 &&
    Number(minute) < 60 &&
    Number(second) < 60 &&
    timeOf(text) !== undefined
  )
}

/** The list of a block, each entry an object. */
function entries(value: unknown, name: string, one: string, most: number): Fields[] {
  if (!Array.isArray(value)) return wrong(`\`${name}\` is ${kindOf(value)}, and should be a list`)
  if (value.length === 0) wrong(`\`${name}\` has nothing in it`)
  if (value.length > most) {
    wrong(
      `it has ${value.length.toLocaleString('en')} ${name}, and at most ${most.toLocaleString('en')} are drawn`,
    )
  }
  value.forEach((entry, index) => {
    if (!isObject(entry)) wrong(`${one} ${index + 1} is ${kindOf(entry)}, and should be an object`)
  })
  return value as Fields[]
}

/** The names of a block itself. */
const namesOf = (kind: Kind) => ['show', 'label', kinds[kind].list, ...bare(kinds[kind].besides)]

/** Words that are put on one line, such as what a press puts into the field. */
const oneLine = (text: string) => text.replace(/\s*[\n\t]\s*/g, ' ').trim()

/** Words that somebody has to read before they press them, so they can't be empty. */
function title(one: ReturnType<typeof part>, name: string, where: string) {
  const text = oneLine(one.words(name))
  if (!text) wrong(`${where}: \`${name}\` is empty`)
  return text
}

function plan(block: ReturnType<typeof part>, label: string, left: Set<string>) {
  block.only(...namesOf('plan'))
  const read = entries(block.need('rows'), 'rows', 'row', kinds.plan.most).map((entry, index) => {
    const one = part(entry, `row ${index + 1}`, left)
    one.only(...bare(kinds.plan.entry))
    const name = title(one, 'title', `row ${index + 1}`)
    const note = one.maybeWords('note')
    const state = one.maybeWords('state')
    const next = one.get('next')
    return {
      title: name,
      ...(note !== undefined && { note }),
      ...(state !== undefined && { state }),
      next,
    }
  })
  const places = new Map<string, number>()
  read.forEach(({ title }, index) => {
    if (places.has(title)) wrong(`row ${index + 1}: two steps are called ${quoted(title)}`)
    places.set(title, index)
  })
  const rows = read.map(({ next, ...row }, index): PlanRow => {
    if (next === undefined) return { ...row, next: index + 1 < read.length ? [index + 1] : [] }
    const names: unknown[] = Array.isArray(next) ? next : [next]
    const to = names.map((name) => {
      const where = `row ${index + 1}: \`next\``
      if (typeof name !== 'string') {
        return wrong(`${where} is ${kindOf(name)}, and should be a title or a list of them`)
      }
      const at = places.get(oneLine(shown(name)))
      if (at === undefined)
        return wrong(`${where} names ${quoted(name)}, and no step has that title`)
      if (at === index) return wrong(`${where} names the step itself`)
      return at
    })
    return { ...row, next: [...new Set(to)] }
  })
  return { show: 'plan' as const, label, rows }
}

function choice(block: ReturnType<typeof part>, label: string, left: Set<string>) {
  block.only(...namesOf('choice'))
  const options = entries(block.need('options'), 'options', 'option', kinds.choice.most).map(
    (entry, index): Option => {
      const one = part(entry, `option ${index + 1}`, left)
      one.only(...bare(kinds.choice.entry))
      const name = title(one, 'title', `option ${index + 1}`)
      const note = one.maybeWords('note')
      return { title: name, ...(note !== undefined && { note }) }
    },
  )
  return {
    show: 'choice' as const,
    label: oneLine(label),
    options,
    several: block.maybeFlag('several') ?? false,
  }
}

function form(block: ReturnType<typeof part>, label: string, left: Set<string>) {
  block.only(...namesOf('form'))
  const fields = entries(block.need('fields'), 'fields', 'field', kinds.form.most).map(
    (entry, index): AskedField => {
      const where = `field ${index + 1}`
      const one = part(entry, where, left)
      one.only(...bare(kinds.form.entry))
      const name = title(one, 'name', where)
      const given = one.maybeWords('label')
      const type = one.maybeOne<AskedField['type']>('type', fieldTypes) ?? 'text'
      const hint = one.maybeWords('hint')
      let options: string[] | undefined
      if (type === 'choice') {
        const list = one.need('options')
        if (!Array.isArray(list))
          wrong(`${where}: \`options\` is ${kindOf(list)}, and should be a list`)
        const texts = list as unknown[]
        if (texts.length === 0 || texts.length > mostFieldOptions) {
          wrong(`${where}: \`options\` should have 1 to ${mostFieldOptions} texts`)
        }
        options = texts.map((text) =>
          typeof text === 'string' && oneLine(text)
            ? oneLine(shown(text))
            : wrong(`${where}: each of \`options\` should be a text`),
        )
      } else if (one.get('options') !== undefined) left.add('options')
      let value = one.get('value') ?? undefined
      if (value !== undefined) {
        const fail = (should: string) =>
          wrong(`${where}: \`value\` is ${kindOf(value)}, and should be ${should}`)
        if (type === 'yes or no') {
          if (typeof value !== 'boolean') fail('`true` or `false`')
        } else if (type === 'number') {
          if (typeof value !== 'number' || !(Math.abs(value) <= largest)) fail('a number')
        } else {
          if (typeof value !== 'string' && typeof value !== 'number') fail('a text')
          value = shown(String(value))
          if (type !== 'long text') value = oneLine(value as string)
          if (options && !options.includes(value as string)) {
            wrong(`${where}: \`value\` isn't one of its \`options\``)
          }
        }
      }
      return {
        label: oneLine(given ?? '') || shown(titleOf(name)),
        type,
        required: one.maybeFlag('required') ?? false,
        ...(hint !== undefined && { hint }),
        ...(options && { options }),
        ...(value !== undefined && { value: value as string | number | boolean }),
      }
    },
  )
  return { show: 'form' as const, label: oneLine(label), fields }
}

/** The names of the fields of a table, in the order in which they were written. */
function fieldNames(source: string): string[] {
  let names = new Set<string>()
  let top = ''
  walk(source, (what, depth, text) => {
    if (what !== 'name') return
    if (depth === 1) {
      top = text()
      // As `JSON.parse` does it, a second list takes the place of the first.
      if (top === 'rows') names = new Set()
    } else if (depth === 3 && top === 'rows') names.add(text())
  })
  return [...names]
}

function table(source: string, block: ReturnType<typeof part>, label: string, left: Set<string>) {
  block.only(...namesOf('table'))
  const rows = entries(block.need('rows'), 'rows', 'row', kinds.table.most)
  rows.forEach((row, index) => {
    for (const [name, value] of Object.entries(row)) {
      const isOne = value === null || ['string', 'number', 'boolean'].includes(typeof value)
      if (!isOne) {
        wrong(
          `row ${index + 1}: ${quoted(name)} is ${kindOf(value)}, and a field of a table is one value`,
        )
      }
      if (typeof value === 'number' && !Number.isFinite(value)) {
        wrong(`row ${index + 1}: ${quoted(name)} is too large a number`)
      }
    }
  })

  const given = block.get('columns')
  let columns: (Omit<Column, 'field'> & { name: string })[]
  if (given === undefined) {
    columns = fieldNames(source).map((name) => ({ name }))
    if (columns.length === 0) wrong('its rows have no fields')
  } else {
    if (!Array.isArray(given)) wrong(`\`columns\` is ${kindOf(given)}, and should be a list`)
    const list = given as unknown[]
    if (list.length === 0) wrong('`columns` has nothing in it')
    columns = list.map((one, index) => {
      if (typeof one === 'string') return { name: one }
      const where = `column ${index + 1}`
      if (!isObject(one)) wrong(`${where} is ${kindOf(one)}, and should be a text or an object`)
      const column = part(one as Fields, where, left)
      column.only(...bare(kinds.table.column))
      const name = column.need('field')
      if (typeof name !== 'string')
        wrong(`${where}: \`field\` is ${kindOf(name)}, and should be a text`)
      const title = column.maybeWords('title')
      const state = column.maybeFlag('state')
      return {
        name: name as string,
        ...column.written(),
        ...(title !== undefined && { title }),
        ...(state && { state }),
      }
    })
  }
  if (columns.length > mostColumns) {
    wrong(`it has ${columns.length} columns, and a table has at most ${mostColumns}`)
  }

  // The block gets names of Flab's own, so no written name is a path or means anything to it.
  const keys = columns.map((_, index) => `c${index}`)
  const made = rows.map((row) =>
    Object.fromEntries(
      columns.map(({ name }, index) => {
        const value = has(row, name) ? row[name] : undefined
        return [keys[index] as string, typeof value === 'string' ? shown(value) : value]
      }),
    ),
  )
  let sort: string | undefined
  const sorted = block.get('sort')
  if (sorted !== undefined) {
    if (typeof sorted !== 'string') wrong(`\`sort\` is ${kindOf(sorted)}, and should be a text`)
    const text = sorted as string
    const down = !columns.some(({ name }) => name === text) && text.startsWith('-')
    const at = columns.findIndex(({ name }) => name === (down ? text.slice(1) : text))
    if (at < 0) wrong(`\`sort\` names ${quoted(down ? text.slice(1) : text)}, which isn't a column`)
    sort = `${down ? '-' : ''}${keys[at]}`
  }
  return {
    show: 'table' as const,
    label,
    rows: made,
    columns: columns.map(({ name, title, ...column }, index) => ({
      ...column,
      field: keys[index] as string,
      // A dot is part of the name here, and not a path.
      title: title ?? shown(name.includes('.') ? name : titleOf(name)),
    })),
    ...(sort && { sort }),
  }
}

/** A block has at most this many conditions, and as many values for one of them. */
const mostConditions = 8
const mostValues = 20
const mostText = 200

/** The part of a block that says what to ask. A name that isn't known is a mistake here. */
function askedFor(value: unknown, kind: LiveKind): LiveBlock['query'] {
  if (!isObject(value)) wrong(`\`query\` is ${kindOf(value)}, and should be an object`)
  const data = value as Fields
  const names = ['from', 'where', 'since', 'group', 'measure', 'sort', 'limit']
  // Left out, a condition would make it say more than was meant.
  for (const name of Object.keys(data)) {
    if (!names.includes(name)) wrong(`\`query\` has ${quoted(name)}, which isn't a part of a query`)
  }
  const get = (name: string) => (has(data, name) ? data[name] : undefined)
  const from = get('from')
  if (typeof from !== 'string' || !Object.hasOwn(askable, from)) {
    const all = Object.keys(askable).map((one) => `\`${one}\``)
    wrong(`\`query\`: \`from\` should be ${all.slice(0, -1).join(', ')} or ${all.at(-1)}`)
  }
  const source = askable[from as Askable]
  const fields: Record<string, Holds> = source.fields
  const field = (name: unknown, where: string): string => {
    if (typeof name !== 'string') return wrong(`${where} is ${kindOf(name)}, and should be a field`)
    if (!Object.hasOwn(fields, name))
      wrong(`${where}: ${source.many} have no field ${quoted(name)}`)
    return name
  }
  const text = (one: unknown, where: string): string => {
    const is = typeof one
    if (is !== 'string' && is !== 'number' && is !== 'boolean') {
      return wrong(`${where} is ${kindOf(one)}, and should be a value or a list of them`)
    }
    if (String(one).length > mostText) wrong(`${where} is too long`)
    return String(one)
  }
  const span = (one: unknown, where: string): string => {
    if (typeof one === 'string' && /^[1-9]\d{0,3}[hdw]$/.test(one)) return one
    return wrong(`${where} should be hours, days or weeks, such as \`24h\`, \`7d\` or \`4w\``)
  }

  const query: Query = { from: from as string }
  const where = get('where')
  if (where !== undefined) {
    if (!isObject(where)) wrong(`\`query\`: \`where\` is ${kindOf(where)}, and should be an object`)
    const all = Object.entries(where as Fields)
    if (all.length > mostConditions) wrong(`\`query\`: at most ${mostConditions} conditions`)
    query.where = Object.fromEntries(
      all.map(([name, wanted]) => {
        const at = `\`query\`: \`where\``
        field(name, at)
        if (isObject(wanted)) {
          if (fields[name] !== 'time') wrong(`${at}: only a time can be older than something`)
          const older = has(wanted, 'older_than') ? wanted.older_than : undefined
          return [name, { older_than: span(older, `${at}: \`older_than\``) }]
        }
        const list = Array.isArray(wanted) ? wanted : [wanted]
        if (list.length === 0 || list.length > mostValues) {
          wrong(`${at}: ${quoted(name)} should have 1 to ${mostValues} values`)
        }
        return [name, list.map((one) => text(one, `${at}: ${quoted(name)}`))]
      }),
    ) as Where
  }
  const since = get('since')
  if (since !== undefined) {
    if (!source.since) wrong(`\`query\`: ${source.many} have no time for \`since\``)
    query.since = span(since, '`query`: `since`')
  }
  const group = get('group')
  if (isObject(group)) {
    const [one, ...more] = Object.entries(group)
    const step = one?.[1]
    if (!one || more.length || (step !== 'day' && step !== 'week')) {
      wrong('`query`: `group` by time is one field with `day` or `week`')
    }
    const name = field((one as [string, unknown])[0], '`query`: `group`')
    if (fields[name] !== 'time') wrong(`\`query\`: \`group\`: ${quoted(name)} isn't a time`)
    query.group = { [name]: step as 'day' | 'week' }
  } else if (group !== undefined) query.group = field(group, '`query`: `group`')
  const measure = get('measure')
  if (measure === 'count') query.measure = measure
  else if (measure !== undefined) {
    const [one, ...more] = isObject(measure) ? Object.entries(measure) : []
    const how = one?.[0]
    if (!one || more.length || !['sum', 'average', 'min', 'max'].includes(how as string)) {
      wrong('`query`: `measure` is `count`, or one of `sum`, `average`, `min` and `max` of a field')
    }
    const name = field(one?.[1], '`query`: `measure`')
    if (fields[name] === 'text' || fields[name] === 'time') {
      wrong(`\`query\`: \`measure\`: ${quoted(name)} isn't a number`)
    }
    query.measure = { [how as string]: name } as Measure
  }
  const results = resultsOf(query)
  const sort = get('sort')
  if (sort !== undefined) {
    if (typeof sort !== 'string')
      wrong(`\`query\`: \`sort\` is ${kindOf(sort)}, and should be a text`)
    const name = (sort as string).replace(/^-/, '')
    if (!(results ?? Object.keys(fields)).includes(name)) {
      wrong(`\`query\`: \`sort\`: it has no ${quoted(name)} to sort by`)
    }
    query.sort = sort as string
  }
  const most = liveKinds[kind]
  const limit = get('limit')
  if (limit !== undefined) {
    if (!Number.isInteger(limit) || (limit as number) < 1) {
      wrong('`query`: `limit` should be a whole number from 1')
    }
    query.limit = Math.min(limit as number, most)
  } else if (most < 100) query.limit = most

  if (kind === 'line' && typeof query.group !== 'object') {
    wrong('a `line` needs a `group` by day or week, such as `{ "started": "day" }`')
  }
  if ((kind === 'bars' || kind === 'numbers') && !results) {
    wrong(`\`${kind}\` needs a \`group\` or a \`measure\``)
  }
  return query as LiveBlock['query']
}

/** The names that the rows of an answer have if it groups or measures. Else they are the things. */
export function resultsOf({ group, measure }: Query): string[] | undefined {
  if (group === undefined && measure === undefined) return
  const by = typeof group === 'object' ? Object.keys(group)[0] : group
  const value = !measure || measure === 'count' ? 'count' : Object.values(measure)[0]
  return [...(by === undefined ? [] : [by]), value as string]
}

function live(
  block: ReturnType<typeof part>,
  show: LiveKind,
  label: string,
  left: Set<string>,
): LiveBlock {
  const ofKind = {
    table: ['columns'],
    bars: ['limit', 'format', 'currency'],
    line: ['limit', 'format', 'currency'],
    numbers: ['better', 'format', 'currency'],
  }
  block.only('show', 'label', 'query', ...ofKind[show])
  if (block.get('rows') !== undefined) wrong('it has both `query` and `rows`')
  const query = askedFor(block.get('query'), show)
  const made: LiveBlock = { show, label, query }
  if (show === 'table') {
    const given = block.get('columns')
    if (given === undefined) return made
    if (!Array.isArray(given) || given.length === 0 || given.length > mostColumns) {
      wrong(`\`columns\` should be a list of 1 to ${mostColumns}`)
    }
    const known = resultsOf(query) ?? Object.keys(askable[query.from].fields)
    made.columns = (given as unknown[]).map((one, index): LiveColumn => {
      const where = `column ${index + 1}`
      if (typeof one !== 'string' && !isObject(one)) {
        wrong(`${where} is ${kindOf(one)}, and should be a text or an object`)
      }
      const column = typeof one === 'string' ? undefined : part(one as Fields, where, left)
      column?.only(...bare(kinds.table.column))
      const name = column ? column.need('field') : one
      if (typeof name !== 'string' || !known.includes(name)) {
        wrong(`${where}: the rows have no ${quoted(String(name))}`)
      }
      const title = column?.maybeWords('title')
      const state = column?.maybeFlag('state')
      return {
        field: name as string,
        ...column?.written(),
        ...(title !== undefined && { title }),
        ...(state !== undefined && { state }),
      }
    })
    return made
  }
  Object.assign(made, block.written())
  if (show === 'numbers') {
    const better = block.maybeOne<'lower' | 'higher'>('better', betters)
    if (better) made.better = better
  } else {
    const limit = block.maybeNumber('limit')
    if (limit !== undefined) made.limit = limit
  }
  return made
}

function drawable(source: string, data: Fields, left: Set<string>): Drawable | LiveBlock {
  const block = part(data, '', left)
  const show = block.need('show')
  if (typeof show !== 'string') wrong(`\`show\` is ${kindOf(show)}, and should be a text`)
  if (!Object.hasOwn(kinds, show as string)) {
    throw new Mistake(`This Flab can't draw ${quoted(show as string)}.`)
  }
  const label = block.words('label')
  if (!label.trim()) wrong('`label` is empty')
  if (has(data, 'query') && Object.hasOwn(liveKinds, show as string)) {
    return live(block, show as LiveKind, label, left)
  }
  const rows = (kind: Kind) => entries(block.need('rows'), 'rows', 'row', kinds[kind].most)
  const row = (entry: Fields, index: number) => part(entry, `row ${index + 1}`, left)

  switch (show as Kind) {
    case 'table':
      return table(source, block, label, left)
    case 'plan':
      return plan(block, label, left)
    case 'choice':
      return choice(block, label, left)
    case 'form':
      return form(block, label, left)
    case 'bars':
    case 'line': {
      const kind = show as 'bars' | 'line'
      block.only(...namesOf(kind))
      const limit = block.maybeNumber('limit')
      const common = { label, ...block.written(), ...(limit !== undefined && { limit }) }
      if (kind === 'bars') {
        return {
          ...common,
          show: kind,
          rows: rows(kind).map((entry, index) => {
            const one = row(entry, index)
            one.only(...bare(kinds.bars.entry))
            const group = one.maybeWords('group')
            const note = one.maybeWords('note')
            return {
              name: one.words('name'),
              value: one.value('value'),
              ...(group !== undefined && { group }),
              ...(note !== undefined && { note }),
            }
          }),
        }
      }
      return {
        ...common,
        show: kind,
        rows: rows(kind).map((entry, index) => {
          const one = row(entry, index)
          one.only(...bare(kinds.line.entry))
          const group = one.maybeWords('group')
          return {
            time: one.time('time'),
            value: one.value('value'),
            ...(group !== undefined && { group }),
          }
        }),
      }
    }
    case 'numbers':
      block.only(...namesOf('numbers'))
      return {
        show: 'numbers',
        label,
        rows: rows('numbers').map((entry, index) => {
          const one = row(entry, index)
          one.only(...bare(kinds.numbers.entry))
          const name = one.words('name')
          const value = one.value('value')
          const before = one.maybeValue('before')
          const better = one.maybeOne<'lower' | 'higher'>('better', betters)
          const note = one.maybeWords('note')
          return {
            name,
            value,
            ...one.written(),
            ...(before !== undefined && { before }),
            ...(better && { better }),
            ...(note !== undefined && { note }),
          }
        }),
      }
    case 'timeline':
      block.only(...namesOf('timeline'))
      return {
        show: 'timeline',
        label,
        rows: rows('timeline').map((entry, index) => {
          const one = row(entry, index)
          one.only(...bare(kinds.timeline.entry))
          const title = one.words('title')
          const start = one.time('start')
          const end = one.maybeEnd('end')
          const state = one.maybeWords('state')
          return {
            title,
            start,
            ...(end !== undefined && { end }),
            ...(state !== undefined && { state }),
          }
        }),
      }
  }
}

/** Where something is, for a person: the line and the column. */
function place(source: string, at: number) {
  const before = source.slice(0, at).split('\n')
  return `line ${before.length}, column ${(before.at(-1) as string).length + 1}`
}

/** Reads a whole block. */
export function readBlock(source: string): Reading {
  try {
    if (source.length > mostBytes || new TextEncoder().encode(source).length > mostBytes) {
      wrong(`it is larger than ${mostBytes / 1_024} KB`)
    }
    if (!source.trim()) wrong('it is empty')
    let data: unknown
    try {
      data = JSON.parse(source)
    } catch {
      const at = walk(source)
      wrong(`it isn't JSON${at === undefined ? '' : `, at ${place(source, at)}`}`)
    }
    if (!isObject(data)) wrong(`it is ${kindOf(data)}, and should be one object`)
    const left = new Set<string>()
    const block = drawable(source, data as Fields, left)
    const names = [...left].map(quoted)
    return 'query' in block ? { live: block, left: names } : { block, left: names }
  } catch (error) {
    if (error instanceof Mistake) return { why: error.message }
    throw error
  }
}

/** What Flab says about the names that it left out. */
export function leftOut(left: string[]) {
  const named = left.length > 5 ? left.slice(0, 4) : left
  const rest = left.length - named.length
  const all = rest
    ? `${named.join(', ')} and ${rest} more`
    : named.length > 1
      ? `${named.slice(0, -1).join(', ')} and ${named.at(-1)}`
      : named[0]
  return `Flab doesn't know ${all}, and left ${left.length > 1 ? 'them' : 'it'} out.`
}

/** What can be said of a block that is still arriving: its heading, and how far it got. */
export function outline(source: string) {
  let label: string | undefined
  let name = ''
  walk(source.slice(0, mostBytes), (what, depth, text) => {
    if (depth !== 1) return
    if (what === 'name') name = text()
    else if (name === 'label') label = shown(text())
  })
  // Only lines that are whole.
  const lines = source.split('\n').length - 1
  return { label: label && label.length > 80 ? `${label.slice(0, 80)}…` : label, lines }
}

export interface Code {
  source: string
  /** Its fence is closed. */
  isWhole: boolean
  /** Which block of the answer it is, from 0. */
  index: number
}

/** What to show for a block, while the answer goes on (`arriving`) or once it ended. */
export function readCode(
  { source, isWhole, index }: Code,
  arriving: boolean,
): Reading | { drawing: ReturnType<typeof outline> } {
  if (!isWhole && arriving) return { drawing: outline(source) }
  if (!isWhole) return { why: 'It ended before it was complete.' }
  if (index >= mostBlocks) {
    return {
      why: `This couldn't be drawn: an answer can have ${mostBlocks} blocks, and this is one more.`,
    }
  }
  return readBlock(source)
}
