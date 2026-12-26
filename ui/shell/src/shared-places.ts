/**
 * The lines around a place that a person has to look at, with what looks private hidden until they
 * ask. Everything in them was written by somebody, so it is only ever shown as text.
 */
import type { Place, SharedFile } from './share.ts'
import { visibly } from './visibly.ts'

export interface Part {
  text: string
  hidden?: boolean
}

export interface Line {
  number: number
  parts: Part[]
  /** The place is in this line. */
  isThere: boolean
}

/** All that was found in one line, or about a file as a whole: the person looks at it once. */
export interface Found {
  file: string
  line?: number
  whys: string[]
}

/** In the order of the first finding of each. */
export function byLine(places: Place[]): Found[] {
  const found = new Map<string, Found>()
  for (const { file, line, why } of places) {
    const key = JSON.stringify([file, line])
    const one = found.get(key) ?? { file, ...(line !== undefined && { line }), whys: [] }
    if (!one.whys.includes(why)) one.whys.push(why)
    found.set(key, one)
  }
  return [...found.values()]
}

const AROUND = 2
/** Of what isn't hidden, so that a long line stays readable. */
const MOST = 80

/** Nothing if the file's text isn't there, or the place is about the whole file. */
export function linesAround(file: SharedFile | undefined, place: Found, all: Place[]): Line[] {
  if (file?.text === undefined || place.line === undefined) return []
  const lines = file.text.split(/\r?\n/)
  const inKey = keyLines(
    lines,
    all.filter((one) => one.file === place.file),
  )
  const from = Math.max(0, place.line - 1 - AROUND)
  return lines.slice(from, place.line + AROUND).map((text, at) => {
    const number = from + at + 1
    const spans = inKey.has(number)
      ? [[0, Number.MAX_SAFE_INTEGER] as [number, number]]
      : all
          .filter((one) => one.file === place.file && one.line === number)
          .flatMap((one) => one.hide ?? [[0, Number.MAX_SAFE_INTEGER] as [number, number]])
    return { number, parts: cut(text, spans), isThere: number === place.line }
  })
}

/** The lines of a private key, of which only the first is found. */
function keyLines(lines: string[], places: Place[]) {
  const found = new Set<number>()
  for (const { line, why } of places) {
    if (why !== 'is a private key' || line === undefined) continue
    for (let number = line; number <= lines.length; number++) {
      found.add(number)
      if (lines[number - 1]?.includes('-----END ')) break
    }
  }
  return found
}

function cut(text: string, spans: [number, number][]): Part[] {
  const letters = Array.from(text)
  const merged: [number, number][] = []
  for (const [from, to] of [...spans].sort((a, b) => a[0] - b[0])) {
    const last = merged.at(-1)
    if (last && from <= last[1]) last[1] = Math.max(last[1], to)
    else merged.push([from, Math.min(to, letters.length)])
  }
  const piece = (from: number, to: number) => visibly(letters.slice(from, to).join(''))
  const short = (words: string) =>
    words.length > MOST * 2 ? `${words.slice(0, MOST)} … ${words.slice(-MOST)}` : words
  const parts: Part[] = []
  let at = 0
  for (const [from, to] of merged) {
    if (from > at) parts.push({ text: short(piece(at, from)) })
    parts.push({ text: piece(from, to), hidden: true })
    at = to
  }
  if (at < letters.length) parts.push({ text: short(piece(at, letters.length)) })
  return parts
}
