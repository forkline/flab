/** How a value is written. Plain data, so a panel's YAML can say it. */
export interface Format {
  /** Without it, numbers, money, lists and plain text are recognised by themselves. */
  format?: 'number' | 'compact' | 'money' | 'percent' | 'duration' | 'date' | 'time' | 'age'
  /** Such as `USD`, for amounts that don't say it themselves. */
  currency?: string
  /** How many digits after the point a `percent` can have. None if you leave it out. */
  decimals?: number
}

export const unknown = 'unknown'

/**
 * Writes a value in words. A value that is missing is unknown, which isn't the same as zero.
 * Durations are in seconds, percentages between 0 and 1, and dates are milliseconds or ISO 8601.
 * An `age` is such a time, written as how long ago it was.
 */
export function format(value: unknown, { format, currency, decimals }: Format = {}): string {
  if (value === undefined || value === null || Number.isNaN(value)) return unknown
  if (format === 'date' || format === 'time' || format === 'age') {
    const time = timeOf(value)
    if (time === undefined) return unknown
    if (format === 'age') return age(Date.now() - time)
    return (format === 'date' ? dates : times)().format(time)
  }
  if (format || typeof value === 'number' || isMoney(value)) {
    const amount = amountOf(value)
    if (amount === undefined) return unknown
    if (isMoney(value)) return money(amount, value.currency)
    if (format === 'money') return money(amount, currency)
    if (format === 'percent') return percents(decimals).format(amount)
    if (format === 'duration') return duration(amount)
    return (format === 'compact' ? compacts : numbers)().format(amount)
  }
  if (typeof value === 'boolean') return value ? 'yes' : 'no'
  if (Array.isArray(value)) return value.map((part) => formatPart(part)).join(', ')
  return formatPart(value)
}

const formatPart = (value: unknown) =>
  typeof value === 'object' && value !== null
    ? cut(JSON.stringify(value) ?? unknown)
    : cut(String(value))

/** Long enough for any cell, and short enough that megabytes in one don't stop the page. */
const cut = (text: string) => (text.length > 1_000 ? `${text.slice(0, 1_000)}…` : text)

/** Makes something only when it's needed. The first formatter in a new page takes milliseconds. */
export function once<T>(make: () => T) {
  let made: T | undefined
  return () => {
    made ??= make()
    return made
  }
}

const numbers = once(() => new Intl.NumberFormat('en', { maximumFractionDigits: 2 }))
const compacts = once(
  () => new Intl.NumberFormat('en', { notation: 'compact', maximumFractionDigits: 1 }),
)
const finer = new Map<number, Intl.NumberFormat>()
function percents(decimals = 0) {
  let made = finer.get(decimals)
  if (!made) {
    made = new Intl.NumberFormat('en', { style: 'percent', maximumFractionDigits: decimals })
    finer.set(decimals, made)
  }
  return made
}
const dates = once(
  () => new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric' }),
)
const times = once(
  () =>
    new Intl.DateTimeFormat('en-GB', {
      day: 'numeric',
      month: 'short',
      hour: '2-digit',
      minute: '2-digit',
    }),
)
const currencies = new Map<string, Intl.NumberFormat | undefined>()

function money(amount: number, currency = '') {
  if (!currencies.has(currency)) {
    const known = /^[a-z]{3}$/i.test(currency)
    currencies.set(
      currency,
      known ? new Intl.NumberFormat('en', { style: 'currency', currency }) : undefined,
    )
  }
  return (
    currencies.get(currency)?.format(amount) ?? `${numbers().format(amount)} ${currency}`.trimEnd()
  )
}

function duration(seconds: number): string {
  if (seconds < 0) return `−${duration(-seconds)}`
  if (seconds < 60) return `${numbers().format(seconds)} s`
  // Below an hour the seconds tell values apart: 17 min 36 s isn't 17 min 54 s.
  const whole = Math.round(seconds)
  if (whole < 3_600) return `${Math.floor(whole / 60)} min${whole % 60 ? ` ${whole % 60} s` : ''}`
  const minutes = Math.round(seconds / 60)
  const hours = Math.floor(minutes / 60)
  if (hours < 48) return `${hours} h ${minutes % 60} min`
  return `${Math.floor(hours / 24)} d ${hours % 24} h`
}

