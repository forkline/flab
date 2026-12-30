/**
 * Shows a panel: a tool that is only a query and a block. Flab makes this call from the `query` and
 * `show` in `extension.yaml`. See `docs/decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields`.
 */
import { bars } from './blocks/bars.ts'
import type { Block, BlockOptions } from './blocks/block.ts'
import { board, type ColumnRule } from './blocks/board.ts'
import { addStyle, make, setText } from './blocks/dom.ts'
import { type Format, fieldOf, format, unknown } from './blocks/format.ts'
import { line } from './blocks/line.ts'
import { list } from './blocks/list.ts'
import { titleOf } from './blocks/names.ts'
import { number } from './blocks/number.ts'
import { type Column, table } from './blocks/table.ts'
import type { Tones } from './blocks/tone.ts'
import { checkedHere, isPullRequest } from './checked.ts'
import { connect, type Flab, type View } from './index.ts'
import { madeBy } from './made-by.ts'
import type { Ref } from './model.ts'
import {
  answer as answerHere,
  isOlder,
  type Older,
  periodOf,
  type Query,
  type QueryAnswer,
  type QueryRow,
  readQuery,
  rowsIn,
} from './query.ts'
import { visibly } from './visibly.ts'

/** What `extension.yaml` says, with the same words. */
export interface PanelDefinition {
  title: string
  /** Each with its kind. In `where`, `{name}` stands for the id of what the input points at. */
  inputs?: Record<string, string>
  selects?: Record<string, string>
  query: Query
  show: Partial<Record<ShowName, ShowOptions>>
  /** The values that the command in `from` needs. Each is an input with that name. */
  values?: readonly string[]
  /** What can be set, by name. In `where` and `since`, `{name}` stands for the value. */
  settings?: Record<string, { title: string; optional?: boolean; choices?: readonly string[] }>
}

type ShowName = 'bars' | 'line' | 'table' | 'list' | 'board' | 'number'

export interface ShowOptions extends Format, Tones {
  limit?: number
  /** Those of a table, or of a board the field that makes its columns, or lines of your own. */
  columns?: readonly Column[] | readonly ColumnRule[] | string
  /** The columns of a board that are always there. */
  order?: readonly string[]
  title?: string
  /** A field, or several. */
  note?: string | readonly NotePart[]
  state?: string
  /** For what a command prints: the field with the id of what a row stands for. */
  id?: string
  empty?: string
}

interface NotePart {
  field: string
  format?: Format['format']
}

const tableColumns = ({ columns }: ShowOptions) =>
  typeof columns === 'object' && columns.every((column) => !isRule(column))
    ? (columns as readonly Column[])
    : []
const rulesOf = ({ columns }: ShowOptions) =>
  typeof columns === 'object' ? columns.filter(isRule) : []
/** A column of a table can be only a field, and a line of a board has no `field` but a title. */
const isRule = (column: Column | ColumnRule): column is ColumnRule =>
  typeof column === 'object' && !('field' in column)
/** Who made a pull request is written with how Flab knows it, also as the only field. */
const partsOf = ({ note }: ShowOptions): readonly NotePart[] => {
  if (typeof note === 'object') return note
  return note === 'made_by' ? [{ field: note }] : []
}

/** The one field of a note that isn't a list. */
const noteOf = ({ note, format }: ShowOptions): NotePart[] => [
  { field: typeof note === 'string' ? note : 'note', format },
]

/** A row as the blocks get it. What a field holds stays apart from what this adds. */
interface Shown {
  data: Record<string, unknown>
  key?: string
  ref?: Ref
  name?: unknown
  value?: unknown
  note?: string
  /** How many had no known value. */
  unknown?: number
  /** A ticket that no work item is known to be made from. */
  makes?: boolean
  /** An open pull request that Flab can fetch, so that the person can check it here. */
  checkable?: boolean
  /** What a block shows for the field `made_by`. */
  madeBy?: string
}

