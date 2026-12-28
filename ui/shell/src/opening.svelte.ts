/** How a preview opens by itself: with which data, and not again if it hung. See decision 0015. */
import type { FlabApi } from './api.ts'
import type { Status } from './host.ts'
import { staysOffline } from './offline.ts'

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
  /** It stopped answering while the page went on. */
  hung?: boolean
}

const marksPlace = 'previews that are open'
const mostMarks = 50
const beat = 1_000
/** After this long without a beat, the page that had it open isn't there any more. */
const longestSilence = 6_000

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
const open = new Map<string, { version: string; count: number; hung: boolean }>()
let beating: ReturnType<typeof setInterval> | undefined

/** In a hidden tab the beats are too far apart, and nobody waits for it. */
function markOpen() {
  const isSeen = document.visibilityState === 'visible'
  for (const [key, { version, hung }] of open) {
    if (hung) mark(key, { version, tab, at: Date.now(), hung })
    else mark(key, isSeen ? { version, tab, at: Date.now() } : undefined)
  }
}

function unmarkOpen() {
  for (const [key, { hung }] of open) if (!hung) mark(key, undefined)
}

/** Whether this version stopped answering the last time that it was open, or took its page along. */
export function didHang(key: string, version: string) {
  const known = marks()[key]
  if (!known || known.version !== version || open.get(key)?.version === version) return false
  return known.hung === true || known.tab === tab || Date.now() - known.at > longestSilence
}

/** Call it before the frame is made. */
export function opens(key: string, version: string) {
  const known = open.get(key)
  const mine = known?.version === version ? known : { version, count: 0, hung: false }
  mine.count++
  open.set(key, mine)
  markOpen()
  if (beating === undefined) {
    beating = setInterval(markOpen, beat)
    document.addEventListener('visibilitychange', markOpen)
    addEventListener('pagehide', unmarkOpen)
  }
  return {
    goes(status: Status) {
      mine.hung = status === 'stuck' || status === 'stopped'
      if (open.get(key) === mine) markOpen()
    },
    closes() {
      if (--mine.count > 0 || open.get(key) !== mine) return
      open.delete(key)
      if (!mine.hung) mark(key, undefined)
      if (open.size > 0) return
      clearInterval(beating)
      beating = undefined
      document.removeEventListener('visibilitychange', markOpen)
      removeEventListener('pagehide', unmarkOpen)
    },
  }
}
