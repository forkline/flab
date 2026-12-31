import type { Notes, Query, QueryAnswer, Ref, WorkChange } from '@forkline/flab-tool'
import { periodOf } from '@forkline/flab-tool/query'
import type {
  Connection,
  DayFile,
  FlabApi,
  LocalTools,
  LocalWorkspaces,
  Reader,
  Source,
} from './api.ts'
import { createLooking } from './connections.ts'
import { createFollowing } from './following.ts'
import { createGate } from './gate.ts'
import { createDelivery } from './shared.ts'
import { isThere } from './talk/there.ts'

/** What was read once and is kept until it changes, however many tools show it. */
interface Entry {
  kind: string
  /** Missing for a list. */
  id?: string
  load(): Promise<unknown>
  /** The answer, or the one that is on its way. Missing if it's outdated. */
  answer?: Promise<Answer>
  /** It goes on elsewhere, and only looking says what is new. */
  isElsewhere?: boolean | undefined
  /** It's asked elsewhere, and only so often. */
  slow?: Slow
  /** Goes up each time it may have changed. */
  version: number
  /** In whose turns it is read again now. */
  checking: Set<Turns>
  /** Milliseconds between two looks, for what is expensive. Missing means right away. */
  pause?: number
  /** When it was asked for last. */
  asked: number
  /** Each reader, with what it got. */
  readers: Map<Told, string | undefined>
}

/** `text` is what tells two answers apart. */
type Answer = { value: unknown; text: string } | { error: unknown; text: string }

interface Told {
  tell(): void
  /** Whether it is on the screen. */
  isSeen(): boolean
  isTool: boolean
}

interface Turns {
  here: ReturnType<typeof createGate>
  /** For what is asked elsewhere. */
  there: ReturnType<typeof createGate>
}

const createTurns = ({ all, there }: typeof mostAgain): Turns => ({
  here: createGate(all - there),
  there: createGate(there),
})

interface Slow {
  /** Milliseconds between two looks. */
  every: number
  /** When the last one began. */
  asked: number
  /** A connection still hadn't answered, so the next look comes sooner. */
  isAsking: boolean
  /** What the last one gave. */
  last?: unknown[]
}

/** Flab sends no events for these. */
const silent = (kind: string) =>
  ['flab/product', 'flab/repository', 'flab/factory', 'flab/day', 'flab/note'].includes(kind)
/** The daily file changes in the person's editor, and at midnight it's another one. */
const pauseOfDays = 5_000
/** A query looks at everything of a kind, so many small changes make one look. */
const pauseOfQueries = 1_000
/** The core asks the service less often than this, if nothing works there. */
const pauseThere = 4_000
/** How soon to look again while a connection hasn't answered yet. */
const pauseAsking = 10_000
/** How often the page looks at what starts by itself, while it is on the screen. */
const pauseOfAutomations = 60_000
/**
 * After a change, so many answers are asked for again at a time, whatever they are, and `there` of
 * those go to a connection, which can be slow. The others don't wait for them.
 */
const mostAgain = { all: 20, there: 5 }
/**
 * What only tools read has its own turns, so nothing that they read, and nothing in it that hangs,
 * holds up what Flab itself shows. A browser has six connections to Flab, and these leave some free.
 */
const mostAgainForTools = { all: 4, there: 2 }
/** Nobody has the services asked more often than this, whatever a tool says is good enough. */
const leastWithin = 60
/** Under which name the page keeps when each conversation was last on the screen. */
const opened = ['flab/opened', 'conversations'] as const
/** So many are kept. */
const mostOpened = 500
/** How long an answer stays without a reader. Whoever is told of a change reads again right after. */
const patience = 1_000
/** Flab doesn't tell everything about these, such as a folder with a name that can't be used. */
const partlySilent = (kind: string) =>
  silent(kind) || kind === 'flab/tool' || kind === 'flab/workspace'

/**
 * Keeps what is on the page up to date. When an event says that something changed, this reads it
 * again and compares. Only readers of something that really is different now are told.
 */
