/** What the menu of the field is for: the word at the caret, and what fits its letters. */
import type { ConversationSummary } from '@forkline/flab-tool'
import { visibly } from '../visibly.ts'

/** A word that began with one of the signs. It ends where the next space is. */
export interface Word {
  sign: '/' | '@'
  /** What stands between the sign and the caret. */
  letters: string
  start: number
  end: number
  /** Nothing is before it, so an engine takes a command there. */
  isFirst: boolean
}

export function wordAt(text: string, caret: number): Word | undefined {
  let start = caret
  while (start > 0 && !/\s/.test(text.charAt(start - 1))) start--
  const sign = text.charAt(start)
  if ((sign !== '/' && sign !== '@') || start === caret) return
  const letters = text.slice(start + 1, caret)
  const rest = /^\S*/.exec(text.slice(caret))?.[0] ?? ''
  // That is a path, and no command.
  if (sign === '/' && (letters + rest).includes('/')) return
  return { sign, letters, start, end: caret + rest.length, isFirst: !text.slice(0, start).trim() }
}

/** The best first: those that begin with the letters, then those with a word that does. */
function best<T>(all: readonly T[], nameOf: (one: T) => string, letters: string) {
  const sought = letters.toLowerCase()
  const rank = (one: T) => {
    const name = nameOf(one).toLowerCase()
    const at = name.indexOf(sought)
    if (at <= 0) return at
    return /[\p{L}\p{N}]/u.test(name.charAt(at - 1)) ? 2 : 1
  }
  return all
    .map((one) => ({ one, rank: rank(one) }))
    .filter(({ rank }) => rank >= 0)
    .sort((a, b) => a.rank - b.rank)
    .map(({ one }) => one)
}

export const commandsFor = (names: readonly string[], letters: string) =>
  best([...new Set(names)], (name) => name, letters)

/** As many as stay in reach below the files. */
const mostOthers = 8

export const conversationsFor = (
  all: readonly ConversationSummary[],
  own: string | undefined,
  letters: string,
) =>
  best(
    all.filter(({ ref }) => ref.id !== own),
    ({ title }) => title,
    letters,
  ).slice(0, mostOthers)

/** A name with a character that nobody sees, or with a quote around it, can't be written exactly. */
export const canBeWritten = (path: string) =>
  visibly(path) === path && !(/\s/.test(path) && path.includes('"'))

export const writtenPath = (path: string) => (/\s/.test(path) ? `@"${path}"` : `@${path}`)
