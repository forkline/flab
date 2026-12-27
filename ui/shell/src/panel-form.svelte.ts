/** What the form for panels works with: the parts of one `extension.yaml`, and its preview. */
import type { CommandResult } from '@forkline/flab-tool'
import type { ActionValues } from '@forkline/flab-tool/protocol'
import { type QueryRow, readQuery, rowsIn } from '@forkline/flab-tool/query'
import { untrack } from 'svelte'
import { SvelteSet } from 'svelte/reactivity'
import type {
  Choices,
  CommandQuestion,
  Commands,
  Draft,
  Edits,
  LocalTool,
  Mistake,
  Part,
  Parts,
  Preview,
} from './api.ts'

/** How long nothing has to change before there is a new preview. */
const settled = 350
/** How long a command goes on without a preview that waits for it. */
const patience = 3_000

export type Path = readonly (string | number)[]
export const keyOf = (path: Path) => JSON.stringify(path.map(String))

export const isMap = (part: Part | undefined): part is Parts =>
  typeof part === 'object' && !Array.isArray(part)

/** A field that somebody can choose, with the values that it can have. */
export interface FieldOption {
  name: string
  isTime: boolean
  words: readonly string[]
}

/** The name of a folder for this title. */
export const folderFor = (title: string) =>
  title
    .normalize('NFD')
    .toLowerCase()
    .replace(/\p{M}/gu, '')
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 50)

/**
 * The lines that a board of one's own starts from, by the kind that it shows: few, and only those
 * that need no press besides. A kind without them starts from a line for each value of its field.
 */
export const startingLines: Readonly<Record<string, readonly Parts[]>> = {
  'flab/ticket': [
    { title: 'New', where: { answered: 'no' } },
    { title: 'Answer them', where: { last_from: 'outside' } },
    { title: 'Waits for them', where: { last_from: ['you', 'team'] } },
    { title: 'Not known' },
  ],
  'flab/run': [
    { title: 'Needs you', where: { state: 'waiting' } },
    { title: 'At work', where: { state: ['queued', 'running'] } },
    { title: 'Failed', where: { state: 'failed' } },
    { title: 'Everything else' },
  ],
}

/** The field that a person most likely means by a title, of those that a command printed. */
function titleAmong(fields: readonly FieldOption[]) {
  const usual = ['title', 'name', 'metadata.name', 'summary', 'id']
  const found = usual.find((name) => fields.some((field) => field.name === name))
  return found ?? fields.find(({ isTime }) => !isTime)?.name
}

const emptyPanel = (): Parts => ({
  kind: 'tool',
  title: '',
  query: { from: 'flab/run', group: 'state' },
  show: 'bars',
})

export class PanelForm {
  /** The name of the folder. Empty until there is one. */
  folder = $state('')
  draft = $state<Parts>({})
  /** Stands for the file that this started from. */
  base = $state<string | null>(null)
  /** The last answer. An older preview stays while there are mistakes. */
  preview = $state.raw<Preview>()
  tool = $state.raw<LocalTool>()
  /** Flab didn't answer, or couldn't build it. */
  problem = $state<string>()
  readonly choices: Choices
  readonly output: Outputs
  readonly isNew: boolean
  /** The fields on the page, so that each mistake is only at one of them. */
  #places = $state<string[]>([])
  /** The parts that somebody wrote something into. */
  readonly #written = new SvelteSet<string>()
  /** Save was pressed. */
  #tried = $state(false)
  #edits: Edits
  #timer: ReturnType<typeof setTimeout> | undefined
  #turn = 0

  constructor(edits: Edits, commands: Commands, choices: Choices, tool: string, file: Draft) {
    this.#edits = edits
    this.choices = choices
    this.output = new Outputs(commands)
    this.isNew = !file.there
    this.folder = tool
    this.base = file.base
    this.draft = file.draft ?? emptyPanel()
  }

  /** What is at this place now. */
  get(...path: Path): Part | undefined {
    let part: Part | undefined = this.draft
    for (const step of path) {
      if (part === undefined || typeof part === 'string') return undefined
      part = (part as Record<string | number, Part>)[step]
    }
    return part
  }