interface Screen {
  block: Pick<Block<never, BlockOptions>, 'loading' | 'fail' | 'change'>
  /** Gives a board other lines for its columns. */
  rules?(rules: readonly ColumnRule[]): void
  show(rows: Shown[]): void
  select(key: string | null): void
}

/** What a command printed, or why there is nothing. */
interface Printed {
  key: string
  at: number
  rows?: QueryRow[]
  why?: [what: string, todo: string]
}

export async function panel(definition: PanelDefinition) {
  const { query, inputs = {}, selects = {}, values = [] } = definition
  const [kindOfBlock, options = {}] = Object.entries(definition.show)[0] as [ShowName, ShowOptions]
  const isKept = query.from.includes('/')
  const flab = (await connect()) as Flab<{
    inputs: Record<string, string>
    selects: Record<string, string>
  }>

  addStyle(style)
  const place = make('div', 'flab-panel-place')
  const foot = make('div', 'flab-panel-foot flab-small flab-quiet')
  const notes = make('span')
  const again = make('button', 'flab-panel-again', 'Run again')
  again.type = 'button'
  again.hidden = isKept
  foot.append(notes, again)
  document.body.append(place, foot)

  const [selection] = Object.keys(selects)
  const screen = makeScreen(
    place,
    definition,
    kindOfBlock,
    options,
    (row) => {
      if (selection) void flab.select(selection, row.ref ?? null)
    },
    query.from === 'flab/ticket' && !readQuery(query).hasResults
      ? { work: makeWork, check: checkHere }
      : undefined,
  )

  /** Flab opens its own form, which says whose code it is. Nothing runs from here. */
  async function checkHere({ ref }: Shown) {
    if (!ref) return
    try {
      const answer = await flab.request('flab/branch.check', ref)
      if (answer.result === 'done' || answer.result === 'declined') return
      say([sentence(answer.reason ?? 'Flab didn’t answer')])
    } catch (error) {
      say([sentence(messageOf(error))])
    }
  }

  /** Flab says on its own page what was made, or shows all of the text first where it has to ask. */
  async function makeWork({ ref, data }: Shown) {
    if (!ref) return
    try {
      const { text: body = '', text_is_cut } = await readLatest(ref)
      const { title, url } = data as { title: string; url?: string }
      const more = text_is_cut ? `\n\nThere is more of this text in the ticket: ${url}` : ''
      const text = `${title}\n\n${body}${more}`.trim()
      const answer = await flab.request('flab/work.create', ref, { text, ...(url && { url }) })
      if (answer.result === 'done' || answer.result === 'declined') return
      say([sentence(answer.reason ?? 'Flab didn’t answer. Look at your work before you try again')])
    } catch (error) {
      say([sentence(messageOf(error))])
    }
  }

  /** News end a view and what it still reads. Then the next one reads it. */
  async function readLatest(ref: Ref): Promise<{ text?: string; text_is_cut?: boolean }> {
    for (;;) {
      const now = view as View
      try {
        return (await now.read(ref)) as { text?: string; text_is_cut?: boolean }
      } catch (error) {
        if (view === now) throw error
      }
    }
  }

  const refs = new Map<string, Ref | null>()
  let view: View | undefined
  /** Only the latest look may draw. */
  let looks = 0
  let printed: Printed | undefined
  let running: { key: string; end: AbortController } | undefined
  /** The query with the settings in it, as it was asked last. */
  let asked = withSince(query)
  let period = periodOf(asked)
  /** The lines of the board that it has, as text. */
  let ruled = JSON.stringify(rulesOf(options))
  /** Rows are on the screen, maybe older ones below a message. */
  let isShowing = false
  let empty = options.empty
  const ages = [options, ...tableColumns(options), ...partsOf(options)].some(
    (one) => typeof one === 'object' && 'format' in one && one.format === 'age',
  )
  /** Then a card can change its column only because time passes. */
  const aging = rulesOf(options).some(({ where }) => Object.values(where ?? {}).some(isOlder))
  /** What is on the screen and nothing is wrong with, to write its ages again. */
  let drawn: QueryAnswer | undefined

  function withSince(query: Query): Query {
    const name = placeholder(query.since)
    return name === undefined ? query : { ...query, since: flab.settings[name] ?? '' }
  }

  /** What each line of a board asks, with the settings in it. */
  function setRules() {
    const rules = rulesOf(options).map((rule) => ({
      ...rule,
      where: fillWhere(rule.where ?? {}, {}, refs, flab.settings).where,
    }))
    const text = JSON.stringify(rules)
    if (text === ruled) return
    screen.rules?.(rules)
    ruled = text
  }

  /** Only if it's different, because every change of an option draws the block again. */
  function setEmpty(words: string | undefined) {
    if (words !== empty) screen.block.change({ empty: words })
    empty = words
  }

  function setLoading() {
    isShowing = false
    drawn = undefined
    screen.block.loading()
    say([])
  }

  function say(words: string[]) {
    setText(notes, visibly(words.join(' ')))
    foot.hidden = words.length === 0 && again.hidden
  }

  /** Shows why there is nothing yet, without making it look like a mistake. */
  function wait(kind: string) {
    isShowing = false
    drawn = undefined
    setEmpty(`Select a ${thingOf(kind)}.`)
    screen.show([])
    say([])
    again.hidden = true
  }

  /** It can't ask before somebody says this. */
  function waitForSetting(title: string) {
    isShowing = false
    drawn = undefined
    setEmpty(`Set “${visibly(title)}” under Settings.`)
    screen.show([])
    say([])
    again.hidden = true
  }

  function fail(what: string, todo: string, retry?: () => void) {
    drawn = undefined
    screen.block.fail(visibly(sentence(what)), visibly(todo), retry)
    // What it says about older rows is still true.
    if (!isShowing) say([])
  }

  function draw(answer: QueryAnswer) {
    isShowing = true
    drawn = answer
    setEmpty(options.empty)
    setRules()
    screen.show(shownRows(definition, options, answer))
    const words = notesFor(definition, options, kindOfBlock, answer)
    if (printed) words.push(`As of ${format(printed.at, { format: 'time' })}.`)
    say(words)
  }

  function look(isUpdate: boolean) {
    const mine = ++looks
    const wanted = fill(query, inputs, refs, flab.settings, definition.settings)
    if ('kind' in wanted) return wait(wanted.kind)
    if ('setting' in wanted) return waitForSetting(wanted.setting)
    asked = wanted.query
    period = periodOf(asked)
    if (!isKept) return lookAtCommand(wanted.query)
    if (!isUpdate) setLoading()
    view?.query(wanted.query).then(
      (answer) => mine === looks && draw(answer),
      (error) => mine === looks && fail(messageOf(error), '', () => look(false)),
    )
  }

  /** Filters what the command printed last. It only runs again if it would get other values. */
  function lookAtCommand(filled: Query) {
    const given: Record<string, string> = {}
    for (const name of values) {
      const ref = refs.get(name)
      if (!ref) {
        stop()
        printed = undefined
        return wait(inputs[name] ?? name)
      }
      given[name] = ref.id
    }
    again.hidden = false
    const key = JSON.stringify(given)
    if (running?.key === key) return
    if (printed?.key !== key) {
      printed = undefined
      return void run(key, given)
    }
    if (!printed.rows) return fail(...(printed.why as [string, string]))
    try {
      const moment = { now: Date.now(), timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone }
      draw(answerHere(filled, printed.rows, moment))
    } catch (error) {
      fail(messageOf(error), '')
    }
  }

  function stop() {
    running?.end.abort()
    running = undefined
    setBusy(false)
  }

  async function run(key: string, given: Record<string, string>) {
    stop()
    const mine = { key, end: new AbortController() }
    running = mine
    if (!printed) setLoading()
    setBusy(true)
    let next: Printed
    try {
      const result = await flab.run(query.from, given, { signal: mine.end.signal })
      const at = (result.result === 'done' && result.at) || Date.now()
      next = { key, at, ...readResult(result) }
    } catch (error) {
      next = { key, at: Date.now(), why: [messageOf(error), ''] }
    }
    // Another one started meanwhile, or nobody wants this any more.
    if (running !== mine) return
    running = undefined
    printed = next
    setBusy(false)
    look(true)
  }

  /** Stays where the keyboard is, so it's never really disabled. */
  function setBusy(busy: boolean) {
    setText(again, busy ? 'Running…' : 'Run again')
    if (busy) again.setAttribute('aria-disabled', 'true')
    else again.removeAttribute('aria-disabled')
  }

  again.onclick = () => {
    if (running) return
    const given = Object.fromEntries(values.map((name) => [name, refs.get(name)?.id ?? '']))
    void run(JSON.stringify(given), given)
  }

  if (selection) flab.onSelected(selection, (ref) => screen.select(keyOf(ref) ?? null))
  const names = Object.keys(inputs)
  const isReady = () => view !== undefined && refs.size === names.length
  flab.onSettings(() => {
    if (isReady()) look(true)
  })
  for (const name of names) {
    flab.watch(name, (ref) => {
      refs.set(name, ref)
      if (isReady()) look(false)
    })
  }
  // Everything is read with this one, which stays the same whatever is selected.
  flab.watch((_, now) => {
    view = now
    if (isReady()) look(now.isUpdate)
  })
  // Midnight changes what `7d` means, and nothing else says so.
  setInterval(() => {
    if (isReady() && period !== periodOf(asked)) look(true)
    // Time passes without anything else changing. Nobody is asked again for that.
    else if ((ages || aging) && drawn) screen.show(shownRows(definition, options, drawn))
  }, 20_000)
}

