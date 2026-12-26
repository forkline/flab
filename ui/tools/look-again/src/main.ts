import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  comesBack,
  connect,
  dateOf,
  type Facts,
  isForgotten,
  list,
  needsYou,
  type Ref,
  readFacts,
  type Work,
} from '@forkline/flab-tool'

interface Row {
  id: string
  ref: Ref<'flab/work'>
  title: string
  note: string
  state: string
}
/** When Flab counted old items the last time. */
interface Counted {
  /** Such as `2026-12-24`. */
  day: string
  /** The person doesn't want to see it again this week. */
  isDone?: boolean
}

const flab = await connect()
const make = <T extends keyof HTMLElementTagNameMap>(tag: T, id: string, parent: Element) => {
  const element = document.createElement(tag)
  element.id = id
  parent.append(element)
  return element
}
const words = make('p', 'words', document.body)
words.className = 'quiet'
words.textContent = 'Loading…'
const place = make('div', 'again', document.body)
const old = make('section', 'old', document.body)
old.setAttribute('aria-label', 'Old work')
old.hidden = true
const count = make('p', 'count', old)
const oldPlace = make('div', 'old-list', old)
const buttons = make('div', 'buttons', old)

const show = ({ ref }: Row) => void flab.show(ref)
const rows = list<Row>(place, {
  label: 'Look again today',
  first: 5,
  onSelect(row) {
    rows.change({ selected: null })
    show(row)
  },
})
const oldRows = list<Row>(oldPlace, {
  label: 'Old work',
  first: 5,
  actions: [{ name: 'close', title: 'Close' }],
  onSelect(row) {
    oldRows.change({ selected: null })
    show(row)
  },
  async onAction(_, { ref }) {
    const done = await flab.request('flab/work.close', ref)
    if ('reason' in done && done.reason) count.textContent = done.reason
  },
})

const button = (text: string, run: () => void) => {
  const element = document.createElement('button')
  element.type = 'button'
  element.textContent = text
  element.onclick = run
  buttons.append(element)
  return element
}
const look = button('Look at them', () => {
  isOpen = true
  draw()
  oldPlace.querySelector('button')?.focus()
})
button('Not this week', () => {
  counted = { day: dateOf(Date.now()), isDone: true }
  draw()
  void flab.store.set('counted', counted).catch(() => {})
})

let facts: Facts | undefined
let gaps = ''
let counted: Counted | undefined
let isOpen = false

flab.watch(async (_, view) => {
  const reads = [
    readFacts(view, ['flab/work', 'flab/run']),
    flab.store.get<Counted>('counted'),
  ] as const
  const [read, kept] = await Promise.all([reads[0], reads[1].catch(() => undefined)])
  ;({ facts, gaps } = read)
  counted = kept
  draw()
})
asTimePasses(() => facts && draw())

function draw() {
  const { works = [], runs = [] } = facts ?? {}
  const now = Date.now()
  // What is under “Needs you” isn't here too.
  const needs = new Set(needsYou({ works, runs }, now).map(({ work }) => work?.id))
  const back = works.flatMap((work) => {
    const back = needs.has(work.ref.id) ? undefined : comesBack(work, now)
    return back ? [{ work, back }] : []
  })
  const today = back
    .toSorted((a, b) => a.back.at.start - b.back.at.start)
    .map(({ work, back }) => rowOf(work, back.at.isDay ? '' : clock(back.at.start)))
  words.textContent = gaps || (today.length ? '' : 'Nothing else to look at again today.')
  words.hidden = !words.textContent
  place.hidden = today.length === 0
  rows.show(today)

  // Without the runs, nobody knows what happened to an item.
  const forgotten = facts?.runs ? works.filter((work) => isForgotten(work, runs, now)) : []
  drawOld(forgotten, now)
}

/** One count, on one day a week. */
function drawOld(forgotten: Work[], now: number) {
  const day = dateOf(now)
  // Days of the calendar, not spans of 24 hours: a day begins at midnight where the person is,
  // however long it is. Both are dates alone, so no time of day and no change of the clocks counts.
  const since = counted ? (Date.parse(day) - Date.parse(counted.day)) / 86_400_000 : Number.NaN
  const isNew = !(since >= 0 && since < 7)
  if (forgotten.length > 0 && isNew) {
    counted = { day }
    void flab.store.set('counted', counted).catch(() => {})
  }
  old.hidden = forgotten.length === 0 || counted?.day !== day || counted.isDone === true
  oldRows.show(isOpen && !old.hidden ? forgotten.map((work) => rowOf(work, '')) : [])
  if (old.hidden) return
  const many = forgotten.length
  count.textContent =
    many === 1
      ? 'Nothing happened to one work item for four weeks.'
      : `Nothing happened to ${many} work items for four weeks.`
  look.hidden = isOpen
  look.textContent = many === 1 ? 'Look at it' : 'Look at them'
  oldPlace.hidden = !isOpen
}

function rowOf({ ref, title, next_step }: Work, state: string): Row {
  return { id: ref.id, ref, title, note: next_step ? `Next: ${next_step}` : '', state }
}

const clock = (at: number) =>
  new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(at)
