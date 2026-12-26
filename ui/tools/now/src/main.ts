import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  dateOf,
  list,
  needsYou,
  type RunSummary,
  readWhen,
  type Work,
} from '@forkline/flab-tool'

interface Row {
  id: string
  title: string
  note: string
}
/** What the person said. Flab never guesses what they're on. */
interface Choice {
  /** The id of a work item. */
  on?: string
  /** The items that were put aside on a day, such as `2026-12-24`. */
  day?: string
  aside?: string[]
}

const flab = await connect()
const title = document.createElement('h2')
const note = document.createElement('p')
note.className = 'quiet'
const place = document.createElement('div')
const buttons = document.createElement('div')
buttons.id = 'buttons'
document.body.append(title, note, place, buttons)
title.hidden = true
note.textContent = 'Loading…'

const choices = list<Row>(place, {
  label: 'What you could go on with',
  onSelect: ({ id }) => choose({ ...choice, on: id }),
})
place.hidden = true

let works: Work[] | undefined
let runs: RunSummary[] = []
let choice: Choice = {}

const button = (words: string, run: () => void) => {
  const element = document.createElement('button')
  element.type = 'button'
  element.textContent = words
  element.onclick = run
  return element
}
const open = button('Open it', () => {
  const work = current()
  if (work) void flab.show(work.ref)
})
const aside = button('Not today', () => {
  const day = dateOf(Date.now())
  const before = choice.day === day ? (choice.aside ?? []) : []
  void choose({ day, aside: [...before, ...(choice.on ? [choice.on] : [])] })
  choices.element.querySelector('button')?.focus()
})
buttons.append(open, aside)
const write = button('New work item', () => flab.newWork())
write.hidden = true
document.body.append(write)

flab.watch(async (_, view) => {
  try {
    const reads = [view.list('flab/work'), view.list('flab/run'), flab.store.get<Choice>('choice')]
    const [all, allRuns, kept] = await Promise.all(
      reads as [Promise<Work[]>, Promise<RunSummary[]>, Promise<Choice | undefined>],
    )
    works = all
    runs = allRuns
    choice = kept ?? {}
    draw()
  } catch (error) {
    note.textContent = `Your work can’t be read. ${(error as Error).message}`
  }
})
asTimePasses(() => works && draw())

const current = () => works?.find(({ ref, state }) => ref.id === choice.on && state === 'open')

async function choose(next: Choice) {
  choice = next
  draw()
  if (current()) open.focus()
  // Without it, the choice is only gone after a reload.
  await flab.store.set('choice', choice).catch(() => {})
}

function draw() {
  const now = Date.now()
  const work = current()
  title.hidden = !work
  buttons.hidden = !work
  write.hidden = true
  choices.change({ selected: null })
  if (work) {
    title.textContent = work.title
    note.textContent = work.next_step ? `Next step: ${work.next_step}` : 'It has no next step yet.'
    const running = runs.filter(
      (run) => run.work?.id === work.ref.id && ['running', 'queued'].includes(run.state),
    )
    if (running.length) note.textContent += ' A run works on it.'
    place.hidden = true
    return
  }
  const rows = candidates(now)
  place.hidden = rows.length === 0
  write.hidden = rows.length > 0
  note.textContent = rows.length
    ? 'What are you on? Choose one, and it stays here.'
    : 'Nothing to go on with. Write down what is to be done, and choose it here.'
  choices.show(rows)
}

/** The open items that can go on right now, the last ones that something happened to first. */
function candidates(now: number): Row[] {
  const day = dateOf(now)
  const not = new Set(choice.day === day ? choice.aside : [])
  for (const { work } of needsYou({ works, runs }, now)) if (work) not.add(work.id)
  const last = new Map<string, number>()
  for (const { work, created, ended } of runs) {
    if (work) last.set(work.id, Math.max(last.get(work.id) ?? 0, at(created), at(ended)))
  }
  const latest = ({ ref, created, changed }: Work) =>
    Math.max(last.get(ref.id) ?? 0, at(created), at(changed))
  return (
    (works ?? [])
      .filter(({ state, waiting_for }) => state === 'open' && !waiting_for)
      // One with a date is under “Look again today”, or its day is still to come.
      .filter(({ ref, look_again }) => !look_again && !not.has(ref.id))
      .toSorted((a, b) => latest(b) - latest(a))
      .slice(0, 3)
      .map(({ ref, title, next_step }) => ({
        id: ref.id,
        title,
        note: next_step ? `Next: ${next_step}` : '',
      }))
  )
}

const at = (text: string | undefined) => readWhen(text)?.start ?? 0
