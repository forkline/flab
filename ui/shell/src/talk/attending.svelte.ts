/** All conversations, and what the person did with each, for the lists that Flab draws itself. */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { onDestroy } from 'svelte'
import type { Attended, Attending, Fact, FlabApi } from '../api.ts'
import type { Looked } from '../opened.ts'
import { watched } from '../watched.svelte.ts'
import { nextBack } from './listed.ts'
import type { TalkServices } from './services.ts'

/** The core gives no more at once. The newest are those that began last. */
export const most = 500

const local = (kind: string, id: string): Ref => ({ connection: 'local', kind, id })

/** Reads them again whenever something changes. Call it while the component is made. */
export function attending(api: FlabApi, attention: Attending, services: TalkServices) {
  const read = watched(
    api,
    (reader) =>
      reader.list('flab/conversation', local('flab/limit', String(most))) as Promise<
        ConversationSummary[]
      >,
  )
  onDestroy(() => read.close())

  let known = $state.raw<Record<string, Attended>>()
  let looked = $state.raw<Looked>()
  let problem = $state('')
  let reads = 0
  async function readAttention() {
    const mine = ++reads
    const [did, saw] = await Promise.allSettled([attention.read(), attention.looked()])
    if (mine !== reads) return
    looked = saw.status === 'fulfilled' ? saw.value : { opened: {}, on: {} }
    if (did.status === 'fulfilled') known = did.value
    else known ??= {}
    problem = did.status === 'fulfilled' ? '' : String(did.reason)
  }
  void readAttention()
  onDestroy(attention.onChange(() => void readAttention()))

  /** Pinned ones and those put off that began before all of these. "Later" is a promise. */
  const far = $derived.by(() => {
    if (!read.value || !known) return ''
    const there = new Set(read.value.map(({ ref }) => ref.id))
    const missing = Object.entries(known).filter(
      ([id, { pinned, later }]) => (pinned || later) && !there.has(id),
    )
    return missing.map(([id]) => id).join(' ')
  })
  let fetched = $state.raw<ConversationSummary[]>([])
  $effect(() => {
    const ids = far.split(' ').filter(Boolean)
    if (ids.length === 0) return
    const one = watched(api, async (reader) => {
      const all = await Promise.allSettled(
        ids.map(
          (id) => reader.read(local('flab/conversation', id)) as Promise<ConversationSummary>,
        ),
      )
      return all.flatMap((answer) => (answer.status === 'fulfilled' ? [answer.value] : []))
    })
    $effect(() => {
      fetched = one.value ?? []
    })
    return () => {
      one.close()
      fetched = []
    }
  })

  const all = $derived.by(() => {
    const byId = new Map((read.value ?? []).map((one) => [one.ref.id, one]))
    for (const one of [...services.asking, ...fetched])
      if (!byId.has(one.ref.id)) byId.set(one.ref.id, one)
    return [...byId.values()]
  })

  let now = $state(Date.now())
  $effect(() => {
    const look = () => {
      if (document.visibilityState === 'visible') now = Date.now()
    }
    const timer = setInterval(look, 20_000)
    document.addEventListener('visibilitychange', look)
    return () => {
      clearInterval(timer)
      document.removeEventListener('visibilitychange', look)
    }
  })
  $effect(() => {
    const next = nextBack(known ?? {}, now)
    // The timer above is enough for one that is far away.
    if (next === undefined || next - now > 60_000) return
    const timer = setTimeout(() => {
      now = Date.now()
    }, next - now)
    return () => clearTimeout(timer)
  })

  return {
    /** Missing until they are read. */
    get read() {
      return read.value
    },
    /** Why there is nothing newer. */
    get unread() {
      return read.problem
    },
    get known() {
      return known
    },
    get looked() {
      return looked
    },
    /** Why what the person did can't be read. The conversations are there all the same. */
    get problem() {
      return problem
    },
    get all() {
      return all
    },
    /** It goes on by itself, so that times and what comes back are right. */
    get now() {
      return now
    },
    async write(id: string, fact: Fact) {
      const did = await attention.attend(id, fact)
      // A look that is on its way may not have this yet. The event brings another one.
      reads++
      known = { ...known, [id]: did }
      now = Date.now()
      void readAttention()
      return did
    },
  }
}

export type All = ReturnType<typeof attending>
