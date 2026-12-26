/** When each one worked, waited and asked, and how that is put onto one axis. */

import { visibly } from '../visibly.ts'
import type { AgentRow } from './agents-tree.ts'
import { calm, format, timeOf } from './format.ts'

export interface Span {
  /** `there` if only the start and the end are known. */
  state: 'working' | 'waiting' | 'asking' | 'there'
  from: number
  to: number
  /** It goes on. */
  open: boolean
}

export interface Life {
  /** Missing if Flab doesn't know when it started: nothing is drawn then. */
  start?: number
  /** Missing if its end was never seen. */
  end?: number
  /** It isn't over. */
  open: boolean
  /** For one that is elsewhere: when Flab last heard of it. Nothing is known after that. */
  heard?: number
  spans: Span[]
}

const over = new Set(['done', 'failed', 'stopped', 'unknown'])

export function lifeOf(agent: AgentRow, present: number): Life {
  const open = !over.has(agent.state)
  const heard = agent.place ? timeOf(agent.seen) : undefined
  // What goes on elsewhere is only known to go on until it was last heard of.
  const now = open && heard !== undefined ? Math.min(heard, present) : present
  const news = heard === undefined ? {} : { heard }
  const start = timeOf(agent.started)
  const end = timeOf(agent.ended) ?? (open ? now : undefined)
  const recorded: Span[] = (agent.spans ?? []).flatMap((span): Span[] => {
    const from = timeOf(span.from)
    if (from === undefined) return []
    const to = timeOf(span.to)
    // One that nobody saw the end of has no length.
    if (to === undefined && !open) return []
    return [{ state: span.state, from, to: Math.max(from, to ?? now), open: to === undefined }]
  })
  if (start === undefined) return { open, spans: recorded, ...news }
  const last = Math.max(start, end ?? start, ...recorded.map(({ to }) => to))
  // Without a word about when it was at work, only that it was there from start to end.
  const bare =
    !agent.spans ||
    (recorded.length > 0 && !recorded.some(({ state }) => state === 'working' || state === 'there'))
  const there: Span = { state: 'there', from: start, to: last, open }
  const spans = bare ? [there, ...recorded] : recorded
  return { start, ...(end !== undefined && { end: Math.max(start, end) }), open, spans, ...news }
}

interface Cut {
  from: number
  to: number
}

export interface Scale {
  from: number
  to: number
  /** Long stretches in which nothing worked, which take little room. */
  cuts: Cut[]
  /** Where a moment is, as CSS. */
  at(time: number): string
  /** The same in pixels, on an axis of this width. */
  px(time: number, width: number): number
}

/** The room that a cut takes. */
export const cutWidth = 36
/** Nothing shorter is cut. */
const shortest = 10 * 60_000

/** When it was at work: while it was there, and not waiting for others or for you. */
function atWork({ spans }: Life): Cut[] {
  const still = spans.filter(({ state }) => state === 'waiting' || state === 'asking')
  still.sort((a, b) => a.from - b.from)
  return spans
    .filter(({ state }) => state === 'working' || state === 'there')
    .flatMap(({ from, to }) => {
      const found: Cut[] = []
      let at = from
      for (const wait of still) {
        if (wait.to <= at || wait.from >= to) continue
        if (wait.from > at) found.push({ from: at, to: wait.from })
        at = wait.to
      }
      if (to > at) found.push({ from: at, to })
      return found
    })
}

/**
 * One axis for all. Time is to scale, apart from long stretches in which no agent worked, such as a
 * night with a question open. A run is there the whole time and works only through its stages.
 */
export function scaleOf(all: { agent: AgentRow; life: Life }[], now: number): Scale | undefined {
  const times = all.flatMap(({ life }) => [
    ...(life.start === undefined ? [] : [life.start, life.end ?? life.start]),
    ...life.spans.flatMap(({ from, to }) => [from, to]),
  ])
  if (times.length === 0) return
  const from = Math.min(...times)
  const to = Math.max(...times, from + 1000)
  const busy = all.filter(({ agent }) => agent.kind !== 'run').flatMap(({ life }) => atWork(life))
  // A start and an end are events too, whatever is in between.
  const events = [
    ...busy.map(({ from, to }) => ({ from, to })),
    { from, to: from },
    { from: Math.min(to, now), to },
  ].sort((a, b) => a.from - b.from)
  const gaps: Cut[] = []
  let reached = from
  let worked = 0
  for (const span of events) {
    if (span.from > reached) gaps.push({ from: reached, to: span.from })
    worked += Math.max(0, span.to - Math.max(span.from, reached))
    reached = Math.max(reached, span.to)
  }
  const cuts = gaps.filter((gap) => gap.to - gap.from > Math.max(shortest, worked / 4))
  const shown = to - from - cuts.reduce((sum, cut) => sum + cut.to - cut.from, 0)

  /** The share of the time that is to scale, and the cuts before, of which one can be a part. */
  function parts(time: number) {
    let skipped = 0
    let before = 0
    for (const cut of cuts) {
      if (time <= cut.from) break
      const inside = Math.min(1, (time - cut.from) / (cut.to - cut.from))
      before += inside
      skipped += inside * (cut.to - cut.from)
    }
    return { share: shown > 0 ? (time - from - skipped) / shown : 0, before }
  }

  return {
    from,
    to,
    cuts,
    at(time) {
      const { share, before } = parts(time)
      const room = cuts.length * cutWidth
      return `calc((100% - ${room}px) * ${share.toFixed(5)} + ${(before * cutWidth).toFixed(1)}px)`
    },
    px(time, width) {
      const { share, before } = parts(time)
      return (width - cuts.length * cutWidth) * share + before * cutWidth
    },
  }
}