type Wanted = string | number | boolean

/** The name in `{name}`. */
const placeholder = (value: unknown) =>
  typeof value === 'string' ? /^\{([\w-]+)\}$/.exec(value)?.[1] : undefined

type Where = [field: string, wanted: Wanted[] | Older]

/**
 * Puts the ids of the inputs and the values of the settings into a `where`. A condition without a
 * value is left out. With `kind`, something of it has to be selected first.
 */
function fillWhere(
  conditions: Record<string, unknown>,
  inputs: Record<string, string>,
  refs: ReadonlyMap<string, Ref | null>,
  settings: Readonly<Record<string, string>>,
  declared: PanelDefinition['settings'] = {},
): { where: Record<string, Wanted[] | Older>; kind?: string; setting?: string } {
  const where: Where[] = []
  for (const [field, wanted] of Object.entries(conditions)) {
    if (isOlder(wanted as Wanted[] | Older)) {
      where.push([field, wanted as Older])
      continue
    }
    const filled: Wanted[] = []
    let isAll = false
    for (const value of [wanted].flat() as Wanted[]) {
      const name = placeholder(value)
      const kind = name && Object.hasOwn(inputs, name) ? inputs[name] : undefined
      if (name !== undefined && kind !== undefined) {
        const ref = refs.get(name)
        if (ref) filled.push(ref.id)
        // As everywhere in Flab, no product means all of them, and no repository does too.
        else if (kind === 'flab/product' || kind === 'flab/repository') isAll = true
        else return { where: {}, kind }
      } else if (name !== undefined && Object.hasOwn(settings, name)) {
        const set = settings[name] ?? ''
        const needed = declared[name]
        if (set) filled.push(set)
        else if (needed && !needed.optional && !needed.choices?.length)
          return { where: {}, setting: needed.title }
      } else filled.push(value)
    }
    // An empty list only if the file wrote one.
    if (!isAll && (filled.length > 0 || [wanted].flat().length === 0)) where.push([field, filled])
  }
  // A field can be called `__proto__`, so nothing is assigned.
  return { where: Object.fromEntries(where) }
}

