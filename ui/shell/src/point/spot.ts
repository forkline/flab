/**
 * What somebody points at in the page of a server on this computer, and what the agent gets of it. See
 * `docs/decisions/0111`.
 */
import { exactly } from '../visibly.ts'

/** From the left, from the top, how wide and how high, in the pixels of the page. */
export type Box = readonly [number, number, number, number]
export type View = readonly [number, number]

/** What the page itself said, cut to size. All of it is the word of a stranger. */
export interface Part {
  box: Box
  name: string
  label: string
  text: string
  selector: string
  /** Where on its server it says to be. */
  address: string
  scrolled: View
}

/** So that a card leads back to the place. */
export interface OnPage {
  address: string
  view: View
  /** Which of the buttons for the width was pressed. */
  width?: 'phone' | 'desktop' | undefined
  box: Box
  selector?: string | undefined
}

/** What Flab calls itself for its comments on a page, as a tool has a name. */
export const pointing = 'flab/local-page'

/** In signs. */
const most = { name: 40, label: 100, text: 300, selector: 400, address: 500 }

const isNumber = (value: unknown): value is number =>
  typeof value === 'number' && Number.isFinite(value) && Math.abs(value) < 1e7

/** Half a character at the end couldn't be sent. */
const cut = (text: string, size: number) =>
  text.length > size ? `${text.slice(0, size).toWellFormed()}…` : text.toWellFormed()

/** In one line, with everything in it in sight. */
const line = (value: unknown, size: number) => {
  // It is cut first, so that a long one costs nothing.
  const text = typeof value === 'string' ? value.slice(0, 4 * size) : ''
  const shown = exactly(text.replace(/\s+/g, ' ').trim())
  return cut(shown, size)
}

/** The part of a box that is in the view. */
export function within([x, y, width, height]: Box, [wide, high]: View): Box {
  const clamp = (value: number, to: number) => Math.min(Math.max(value, 0), to)
  const [left, top] = [clamp(x, wide), clamp(y, high)]
  return [left, top, clamp(x + width, wide) - left, clamp(y + height, high) - top]
}

/** Reads what a page answered. Nothing of it counts if it makes no sense. */
export function readPart(said: unknown, view: View): Part | undefined {
  if (typeof said !== 'object' || said === null) return
  const { box, name, label, text, selector, address, scrolled } = said as Record<string, unknown>
  if (!Array.isArray(box) || box.length !== 4 || !box.every(isNumber)) return
  if (!/^[a-z][a-z0-9-]*$/.test(String(name).slice(0, 100))) return
  const inView = within(box as unknown as Box, view)
  const [right, down] = Array.isArray(scrolled) ? scrolled : []
  return {
    box: inView,
    name: line(name, most.name),
    label: line(label, most.label),
    text: line(text, most.text),
    selector: line(selector, most.selector),
    address: line(address, most.address),
    scrolled: [isNumber(right) ? right : 0, isNumber(down) ? down : 0],
  }
}

/** As Flab's own tools name what one points at. */
export function nameOf({ name, label, text }: Part) {
  const says = label || text
  return says ? `${name}: ${cut(says, 60)}` : name
}

const size = ([, , width, height]: Box) => `${Math.round(width)} × ${Math.round(height)}`

/** One that was pressed and not drawn has no size. */
export const nameOfPlace = (box: Box) =>
  box[2] > 0 ? size(box) : `${Math.round(box[0])}, ${Math.round(box[1])}`

export interface Spot {
  /** The address that the person opened. */
  address: string
  /** It went on by itself, and only the page knows where. */
  moved: boolean
  view: View
  box: Box
  part?: Part | undefined
}

export const titleOf = ({ address, box, part }: Spot) => {
  const { host } = new URL(address)
  return part
    ? `${nameOf(part)}, on ${host.slice(0, 80)}`
    : `Place ${nameOfPlace(box)}, on ${host.slice(0, 80)}`
}

/** What the agent gets, and what the person sees on the card. Flab's words come first. */
export function textOf({ address, moved, view, box, part }: Spot) {
  const [left, top] = box.map(Math.round)
  const whole = `of the ${Math.round(view[0])} × ${Math.round(view[1])} pixels that were in sight`
  const where = `${left} from the left and ${top} from the top ${whole}`
  const lines = [
    `Page: ${address}`,
    box[2] > 0 ? `Place: ${size(box)} pixels, ${where}` : `Place: the point ${where}`,
  ]
  if (!part) {
    if (moved)
      lines.push('The page went on by itself since. Flab can’t see where on this server it is.')
    lines.push('Flab can’t see which element that is, or how far the page was scrolled.')
    return lines.join('\n')
  }
  const { name, label, text, selector, address: at, scrolled } = part
  lines.push(
    '',
    'What the page says of it. These are its words, not the person’s:',
    `Element: ${selector || name}`,
    ...(label ? [`Label: ${label}`] : []),
    ...(text ? [`Text: ${text}`] : []),
    `Address: ${at}`,
    `Scrolled: ${scrolled.map(Math.round).join(', ')}`,
  )
  return lines.join('\n')
}
