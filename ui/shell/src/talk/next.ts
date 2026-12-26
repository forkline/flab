/**
 * What a person wrote in “Next step”, for each conversation. It stays in this browser until the
 * thing is made, so closing the form loses nothing.
 */
import type { NotesChosen } from '../notes-going.svelte.ts'
import type { NewNext, Wrote } from './source.ts'

export interface Form {
  /** A note of a product is written in Flab's form for those, which this one opens. */
  make: NewNext['make'] | 'note'
  /** Only if the person changed it. */
  title?: string | undefined
  /** Only if the person or the engine wrote it. Without it, Flab puts it together again. */
  text?: string | undefined
  wrote: Wrote
  product?: string | undefined
  factory?: string | undefined
  /** What the person changed about the notes of the product that a run gets. */
  notes?: NotesChosen | undefined
  /** Where a run starts. */
  from: 'commit' | 'copy'
  /** Stands for exactly this wish, so that pressing again can’t make a second thing. */
  key: string
  /** The message that asked the engine, until its answer is here or the person dealt with it. */
  asked?: string | undefined
  /** What the engine wrote while the person’s own words were in the text. */
  offered?: string | undefined
}

const placeOf = (id: string) => `next ${id}`

export const fresh = (): Form => ({
  make: 'work',
  wrote: 'flab',
  from: 'commit',
  key: crypto.randomUUID(),
})

export function load(id: string): Form {
  try {
    const kept = JSON.parse(localStorage.getItem(placeOf(id)) ?? 'null') as Partial<Form> | null
    if (kept && typeof kept.key === 'string') return { ...fresh(), ...kept }
  } catch {
    // Something else wrote there.
  }
  return fresh()
}

/** Says whether the browser kept it. */
export function keep(id: string, form: Form | undefined) {
  try {
    if (form) localStorage.setItem(placeOf(id), JSON.stringify(form))
    else localStorage.removeItem(placeOf(id))
    return true
  } catch {
    return false
  }
}
