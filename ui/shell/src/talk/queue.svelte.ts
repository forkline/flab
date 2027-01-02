/**
 * The conversations that wait for the person, one after the other. See
 * `docs/decisions/0019-today.md#the-queue-one-after-the-other`.
 */
import type { ConversationSummary, Ref } from '@forkline/flab-tool'
import { type Queued, queue, queueWords } from '@forkline/flab-tool/queue'
import { SvelteMap } from 'svelte/reactivity'
import type { Looked } from '../opened.ts'
import { untitled, visibly } from '../visibly.ts'
import { isSameAddress } from '../where.ts'
import type { All } from './attending.svelte.ts'
import { isUpTo, waits, works } from './listed.ts'
import { settle } from './steady.svelte.ts'

export const titleOf = (one: ConversationSummary) => visibly(one.title) || untitled

/** Which ones were in the middle before the person dealt with them, and how far each was then. */
const kept = 'flab queue shown'
const mostKept = 100

const timeOf = (text: string | undefined) => (text && Date.parse(text)) || 0

const sinceOf = (one: ConversationSummary) => one.since ?? one.changed ?? one.started

/** Whether something came while they had it on the screen. */
function cameInSight(one: ConversationSummary, { on }: Looked) {
  const began = on[one.ref.id]
  return began !== undefined && timeOf(sinceOf(one)) > timeOf(began)
}

interface From {
  all: All
  /** The address of the repository that all of it is about. */
  repository(): string | undefined
  /** The id of the one in the middle. */
  current(): string | undefined
  choose(ref: Ref | null): void
}

export class Queue {
  readonly #from: From
  /** Skipped ones, each with how far it was. Something new in it counts again. */
  readonly #skipped = new SvelteMap<string, number>()
  readonly #shown = new SvelteMap<string, number>(JSON.parse(sessionStorage.getItem(kept) ?? '[]'))
  /** Those that were in the middle, the latest last. */
  #past = $state.raw<Ref[]>([])
  /** Where the person was when they looked at another one. */
  #returnTo = $state.raw<string>()
  /** They skipped the last one. Nothing begins anew by itself. */
  isThrough = $state(false)
  /** It grows with each one that the queue brought, which gets the keyboard. */
  arrivals = $state(0)
  #welcomed = 0
  /** Until then, no press and no key does anything. */
  #quiet = 0
  /** What "Done" couldn't do. */
  problem = $state('')

  constructor(from: From) {
    this.#from = from
  }