  text(...path: Path): string {
    const part = this.get(...path)
    return typeof part === 'string' ? part : ''
  }

  map(...path: Path): Parts {
    const part = this.get(...path)
    return isMap(part) ? part : {}
  }

  /** Without a value, the part goes away. So does a map that has nothing in it any more. */
  set(path: Path, value: Part | undefined) {
    const [first, ...rest] = path
    this.#written.add(keyOf(path))
    this.draft = change(this.draft, [first as string, ...rest], value) as Parts
    this.look()
  }

  /** Gives a part another name, and leaves it where it is. */
  rename(path: Path, from: string, to: string) {
    const entries = Object.entries(this.map(...path))
    if (!to || from === to || entries.some(([name]) => name === to)) return
    this.set(
      path,
      Object.fromEntries(entries.map(([name, part]) => [name === from ? to : name, part])),
    )
  }

  /** Also where `{name}` stands for it. */
  renameInput(from: string, to: string) {
    this.rename(['inputs'], from, to)
    if (this.get('inputs', from) !== undefined) return
    const replaced = (part: Part): Part =>
      typeof part === 'string'
        ? part.replaceAll(`{${from}}`, `{${to}}`)
        : Array.isArray(part)
          ? part.map(replaced)
          : Object.fromEntries(Object.entries(part).map(([name, one]) => [name, replaced(one)]))
    for (const path of [['commands'], ['query', 'where']]) {
      const part = this.get(...path)
      if (part !== undefined) this.set(path, replaced(part))
    }
  }

  /** Without it, nothing may ask for it any more. */
  forgetInput(name: string) {
    for (const [field, value] of Object.entries(this.map('query', 'where'))) {
      if (value === `{${name}}`) this.set(['query', 'where', field], undefined)
    }
  }

  /** Flab knows which field of its own kinds has a thing of this kind. */
  useInput(name: string, kind: string) {
    const field = this.kind?.fields.find(({ of }) => of === kind)
    if (field && this.get('query', 'where', field.name) === undefined)
      this.set(['query', 'where', field.name], `{${name}}`)
  }

  #before = new Map<string, Pick<Parts, 'query' | 'show'>>()

  /** Asks for something else, which has other fields. What belonged to the last one comes back with it. */
  chooseFrom(from: string, fields: readonly FieldOption[]) {
    const { query, show } = this.draft
    this.#before.set(this.from, { query: query ?? {}, show: show ?? '' })
    const before = this.#before.get(from)
    const columns = fields.slice(0, 2).map(({ name }) => name)
    // Only a panel of tickets can say what it reads besides them.
    const { reads: _, ...kept } = this.draft
    this.draft = {
      ...(from === 'flab/ticket' ? this.draft : kept),
      query: before?.query ?? { from },
      show: before?.show ?? { table: columns.length > 0 ? { columns } : { columns: ['id'] } },
    }
    this.look()
  }

  // What it shows

  readonly from = $derived.by(() => this.text('query', 'from'))
  readonly isCommand = $derived.by(() => !this.from.includes('/'))
  readonly kind = $derived.by(() => this.choices.kinds.find(({ name }) => name === this.from))
  /** The block, and its options. */
  readonly block = $derived.by(() => {
    const show = this.get('show')
    return typeof show === 'string' ? show : (Object.keys(this.map('show'))[0] ?? '')
  })
  readonly hasResults = $derived.by(
    () => this.get('query', 'group') !== undefined || this.get('query', 'measure') !== undefined,
  )

  chooseBlock(block: string) {
    // A new panel starts with bars of its runs by state. A list or a board shows the runs
    // themselves, so what only the bars needed goes away.
    const isStart = JSON.stringify(this.draft.query) === JSON.stringify(emptyPanel().query)
    if (this.isNew && isStart && ['list', 'board'].includes(block))
      this.draft = { ...this.draft, query: { from: this.from } }
    const before = this.map('show', this.block)
    const known = this.choices.blocks.find(({ name }) => name === block)?.options ?? []
    const wasBoard = this.choices.blocks
      .find(({ name }) => name === this.block)
      ?.options.includes('order')
    const kept = Object.entries(before).filter(
      // The columns of a table and those of a board say different things.
      ([name]) =>
        known.includes(name) && (name !== 'columns' || wasBoard === known.includes('order')),
    )
    const options: Parts = Object.fromEntries(kept)
    // A list from a command has to know its title, so it gets the likely one of what was printed.
    if (this.isCommand && ['list', 'board'].includes(block) && options.title === undefined) {
      const printed = (this.output.rows[this.from] ?? []).map(({ data }) => data)
      const title = titleAmong(fieldsIn(printed))
      if (title) options.title = title
    }
    this.#show(block, options)
  }

