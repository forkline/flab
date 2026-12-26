import '@forkline/flab-tool/base.css'
import './style.css'
import {
  asTimePasses,
  connect,
  dateOf,
  type Facts,
  readFacts,
  readWhen,
  startOfDay,
  type View,
} from '@forkline/flab-tool'
import { draftOf, wasClosedToday } from './draft.ts'

/** From this hour on, the draft is there by itself. */
const evening = 16
/** What the person wrote, and for which day. */
interface Kept {
  day: string
  text: string
}

const flab = await connect()
const words = document.createElement('p')
words.className = 'quiet'
words.setAttribute('role', 'status')
words.textContent = 'Loading…'
const field = document.createElement('textarea')
field.setAttribute('aria-label', 'Draft of the day')
field.spellcheck = false
const buttons = document.createElement('div')
buttons.id = 'buttons'
document.body.append(words, field, buttons)

const button = (text: string, run: () => void) => {
  const element = document.createElement('button')
  element.type = 'button'
  element.textContent = text
  element.onclick = run
  buttons.append(element)
  return element
}
const start = button('Write it now', () => {
  isWanted = true
  draw()
  begin()
})
const copy = button('Copy', copyAll)
copy.className = 'main'
const again = button('Write it again', () => {
  thrown = mine() ?? thrown
  kept = undefined
  isWanted = true
  void save()
  draw()
  begin()
})
const back = button('Bring back what you wrote', () => {
  const old = gone()
  if (!old) return
  // What is there now goes where that was, so that neither is lost.
  thrown = mine()
  kept = { day: dateOf(Date.now()), text: old.text }
  isWanted = true
  void save()
  draw()
  begin()
})
const said = document.createElement('span')
said.className = 'small quiet'
said.setAttribute('role', 'status')
buttons.append(said)

let facts: Facts | undefined
let gaps = ''
let closed: ReadonlySet<string> = new Set()
let kept: Kept | undefined
/** What the person wrote and then replaced, until it is brought back. */
let thrown: Kept | undefined
/** The last change didn't get to Flab. */
let isUnkept = false
let isWanted = false
let hasRead = false

draw()
flab.watch(async (_, view) => {
  if (!hasRead) await readKept()
  const read = await readFacts(view, ['flab/work', 'flab/run', 'flab/conversation'])
  closed = await closedIn(view, read.facts)
  ;({ facts, gaps } = read)
  draw()
})
asTimePasses(() => facts && draw())

/** Nothing is written over before it was read, so this is tried again until it was. */
async function readKept() {
  try {
    const [draft, old] = await Promise.all([
      flab.store.get<Kept | null>('draft'),
      flab.store.get<Kept | null>('thrown'),
    ])
    // Another reading was faster. What was thrown away is what it says.
    if (hasRead) return
    // What was typed meanwhile is newer.
    if (kept) thrown = draft ?? old ?? undefined
    else {
      kept = draft ?? undefined
      thrown = old ?? undefined
    }
    hasRead = true
    if (isOld) void save()
  } catch {
    hasRead = false
  }
}

const mine = () => (kept?.day === dateOf(Date.now()) ? kept : undefined)
/** What was written and isn't shown: replaced, or of another day. */
const gone = () => (kept && !mine() ? kept : (thrown ?? undefined))

/** Goes to the beginning of the draft. */
function begin() {
  field.focus()
  field.setSelectionRange(0, 0)
  field.scrollTop = 0
}

/** Only what changed today can have been closed today, so few histories are read. */
async function closedIn(view: View, { works = [] }: Facts) {
  const now = Date.now()
  const maybe = works.filter(
    ({ state, changed }) =>
      state === 'closed' && (readWhen(changed)?.start ?? 0) >= startOfDay(now),
  )
  const found = maybe.slice(0, 100).map(async ({ ref }) => {
    const history = await view.history(ref).catch(() => [])
    return wasClosedToday(history, now) ? [ref.id] : []
  })
  return new Set((await Promise.all(found)).flat())
}

field.oninput = () => {
  // Another day's words don't go under today's.
  if (kept && !mine()) thrown = kept
  kept = { day: dateOf(Date.now()), text: field.value }
  said.textContent = ''
  draw()
  void save()
}

let isSaving = false
let isOld = false
/** At once, so that a reload loses nothing, and with one at a time while somebody types. */
async function save() {
  isOld = true
  if (isSaving || !hasRead) return
  isSaving = true
  while (isOld) {
    isOld = false
    try {
      await flab.store.set('thrown', thrown ?? null)
      await flab.store.set('draft', kept ?? null)
      isUnkept = false
    } catch {
      isUnkept = true
    }
  }
  isSaving = false
  draw()
}

function draw() {
  if (!facts) {
    for (const element of [field, start, copy, again, back]) element.hidden = true
    return
  }
  const now = Date.now()
  // Yesterday's draft is over at midnight.
  const own = mine()?.text
  const isOpen = isWanted || own !== undefined || new Date(now).getHours() >= evening
  const text = isOpen ? draftOf(facts, closed, now) : ''
  const shown = own ?? text
  const trouble = !hasRead
    ? 'Flab can’t read what you wrote before, so what you write now isn’t kept yet.'
    : isUnkept
      ? 'Flab couldn’t keep your last change. Copy it before you close this.'
      : ''
  const usual = isOpen
    ? [
        shown ? 'What Flab knows of today. Correct it, and copy it to where you keep it.' : '',
        shown ? '' : 'Flab knows of nothing that happened today.',
        gaps,
      ]
        .filter(Boolean)
        .join(' ')
    : 'In the evening, a draft of what happened today is here.'
  words.textContent = [trouble, usual].filter(Boolean).join(' ')
  if (field.value !== shown) field.value = shown
  field.hidden = !isOpen || (!shown && own === undefined)
  start.hidden = isOpen
  copy.hidden = field.hidden
  again.hidden = own === undefined || own === text
  const old = gone()
  back.hidden = !old?.text || old.text === shown
}

/** A frame may not use the newer way to copy, but this one works after a click. */
function copyAll() {
  field.focus()
  field.select()
  said.textContent = document.execCommand('copy')
    ? 'Copied.'
    : 'The text is selected. Copy it with Ctrl+C, or ⌘C on a Mac.'
}