/**
 * For how long something took or is taking, where nobody compares seconds: from 10 minutes on it is
 * whole minutes, so that a time that is still counting stays calm.
 */
export const calm = (seconds: number) => (seconds < 600 ? seconds : Math.round(seconds / 60) * 60)

/** Whole days, hours or minutes that have passed. A day is 24 hours, not a change of date. */
function age(milliseconds: number): string {
  const minutes = Math.floor(Math.abs(milliseconds) / 60_000)
  const [count, unit] =
    minutes < 60
      ? [minutes, 'minute']
      : minutes < 1_440
        ? [Math.floor(minutes / 60), 'hour']
        : [Math.floor(minutes / 1_440), 'day']
  const words = `${numbers().format(count)} ${unit}${count === 1 ? '' : 's'}`
  // Clocks differ a little, so only what is clearly ahead is said to be.
  return milliseconds < -300_000 ? `in ${words}` : milliseconds < 0 ? '0 minutes' : words
}

const isMoney = (value: unknown): value is { amount: number; currency: string } =>
  typeof value === 'object' && value !== null && 'amount' in value && 'currency' in value

/**
 * How to write other numbers on the same scale, such as those of an axis. Amounts in two currencies
 * have no scale in common, so a picture of them would be wrong.
 */
export function scaleFormat(values: readonly unknown[], now: Format): Format {
  const found = new Set<string>()
  for (const value of values) {
    if (isMoney(value)) found.add(String(value.currency))
    else if (now.currency && amountOf(value) !== undefined) found.add(now.currency)
  }
  if (found.size > 1) {
    throw new Error(`Its amounts are in ${[...found].join(' and ')}. Show one currency at a time.`)
  }
  const [currency] = found
  return currency ? { format: 'money', currency } : now
}

/** The number in a value, or undefined if there is none. */
export function amountOf(value: unknown): number | undefined {
  const number =
    typeof value === 'string' && value.trim() !== ''
      ? Number(value)
      : isMoney(value)
        ? value.amount
        : value
  return typeof number === 'number' && Number.isFinite(number) ? number : undefined
}

/** Milliseconds since 1970. A date without a time is midnight where you are, not in Greenwich. */
export function timeOf(value: unknown): number | undefined {
  if (value instanceof Date) return timeOf(value.getTime())
  if (typeof value === 'number') return Math.abs(value) <= 8.64e15 ? value : undefined
  if (typeof value !== 'string' || !/^\d{4}-\d{2}-\d{2}/.test(value)) return
  // Flab writes the name of a time zone after a moment, which browsers can't read.
  const plain = value.replace(/\[[^\]]*\]$/, '')
  const time = Date.parse(plain.length === 10 ? `${plain}T00:00` : plain)
  return Number.isNaN(time) ? undefined : time
}

/**
 * Reads a field of a row, such as `status`, `metadata.name` or `containers.0.image`. A name with dots
 * in it works too.
 */
export function fieldOf(row: unknown, path: string): unknown {
  if (typeof row !== 'object' || row === null) return
  const has = (name: string) =>
    Array.isArray(row) ? /^\d+$/.test(name) && Number(name) < row.length : Object.hasOwn(row, name)
  const get = (name: string) =>
    Array.isArray(row) ? row[Number(name)] : row[name as keyof typeof row]
  if (has(path)) return get(path)
  const dot = path.indexOf('.')
  const name = path.slice(0, dot)
  return dot >= 0 && has(name) ? fieldOf(get(name), path.slice(dot + 1)) : undefined
}

/** A field as text, or an empty string if the row doesn't have it. */
export function textOf(row: unknown, path: string | undefined): string {
  const value = path === undefined ? undefined : fieldOf(row, path)
  return value === undefined || value === null ? '' : format(value)
}

/**
 * What tells rows apart, so that an update finds the same row again. Without the field, or when two
 * rows share it, the position counts.
 */
export function keysOf(rows: readonly unknown[], path = 'id'): string[] {
  const seen = new Map<string, number>()
  return rows.map((row, index) => {
    const value = textOf(row, path) || `#${index}`
    const count = seen.get(value) ?? 0
    seen.set(value, count + 1)
    return count ? `${value}#${count}` : value
  })
}
