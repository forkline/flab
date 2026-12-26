/** The wish for Flab's own form of a note. Whatever asks, only the person can commit there. */

export interface NoteWish {
  product?: string | undefined
  /** An existing note. Without it, a new one. */
  name?: string | undefined
  /** What a new one begins with. */
  title?: string | undefined
  text?: string | undefined
  question?: string | undefined
  options?: string | undefined
  answer?: string | undefined
  /** Addresses, one on each line. */
  from?: string | undefined
  /** A file of an existing one that has a new name. */
  moved?: { from: string; to: string } | undefined
}

export const noteForm = $state<{
  open?: { of: NoteWish; answer(saved: string | null): void } | undefined
}>({})

/** The id of the note that was committed, or null. */
export function writeNote(of: NoteWish): Promise<string | null> {
  if (noteForm.open) return Promise.resolve(null)
  return new Promise((resolve) => {
    noteForm.open = {
      of,
      answer(saved) {
        noteForm.open = undefined
        resolve(saved)
      },
    }
  })
}
