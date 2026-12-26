import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  comesBack,
  connect,
  type Facts,
  list,
  needsYou,
  type Ref,
  readFacts,
  readWhen,
  waitsFor,
} from '@forkline/flab-tool'

interface Row {
  id: string
  ref: Ref<'flab/work'>
  title: string
  note: string
  /** Empty, so that no row has one. */
  state: string
}

const flab = await connect()
const words = document.createElement('p')
words.className = 'quiet'
words.textContent = 'Loading…'
const place = document.createElement('div')
document.body.append(words, place)

const rows = list<Row>(place, {
  label: 'Waiting',
  first: 5,
  onSelect({ ref }) {
    rows.change({ selected: null })
    void flab.show(ref)
  },
})
place.hidden = true

let facts: Facts | undefined
let gaps = ''

flab.watch(async (_, view) => {
  ;({ facts, gaps } = await readFacts(view, ['flab/work', 'flab/run']))
  draw()
})
asTimePasses(() => facts && draw())

function draw() {
  const now = Date.now()
  const { works = [], runs = [] } = facts ?? {}
  // What is under “Needs you” or “Look again today” isn't here too.
  const needs = new Set(needsYou({ works, runs }, now).map(({ work }) => work?.id))
  const waiting = works.filter(
    (work) =>
      work.state === 'open' && work.waiting_for && !needs.has(work.ref.id) && !comesBack(work, now),
  )
  // What comes back soonest is first, and what nobody gave a date is last.
  const next = (look_again?: string) => readWhen(look_again)?.start ?? Number.POSITIVE_INFINITY
  const shown = waiting
    .map((work) => ({ work, at: next(dateIn(work)) }))
    .toSorted((a, b) => (a.at === b.at ? 0 : a.at - b.at))
    .map(({ work }): Row => {
      const { ref, title, look_again } = work
      const again = readWhen(look_again)?.words
      const note = [`For ${waitsFor(work)}`, again && `look again ${again}`]
      return { id: ref.id, ref, title, note: note.filter(Boolean).join(', '), state: '' }
    })
  words.textContent = gaps || (shown.length ? '' : 'Nothing waits for somebody else.')
  words.hidden = !words.textContent
  place.hidden = shown.length === 0
  rows.show(shown)
}

function dateIn({ look_again, waiting_for }: NonNullable<Facts['works']>[number]) {
  return look_again ?? (waiting_for?.type === 'date' ? waiting_for.date : undefined)
}