/** The query with the ids and values in it, or what it waits for. */
function fill(
  query: Query,
  inputs: Record<string, string>,
  refs: ReadonlyMap<string, Ref | null>,
  settings: Readonly<Record<string, string>>,
  declared: PanelDefinition['settings'],
): { query: Query } | { kind: string } | { setting: string } {
  const { where, kind, setting } = fillWhere(query.where ?? {}, inputs, refs, settings, declared)
  if (kind !== undefined) return { kind }
  if (setting !== undefined) return { setting }
  const since = placeholder(query.since)
  const filled = since === undefined ? query.since : settings[since]
  return { query: { ...query, where, since: filled || undefined } }
}

type Result = Awaited<ReturnType<View['run']>>

function readResult(result: Result): Pick<Printed, 'rows' | 'why'> {
  if (result.result === 'done') {
    try {
      return { rows: rowsIn(result.output) }
    } catch (error) {
      return { why: [messageOf(error), 'Change the command so that it prints a list as JSON.'] }
    }
  }
  const { reason } = result
  const said = (result.result === 'failed' && result.errors.trim().split('\n').at(-1)) || ''
  // Often the reason has it already.
  return { why: [reason, reason.includes(said) ? '' : said.slice(0, 300)] }
}

const nouns: Record<string, [one: string, more: string]> = {
  'flab/run': ['run', 'runs'],
  'flab/conversation': ['conversation', 'conversations'],
  'flab/work': ['work item', 'work items'],
  'flab/product': ['product', 'products'],
  'flab/ticket': ['ticket', 'tickets'],
}
/** Two trackers can have a ticket with the same id. */
const keyOf = (ref: Ref | null | undefined) =>
  !ref || ref.connection === 'local' ? ref?.id : `${ref.connection} ${ref.id}`

