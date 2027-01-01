import type {
  Published,
  Query,
  QueryAnswer,
  Ref,
  SharedRecord,
  WriteResult,
} from '@forkline/flab-tool'
import { answer } from '@forkline/flab-tool/query'
import type { FlabApi, NewEvent, Reader, Write } from './api.ts'

/** As the core has it, for one record. */
const largest = 256 * 1024
/** Of everything that a preview wrote since it opened. It is in the memory of Flab's page. */
const mostOfAll = 20_000_000

const keyOf = ({ connection, kind, id }: Ref) => JSON.stringify([connection, kind, id])
const copied = <T>(value: T): T => JSON.parse(JSON.stringify(value))

/**
 * Flab as a preview sees it. What the tool writes, keeps or publishes stays in here, over what really
 * is there, and goes with the preview. Nothing here calls what writes. One that `isNew` has kept
 * nothing yet: what is there under its name is from another tool. See
 * `docs/decisions/0015-three-ways-to-make-a-tool.md#a-preview-opens-at-once-because-it-cant-do-anything`.
 */
export function copyOf(api: FlabApi, tool: string, isNew = false): FlabApi {
  const values = new Map<string, string>()
  /** What was made or changed here. `null` was removed. */
  const records = new Map<string, SharedRecord | null>()
  const events: Published[] = []
  const listeners = new Set<{ names: string[]; hear(event: Published): void }>()
  const readers = new Set<{ kinds: Set<string>; tell(): void }>()
  const by = { who: 'tool' as const, claimed_name: tool, through: 'page' as const }

  let used = 0

  /** A preview that writes in a loop would fill the memory of the page. */
  function makeRoomFor(text: string) {
    used += text.length
    if (used > mostOfAll)
      throw new Error('Refused: a preview can keep at most 20 MB. Open it again to begin anew.')
  }

  const hasOf = (kind: string) => [...records.keys()].some((key) => JSON.parse(key)[1] === kind)

  /** With what is only here, the newest first, as Flab has them. */
  function over(kind: string, there: SharedRecord[]) {
    const known = new Set(there.map(({ ref }) => keyOf(ref)))
    const kept = there.flatMap((record) => {
      const here = records.get(keyOf(record.ref))
      return here === null ? [] : (here ?? record)
    })
    const added = [...records.values()].filter(
      (record): record is SharedRecord =>
        record?.ref.kind === kind && !known.has(keyOf(record.ref)),
    )
    return [...added.reverse(), ...kept]
  }

  function reader(mayRead: 'flab' | string[], changed: () => void, isSeen?: () => boolean): Reader {
    const kinds = new Set<string>()
    let isOpen = true
    const close = () => {
      isOpen = false
      readers.delete(me)
      real.close()
    }
    const me = {
      kinds,
      tell() {
        if (!isOpen) return
        close()
        changed()
      },
    }
    const real = api.reader(mayRead, me.tell, isSeen)
    readers.add(me)
    /** Before it asks, so that a change on the way is told too. */
    const reads = (kind: string) => void (isOpen && kinds.add(kind))
    return {
      ...real,
      close,
      async read(ref, offset) {
        reads(ref.kind)
        const here = records.get(keyOf(ref))
        if (here) return copied(here)
        if (here === null) throw new Error(missing(ref))
        return real.read(ref, offset)
      },
      async list(kind, of) {
        reads(kind)
        const there = await real.list(kind, of)
        return hasOf(kind) ? copied(over(kind, there as SharedRecord[])) : there
      },
      async query(query: Query): Promise<QueryAnswer> {
        reads(query.from)
        // Flab's own answer explains what is wrong in a query, also if it isn't used.
        const there = await real.query(query)
        if (!hasOf(query.from)) return there
        const all = over(query.from, (await real.list(query.from, null)) as SharedRecord[])
        const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
        return copied(answer(query, all, { now: Date.now(), timeZone }))
      },
    }
  }

  const missing = ({ kind, id }: Ref) => `Flab has no record of ${kind} "${id}"`

  async function recordNow(ref: Ref): Promise<SharedRecord | undefined> {
    const here = records.get(keyOf(ref))
    if (here !== undefined) return here ?? undefined
    const real = api.reader([ref.kind], () => {})
    try {
      return (await real.read(ref)) as SharedRecord
    } catch {
      return undefined
    } finally {
      real.close()
    }
  }

  function put(ref: Ref, record: SharedRecord | null) {
    records.set(keyOf(ref), record)
    // Whoever is told closes its reader, and opens another one.
    for (const one of [...readers]) if (one.kinds.has(ref.kind)) one.tell()
  }

  const refused = (reason: string) => ({ result: 'refused' as const, reason })

  async function write(_: string, change: Write): Promise<WriteResult> {
    const at = new Date().toISOString()
    if (change.type !== 'remove') {
      const text = JSON.stringify(change.data)
      if (text.length > largest) return refused(`a record can have at most ${largest / 1024} KB`)
      makeRoomFor(text)
    }
    if (change.type === 'create') {
      const { kind, as, data } = change
      if (as !== undefined && !as.trim())
        return refused(`An empty text can’t be the id of a ${kind}.`)
      const ref: Ref = { connection: 'local', kind, id: as ?? crypto.randomUUID() }
      if (await recordNow(ref)) return refused(`there is already a ${kind} with the id "${ref.id}"`)
      put(ref, {
        ref,
        data: copied(data) as SharedRecord['data'],
        revision: 1,
        created: at,
        created_by: by,
        problems: [],
      })
      return { result: 'done', ref, revision: 1 }
    }
    const { ref, revision } = change
    const now = await recordNow(ref)
    if (!now) return refused(missing(ref))
    if (now.revision !== revision) {
      const reason = `${ref.kind} "${ref.id}" is at revision ${now.revision}, and this was based on ${revision}. Read it again`
      return { result: 'outdated', reason }
    }
    const next = revision + 1
    put(
      ref,
      change.type === 'remove'
        ? null
        : {
            ...now,
            data: copied(change.data) as SharedRecord['data'],
            revision: next,
            changed: at,
            changed_by: by,
          },
    )
    return { result: 'done', ref, revision: next }
  }

  return {
    ...api,
    reader,
    write,
    async publish(_, { event, about, data }: NewEvent) {
      makeRoomFor(JSON.stringify(data))
      const one = {
        id: `preview-${events.length + 1}`,
        at: new Date().toISOString(),
        by,
        event,
        about,
        data: copied(data) as Published['data'],
      }
      events.push(one)
      for (const { names, hear } of [...listeners]) if (names.includes(event)) hear(one)
    },
    async events(name) {
      return [...(await api.events(name)), ...events.filter(({ event }) => event === name)]
    },
    listen(names, hear) {
      const listener = { names, hear }
      listeners.add(listener)
      const deaf = api.listen(names, hear)
      return () => {
        listeners.delete(listener)
        deaf()
      }
    },
    load: async (name, key) => values.get(key) ?? (isNew ? null : api.load(name, key)),
    async save(_, key, json) {
      makeRoomFor(json)
      values.set(key, json)
    },
    // Looking at a preview isn't looking at a conversation.
    sawConversation: () => {},
    // What the person did with one is nobody else's business.
    attention: undefined,
  }
}
