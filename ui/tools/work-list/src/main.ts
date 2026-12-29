import '@forkline/flab-tool/base.css'
import './style.css'
import {
  connect,
  isDue,
  list,
  type Ref,
  type RunSummary,
  readWhen,
  type Tone,
  type View,
  type Work,
} from '@forkline/flab-tool'

/** What a person looks for. Closed items are only in the last one. */
const filters = {
  open: 'Open',
  due: 'Look at now',
  waiting: 'Waiting',
  closed: 'Closed',
} as const
type Filter = keyof typeof filters

/** The word on the right of each row, the most urgent first. Without one, nothing is going on. */
const tones: Record<string, Tone> = {
  'Needs you': 'attention',
  'Look again': 'attention',
  'Run succeeded': 'good',
  Running: 'running',
  Waiting: 'quiet',
  Closed: 'quiet',
}
const order = Object.keys(tones)

interface Row {
  id: string
  ref: Ref<'flab/work'>
  title: string
  note: string
  state: string
  work: Work
  /** What is below it can be shown, or hidden again. */
  isFolded?: boolean
  isUnfolded?: boolean
}

/** What isn't folded away, because it wants something from the person. */
const urgent = new Set(['Needs you', 'Look again'])

/** The first ones are what you look for. A search finds the others. */
const most = 200

const flab = await connect<{
  inputs: { product: 'flab/product' }
  selects: { work: 'flab/work' }
}>()

const bar = document.createElement('div')
bar.id = 'find'
const which = document.createElement('select')
which.setAttribute('aria-label', 'Which work items')
const search = document.createElement('input')
search.type = 'search'
search.placeholder = 'Find'
search.setAttribute('aria-label', 'Find a work item')
const place = document.createElement('div')
place.id = 'list'
const others = document.createElement('p')
others.id = 'others'
others.className = 'small quiet'
const write = document.createElement('button')
write.type = 'button'
write.textContent = 'New work item'
write.hidden = true
write.onclick = () => flab.newWork()
bar.append(search, which)
document.body.append(bar, place, others)

/** The items whose lower ones the person wants to see. */
const unfolded = new Set<string>()

const items = list<Row>(place, {
  label: 'Work items',
  tones,
  actions: [
    { name: 'unfold', title: 'Show below', when: 'isFolded', quiet: true },
    { name: 'fold', title: 'Hide below', when: 'isUnfolded', quiet: true },
  ],
  onAction(name, { id }) {
    if (name === 'unfold') unfolded.add(id)
    else unfolded.delete(id)
    draw()
  },
  onSelect: ({ ref }) => select(ref),
})

let works: Work[] = []
/** The runs of each work item, by its id. */
let runs = new Map<string, RunSummary[]>()
let product: string | undefined
let filter: Filter = 'open'
/** What is selected, also while it isn't in the list. */
let selected: string | undefined
/** Flab selected it, such as one that was just made. The list can be a moment behind. */
let isByFlab = false
/** What was taken from what this tool keeps. Another window may have chosen it last. */
let taken: string | undefined

const choices = Object.entries(filters).map(([name, words]) => {
  const choice = document.createElement('option')
  choice.value = name
  which.append(choice)
  return { name: name as Filter, words, choice }
})
which.onchange = () => {
  filter = which.value as Filter
  draw()
  // Only for the next visit, so it doesn't matter if Flab can't keep it. So below.
  flab.store.set('filter', filter).catch(() => {})
}
search.oninput = () => draw()

flab.onSelected('work', (ref) => {
  selected = ref?.id
  isByFlab = ref !== null
  items.change({ selected: selected ?? null })
  // It can be one that is folded away.
  if (works.length > 0) draw()
  if (selected) flab.store.set('selected', selected).catch(() => {})
})

flab.watch('product', (chosen, view) => {
  product = chosen?.id
  if (!view.isUpdate) items.loading()
  void load(view)
})

async function load(view: View) {
  try {
    const [all, allRuns] = await Promise.all([view.list('flab/work'), view.list('flab/run')])
    works = all
    runs = Map.groupBy(
      allRuns.filter(({ work }) => work),
      ({ work }) => work?.id ?? '',
    )
    const nothingYet = selected === undefined
    if (nothingYet) {
      const kept = await flab.store.get<string>('filter')
      if (kept && Object.hasOwn(filters, kept)) filter = kept as Filter
      // It can be from another browser, which has this list open too.
      if (selected === undefined) selected = taken = await flab.store.get<string>('selected')
    }
    const rows = draw()
    // An update never moves you to another item, and an item stays when it leaves the list.
    if (nothingYet || !view.isUpdate) {
      let known = works.find(({ ref }) => ref.id === selected)
      // What may be another window's choice isn't taken into one that is about another product.
      if (known && selected === taken && !isHere(known)) known = undefined
      if (known || !isByFlab) select((known ?? rows[0])?.ref ?? null)
    }
  } catch (error) {
    items.fail(`The work items can’t be read. ${(error as Error).message}`, '', () => load(view))
  }
}

// Something becomes due although nothing changed.
setInterval(() => {
  if (works.length > 0) draw()
}, 30_000)