  readonly #here = $derived.by(() => {
    const repository = this.#from.repository()
    const all = this.#from.all.all
    if (!repository) return all
    return all.filter((one) => one.repository?.some((other) => isSameAddress(other, repository)))
  })

  /** Those that wait, the next one first, and nothing until all is read. */
  readonly waiting: Queued<ConversationSummary>[] | undefined = $derived.by(() => {
    const { read, known, looked, now } = this.#from.all
    if (!read || !known || !looked) return
    const current = this.#from.current()
    // What they only looked at here stays until they dealt with it.
    const openedOf = (one: ConversationSummary) => {
      const { id } = one.ref
      if (this.#shown.get(id) === one.mark) return
      if (!cameInSight(one, looked)) return looked.opened[id] ?? looked.since
      return id === current ? undefined : sinceOf(one)
    }
    const did = (one: ConversationSummary) => ({ ...known[one.ref.id], opened: openedOf(one) })
    return queue(this.#here, did, now)
  })

  /** The longest first, after those that are pinned. */
  readonly atWork: ConversationSummary[] = $derived.by(() => {
    const known = this.#from.all.known ?? {}
    const pinned = ({ ref }: ConversationSummary) =>
      timeOf(known[ref.id]?.pinned) || Number.POSITIVE_INFINITY
    const since = (one: ConversationSummary) => timeOf(one.since ?? one.changed)
    return this.#here
      .filter((one) => works(one) && !one.closing)
      .toSorted((a, b) => pinned(a) - pinned(b) || since(a) - since(b))
  })

  /** The one in the middle, if Flab knows it. */
  readonly current = $derived.by(() => {
    const id = this.#from.current()
    return id === undefined ? undefined : this.#from.all.all.find(({ ref }) => ref.id === id)
  })

  /** Why the one in the middle is in the queue. */
  readonly reason = $derived.by(
    () => this.waiting?.find(({ one }) => one.ref.id === this.#from.current())?.reason,
  )

  readonly #others = $derived.by(() =>
    (this.waiting ?? []).filter(
      // One that makes a tool is shown beside that.
      ({ one }) => one.ref.id !== this.#from.current() && !one.makes,
    ),
  )
  readonly #fresh = $derived.by(() =>
    this.#others.filter(({ one }) => this.#skipped.get(one.ref.id) !== one.mark),
  )

  /** What comes after this one. */
  readonly next: Queued<ConversationSummary> | undefined = $derived.by(
    () =>
      this.#others.find(({ one }) => one.ref.id === this.#returnTo) ??
      this.#fresh[0] ??
      this.#others[0],
  )

  readonly canSkip = $derived.by(() => this.#others.length > 0 && !this.isThrough)
  readonly canGoBack = $derived.by(() => this.#past.length > 0)

  /** What "Done" would do with the one in the middle. */
  readonly done = $derived.by((): 'done' | 'not done' | undefined => {
    const { current } = this
    if (!current || current.closing) return
    if (isUpTo(current, this.#from.all.known?.[current.ref.id]?.done)) return 'not done'
    return waits(current) || works(current) ? undefined : 'done'
  })

  /** What the page says of all of it, below its title. */
  readonly words = $derived.by(() => {
    if (!this.waiting) return ''
    const { length } = this.waiting
    const needs =
      length === 1 ? '1 needs you' : `${length || 'Nothing'} need${length ? '' : 's'} you`
    return this.atWork.length ? `${needs}, ${this.atWork.length} at work` : needs
  })

  /** Remembers that this one is in the middle, so that looking at it isn't all that it needs. */
  keep() {
    const { current, reason } = this
    if (!current || !reason || this.#shown.get(current.ref.id) === current.mark) return
    this.#shown.delete(current.ref.id)
    this.#shown.set(current.ref.id, current.mark)
    const last = [...this.#shown].slice(-mostKept)
    sessionStorage.setItem(kept, JSON.stringify(last))
  }

  /** The first one, for who comes here with nothing in the middle. */
  begin() {
    const first = this.#from.current() === undefined && this.next
    if (first) this.#bring(first.one.ref)
  }

  /** Whether the one in the middle has just come, which is so once for each. */
  welcomes(): boolean {
    const { arrivals } = this
    const isNew = arrivals > this.#welcomed
    this.#welcomed = arrivals
    return isNew
  }

  #bring(ref: Ref | null) {
    this.isThrough = false
    this.problem = ''
    this.#from.choose(ref)
    this.arrivals++
    this.hush()
  }

  #leave() {
    const { current } = this
    if (current) this.#past = [...this.#past.slice(-mostKept), current.ref]
  }

  /** To the next one, because nothing more is to be done with this one. */
  goOn() {
    const { next } = this
    this.#leave()
    this.#returnTo = undefined
    if (next && this.#skipped.get(next.one.ref.id) === next.one.mark) this.#skipped.clear()
    this.#bring(next?.one.ref ?? null)
  }

  skip() {
    const { current } = this
    if (!this.canSkip) return
    if (current && this.reason) this.#skipped.set(current.ref.id, current.mark)
    const next = this.#others.find(({ one }) => one.ref.id === this.#returnTo) ?? this.#fresh[0]
    if (!next) {
      this.isThrough = true
      return
    }
    this.#leave()
    this.#returnTo = undefined
    this.#bring(next.one.ref)
  }

  /** From the first again, after all were skipped. */
  again() {
    this.#skipped.clear()
    this.isThrough = false
    const first = this.waiting?.find(({ one }) => !one.makes)
    if (!first || first.one.ref.id === this.#from.current()) return
    this.#leave()
    this.#bring(first.one.ref)
  }

  back() {
    const ref = this.#past.at(-1)
    if (!ref) return
    this.#past = this.#past.slice(0, -1)
    if (this.reason) this.#returnTo = this.#from.current()
    this.#bring(ref)
  }

  /** One that the person pressed in the list. */
  show(ref: Ref) {
    if (ref.id === this.#from.current()) return
    this.#leave()
    if (this.reason) this.#returnTo = this.#from.current()
    this.#bring(ref)
  }

  async finish() {
    const { current, done } = this
    if (!current || !done) return
    const { id } = current.ref
    this.problem = ''
    try {
      await this.#from.all.write(id, { done: done === 'done' ? { seen: current.mark } : null })
    } catch (error) {
      this.problem = `That didn’t work. ${visibly(String(error))}`
      return
    }
    if (done === 'done' && this.#from.current() === id) this.goOn()
  }

  /** Something took the place of what the person looked at, or they still press what was there. */
  hush() {
    this.#quiet = performance.now() + settle
  }

  /** Whether this was meant for what was there before. Who goes on with it has to stop first. */
  isTooSoon({ timeStamp }: Event) {
    if (timeStamp >= this.#quiet) return false
    this.hush()
    return true
  }
}

export const reasonWords = queueWords
