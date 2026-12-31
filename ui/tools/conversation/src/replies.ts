/**
 * What a person said first after each answer. It is worked out from the entries each time and stored
 * nowhere. A message that still waits to be sent isn't an entry, so it doesn't count.
 */
import type { Asker, Entry } from '@forkline/flab-tool'
import type { Drawn } from './entry.ts'

// Not what an agent, a tool or Flab itself said.
export const isPerson = (by: Asker | undefined) =>
  !by || by.who === 'person' || by.who === 'account'

/** Where the first one with a larger number is, or would be, in a list that is in order. */
function after(list: readonly { n: number }[], n: number) {
  let [low, high] = [0, list.length]
  while (low < high) {
    const middle = (low + high) >> 1
    if ((list[middle] as { n: number }).n > n) high = middle
    else low = middle + 1
  }
  return low
}

/**
 * For the entries of the main agent, which can come in any order. Both lists are kept in order, so
 * that a long conversation costs little more for each entry.
 */
export function replies(signal: AbortSignal) {
  const messages: { n: number; text: string }[] = []
  const answers: { n: number; drawn: Drawn }[] = []
  signal.addEventListener('abort', () => {
    messages.length = answers.length = 0
  })

  return (entry: Entry, drawn: Drawn) => {
    const { n } = entry
    if (entry.type === 'answer') {
      answers.splice(after(answers, n), 0, { n, drawn })
      const message = messages[after(messages, n)]
      if (message) drawn.replied?.(message.text)
    } else if (entry.type === 'message' && isPerson(entry.by)) {
      const at = after(messages, n)
      messages.splice(at, 0, { n, text: entry.text })
      // Those since the message before it have this one as the first after them.
      const since = messages[at - 1]?.n ?? -1
      for (let one = after(answers, since); (answers[one]?.n ?? n) < n; one++) {
        answers[one]?.drawn.replied?.(entry.text)
      }
    }
  }
}
