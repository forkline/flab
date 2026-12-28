/**
 * What an agent can help to set up in your Flab repository. Flab puts its words into the field of a
 * new conversation there, and you read and send them.
 */
import automation from './setup-automation.md?raw'
import checks from './setup-checks.md?raw'
import factory from './setup-factory.md?raw'

export type SetUp = 'factory' | 'checks' | 'automation'

/** Stands for your Flab repository where a new conversation says what it is about. */
export const FLAB = ':flab'

export const SET_UP: Record<SetUp, { command: string; title: string; words: string }> = {
  factory: { command: 'Make a factory with an agent', title: 'A new factory', words: factory },
  checks: {
    command: 'Set up a product’s checks with an agent',
    title: 'Checks of a product',
    words: checks,
  },
  automation: {
    command: 'Start something by itself with an agent',
    title: 'Something that starts by itself',
    words: automation,
  },
}

/** Flab's words for one of them, about one product if the person pressed it there. */
export function wordsFor(what: SetUp, product?: string) {
  const words = SET_UP[what].words.trim()
  return product ? `${words}\n\nIt’s about the product \`${product}\`.` : words
}

/** Which of them these words are, as Flab put them in, and with them a title for the conversation. */
export function titleOf(text: string): string | undefined {
  for (const what of Object.keys(SET_UP) as SetUp[]) {
    const words = wordsFor(what)
    const { title } = SET_UP[what]
    if (text === words) return title
    const about = /^It’s about the product `([A-Za-z0-9_-]+)`\.$/.exec(
      text.slice(words.length).trim(),
    )
    if (text.startsWith(words) && about) return `${title}: ${about[1]}`
  }
}
