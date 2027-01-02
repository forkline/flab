/**
 * First messages that were still on their way when the person went on to another new conversation. What
 * such a one makes is only in the list, because the person is somewhere else by now. If it didn't get
 * there, it is kept here until the person puts it into the field of a new one. See
 * `docs/decisions/0057-the-field-is-flabs.md`.
 */
import { named, visibly } from '../visibly.ts'
import { type Draft, type Drafts, read } from './drafts.svelte.ts'
import type { Pictures } from './pictures.svelte.ts'
import type { Talked, Talks } from './source.ts'

/** One that didn't get there. */
export interface NotSent {
  draft: Draft
  why: string
}

/** A message can be only pictures. */
export const notSentOf = ({ draft, why }: NotSent) =>
  `${draft.text.trim() ? named(draft.text) : 'Your message'} wasn’t sent. ${visibly(why)}`

const started = 'sent '
const placeOf = ({ key }: Draft) => `${started}${key}`

function whyOf(result: Talked) {
  if (result.result === 'refused') return result.reason
  const reason = result.result === 'unknown' ? result.reason : undefined
  return `${reason ?? 'Flab didn’t answer.'} It may have arrived or not.`
}

interface Around {
  drafts: Drafts
  pictures: Pictures
  talks(): Talks
  /** The person may be where nothing says it. */
  tell(one: NotSent): void
}

export class LeftBehind {
  /** The earliest first. */
  notSent = $state.raw<NotSent[]>([])
  readonly #around: Around

  constructor(around: Around) {
    this.#around = around
    for (const name of Object.keys(localStorage)) {
      if (!name.startsWith(started)) continue
      const kept = localStorage.getItem(name)
      const draft = read(kept)
      if (!draft) continue
      const why = JSON.parse(kept ?? '{}').why
      this.#add(
        draft,
        typeof why === 'string' ? why : 'The page was closed while it was on its way.',
      )
    }
    // Another tab has put it into its field, or Flab has it after all.
    addEventListener('storage', ({ key, newValue }) => {
      if (key?.startsWith(started) && newValue === null) this.#drop(key)
    })
  }

  /** It goes on without the person. `after` is what they sent after it, for the same conversation. */
  async goes(draft: Draft, sent: Promise<Talked>, after?: Draft) {
    this.#keep(draft)
    if (after) this.#keep(after)
    const made = this.#ends(draft, await sent)
    if (!after) return
    if (!made) return this.fails(after, 'The message before it didn’t get there.')
    const { text, key, along = [], pictures } = after
    const shown = pictures?.map(({ id }) => id)
    this.#ends(after, await this.#around.talks().write(made, text, key, along, shown))
  }

  /** Gives back the conversation that has it. */
  #ends(draft: Draft, result: Talked) {
    const made = result.result === 'done' ? result.conversation.ref.id : undefined
    const there = made ?? (result.result === 'refused' ? result.conversation : undefined)
    if (!there) {
      this.fails(draft, whyOf(result))
      return
    }
    this.#around.pictures.sent((draft.pictures ?? []).map(({ id }) => id))
    this.#forget(draft)
    return there
  }

  fails(draft: Draft, why: string) {
    this.#keep(draft, why)
    this.#add(draft, why)
    this.#around.tell({ draft, why })
  }

  /** Into the field of the next new one, in front of what is there. Gives back what `putBack` does. */
  putBack(id: string, { draft }: NotSent) {
    this.#forget(draft)
    return this.#around.drafts.comesBack(id, draft)
  }

  #add(draft: Draft, why: string) {
    this.notSent = [...this.notSent.filter((one) => one.draft.key !== draft.key), { draft, why }]
  }

  #drop(place: string) {
    this.notSent = this.notSent.filter(({ draft }) => placeOf(draft) !== place)
  }

  #forget(draft: Draft) {
    this.#drop(placeOf(draft))
    localStorage.removeItem(placeOf(draft))
  }

  #keep(draft: Draft, why?: string) {
    try {
      localStorage.setItem(placeOf(draft), JSON.stringify({ ...draft, ...(why && { why }) }))
    } catch {
      this.#around.drafts.lost = true
    }
  }
}
