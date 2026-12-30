/** How a preview opens by itself: with which data, and not again if it hung. See decision 0015. */
import type { FlabApi } from './api.ts'
import type { Status } from './host.ts'
import { staysOffline } from './offline.ts'
import { beatOfPage, createPageTime } from './page-time.ts'

// With which data

export type PreviewData = 'mine' | 'made-up'

const dataPlace = 'what previews are shown with'
/** Of so many conversations. The question comes again in one that is older. */
const mostAnswers = 200

type Answers = [of: string, data: PreviewData][]

function kept<T>(place: string, otherwise: T): T {
  try {
    return (JSON.parse(localStorage.getItem(place) ?? 'null') as T | null) ?? otherwise
  } catch {
    return otherwise
  }
}

let answers = $state.raw<Answers>(kept(dataPlace, []))

/**
 * Nothing until the person said it, where a tool could send out what it reads. `of` is the
 * conversation, or the run.
 */
export const dataOf = (of: string): PreviewData | undefined =>
  staysOffline ? 'mine' : answers.find(([id]) => id === of)?.[1]

export function showWith(of: string, data: PreviewData) {
  // Another tab may have an answer about another one.
  const others = kept<Answers>(dataPlace, []).filter(([id]) => id !== of)
  answers = [[of, data] as Answers[number], ...others].slice(0, mostAnswers)
  localStorage.setItem(dataPlace, JSON.stringify(answers))
}

let madeUp: Promise<FlabApi> | undefined

/** Flab with things that nobody made. It is only loaded for who asks for it. */
export const madeUpData = () =>
  (madeUp ??= Promise.all([import('./fixtures.ts'), import('./data.ts')]).then(
    ([{ sampleSource }, { createData }]) => createData(sampleSource(0)),
  ))

// Not again if it hung

/**
 * A tool that never ends can take the whole page along, where a frame shares its process, and then
 * nothing here runs any more to say so. So the page notes that it opens one before it does, says
 * every second that all is well, and takes the note away when it closes.
 */
interface Mark {
  version: string
  tab: string
  at: number
  /** It stopped answering while the page went on, or it left the page no time. */
  hung?: boolean
  /** Its tab was hidden, where the beats are far apart. */
  hidden?: boolean
}

const marksPlace = 'previews that are open'
const mostMarks = 50
const beat = 1_000
/** After this long without a beat, the page that had it open isn't there any more. */
const longestSilence = 6_000
/** In a hidden tab, browsers let one beat through in a minute. */
const longestHidden = 130_000

/** This tab, also after it was loaded anew. */
const tab = (() => {
  const place = 'this tab'
  const known = sessionStorage.getItem(place) ?? crypto.randomUUID()
  sessionStorage.setItem(place, known)
  return known
})()

const marks = () => kept<Record<string, Mark>>(marksPlace, {})

function mark(key: string, one: Mark | undefined) {
  const others = Object.entries(marks()).filter(([known]) => known !== key)
  const all = one ? [...others, [key, one] as const] : others
  localStorage.setItem(marksPlace, JSON.stringify(Object.fromEntries(all.slice(-mostMarks))))
}

/** Those that this page has open, and in how many places. */
const open = new Map<
  string,
  { version: string; count: number; hung: boolean; hogs: Set<() => void> }
>()
let beating: ReturnType<typeof setInterval> | undefined

/** Also in a hidden tab, or one that took the page along would be gone once somebody looks away. */
function markOpen() {
  if (isLeaving) return
  const hidden = document.visibilityState !== 'visible'
  for (const [key, { version, hung }] of open)
    mark(key, { version, tab, at: Date.now(), ...(hung && { hung }), ...(hidden && { hidden }) })
}

const pageTime = createPageTime()
let looking: ReturnType<typeof setInterval> | undefined

/** Nobody knows which of them it is, so all of them go. */
function look() {
  if (document.visibilityState !== 'visible') return pageTime.forget()
  if (!pageTime.beat(performance.now())) return
  pageTime.forget()
  for (const one of open.values()) {
    one.hung = true
    for (const put of [...one.hogs]) put()
  }
  markOpen()
}

/** The page goes away in good order. It's told that it is hidden after that, which is no news. */
let isLeaving = false

function leave() {
  isLeaving = true
  for (const [key, { hung }] of open) if (!hung) mark(key, undefined)
}

function comeBack() {
  isLeaving = false
  markOpen()
}

/** Whether this version stopped answering the last time that it was open, or took its page along. */
export function didHang(key: string, version: string) {
  const known = marks()[key]
  if (!known || known.version !== version || open.get(key)?.version === version) return false
  if (known.hung) return true
  // The browser itself took the page away, to save memory.
  if (known.tab === tab)
    return !(known.hidden && (document as { wasDiscarded?: boolean }).wasDiscarded)
  return Date.now() - known.at > (known.hidden ? longestHidden : longestSilence)
}

/**
 * Call it before the frame is made. `onHog` is for when the page gets almost no time while it is open:
 * then the frame has to go.
 */
export function opens(key: string, version: string, onHog: () => void) {
  const known = open.get(key)
  const mine =
    known?.version === version
      ? known
      : { version, count: 0, hung: false, hogs: new Set<() => void>() }
  mine.count++
  mine.hogs.add(onHog)
  open.set(key, mine)
  markOpen()
  if (beating === undefined) {
    isLeaving = false
    beating = setInterval(markOpen, beat)
    pageTime.forget()
    looking = setInterval(look, beatOfPage)
    document.addEventListener('visibilitychange', markOpen)
    addEventListener('pagehide', leave)
    addEventListener('pageshow', comeBack)
  }
  return {
    goes(status: Status) {
      mine.hung = status === 'stuck' || status === 'stopped'
      if (open.get(key) === mine) markOpen()
    },
    closes() {
      mine.hogs.delete(onHog)
      if (--mine.count > 0 || open.get(key) !== mine) return
      open.delete(key)
      if (!mine.hung) mark(key, undefined)
      if (open.size > 0) return
      clearInterval(beating)
      clearInterval(looking)
      beating = undefined
      document.removeEventListener('visibilitychange', markOpen)
      removeEventListener('pagehide', leave)
      removeEventListener('pageshow', comeBack)
    },
  }
}