const thingOf = (kind: string) =>
  nouns[kind]?.[0] ?? titleOf(kind.split('/').at(-1) ?? kind).toLowerCase()

/** Such as `2 runs with unknown cost`. */
function howUnknown({ query }: PanelDefinition, count = 0) {
  if (!count) return ''
  const { value } = readQuery(query)
  const noun = nouns[query.from]?.[count === 1 ? 0 : 1]
  return `${count}${noun ? ` ${noun}` : ''} with unknown ${visibly(titleOf(value).toLowerCase())}`
}

function shownRows(
  definition: PanelDefinition,
  options: ShowOptions,
  { rows }: QueryAnswer,
): Shown[] {
  const { query, selects = {} } = definition
  const { hasResults, by, value } = readQuery(query)
  const [kind] = Object.values(selects)
  return rows.map((row) => {
    const { data } = row
    let { ref } = row
    if (!ref && options.id !== undefined && kind) {
      const id = fieldOf(data, options.id)
      if (typeof id === 'string' || typeof id === 'number') {
        ref = { connection: 'local', kind, id: String(id) }
      }
    }
    if (!hasResults) {
      // Only who reads work items knows this. Flab says it otherwise, when the button is pressed.
      const makes = data.work === undefined
      const isTicket = query.from === 'flab/ticket'
      const checkable = isTicket && isPullRequest(data)
      const parts = partsOf(options)
      const written = parts.length || !isTicket ? parts : noteOf(options)
      const made = madeBy(data) || undefined
      const shown = { data, ref, key: keyOf(ref), makes, checkable, madeBy: made }
      if (written.length === 0) return shown
      // What isn't known is left out, so that the line doesn't say so again and again.
      const words = written.map((part) => {
        if (part.field === 'made_by') return madeBy(data)
        const value = fieldOf(data, part.field)
        return value === undefined || value === null ? '' : format(value, { format: part.format })
      })
      // Only who reads work items gets the field.
      words.push(checkedHere[String(data.checked_here)] ?? '')
      return { ...shown, note: words.filter(Boolean).join(' · ') }
    }
    const group = by === undefined ? undefined : (data[by] ?? unknown)
    // A group has no `made_by_from`, so it says the name only as a claim.
    const name = by === 'made_by' ? madeBy({ made_by: group }) || group : group
    const missed = howUnknown(definition, row.unknown)
    return {
      data: by === undefined ? data : { ...data, [by]: name },
      ref,
      key: keyOf(ref) ?? (by === undefined ? undefined : JSON.stringify(data[by])),
      name,
      value: data[value],
      note: missed && (data[value] === null ? missed : `and ${missed}`),
      unknown: row.unknown ?? 0,
      madeBy: by === 'made_by' ? String(name) : undefined,
    }
  })
}