export function createData(source: Source): FlabApi {
  const entries = new Map<string, Entry>()
  const connections = new Set<(now: Connection) => void>()
  let connection: Connection = 'connecting'
  const delivery = createDelivery(source.published)
  // Tickets are kept nowhere, so no event says that they changed. Looking does.
  const looking =
    source.connections &&
    createLooking(source.connections, () => {
      // A connection that answered can have shown repositories.
      for (const entry of entries.values())
        if (entry.kind === 'flab/ticket' || entry.kind === 'flab/repository') outdated(entry)
    })
  const following = createFollowing(source.news)
  const turns = createTurns(mostAgain)
  const turnsOfTools = createTurns(mostAgainForTools)

  function entryFor(
    key: string,
    make: () => Pick<Entry, 'kind' | 'id' | 'load' | 'pause' | 'isElsewhere' | 'slow'>,
  ) {
    let entry = entries.get(key)
    if (!entry) {
      entry = { ...make(), version: 0, checking: new Set(), asked: -Infinity, readers: new Map() }
      entries.set(key, entry)
    }
    return entry
  }

  function ask(entry: Entry): Promise<Answer> {
    if (entry.answer) return entry.answer
    entry.asked = performance.now()
    const answer = entry.load().then(
      (value): Answer => ({ value, text: JSON.stringify(value) }),
      (error): Answer => ({ error, text: `failed: ${error}` }),
    )
    entry.answer = answer
    void answer.then((result) => {
      // Without events, nobody would say when it's outdated.
      const keep = connection === 'live' && !silent(entry.kind) && !('error' in result)
      if (!keep && entry.answer === answer) entry.answer = undefined
    })
    return answer
  }

  let days: ReturnType<typeof setInterval> | undefined

  /** Looks at the daily file again and again, as long as somebody reads it. */
  function lookAtDays() {
    days ??= setInterval(() => {
      // A factory is a file too, which the person's editor changes.
      const all = [...entries.values()].filter(
        ({ kind, id }) =>
          kind === 'flab/day' ||
          kind === 'flab/note' ||
          (kind === 'flab/factory' && id !== undefined),
      )
      if (all.length === 0) {
        clearInterval(days)
        days = undefined
      }
      if (document.visibilityState === 'hidden' || connection !== 'live') return
      for (const entry of all) outdated(entry)
    }, pauseOfDays)
  }

  let there: ReturnType<typeof setInterval> | undefined

  /** No event says that something happens elsewhere, so this looks while somebody reads it. */
  function lookThere() {
    there ??= setInterval(() => {
      const all = [...entries.values()].filter(({ isElsewhere }) => isElsewhere)
      if (all.every(({ readers }) => readers.size === 0)) {
        clearInterval(there)
        there = undefined
      }
      if (document.visibilityState === 'hidden' || connection !== 'live') return
      for (const entry of all) outdated(entry)
    }, pauseThere)
  }

  let slow: ReturnType<typeof setInterval> | undefined

  const isShown = ({ readers }: Entry) =>
    document.visibilityState !== 'hidden' && [...readers.keys()].some((one) => one.isSeen())

  /** Asks what is asked only so often, if it's time and somebody has it on the screen. */
  function lookSlowly() {
    let isKept = false
    for (const entry of entries.values()) {
      const { slow: look, readers } = entry
      if (!look || readers.size === 0) continue
      isKept = true
      const every = look.isAsking ? pauseAsking : look.every
      if (connection === 'live' && performance.now() - look.asked >= every && isShown(entry)) {
        outdated(entry)
      }
    }
    if (isKept) return
    clearInterval(slow)
    slow = undefined
    document.removeEventListener('visibilitychange', lookSlowly)
  }

  function keepLooking() {
    if (slow !== undefined) return
    slow = setInterval(lookSlowly, 2_000)
    // Who comes back after a long time sees it asked at once.
    document.addEventListener('visibilitychange', lookSlowly)
  }

  /**
   * Every connection with all its agents. Nothing is asked while nobody has it on the screen, also
   * if something else makes a tool read again.
   */
  function slowEntry(
    key: string,
    every: number,
    kind: 'flab/connection' | 'flab/automation',
    of: Ref | null,
    notAsked: () => Promise<unknown>,
  ) {
    let entry = entries.get(key)
    if (entry) return entry
    const look: Slow = { every, asked: -Infinity, isAsking: false }
    const made: Entry = entryFor(key, () => ({
      kind,
      slow: look,
      async load() {
        if (!isShown(made)) return look.last ?? notAsked()
        look.asked = performance.now()
        const all = (await source.list(kind, of)) as { asking?: boolean }[]
        look.isAsking = all.some(({ asking }) => asking)
        look.last = all
        return all
      },
    }))
    entry = made
    return entry
  }

  /** Before the first look, nobody may take an empty list for "nothing there". */
  const notAsked = async () =>
    (await source.list('flab/connection', null)).map((one) => ({
      ...(one as object),
      state: 'asking',
      asking: true,
      agents: [],
    }))

  async function openedConversations(): Promise<Record<string, string>> {
    const kept = await source.load(...opened).catch(() => null)
    return kept === null ? {} : JSON.parse(kept)
  }

  /** One after the other, so that none overwrites what another one added. */
  let keeping = Promise.resolve()

  function sawConversation(id: string) {
    keeping = keeping
      .then(async () => {
        const all = { ...(await openedConversations()), [id]: new Date().toISOString() }
        const newest = Object.entries(all).sort(([, a], [, b]) => b.localeCompare(a))
        const kept = Object.fromEntries(newest.slice(0, mostOpened))
        await source.save(...opened, JSON.stringify(kept))
        for (const entry of entries.values()) {
          if (entry.kind === 'flab/conversation' && entry.id === undefined) outdated(entry)
        }
      })
      // Then it shows as not opened, which only shows it once more.
      .catch(() => {})
  }

  /** A conversation also says when the person last had it on the screen. */
  async function queried(query: Query) {
    const found = await source.query(query)
    if (query.from !== 'flab/conversation') return found
    const seen = await openedConversations()
    const rows = found.rows.map((row) => {
      const at = row.ref && seen[row.ref.id]
      return at ? { ...row, data: { ...row.data, opened: at } } : row
    })
    return { ...found, rows }
  }

  function outdated(entry: Entry) {
    entry.version++
    entry.answer = undefined
    void check(entry)
  }

  /** Reads it again, and tells whoever has another answer. */
  async function check(entry: Entry) {
    const mine = [...entry.readers.keys()].every(({ isTool }) => isTool) ? turnsOfTools : turns
    // Flab doesn't wait behind the tools for what one of them asked for before it.
    if (entry.checking.has(mine)) return
    entry.checking.add(mine)
    let version = entry.version
    do {
      const early = entry.asked + (entry.pause ?? 0) - performance.now()
      if (early > 0) await new Promise((resolve) => setTimeout(resolve, early))
      const now = async () => {
        version = entry.version
        return entry.readers.size === 0 ? undefined : ask(entry)
      }
      const gate = entry.isElsewhere || entry.slow ? mine.there : mine.here
      const answer = await gate(now)
      if (!answer) break
      const { text } = answer
      for (const [reader, got] of [...entry.readers]) {
        // Without an answer yet, it gets this one or looks again itself.
        if (got !== undefined && got !== text) reader.tell()
      }
    } while (version !== entry.version)
    entry.checking.delete(mine)
  }

  source.follow({
    changed(event, ref) {
      const [, what] = event.split('.')
      if (event === 'event.published') return delivery.look()
      // Nothing that is read here has what you did with a conversation, so no tool learns that you did.
      if (event === 'attention.changed') return
      if (ref.kind === 'flab/connection') {
        for (const entry of entries.values())
          if (entry.kind === 'flab/connection' || entry.kind === 'flab/repository') outdated(entry)
        return looking?.soon()
      }
      if (ref.kind === 'flab/conversation') {
        following.wake(ref.id)
        // What it has on a connection follows from its record.
        for (const entry of entries.values())
          if (entry.kind === 'flab/connection' && entry.id === ref.id) outdated(entry)
      }
      // A press for one elsewhere, also from another tab.
      if (event === 'change.changed') {
        following.wake(ref.id)
        for (const entry of entries.values())
          if (entry.isElsewhere && entry.id === ref.id) outdated(entry)
      }
      // Only what somebody said, which nobody has read here. The rest is as it was.
      if (event === 'conversation.grew') return
      for (const entry of entries.values()) {
        const same = entry.kind === ref.kind && (entry.id === undefined || entry.id === ref.id)
        // An item says how many are below it, and no event of its own says that this changed.
        const above = entry.kind === 'flab/work' && ref.kind === 'flab/work'
        // A product names its runs.
        const runs = entry.kind === 'flab/product' && ref.kind === 'flab/run' && what !== 'changed'
        const counts = entry.kind === 'flab/kind' && event.startsWith('record.')
        // What a panel may start with depends on the inputs that its tool has.
        const panels = entry.kind === 'flab/workspace' && ref.kind === 'flab/tool'
        // A ticket says how the work item made from it is, and what works on it.
        const tickets =
          entry.kind === 'flab/ticket' &&
          ['flab/work', 'flab/run', 'flab/conversation'].includes(ref.kind)
        if (same || above || runs || counts || panels || tickets) outdated(entry)
      }
    },
    reset() {
      delivery.look()
      looking?.soon()
      following.wake()
      for (const entry of entries.values()) outdated(entry)
    },
    connection(now) {
      const back = connection !== 'live' && now === 'live'
      connection = now
      // What failed meanwhile can work now. Changes come as events, or as a reset.
      if (back) {
        delivery.look()
        following.wake()
        for (const entry of entries.values()) {
          const failed = [...entry.readers.values()].some((got) => got?.startsWith('failed'))
          if (failed || silent(entry.kind)) outdated(entry)
        }
      }
      for (const show of connections) show(now)
    },
  })

  function forget() {
    for (const [key, entry] of entries) if (entry.readers.size === 0) entries.delete(key)
  }

  /**
   * What was written to a work item is read anew, also before an event says that it changed. The
   * next look would otherwise get what was there before.
   */
  async function written<T>(id: string, write: Promise<T>): Promise<T> {
    const answer = await write
    for (const entry of entries.values())
      if (entry.kind === 'flab/work' && entry.id === id) outdated(entry)
    return answer
  }

  function reader(reads: 'flab' | string[], changed: () => void, isSeen = () => true): Reader {
    // Evidence of a conversation is a part of it.
    const onlyOfRuns = reads !== 'flab' && !reads.includes('flab/conversation')
    let open = true
    const mine = new Set<Entry>()
    const me: Told = {
      isSeen,
      isTool: reads !== 'flab',
      tell() {
        if (!open) return
        close()
        changed()
      },
    }

    function close() {
      open = false
      for (const entry of mine) entry.readers.delete(me)
      setTimeout(forget, patience)
    }

    async function get(entry: Entry) {
      if (open && !entry.readers.has(me)) {
        mine.add(entry)
        entry.readers.set(me, undefined)
      }
      const { version } = entry
      const answer = await ask(entry)
      if (open) {
        entry.readers.set(me, answer.text)
        // It changed on the way, and whoever looked then found no answer to compare.
        if (version !== entry.version) void check(entry)
      }
      if ('error' in answer) throw answer.error
      return answer.value
    }

    return {
      read(ref, offset) {
        // Evidence is large and doesn't change once it's complete, so nobody keeps it.
        if (ref.kind === 'flab/evidence') return source.read(ref, offset, onlyOfRuns)
        const { connection, kind, id } = ref
        if (kind === 'flab/day' || kind === 'flab/factory' || kind === 'flab/note') lookAtDays()
        const isElsewhere =
          (kind === 'flab/conversation' && isThere(ref)) || kind === 'flab/connection'
        if (isElsewhere) lookThere()
        return get(
          entryFor(JSON.stringify(['read', connection, kind, id]), () => ({
            kind,
            id,
            isElsewhere,
            load: () => source.read(ref),
          })),
        )
      },
      list(kind, asked) {
        const isWithin = kind === 'flab/connection' && asked?.kind === 'flab/within'
        const seconds = Math.ceil(Number(asked?.id)) || leastWithin
        const within = Math.min(Math.max(leastWithin, seconds), 86_400)
        const of = isWithin ? { ...asked, id: String(within) } : asked
        const key = JSON.stringify(['list', kind, of?.connection, of?.kind, of?.id])
        const slow =
          isWithin && of
            ? slowEntry(key, within * 1_000, kind, of, notAsked)
            : kind === 'flab/automation'
              ? // Flab's core asks a connection less often than the page looks.
                slowEntry(key, pauseOfAutomations, kind, null, async () => [])
              : undefined
        if (slow) {
          const answer = get(slow)
          keepLooking()
          return answer as Promise<unknown[]>
        }
        // Notes are files too, which the person's editor changes.
        if (kind === 'flab/note') lookAtDays()
        // What a conversation has there goes on there, so it is looked at again.
        const isElsewhere = kind === 'flab/connection' && of !== null && of !== undefined
        if (isElsewhere) lookThere()
        const entry = entryFor(key, () => ({
          kind,
          ...(isElsewhere && { id: of.id, isElsewhere }),
          load: () => source.list(kind, of),
        }))
        return get(entry) as Promise<unknown[]>
      },
      history(ref) {
        const { connection, kind, id } = ref
        const key = JSON.stringify(['history', connection, kind, id])
        const entry = entryFor(key, () => ({ kind, id, load: () => source.history(ref) }))
        return get(entry) as Promise<WorkChange[]>
      },
      notes(ref, before) {
        const { connection, kind, id } = ref
        const key = JSON.stringify(['notes', connection, kind, id, before])
        const load = () => source.notes(ref, before)
        return get(entryFor(key, () => ({ kind, id, load }))) as Promise<Notes>
      },
      query(query) {
        // An answer from yesterday isn't one for today.
        const key = JSON.stringify(['query', query, periodOf(query)])
        const entry = entryFor(key, () => ({
          kind: query.from,
          pause: pauseOfQueries,
          load: () => queried(query),
        }))
        return get(entry) as Promise<QueryAnswer>
      },
      dayFile() {
        lookAtDays()
        const entry = entryFor('day file', () => ({ kind: 'flab/day', load: source.dayFile }))
        return get(entry) as Promise<DayFile>
      },
      tools() {
        const entry = entryFor('tools', () => ({ kind: 'flab/tool', load: source.tools }))
        return get(entry) as Promise<LocalTools>
      },
      workspaces() {
        const entry = entryFor('workspaces', () => ({
          kind: 'flab/workspace',
          load: source.workspaces,
        }))
        return get(entry) as Promise<LocalWorkspaces>
      },
      close,
    }
  }

  return {
    reader,
    sawConversation,
    act: source.act,
    start: source.start,
    look: source.look,
    runNotes: source.runNotes,
    readLine: source.readLine,
    makeWork: source.makeWork,
    setLinks: source.setLinks,
    setProductNotes: source.setProductNotes,
    changeNotes: (id, text, revision) => written(id, source.changeNotes(id, text, revision)),
    allowNotes: (id, allowed) => written(id, source.allowNotes(id, allowed)),
    commands: source.commands,
    links: source.links,
    talks: source.talks,
    agentBlocks: source.agentBlocks,
    endOfDay: source.endOfDay,
    openInWorkspace: source.openInWorkspace,
    useWorkspace: source.useWorkspace,
    arrange: source.arrange,
    setSettings: source.setSettings,
    newWorkspace: source.newWorkspace,
    orderWorkspaces: source.orderWorkspaces,
    removeWorkspace: source.removeWorkspace,
    workspaceFiles: source.workspaceFiles,
    saveFactory: source.saveFactory,
    saveNote: source.saveNote,
    confirmNote: source.confirmNote,
    edits: source.edits,
    connections: source.connections,
    ready: source.ready,
    added: source.added,
    share: source.share,
    looking,
    history: source.history,
    where: source.where,
    onConnection(show) {
      connections.add(show)
      show(connection)
      return () => void connections.delete(show)
    },
    lookAgain() {
      for (const entry of entries.values()) if (partlySilent(entry.kind)) outdated(entry)
    },
    write: source.write,
    publish: source.publish,
    events: source.events,
    listen: delivery.listen,
    // With a signal, it waits for Flab for as long as somebody wants the answer.
    entries: (ref, which, signal) =>
      signal
        ? following.read(ref.id, () => source.entries(ref, which), signal)
        : source.entries(ref, which),
    follow: following.follow,
    picture: source.picture,
    load: source.load,
    save: source.save,
  }
}
