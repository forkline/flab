/**
 * The notes of the product that a new conversation is about, and those that are put on its work item,
 * as cards that the person sees before they go, and can take off. See
 * `docs/decisions/0106-notes-of-a-product.md`.
 */
import type { Ref } from '@forkline/flab-tool'
import type { FlabApi } from '../api.ts'
import { type Drafts, newOne } from './drafts.svelte.ts'
import type { Card } from './source.ts'

export function createNotesCard(api: FlabApi, drafts: Drafts, failed: (why: string) => void) {
  /** What the cards were last put there for. Taken off, one stays off until this changes. */
  let last = ''
  /** What they are about, to take them off again. */
  let added: string[] = []
  let isLoading = $state(false)

  function drop() {
    for (const id of added) {
      const at = drafts
        .of(newOne)
        ?.along?.findIndex(({ about }) => about?.kind === 'flab/note' && about.id === id)
      if (at !== undefined && at >= 0) drafts.detach(newOne, at, true)
    }
    added = []
  }

  return {
    /** The first message would go without them, so it waits. */
    get isLoading() {
      return isLoading
    },
    async keep(product: string, work: string | undefined) {
      // Without a product, only those that are put on the work item.
      const id = product ? `+${product}${work ? `/${work}` : ''}` : work ? `+/${work}` : ''
      if (id === last) return
      last = id
      isLoading = !!id
      if (!id) return drop()
      const thing: Ref = { connection: 'local', kind: 'flab/note', id }
      try {
        const result = await api.talks.along([thing])
        if (id !== last) return
        drop()
        if (result.result !== 'done') {
          failed(result.reason ?? 'Flab didn’t answer, so the notes aren’t with your message.')
          return
        }
        // A product without notes has no card.
        const left = drafts.attach(newOne, result.cards, true)
        added = result.cards
          .filter((card) => !left.includes(card))
          .map((card) => (card.about as unknown as Ref).id)
        const [out] = result.left_out
        if (out) failed(`The notes aren’t with your message: ${out.reason}.`)
        else if (left.length > 0) failed('Not all notes are with your message: too many cards.')
      } catch (error) {
        if (id === last) failed(`The notes aren’t with your message. ${(error as Error).message}`)
      } finally {
        if (id === last) isLoading = false
      }
    },
    /** Whether this is one that was put there by itself. */
    has({ about }: Card) {
      return about?.kind === 'flab/note' && added.includes(about.id)
    },
    /** The message went, so the next one gets them again. */
    sent() {
      last = ''
      added = []
    },
  }
}