  option(name: string, value: Part | undefined) {
    const options = { ...this.map('show', this.block) }
    if (value === undefined || value === '') delete options[name]
    else options[name] = value
    this.#show(this.block, options)
  }

  /** `bars` alone says the same as `bars: {}`, and is what people write. */
  #show(block: string, options: Parts) {
    this.set(['show'], Object.keys(options).length > 0 ? { [block]: options } : block)
  }

  /** The names in an answer that has groups or a measured value. */
  results(): FieldOption[] {
    const query = this.map('query')
    const { by, step, value } = readQuery(query as never)
    const names = by === undefined ? [value] : [by, value]
    return names
      .filter(Boolean)
      .map((name) => ({ name, isTime: step !== undefined && name === by, words: [] }))
  }

  // Mistakes

  /** Says that there is a field for this part, until the returned function is called. */
  place(key: string) {
    // Every field calls this in an effect. If that depended on the others, they would all run again
    // for each one, and the page would stand still for seconds.
    this.#places = [...untrack(() => this.#places), key]
    return () => {
      const places = untrack(() => this.#places)
      const at = places.indexOf(key)
      this.#places = places.filter((_, index) => index !== at)
    }
  }

  /** Those about a part and what is in it, unless something in it has a field of its own. */
  mistakesAt(key: string): Mistake[] {
    return this.said.filter((mistake) => this.#placeOf(mistake) === key)
  }

  /** Save was pressed, so everything that isn't right is said, also what was never written. */
  tried() {
    this.#tried = true
  }

  readonly mistakes = $derived.by(() => this.preview?.mistakes ?? [])
  /** Those that the page says. A new panel doesn't begin with mistakes about what is still empty. */
  readonly said = $derived.by(() => {
    if (!this.isNew || this.#tried) return this.mistakes
    return this.mistakes.filter(({ path }) => {
      const part = this.get(...path)
      return (part !== undefined && part !== '') || this.#written.has(keyOf(path))
    })
  })
  /** Those without a field on the page. */
  readonly others = $derived.by(() =>
    this.said.filter((mistake) => this.#placeOf(mistake) === undefined),
  )

  #placeOf({ path }: Mistake) {
    for (let length = path.length; length > 0; length--) {
      const key = keyOf(path.slice(0, length))
      if (this.#places.includes(key)) return key
    }
  }

  // The preview

  /** Asks for a new preview when nothing has changed for a moment. */
  look(wait = settled) {
    clearTimeout(this.#timer)
    const turn = ++this.#turn
    this.#timer = setTimeout(async () => {
      const draft = $state.snapshot(this.draft) as Parts
      try {
        // Until it has a name, any will do. The approval of a command belongs to the name.
        const preview = await this.#edits.preview(this.folder || 'panel', draft)
        if (turn !== this.#turn) return
        this.problem = undefined
        this.preview = preview
        if (preview.tool) this.tool = preview.tool
      } catch (error) {
        if (turn === this.#turn) this.problem = String(error)
      }
    }, wait)
  }

  close() {
    clearTimeout(this.#timer)
    this.#turn++
    this.output.close()
  }
}

function change(part: Part | undefined, path: Path, value: Part | undefined): Part | undefined {
  const [step, ...rest] = path
  if (step === undefined) return value
  if (Array.isArray(part)) {
    const items = [...part]
    const next = change(items[step as number], rest, value)
    if (next === undefined) items.splice(step as number, 1)
    else items[step as number] = next
    return items.length > 0 ? items : undefined
  }
  const map: Parts = isMap(part) ? { ...part } : {}
  const next = change(map[step], rest, value)
  if (next === undefined) delete map[step]
  else map[step] = next
  return Object.keys(map).length > 0 ? map : undefined
}

type Ran = CommandResult | { result: 'asks'; question: CommandQuestion }

interface Running {
  answer: Promise<Ran>
  end: AbortController
  waiting: number
}

/**
 * What the commands of a panel printed while its form is open. The same command with the same values
 * runs once, however often the preview is built again.
 */
class Outputs {
  /** The rows that a command printed last, by its name. */
  rows = $state.raw<Record<string, QueryRow[]>>({})
  #commands: Commands
  #kept = new Map<string, CommandResult>()
  #running = new Map<string, Running>()

  constructor(commands: Commands) {
    this.#commands = commands
  }

  /** The commands for one preview. What it asks for a second time really runs. */
  for(tool: LocalTool): Commands {
    const version = tool.version as string
    const served = new Set<string>()
    return {
      run: async (name, command, values, signal) => {
        const key = JSON.stringify([tool.name, command, tool.commands[command], values])
        const kept = served.has(key) ? undefined : this.#kept.get(key)
        served.add(key)
        if (kept) {
          this.#show(command, kept)
          return kept
        }
        return this.#run(key, name, command, values, signal, version)
      },
      allow: (name, question) => this.#commands.allow(name, question, version),
      withdraw: this.#commands.withdraw,
    }
  }

  close() {
    for (const { end } of this.#running.values()) end.abort()
  }

  async #run(
    key: string,
    tool: string,
    command: string,
    values: ActionValues,
    signal: AbortSignal,
    version: string,
  ): Promise<Ran> {
    let running = this.#running.get(key)
    if (!running) {
      const end = new AbortController()
      const answer = this.#commands.run(tool, command, values, end.signal, { preview: version })
      running = { answer, end, waiting: 0 }
      this.#running.set(key, running)
      void answer.finally(() => this.#running.delete(key))
    }
    const mine = running
    mine.waiting++
    const gone = new Promise<Ran>((resolve) => {
      signal.addEventListener('abort', () =>
        resolve({ result: 'refused', reason: 'Nobody waits for it any more.' }),
      )
    })
    const result = await Promise.race([mine.answer, gone])
    mine.waiting--
    if (signal.aborted) {
      // The next preview usually wants the same one.
      setTimeout(() => mine.waiting === 0 && mine.end.abort(), patience)
      return result
    }
    if (result.result === 'done') {
      const kept = { ...result, at: Date.now() }
      this.#kept.set(key, kept)
      this.#show(command, kept)
      return kept
    }
    return result
  }

  #show(command: string, result: CommandResult) {
    if (result.result !== 'done') return
    try {
      this.rows = { ...this.rows, [command]: rowsIn(result.output) }
    } catch {
      // The preview says what is wrong with it.
    }
  }
}

const mostFields = 300

/** The fields that these things have, also those in other fields, such as `metadata.name`. */
export function fieldsIn(rows: readonly Record<string, unknown>[]): FieldOption[] {
  const found = new Map<string, FieldOption>()
  function add(data: Record<string, unknown>, before: string, depth: number) {
    for (const [name, value] of Object.entries(data)) {
      // A dot in a name can't be written in a query.
      if (name.includes('.') || found.size >= mostFields) continue
      const field = before + name
      if (typeof value === 'object' && value !== null) {
        // Of a list, the first one stands for the others: `containers.0.image`.
        const inside = Array.isArray(value) ? { ...value.slice(0, 1) } : value
        if (depth < 5) add(inside as Record<string, unknown>, `${field}.`, depth + 1)
        continue
      }
      const isTime = typeof value === 'string' && /^\d{4}-\d\d-\d\d(T|$)/.test(value)
      const known = found.get(field)
      if (known) known.isTime ||= isTime
      else found.set(field, { name: field, isTime, words: [] })
    }
  }
  for (const row of rows.slice(0, 100)) add(row, '', 0)
  return [...found.values()].sort((a, b) => a.name.localeCompare(b.name))
}
