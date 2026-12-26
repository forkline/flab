import '@forkline/flab-tool/base.css'
import './style.css'
import {
  connect,
  format,
  list,
  type Ref,
  type RunState,
  type RunSummary,
  stateWord,
  type View,
} from '@forkline/flab-tool'

type Row = RunSummary & { id: string; now: string; note: string }

const flab = await connect<{ inputs: { product: 'flab/product' }; selects: { run: 'flab/run' } }>()

/** What is selected, also while it isn't in the list. */
let selected: string | undefined

/** What waits for you first, then what is going on, then the rest. */
const groups = [
  group('Waiting for you', ['waiting', 'unknown'], {
    empty:
      'No runs yet. Work that a factory does is listed here. Start one with the button above, or with flab run in a terminal.',
  }),
  group('Working', ['running', 'queued']),
  // There can be hundreds, and you look for the last ones.
  group('Finished', ['finished'], { first: 30 }),
] as const

/** Only the first group says that there are no runs. */
function group(title: string, states: RunState[], { empty = '', first = 0 } = {}) {
  const section = document.createElement('section')
  const heading = document.createElement('h2')
  section.append(heading)
  document.body.append(section)
  const runs = list<Row>(section, {
    label: title,
    state: 'now',
    empty,
    ...(first && { first }),
    onSelect: ({ ref }) => {
      select(ref)
      mark()
    },
  })
  return { title, states, section, heading, runs }
}

function mark() {
  for (const { runs } of groups) runs.change({ selected: selected ?? null })
}

/** Only one group says that it loads, or that something went wrong. */
function alone() {
  for (const { section } of groups.slice(1)) section.hidden = true
  const [first] = groups
  first.section.hidden = false
  first.heading.hidden = true
}

alone()

flab.onSelected('run', (ref) => {
  selected = ref?.id
  mark()
  if (selected) remember(selected)
})

flab.watch('product', (product, view) => {
  if (!view.isUpdate) {
    alone()
    groups[0].runs.loading()
  }
  void load(product, view)
})

async function load(product: Ref<'flab/product'> | null, view: View) {
  try {
    const found = await view.list('flab/run', product ?? undefined)
    const rows = found.map((run) => rowOf(run, product === null))
    const nothingYet = selected === undefined
    // It can be from another browser, which has this list open too.
    selected ??= await flab.store.get<string>('selected')
    const sorted = groups.map(({ states }) => rows.filter(({ state }) => states.includes(state)))
    const known = rows.find(({ id }) => id === selected)
    // An update never moves you to another run.
    if (!view.isUpdate || nothingYet) select((known ?? sorted.flat()[0])?.ref ?? null)
    mark()
    show(sorted)
  } catch (error) {
    alone()
    const what = `The runs can’t be read. ${(error as Error).message}`
    groups[0].runs.fail(what, '', () => load(product, view))
  }
}

/** The runs that are shown now, group by group. */
let shown: Row[][] = []

const rowsIn = (section: HTMLElement) => [...section.querySelectorAll<HTMLElement>('.flab-item')]

function show(sorted: Row[][]) {
  // A run that moves to another group takes the keyboard with it.
  const from = groups.findIndex(({ section }) => section.contains(document.activeElement))
  const held = groups[from]
  const id =
    held && shown[from]?.[rowsIn(held.section).indexOf(document.activeElement as HTMLElement)]?.id
  shown = sorted
  const none = sorted.every((rows) => rows.length === 0)
  groups.forEach(({ title, section, heading, runs }, at) => {
    const rows = sorted[at] ?? []
    // Without any run, the first one says so.
    section.hidden = rows.length === 0 && !(none && at === 0)
    heading.hidden = none
    heading.textContent = `${title} (${rows.length})`
    runs.show(rows)
  })
  const to = sorted.findIndex((rows) => rows.some((row) => row.id === id))
  const group = groups[to]
  if (!group || to === from) return
  rowsIn(group.section)[sorted[to]?.findIndex((row) => row.id === id) ?? 0]?.focus()
}

function rowOf(run: RunSummary, all: boolean): Row {
  const about = [
    run.tool ? 'A tool for Flab' : all && (run.product ?? 'Unknown product'),
    run.state === 'waiting' && run.question?.text,
    run.state === 'unknown' && 'It stopped half way',
    run.state !== 'waiting' && run.factory?.replace(/@.*/, ''),
    run.created && format(run.created, { format: 'time' }),
  ]
  return {
    ...run,
    id: run.ref.id,
    now: stateWord(run),
    note: about.filter(Boolean).join(', '),
  }
}

function select(ref: Ref<'flab/run'> | null) {
  selected = ref?.id
  flab.select('run', ref)
  if (ref) remember(ref.id)
}

/** Only for the next visit, so it doesn't matter if Flab can't keep it. */
function remember(id: string) {
  flab.store.set('selected', id).catch(() => {})
}
