import { timeOf } from './blocks/format.ts'

/** A day, or a moment on a day, such as when to look at a work item again. */
export interface When {
  /** A day has no time zone. It begins at midnight wherever you are. */
  isDay: boolean
  /** When it begins, in milliseconds since 1970. */
  start: number
  /**
   * In words, where you are: `Fri 25 Dec 2026, 10:00`. If it was meant in another time zone, that is
   * there too.
   */
  words: string
}

/** Reads `2026-12-24` or `2026-12-24T10:00:00+01:00[Europe/Madrid]`, as Flab writes them. */
export function readWhen(text: string | undefined): When | undefined {
  const start = timeOf(text)
  if (text === undefined || start === undefined) return
  const isDay = text.length === 10
  const words = isDay ? days().format(start) : moments().format(start)
  const zone = /\[([^\]]+)\]$/.exec(text)?.[1]
  if (isDay || !zone || zone === zoneHere()) return { isDay, start, words }
  return { isDay, start, words: `${words} (${momentIn(zone, start, words)} in ${zone})` }
}

/** Only the time if it's the same day there. Zones with another name can have the same time. */
function momentIn(zone: string, start: number, here: string) {
  try {
    const there = new Intl.DateTimeFormat('en-GB', { ...moment, timeZone: zone }).format(start)
    const [day] = here.split(/, (?=\d\d:)/)
    return there.startsWith(`${day}, `) ? there.slice(-5) : there
  } catch {
    // A zone that this browser doesn't know.
    return 'another time'
  }
}

/** Midnight where you are, on the day of `now` or so many days later. Not every day has 24 hours. */
export function startOfDay(now: number, days = 0) {
  const at = new Date(now)
  return new Date(at.getFullYear(), at.getMonth(), at.getDate() + days).getTime()
}

/** How long ago, as short as it can be said. Nothing for 0. */
export function agoOf(at: number, now: number) {
  if (at === 0) return ''
  const minutes = Math.floor((now - at) / 60_000)
  if (minutes < 1) return 'now'
  if (minutes < 60) return `${minutes} min`
  if (minutes < 24 * 60) return `${Math.floor(minutes / 60)} h`
  const date = new Date(at)
  if (now - at < 7 * 86_400_000) return date.toLocaleDateString('en-GB', { weekday: 'short' })
  return date.toLocaleDateString('en-GB', {
    day: 'numeric',
    month: 'short',
    ...(date.getFullYear() !== new Date(now).getFullYear() && { year: '2-digit' }),
  })
}

/** The day of `now` where you are, as Flab writes it: `2026-12-24`. */
export function dateOf(now: number) {
  const at = new Date(now)
  const two = (number: number) => String(number).padStart(2, '0')
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`
}

/**
 * Calls this again and again, because a day begins and a moment comes without any news. A computer
 * can sleep and its clock can be changed, so look at `Date.now()` in there and don't count.
 */
export function asTimePasses(look: () => void) {
  setInterval(look, 20_000)
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') look()
  })
}

const day = { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' } as const
const moment = { ...day, hour: '2-digit', minute: '2-digit' } as const
const zoneHere = () => Intl.DateTimeFormat().resolvedOptions().timeZone
const days = () => new Intl.DateTimeFormat('en-GB', day)
const moments = () => new Intl.DateTimeFormat('en-GB', moment)
