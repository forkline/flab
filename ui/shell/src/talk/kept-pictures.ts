/** What a draft keeps of a picture that Flab took, and how the page talks about pictures. */
import type { Picture } from './source.ts'

/** As many as one message can have. */
export const mostPictures = 10

/** How long Flab keeps one that no message names, less a minute, so that the page isn't late. */
const keptFor = 24 * 60 * 60 * 1_000 - 60_000

export interface KeptPicture extends Picture {
  /** When Flab took it. Missing for one of a message that was taken back, which Flab keeps. */
  at?: number
  /** The conversation that it is in already. */
  of?: string
  /** A small one of it, as a `data:` address. */
  small?: string
  /** What the page changed about it. */
  note?: string
  /** Flab said that it doesn't have it any more. */
  gone?: boolean
}

/** What it is called on the page. Whoever made the file chose the name, and can have given it none. */
export const nameOf = ({ name }: { name?: string | undefined }) => name || 'Picture without a name'

const isMissingOr = (value: unknown, type: string) => value === undefined || typeof value === type

/** Another version of Flab, or something else, can have written it. */
export function isPictureKept(value: unknown): value is KeptPicture {
  const one = (value ?? {}) as Record<keyof KeptPicture, unknown>
  return (
    [one.id, one.mime].every((text) => typeof text === 'string') &&
    isMissingOr(one.name, 'string') &&
    [one.bytes, one.width, one.height].every(Number.isFinite) &&
    isMissingOr(one.at, 'number') &&
    isMissingOr(one.of, 'string') &&
    isMissingOr(one.note, 'string') &&
    isMissingOr(one.gone, 'boolean') &&
    (one.small === undefined ||
      (typeof one.small === 'string' && one.small.startsWith('data:image/')))
  )
}

export const isOver = ({ at, gone }: KeptPicture, now: number) =>
  gone === true || (at !== undefined && now - at > keptFor)

/** When the next one of these is over. */
export const nextOver = (pictures: readonly KeptPicture[], now: number) =>
  Math.min(
    ...pictures.flatMap((one) =>
      one.at === undefined || isOver(one, now) ? [] : [one.at + keptFor + 1],
    ),
  )

const count = (number: number, what: string) => `${number} ${what}${number === 1 ? '' : 's'}`

/** "1 card and 2 pictures go along." */
export function goAlong(cards: number, pictures: number) {
  const parts = [cards > 0 && count(cards, 'card'), pictures > 0 && count(pictures, 'picture')]
  const words = parts.filter(Boolean).join(' and ')
  return words && `${words} ${cards + pictures === 1 ? 'goes' : 'go'} along.`
}

const inNumbers = (value: number) => value.toLocaleString('en-US')
export const inPixels = ({ width, height }: { width: number; height: number }) =>
  `${inNumbers(width)} × ${inNumbers(height)}`