/** What has to be said besides the rows, so that nobody mistakes them for everything. */
function notesFor(
  { query }: PanelDefinition,
  options: ShowOptions,
  block: ShowName,
  { rows, more, missing }: QueryAnswer,
): string[] {
  const { hasResults, by } = readQuery(query)
  const notes: string[] = []
  if (more > 0) notes.push(`${more} more ${more === 1 ? "isn't" : "aren't"} shown.`)
  if (block === 'line' && by && rows.some(({ data }) => data[by] === null)) {
    notes.push("What has no known time isn't shown.")
  }
  const shown = [
    ...(typeof options.columns === 'string' ? [options.columns] : []),
    ...tableColumns(options).map((column) => (typeof column === 'string' ? column : column.field)),
    ...rulesOf(options).flatMap(({ where }) => Object.keys(where ?? {})),
    ...partsOf(options).map(({ field }) => field),
    ...[options.title, options.state, options.id],
    ...(typeof options.note === 'string' ? [options.note] : []),
  ]
  // Flab's own kinds have all fields that `flab check` accepts.
  const isFree = !query.from.startsWith('flab/') && !hasResults && rows.length > 0
  const lost = shown.filter(
    (field) => isFree && field && rows.every(({ data }) => fieldOf(data, field) === undefined),
  )
  for (const field of new Set([...missing, ...lost])) {
    notes.push(`Nothing here has a field “${field}”.`)
  }
  return notes
}

