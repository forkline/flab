import { once } from './format.ts'

/** Turns values into places on a chart, with round numbers and times for its axis. */
export interface Scale {
  place(value: number): number
  ticks: number[]
  /** Between two ticks. */
  step: number
}

type Range = [start: number, end: number]

const between = (from: number, to: number, [start, end]: Range) => {
  const size = to - from || 1
  return (value: number) => start + ((value - from) / size) * (end - start)
}

/** About as many ticks as there can be, however much room there is. */
const mostTicks = 10

/** Steps between two ticks of a duration, in seconds, below a day. */
const spans = [
  1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 10_800, 21_600, 43_200,
]

/** 1, 2, 5 or 10 times a power of ten, at least as large as `rough`. */
function round(rough: number) {
  const power = 10 ** Math.floor(Math.log10(rough))
  return ([1, 2, 5, 10].find((times) => times * power >= rough) ?? 10) * power
}

/** A step that reads well as a duration: 5 min, not 8 min 20 s. Below a second, a number's. */
function span(seconds: number) {
  if (seconds <= 1) return round(seconds)
  const day = 86_400
  return spans.find((span) => span >= seconds) ?? round(seconds / day) * day
}

/**
 * Always includes zero, so that a small change doesn't look like a big one. It takes any numbers:
 * it counts in units of the largest, so that no difference between two of them is too large. The
 * values of a `duration` are seconds, and its ticks are round times.
 */
export function valueScale(values: number[], range: Range, duration = false): Scale {
  const known = values.filter(Number.isFinite)
  const low = known.reduce((a, b) => Math.min(a, b), 0)
  const high = known.reduce((a, b) => Math.max(a, b), 0)
  const largest = Math.max(-low, high)
  // Closer to zero than this, a power of ten can't be told from nothing.
  const unit = largest > 1e-300 ? 10 ** Math.floor(Math.log10(largest)) : 1
  const [least, most] = [low / unit, high / unit]
  const room = Math.floor(Math.abs(range[1] - range[0]) / 45)
  const wanted = Math.min(mostTicks, Math.max(2, room || 0))
  const rough = (most - least > 1e-12 ? most - least : 1) / wanted
  const step = duration ? span(rough * unit) / unit : round(rough)
  const from = Math.floor(least / step) * step
  const to = Math.max(Math.ceil(most / step) * step, from + step)
  const ticks: number[] = []
  // Counted instead of added up, so that 0.1 + 0.2 stays 0.3.
  for (let n = Math.round(from / step); n <= Math.round(to / step); n++) {
    const tick = Number((Number((n * step).toPrecision(12)) * unit).toPrecision(12))
    // Past the largest number that there is.
    if (Number.isFinite(tick)) ticks.push(tick)
  }
  const place = between(from, to, range)
  return { place: (value) => place(value / unit), ticks, step: step * unit }
}

const second = 1_000
const minute = 60 * second
const hour = 60 * minute
const day = 24 * hour
const steps = [
  ...[1, 5, 15, 30].map((n) => n * second),
  ...[1, 5, 15, 30].map((n) => n * minute),
  ...[1, 3, 6, 12].map((n) => n * hour),
  ...[1, 2, 7, 14, 30, 90, 365, 1_825, 3_650, 36_500].map((n) => n * day),
]

/** The furthest from 1970 that a `Date` can be. */
const furthest = 8.64e15

export function timeScale(start: number, end: number, range: Range): Scale {
  const inTime = (time: number) => Math.max(-furthest, Math.min(furthest, time || 0))
  const [from, to] = [inTime(start), inTime(end)]
  const room = Math.floor((range[1] - range[0]) / 80)
  const wanted = Math.min(2 * mostTicks, Math.max(1, room || 0))
  const years = 365 * day
  const step =
    steps.find((step) => (to - from) / step <= wanted) ??
    Math.ceil((to - from) / wanted / years) * years
  // A single moment sits in the middle.
  const place = from === to ? () => (range[0] + range[1]) / 2 : between(from, to, range)
  const ticks: number[] = []
  const isMore = (time: number) => time <= to && ticks.length <= wanted
  const at = new Date(from)
  if (step < day) {
    const midnight = new Date(from).setHours(0, 0, 0, 0)
    for (
      let time = midnight + Math.ceil((from - midnight) / step) * step;
      isMore(time);
      time += step
    ) {
      ticks.push(time)
    }
  } else {
    // Days and months aren't equally long everywhere, so count them in the calendar.
    at.setHours(0, 0, 0, 0)
    if (at.getTime() < from) at.setDate(at.getDate() + 1)
    const months = Math.round(step / (30 * day))
    if (months > 0 && at.getDate() !== 1) at.setMonth(at.getMonth() + 1, 1)
    // Past the last date there is, the time is no number, and that ends it.
    while (isMore(at.getTime())) {
      ticks.push(at.getTime())
      if (months > 0) at.setMonth(at.getMonth() + months)
      else at.setDate(at.getDate() + Math.round(step / day))
    }
  }
  return { place, ticks: ticks.length ? ticks : [from], step }
}

const write = (options: Intl.DateTimeFormatOptions) =>
  once(() => new Intl.DateTimeFormat('en-GB', options))
const clock = write({ hour: '2-digit', minute: '2-digit' })
const exact = write({ hour: '2-digit', minute: '2-digit', second: '2-digit' })
const date = write({ day: 'numeric', month: 'short' })
const month = write({ month: 'short', year: 'numeric' })

/** As short as the distance between two ticks allows. */
export const writeTime = (time: number, step: number) =>
  (step < minute ? exact : step < day ? clock : step < 30 * day ? date : month)().format(time)
