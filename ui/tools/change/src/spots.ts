import { type File, isLine, type Line } from './files.ts'

/** Which lines of both sides: in one column all of them, and in two those of the column. */
export type Side = 'both' | 'before' | 'after'

/** Lines below each other in one file, which a comment is on. */
export interface Spot {
  path: string
  side: Side
  lines: Line[]
}

const isOn = (side: Side) => (line: Line) =>
  side === 'both' || line.kind === 'same' || (side === 'before') === (line.kind === 'removed')

/** From one line to the other, in either order. What is left out between them ends it. */
export function spotOf(file: File, from: Line, to: Line, side: Side): Spot {
  const [a, b] = [file.items.indexOf(from), file.items.indexOf(to)]
  const step = a <= b ? 1 : -1
  const lines: Line[] = []
  for (let at = a; at >= 0 && at !== b + step; at += step) {
    const item = file.items[at]
    if (!item || item.kind === 'gap') break
    if (isLine(item)) lines.push(item)
  }
  if (step < 0) lines.reverse()
  return { path: file.path, side, lines: lines.filter(isOn(side)) }
}

export const lastOf = ({ lines }: Spot) => lines.at(-1) as Line

const signs = { same: ' ', added: '+', removed: '-' } as const
/** The lines as in a patch, which is how engines know a change. */
export const textOf = ({ lines }: Spot) =>
  lines.map(({ kind, text }) => signs[kind] + text).join('\n')

/** Such as `src/cart.js, lines 25–27`. */
export function titleOf({ path, lines }: Spot) {
  const isGone = lines.every(({ kind }) => kind === 'removed')
  const numbers = lines.flatMap(({ before, after }) => (isGone ? before : after) ?? [])
  const [first, last] = [numbers[0], numbers.at(-1)]
  const words = first === last ? `line ${first}` : `lines ${first}–${last}`
  return `${path}, ${isGone ? 'removed ' : ''}${words}`
}

const placeOf = ({ before, after }: Line) => (after === undefined ? `b${before}` : `a${after}`)

function sumOf(text: string) {
  let sum = 0
  for (let at = 0; at < text.length; at++) sum = (Math.imul(sum, 31) + text.charCodeAt(at)) | 0
  return (sum >>> 0).toString(36)
}

/** The same lines have the same one in every change that has them. */
export const keyOf = (spot: Spot) =>
  JSON.stringify([
    spot.path,
    spot.side,
    placeOf(spot.lines[0] as Line),
    placeOf(lastOf(spot)),
    sumOf(textOf(spot)),
  ])

/** The file of a key, and the lines from one to the other, if they are there after the change. */
export function rangeOf(key: string): { path: string; range: [number, number] } | undefined {
  try {
    const [path, , from, to] = JSON.parse(key) as [string, Side, string, string]
    const [a, b] = [from, to].map((place) => /^a(\d+)$/.exec(place)?.[1])
    return a && b ? { path, range: [Number(a), Number(b)] } : undefined
  } catch {
    // Not one of these.
  }
}

/** The lines that a key is for, if this change has them as they were. */
export function spotAt(files: readonly File[], key: string): Spot | undefined {
  try {
    const [path, side, from, to] = JSON.parse(key) as [string, Side, string, string]
    const file = files.find((one) => one.path === path)
    const lines = file?.items.filter(isLine) ?? []
    const first = lines.find((line) => placeOf(line) === from)
    const last = lines.find((line) => placeOf(line) === to)
    if (!file || !first || !last) return
    const spot = spotOf(file, first, last, side)
    return keyOf(spot) === key ? spot : undefined
  } catch {
    // Not one of these.
  }
}
