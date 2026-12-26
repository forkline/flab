/**
 * A panel that the form for a new one begins with, from "Make a panel of it" below a block of an
 * answer. A model wrote what it came from, so only the parts that such a block can have are taken,
 * and the person reads them in the form before anything is saved.
 */
import type { Part, Parts } from './api.ts'

/** Where the form keeps a new panel that isn't saved. */
export const newPanelPlace = 'panel form '

const kinds = ['flab/run', 'flab/work', 'flab/product']
const blocks = ['bars', 'line', 'table', 'number']

let seed: Parts | undefined

export const seedPanel = (draft: Parts) => {
  seed = draft
}

/** Once, for the form that opens next. */
export function takeSeed() {
  const taken = seed
  seed = undefined
  return taken ?? null
}

/** Every number and word as a text, as the form keeps them. */
function part(value: unknown): Part {
  if (Array.isArray(value)) return value.map(part)
  if (typeof value === 'object' && value !== null) {
    return Object.fromEntries(Object.entries(value).map(([name, one]) => [name, part(one)]))
  }
  return String(value)
}

const parsed = (text: unknown): unknown => {
  try {
    return JSON.parse(String(text))
  } catch {
    return undefined
  }
}

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

/** The draft, or nothing if this isn't what such a block asks for. */
export function panelFrom({ title, query, show }: Record<string, string | number>) {
  const asked = parsed(query)
  const shown = parsed(show)
  if (!isObject(asked) || !kinds.includes(String(asked.from))) return
  const names = ['from', 'where', 'since', 'group', 'measure', 'sort', 'limit']
  if (Object.keys(asked).some((name) => !names.includes(name))) return
  const block = isObject(shown) ? Object.keys(shown) : [shown]
  if (block.length !== 1 || !blocks.includes(String(block[0]))) return
  return { kind: 'tool', title: String(title), query: part(asked), show: part(shown) } as Parts
}