/** One without a product is always there, so that nobody forgets it. */
const isHere = (work: Work) => !product || !work.product || work.product === product

function draw() {
  const now = Date.now()
  const mine = works.filter(isHere)
  const left = works.length - mine.length
  others.textContent = left
    ? `${left} more ${left === 1 ? 'belongs' : 'belong'} to other products.`
    : ''
  for (const { name, words, choice } of choices) {
    const says = `${words} ${mine.filter((work) => fits(work, name, now)).length}`
    // Writing the same again would close it under somebody's finger.
    if (choice.textContent !== says) choice.textContent = says
  }
  which.value = filter
  // Without any, there is nothing to find.
  bar.hidden = works.length === 0

  const words = search.value.toLowerCase().split(/\s+/).filter(Boolean)
  const found = mine
    .filter((work) => fits(work, filter, now))
    .filter(({ text, next_step, product, source, waiting_for }) => {
      const all = JSON.stringify([text, next_step, product, source?.id, waiting_for]).toLowerCase()
      return words.every((word) => all.includes(word))
    })
  const sorted = found
    .map((work) => rowOf(work, now))
    // They come with the newest first, and that stays so among the same state.
    .toSorted((a, b) => rank(a) - rank(b))
  // A search, and the lists of what is due and waits, show each one that fits.
  const rows = words.length || filter === 'due' || filter === 'waiting' ? sorted : fold(sorted)
  items.change({
    selected: selected ?? null,
    empty: words.length
      ? 'Nothing here has these words.'
      : works.length === 0
        ? 'No work items yet. Press Ctrl+I, or ⌘I on a Mac, and write what is to be done.'
        : { open: 'Nothing is open.', due: 'Nothing to look at now.' }[filter as string] ||
          'Nothing here.',
  })
  // Below the words of the list, which say what belongs there.
  place.append(write)
  write.hidden = works.length > 0
  items.show(rows.slice(0, most))
  if (rows.length > most) {
    const more = `These are the first ${most} of ${rows.length}. Find the others by their words.`
    others.textContent = [more, others.textContent].filter(Boolean).join(' ')
  }
  return rows
}

/** What is below an item follows it, and only as much of it as the person wants to see. */
function fold(rows: Row[]) {
  const here = new Set(rows.map(({ id }) => id))
  const below = Map.groupBy(rows, ({ work }) =>
    work.part_of && here.has(work.part_of) ? work.part_of : '',
  )
  return (below.get('') ?? []).flatMap((row) => {
    const lower = below.get(row.id) ?? []
    const isOpen = unfolded.has(row.id)
    const shown = lower.filter(({ id, state }) => isOpen || id === selected || urgent.has(state))
    const canFold = lower.some(({ id, state }) => id !== selected && !urgent.has(state))
    return [{ ...row, isFolded: canFold && !isOpen, isUnfolded: canFold && isOpen }, ...shown]
  })
}

function rank({ state }: Row) {
  const at = order.indexOf(state)
  // What waits comes after what you can go on with.
  return state === 'Waiting' ? order.length : at < 0 ? order.indexOf('Waiting') : at
}

function fits(work: Work, name: Filter, now: number) {
  if (name === 'closed') return work.state === 'closed'
  if (work.state === 'closed') return false
  if (name === 'due') return isDue(work, now)
  return name === 'open' || work.waiting_for !== undefined
}

function stateOf(work: Work, now: number) {
  if (work.state === 'closed') return 'Closed'
  const states = (runs.get(work.ref.id) ?? []).map(({ state }) => state)
  if (states.includes('waiting') || states.includes('unknown')) return 'Needs you'
  if (isDue(work, now)) return 'Look again'
  if (work.closing_suggested_by) return 'Run succeeded'
  if (states.includes('running') || states.includes('queued')) return 'Running'
  return work.waiting_for ? 'Waiting' : ''
}

function rowOf(work: Work, now: number): Row {
  const { ref, title, next_step, waiting_for, look_again, below, part_of } = work
  const above = part_of && works.find((one) => one.ref.id === part_of)
  const wait =
    waiting_for &&
    (waiting_for.type === 'date'
      ? (readWhen(waiting_for.date)?.words ?? 'a date')
      : waiting_for.type === 'text'
        ? waiting_for.text
        : waiting_for.name)
  const note = [
    above && `Below “${above.title}”`,
    below && `${below.closed} of ${below.open + below.closed} below closed`,
    !product && work.product,
    next_step && `Next: ${next_step}`,
    wait && `Waits for ${wait}`,
    look_again && readWhen(look_again)?.words,
    work.problems.length > 0 && 'Its file has a problem',
  ]
  return {
    id: ref.id,
    ref,
    title,
    note: note.filter(Boolean).join(' · '),
    state: stateOf(work, now),
    work,
  }
}

function select(ref: Ref<'flab/work'> | null) {
  selected = ref?.id
  isByFlab = false
  items.change({ selected: selected ?? null })
  flab.select('work', ref)
  if (ref) flab.store.set('selected', ref.id).catch(() => {})
}