/** The block, with the names that its rows have here. */
function makeScreen(
  place: HTMLElement,
  definition: PanelDefinition,
  name: ShowName,
  options: ShowOptions,
  onSelect: (row: Shown) => void,
  onTicket: Record<'work' | 'check', (row: Shown) => Promise<void>> | undefined,
): Screen {
  const { title, query, selects = {} } = definition
  const { hasResults, by, value } = readQuery(query)
  const written: Format = { format: options.format, currency: options.currency }
  const shared: BlockOptions = { label: title, empty: options.empty }
  const selectable = Object.keys(selects).length > 0
  const rows = { id: 'key', onSelect: selectable ? onSelect : undefined }
  const held = (field: string) => `data.${field}`
  /** Where a block shows a field. A rule of a column asks for what the field holds. */
  const at = (field: string) => (field === 'made_by' ? 'madeBy' : held(field))
  const selecting = <T extends Shown>(
    block: Block<readonly T[], BlockOptions & { selected?: string | null }>,
  ) => ({
    block,
    show: (rows: Shown[]) => block.show(rows as T[]),
    select: (selected: string | null) => block.change({ selected }),
  })
  /** What a list and a board say in the same way. */
  const ofItem = () => ({
    title: at(options.title ?? 'title'),
    // Several fields are written into one text beforehand.
    // The line of a ticket is written here, so that it can end with what was checked.
    note: onTicket || partsOf(options).length > 0 ? 'note' : at(String(options.note ?? 'note')),
    noteFormat: onTicket || partsOf(options).length > 0 ? {} : written,
    ...(onTicket && {
      actions: [
        { name: 'work', title: 'Make a work item', when: 'makes', quiet: true },
        { name: 'check', title: 'Check it here', when: 'checkable', quiet: true },
      ],
      onAction: (name: string, row: Shown) => onTicket[name as 'work' | 'check'](row),
    }),
    tones: options.tones,
  })
  switch (name) {
    case 'bars': {
      const { limit } = options
      return selecting(
        bars<Shown>(place, {
          ...shared,
          ...written,
          ...rows,
          ...(limit !== undefined && { limit }),
          note: 'note',
        }),
      )
    }
    case 'board': {
      const { columns, order, state } = options
      const linesOf = (rules: readonly ColumnRule[]) =>
        rules.map(({ title, where }) => ({
          title,
          where: Object.fromEntries(
            Object.entries(where ?? {}).map(([field, value]) => [held(field), value]),
          ),
        }))
      const screen = selecting(
        board<Shown>(place, {
          ...shared,
          ...rows,
          ...ofItem(),
          columns:
            rulesOf(options).length > 0
              ? linesOf(rulesOf(options))
              : at(typeof columns === 'string' ? columns : 'state'),
          order,
          // Without one, the name of the column says it.
          state: state === undefined ? '' : at(state),
        }),
      )
      return {
        ...screen,
        rules: (next) =>
          (screen.block as Block<never, BlockOptions & { columns: unknown }>).change({
            columns: linesOf(next),
          }),
      }
    }
    case 'list': {
      if (!hasResults) {
        // What all rows say anyway, because the query asks for nothing else, isn't said.
        const states = [query.where?.state ?? []].flat()
        const isOne = states.length === 1 && !String(states[0]).startsWith('{')
        const state = options.state === undefined && isOne ? '' : at(options.state ?? 'state')
        return selecting(list<Shown>(place, { ...shared, ...rows, ...ofItem(), state }))
      }
      const { block, show, select } = selecting(
        list<Shown>(place, { ...shared, ...rows, title: 'name', note: 'note', state: 'state' }),
      )
      // The second line has the value and what isn't known of it.
      const inWords = (row: Shown): Shown => {
        const words = [format(row.value, written), row.note].filter(Boolean).join(', ')
        return by === undefined ? { ...row, name: words } : { ...row, note: words }
      }
      return { block, show: (rows) => show(rows.map(inWords)), select }
    }
    case 'table': {
      const all = tableColumns(options)
      const columns = all.map((column) => ({
        ...column,
        title: column.title ?? titleOf(column.field),
        field: at(column.field),
      }))
      const { block, show, select } = selecting(
        table<Shown>(place, { ...shared, ...rows, columns }),
      )
      const unknowns = {
        field: 'unknown',
        title: `Unknown ${visibly(titleOf(value).toLowerCase())}`,
      }
      return {
        block,
        show(rows) {
          const has = rows.some(({ unknown }) => unknown)
          ;(block as Block<readonly Shown[], { columns: readonly Column[] }>).change({
            columns: has ? [...columns, unknowns] : columns,
          })
          show(rows)
        },
        select,
      }
    }
    case 'line': {
      const block = line<Shown>(place, {
        ...shared,
        ...written,
        limit: options.limit,
        time: 'name',
      })
      const known = (rows: Shown[]) => rows.filter(({ name }) => name !== unknown)
      return {
        block,
        show: (rows) => block.show(known(rows).length ? known(rows) : undefined),
        select() {},
      }
    }
    case 'number': {
      const block = number(place, { ...shared, ...written, label: visibly(titleOf(value)) })
      return {
        block,
        show([row]) {
          if (!row) return block.show(undefined)
          const { value, note } = row as { value: number | null; note?: string }
          block.show({ value, note })
        },
        select() {},
      }
    }
  }
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error))

function sentence(text: string) {
  const full = text.charAt(0).toUpperCase() + text.slice(1)
  return /[.!?}`]$/.test(full) ? full : `${full}.`
}

const style = `
body { display: flex; flex-direction: column; overflow-x: hidden; }
.flab-panel-place { display: flex; flex: 0 1 auto; flex-direction: column; min-height: 0; }
.flab-panel-foot { display: flex; flex: none; flex-wrap: wrap; align-items: center; gap: 4px 20px; padding-top: 6px; }
.flab-panel-foot[hidden], .flab-panel-foot [hidden] { display: none; }
.flab-panel-foot span { flex: 0 1 auto; min-width: 0; max-width: var(--flab-reading-width, 70ch); overflow-wrap: anywhere; }
.flab-panel-again { flex: none; }
`