const steps = [1, 2, 5, 10, 15, 30, 60, 120, 180, 360, 720, 1440].map((minutes) => minutes * 60_000)
const clock = new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' })
const day = new Intl.DateTimeFormat('en-GB', { weekday: 'short' })

/** A time, with its day if that isn't today. */
export function sayTime(time: number, now: number) {
  const same = new Date(time).toDateString() === new Date(now).toDateString()
  return same ? clock.format(time) : `${day.format(time)} ${clock.format(time)}`
}

/** The words of the axis, none too close to the one before. */
export function ticksOf(scale: Scale, width: number, now: number) {
  const ticks: { time: number; x: number; words: string; after?: true }[] = []
  const edges = [scale.from, ...scale.cuts.flatMap((cut) => [cut.from, cut.to]), scale.to]
  let last = -Infinity
  let dayBefore = new Date(now).toDateString()
  for (let at = 0; at < edges.length; at += 2) {
    const from = edges[at] as number
    const to = edges[at + 1] as number
    const room = scale.px(to, width) - scale.px(from, width)
    if (to <= from) continue
    // After a cut, the time when it goes on says more than a round one.
    if (at > 0) {
      const x = scale.px(from, width)
      if (x <= width - 60) {
        const today = new Date(from).toDateString()
        const words = today === dayBefore ? clock.format(from) : sayTime(from, now)
        dayBefore = today
        ticks.push({ time: from, x, words, after: true })
        last = x + 40
      }
    }
    const step = steps.find((step) => (step / (to - from)) * room >= 56) ?? steps.at(-1)
    // Full hours and minutes where you are, not in Greenwich.
    const offset = new Date(from).getTimezoneOffset() * 60_000
    let time = Math.ceil((from - offset) / (step as number)) * (step as number) + offset
    for (; time <= to; time += step as number) {
      const x = scale.px(time, width)
      if (x - last < 56 || x > width - 18 || x < 0) continue
      const today = new Date(time).toDateString()
      const words = today === dayBefore ? clock.format(time) : sayTime(time, now)
      dayBefore = today
      ticks.push({ time, x, words })
      last = x + (words.length > 5 ? 24 : 0)
    }
  }
  return ticks
}

const long = (ms: number) =>
  format(calm(Math.max(0, Math.round(ms / 1000))), { format: 'duration' })

/** How long a cut is, short enough to stand over it. */
export function sayCut({ from, to }: Cut) {
  const hours = (to - from) / 3_600_000
  return hours >= 1 ? `${Math.round(hours)} h` : `${Math.round(hours * 60)}′`
}

const did = { working: 'Worked', waiting: 'Waited for agents', asking: 'Asked you' }

/** The same as the lane, in words. Only what was recorded. */
export function sayLife(agent: AgentRow, life: Life, now: number) {
  if (life.start === undefined) return 'Flab doesn’t know when it started.'
  const words = agent.place ? [`On ${visibly(agent.place)}`] : []
  words.push(`Started ${sayTime(life.start, now)}`)
  // Of one that is elsewhere, this is what it said when it was last heard of.
  const until = life.open ? Math.min(life.heard ?? now, now) : now
  for (const span of life.spans) {
    if (span.state === 'there' || span.state === 'working') continue
    const going = { working: 'Works', waiting: 'Waits for agents', asking: 'Asks you' }
    const what = (span.open ? going : did)[span.state]
    words.push(
      span.open
        ? `${what} since ${sayTime(span.from, now)}, ${long(span.to - span.from)}`
        : `${what} ${sayTime(span.from, now)} to ${sayTime(span.to, now)}, ${long(span.to - span.from)}`,
    )
  }
  const asked = life.spans.some(({ state, open }) => open && state === 'asking')
  if (agent.state === 'asking' && !asked) words.push('Asks you, since when isn’t known')
  if (life.open) words.push(`${long(until - life.start)} so far`)
  else if (agent.state === 'unknown') words.push('Its end wasn’t seen')
  else if (life.end !== undefined) {
    words.push(`Ended ${sayTime(life.end, now)}, after ${long(life.end - life.start)}`)
  }
  if (life.heard !== undefined && life.open) words.push(`Last heard ${sayTime(life.heard, now)}`)
  return `${words.join('. ')}.`
}
