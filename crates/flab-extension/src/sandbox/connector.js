// `@forkline/flab-connector`, as an extension imports it. Its types are in `connector.d.ts` next to it.

/** Says what an extension gives. The types are what it is for. */
export const connector = (give) => give

/** Why there is nothing, and what the person can do. Throw it. */
export class Problem extends Error {
  constructor(problem, todo = '') {
    super(String(problem))
    this.name = 'Problem'
    this.problem = String(problem)
    this.todo = String(todo)
  }
}

/** A line that says what isn't there and why. */
export const note = (text) => ({ note: String(text) })

/** A line that says how many there are, if that is more than are given. */
export const count = (many) => ({ count: many })

/**
 * What nobody could find out. It's not the same as none: `[]` and `null` say that there is nothing,
 * and a field with this is left out of the line, so Flab shows it as not known. It is no list and no
 * text, so code that forgets to look fails instead of saying "none".
 */
export const unknown = Symbol('unknown')

/** Whether it is something, and not `unknown`. */
export const isKnown = (it) => it !== unknown

// Only a session's own address, on claude.ai and nowhere else. It begins a word, so it is no part of
// another address. After its id the word ends, with nothing but signs that close a sentence or a
// bracket, so it is no longer address either, and not the words of a link that goes elsewhere.
const session =
  /(?<![^\s(<[])https:\/\/claude\.ai\/code\/session_[A-Za-z0-9]+(?=[.,;:!?)>\]"'*]*(?:\s|$))/

/** A line without what it shows as code: from a row of backticks to the next one of that length. */
function withoutCode(line) {
  const rows = [...line.matchAll(/`+/g)]
  let own = ''
  let from = 0
  for (let at = 0; at < rows.length; at++) {
    const end = rows.findIndex((row, index) => index > at && row[0].length === rows[at][0].length)
    // A row that nothing ends is only backticks.
    if (end < 0) continue
    own += `${line.slice(from, rows[at].index)} `
    from = rows[end].index + rows[end][0].length
    at = end
  }
  return own + line.slice(from)
}

/**
 * The lines of a text without what it quotes, shows as code or hides. Where it is in doubt, a line
 * isn't the text's own: a claim that is missed costs less than one that somebody else wrote.
 */
function ownLines(text) {
  let fence
  let quoted = false
  const own = []
  const shown = String(text)
    .replace(/<!--[\s\S]*?(-->|$)/g, ' ')
    // What HTML quotes or shows as code, to its end or to the end of the text.
    .replace(/<(blockquote|pre|code)\b[\s\S]*?(<\/\1\s*>|$)/gi, ' ')
  for (const line of shown.split(/\r\n|[\n\r\u2028\u2029]/)) {
    // A quote or a block of code can begin in an item of a list.
    const inList = line.replace(/^ {0,3}(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)+/, '')
    const mark = /^ {0,3}(`{3,}|~{3,})/.exec(fence ? line : inList)?.[1]
    // Four spaces or a tab are code, also before a sign.
    const isCode = /^( {4}| {0,3}\t)/.test(line)
    if (fence) {
      // Only its own sign ends a block of code: as long or longer, and alone on its line.
      if (mark?.startsWith(fence) && line.trim() === mark) fence = undefined
    } else if (mark && !isCode) {
      fence = mark
      quoted = false
    } else if (!isCode) {
      // A quote goes on until an empty line, also without its sign.
      quoted = /^ {0,3}>/.test(inList) || (quoted && line.trim() !== '')
      if (!quoted) own.push(withoutCode(line))
    }
  }
  return own
}

/**
 * The address of the first session of Claude that one of these texts names as its own, such as the
 * text of a pull request and the message of its newest commit. Not one that it quotes or shows as
 * code. Anybody can write it, so it is a claim.
 */
export function sessionIn(...texts) {
  for (const text of texts) {
    for (const line of text ? ownLines(text) : []) {
      const found = session.exec(line)
      if (found) return found[0]
    }
  }
  return undefined
}

/**
 * Does `one` for each item, `atOnce` at a time. What couldn't be asked, or gave no JSON, is
 * `unknown`. Every other error is thrown, so that a mistake in the code doesn't hide.
 */
export async function each(items, one, { atOnce = 4 } = {}) {
  const rest = Array.from(items).entries()
  const results = []
  const work = async () => {
    for (const [at, item] of rest) {
      try {
        results[at] = await one(item)
      } catch (error) {
        const couldNot = error?.why !== undefined || error instanceof SyntaxError
        if (!couldNot) throw error
        results[at] = unknown
      }
    }
  }
  await Promise.all(Array.from({ length: Math.max(1, atOnce) }, work))
  return results
}
