import type { Contract, Flab, Values, Work } from '@forkline/flab-tool'
import { valuesOf } from './values.ts'

/** What somebody wrote into the form of an item, and the item as they started from it. */
export interface Draft {
  base: Work
  values: Values
}

interface Written {
  /** In the form, and not saved. */
  draft?: Draft
  /** What they chose not to save. It waits in case that was a slip. */
  away?: Draft
}

/**
 * Nothing that somebody wrote goes without a way back, also when the page is loaded again. So it is
 * kept in Flab, by the id of the item.
 */
export function drafts(store: Flab<Contract>['store']) {
  const all = new Map<string, Written>()
  /** What Flab has, or is about to have. */
  const sent = new Map<string, string>()
  const sending = new Set<string>()

  const of = (id: string) => {
    const written = all.get(id) ?? {}
    all.set(id, written)
    return written
  }

  const changed = (draft: Draft | undefined) =>
    draft !== undefined &&
    // A form has not always all the fields.
    Object.entries(draft.values).some(([name, value]) => valuesOf(draft.base)[name] !== value)

  const json = (id: string) => {
    const { draft, away } = of(id)
    const kept: Written = { draft: changed(draft) ? draft : undefined, away }
    return kept.draft || kept.away ? JSON.stringify(kept) : 'null'
  }

  /** One at a time for each item, and always with the newest. */
  async function keep(id: string) {
    if (sending.has(id)) return
    sending.add(id)
    for (let next = json(id); next !== (sent.get(id) ?? 'null'); next = json(id)) {
      sent.set(id, next)
      await store.set(`written:${id}`, JSON.parse(next)).catch(() => {})
    }
    sending.delete(id)
  }

  return {
    /** Asks Flab for what it has, once. */
    async recall(id: string) {
      if (all.has(id)) return
      const kept = await store.get<Written>(`written:${id}`)
      // Something may have been written while Flab was asked.
      if (all.has(id)) return
      all.set(id, kept ?? {})
      sent.set(id, json(id))
    },
    get: (id: string) => all.get(id)?.draft,
    isUnsaved: (id: string) => changed(all.get(id)?.draft),
    isAway: (id: string) => all.get(id)?.away !== undefined,
    set(id: string, draft: Draft) {
      of(id).draft = draft
      void keep(id)
    },
    /** It is saved, or there was nothing in it. */
    done(id: string) {
      of(id).draft = undefined
      void keep(id)
    },
    putAway(id: string) {
      const written = of(id)
      if (changed(written.draft)) written.away = written.draft
      written.draft = undefined
      void keep(id)
    },
    getBack(id: string) {
      const written = of(id)
      written.draft = written.away ?? written.draft
      written.away = undefined
      void keep(id)
    },
  }
}

export type Drafts = ReturnType<typeof drafts>
