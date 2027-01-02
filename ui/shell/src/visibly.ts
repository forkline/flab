import { untitled, visibly } from '@forkline/flab-tool/visibly'

export { untitled, visibly }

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

/** What looks like a double quote alone: quotes, primes, ditto marks and accents. */
const double =
  '["“”„‟«»″‴⁗‶‷❝❞❠⹂〃〝〞〟＂\\u{1f676}-\\u{1f678}\\u00a8\\u02ba\\u02dd\\u02ee\\u02f5\\u02f6\\u05f4\\u1cd3]'
/** Two accents above nothing. Above a letter they belong to it. */
const accents = '(?<![\\p{L}\\p{M}])[\\u030b\\u030e]'
/** What looks like one half of a double quote, so that only several are the whole of it. */
const single =
  "['`´‘’‚‛′‵‹›❛❜❟＇｀\\u02b9\\u02bb-\\u02bf\\u02c8\\u02ca\\u02cb\\u02f4\\u030d\\u0313-\\u0315\\u0374\\u0384\\u055a\\u055b\\u055d\\u05f3\\u07f4\\u07f5\\u16cc\\u1fbd\\u1fbf\\u1fef\\u1ffd\\u1ffe\\ua78b\\ua78c]"
/** Letters that look like quotes, unless they are in a word of their own script. */
const letters = [
  '(?<!\\p{Script=Hebrew})[\\u05d9\\u05f2]+(?!\\p{Script=Hebrew})',
  '(?<!\\p{Script=Cans})[\\u141f\\u1420\\u1424-\\u1426\\u144a]+(?!\\p{Script=Cans})',
]
/** Spaces so thin that two marks around one still look like a quote. */
const thin = '[\\u2006\\u2008-\\u200a\\u202f]*'
const mark = [double, accents, ...letters, single].join('|')
const marks = new RegExp(`(?:${mark})(?:${thin}(?:${mark}))*`, 'gu')
const isHalf = new RegExp(`^${single}$`, 'u')

/**
 * Words of somebody else in a sentence of Flab's. Nothing in them can look like the quote that ends
 * them, so whatever comes after that isn't taken for what Flab says. One apostrophe stays as it is.
 */
export const quoted = (text: string) =>
  `“${visibly(text).replace(marks, (found) => (isHalf.test(found) ? found : '’'))}”`

/** The beginning of a long text, for a sentence about it. */
export const named = (text: string) => quoted(text.length > 80 ? `${text.slice(0, 79)}…` : text)

/** More than a few lines with nothing in them. */
const empty = /(?<=^|\n)(?:[ \t]*\n){4,}/g

/**
 * For a box that a person reads before they agree. Many empty lines would hide what is between them,
 * so one line says how many they were.
 */
export const inFull = (text: string) =>
  exactly(text).replace(empty, (lines) => `⟨${lines.split('\n').length - 1} empty lines⟩\n`)
