/**
 * The notes of a product that would go to the workers of a run, for a form that starts one. Flab
 * looks again while the person writes, and the start says which ones the form showed: if others would
 * go by then, nothing starts. See `docs/decisions/0106-notes-of-a-product.md`.
 */
import { untrack } from 'svelte'
import type { FlabApi, NotesBefore, NotesWish } from './api.ts'

/** What a person changed. Apart, so that what was taken off never counts as ticked. */
export interface NotesChosen {
  /** On a stranger’s branch, where nothing else goes along. */
  ticked: string[]
  /** Taken off. */
  without: string[]
  /** Added by the person, as `<product>/<name>`, from any product. */
  added?: string[]
}

export const noneChosen = (): NotesChosen => ({ ticked: [], without: [] })

/** What a start says about them. */
export function notesOf(
  shown: NotesBefore | undefined,
  { ticked, without, added = [] }: NotesChosen,
) {
  const isThere = (name: string) => shown?.notes.some((note) => note.name === name) ?? false
  return {
    seen: shown?.seen ?? '',
    ...(shown?.is_stranger
      ? { ticked: [...ticked.filter(isThere), ...added] }
      : { without, ...(added.length > 0 && { ticked: added }) }),
  }
}

export class NotesGoing {
  /** Nothing until Flab has said it. */
  shown = $state.raw<NotesBefore>()
  #rounds = $state(0)

  /** `wish` is what would start. Without one, nothing is looked for. */
  constructor(api: FlabApi, wish: () => NotesWish | undefined) {
    let last: string | undefined
    $effect(() => {
      void this.#rounds
      const asked = wish()
      // Another product has others.
      if (asked?.product !== last) untrack(() => (this.shown = undefined))
      const isFirst = asked?.product !== last
      last = asked?.product
      if (!asked) return
      let isLate = false
      const look = () =>
        void api.runNotes(asked).then(
          (found) => {
            if (!isLate) this.shown = found
          },
          // Whatever is wrong with the product, the start says it.
          () => {
            if (!isLate) this.shown = undefined
          },
        )
      // Not at every letter.
      const soon = setTimeout(look, isFirst ? 0 : 400)
      return () => {
        isLate = true
        clearTimeout(soon)
      }
    })
  }

  /** Those of a moment ago may not be the ones any more. */
  again() {
    this.#rounds += 1
  }

  /** Changes with what the person sees of them. */
  get sign() {
    const { notes = [], listed = 0, is_stranger = false } = this.shown ?? {}
    return notes.length > 0 || listed > 0
      ? `${is_stranger} ${notes.map(({ name }) => name).join(' ')}`
      : null
  }
}
