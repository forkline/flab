import { visibly } from '@forkline/flab-tool/visibly'

export { visibly }

/**
 * What `visibly` leaves and a person can't tell from a space or from nothing: other spaces, which a
 * shell doesn't take for one, the blank Braille pattern, the blanks of some scripts and of music, and
 * what no font has to draw (private use, and what is no character).
 */
const looksBlank =
  /[\u00a0\u1680\u2000-\u200a\u202f\u205f\u3000\u2800\u{13441}\u{13442}\u{16fe4}\u{1d159}\p{Co}\p{Cn}]/gu

/** Every character that counts can be seen. */
export const exactly = (text: string) =>
  visibly(text).replace(
    looksBlank,
    (character) => `⟨${character.codePointAt(0)?.toString(16).toUpperCase().padStart(4, '0')}⟩`,
  )

/**
 * Words of somebody else in a sentence of Flab's. No quote in them can look like the end of them, so
 * whatever comes after that isn't taken for what Flab says.
 */
export const quoted = (text: string) => `“${visibly(text).replace(/["“”„‟«»″]/g, '’')}”`

/** More than a few lines with nothing in them. */
const empty = /(?<=^|\n)(?:[ \t]*\n){4,}/g

/**
 * For a box that a person reads before they agree. Many empty lines would hide what is between them,
 * so one line says how many they were.
 */
export const inFull = (text: string) =>
  exactly(text).replace(empty, (lines) => `⟨${lines.split('\n').length - 1} empty lines⟩\n`)
