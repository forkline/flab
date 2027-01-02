/**
 * When `Enter` in the field counts. A button waits until it has been on the screen for a while, because
 * it can have come under the pointer of somebody who pressed something else. Nobody writes by mistake:
 * who has written here means it, however fast that was. See
 * `docs/decisions/0057-the-field-is-flabs.md#no-button-counts-right-after-it-appeared`.
 */
import { settle } from './steady.svelte.ts'

interface Field {
  /** Which draft stands there. Another one is another field. */
  draft(): string
  /** The question that takes the words as its “No”. */
  question(): string | undefined
  /** What goes with them, such as the model. */
  does(): string
  /** The page has read all of that. */
  isKnown(): boolean
  /** The keys may be meant for a tool. */
  refuses(event: Event): boolean
}

export function createEnter(field: Field) {
  let isWritten = false
  let since = -Infinity
  /** Not before a person can have seen it. */
  function waits() {
    since = Infinity
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        since = performance.now()
      }),
    )
  }
  let draft: string | undefined
  let before = ''
  let asked: string | undefined
  let isKnown = false
  let openedAt = 0
  $effect(() => {
    const does = field.does()
    const isOther = field.draft() !== draft
    draft = field.draft()
    const wasKnown = !isOther && isKnown
    isKnown = field.isKnown()
    if (isOther) openedAt = performance.now()
    if (isOther) isWritten = false
    // What the page reads right after it opened is how it begins, and nothing that changed.
    const begins = isOther || (!wasKnown && performance.now() < openedAt + settle)
    const question = field.question()
    if ((question && question !== asked) || (does !== before && !begins)) waits()
    asked = question
    before = does
  })
  return {
    /** The person has written or pasted there. */
    wrote() {
      isWritten = true
    },
    /** These words are there by something else, such as a tool. So `Enter` waits as a button does. */
    given() {
      isWritten = false
    },
    counts: (event: Event) =>
      isWritten && !field.refuses(event) && event.timeStamp >= since + settle,
    /** The person wrote that, and only what it would do is too new. They have to hear of it. */
    isTooNew: (event: Event) =>
      isWritten && !field.refuses(event) && event.timeStamp < since + settle,
  }
}
