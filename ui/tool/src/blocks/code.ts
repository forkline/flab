/** Draws code with its colours, the same ones wherever Flab shows some. */
import type { Kind, Piece } from '../syntax.ts'
import { addStyle, make } from './dom.ts'

/** What else is said about some of the characters of a line, such as that somebody looked for them. */
export interface Mark {
  from: number
  to: number
  name: string
}

/** One line, in as few elements as possible. `found` are the marks that a search made. */
export function colouredLine(
  text: string,
  pieces: readonly Piece[],
  marks: readonly Mark[] = [],
  found: readonly Mark[] = [],
): (string | HTMLElement)[] {
  addStyle(codeStyle)
  const ends = new Set([0, text.length])
  for (const { from, to } of [...pieces, ...marks, ...found]) ends.add(from).add(to)
  const places = [...ends].sort((a, b) => a - b)
  const line: (string | HTMLElement)[] = []
  let at = 0
  for (let index = 0; index < places.length - 1; index++) {
    const from = places[index] as number
    const isHere = (one: Mark | Piece) => one.from <= from && from < one.to
    while ((pieces[at]?.to ?? Number.POSITIVE_INFINITY) <= from) at++
    const piece = pieces[at]
    const hit = found.find(isHere)
    const names = [
      piece && isHere(piece) ? kindClass(piece.kind) : '',
      ...marks.filter(isHere).map(({ name }) => name),
      hit?.name ?? '',
    ].filter(Boolean)
    const words = text.slice(from, places[index + 1])
    line.push(names.length > 0 ? make(hit ? 'mark' : 'span', names.join(' '), words) : words)
  }
  return line
}

export const kindClass = (kind: Kind) => `is-${kind}`

/** For who draws it in another way, with `kindClass`. */
export const addCodeStyle = () => addStyle(codeStyle)

/** Colours of the theme, mixed with that of its text. A test reads each on all that is behind code. */
export const codeStyle = `
.is-c { color: var(--flab-text-quiet); }
.is-k { color: color-mix(in oklab, var(--flab-groups-d) 65%, var(--flab-text)); }
.is-s { color: color-mix(in oklab, var(--flab-groups-c) 50%, var(--flab-text)); }
.is-n { color: color-mix(in oklab, var(--flab-groups-a) 50%, var(--flab-text)); }
.is-f { color: color-mix(in oklab, var(--flab-groups-b) 50%, var(--flab-text)); }
.is-add { color: var(--flab-added-text); }
.is-del { color: var(--flab-removed-text); }
.added .differs { background: color-mix(in srgb, var(--flab-added-text) 12%, transparent); }
.removed .differs { background: color-mix(in srgb, var(--flab-removed-text) 12%, transparent); }
`
