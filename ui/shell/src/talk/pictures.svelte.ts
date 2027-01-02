/**
 * The pictures of each message that isn't sent yet: those on their way to Flab, and with the drafts,
 * which keep them, those that Flab has. See `docs/decisions/0057-the-field-is-flabs.md#pictures`.
 */
import { counted } from '../leaving.ts'
import { visibly } from '../visibly.ts'
import type { Drafts } from './drafts.svelte.ts'
import {
  inPixels,
  isOver,
  type KeptPicture,
  mostPictures,
  nameOf,
  nextOver,
} from './kept-pictures.ts'
import { prepare } from './shrink.ts'
import type { AddedPicture, Picture, Talks } from './source.ts'
import { sizeOf } from './words.ts'

/** Longer than a small picture ever takes, so that nothing waits without an end. */
const longest = 60_000

const noAnswer = 'Flab didn’t answer, so it isn’t there yet.'
const tooOld = 'It lay here for more than a day, so Flab doesn’t have it any more.'
const isGone = 'Flab doesn’t have it for this message any more.'

/** One that Flab doesn't have yet, or didn't take. */
interface Coming {
  key: string
  /** Of the file, and empty if it has none. */
  name: string
  /** What the person gave. */
  file: Blob
  state: 'waits' | 'sending' | 'refused'
  /** What goes, once the page has made it ready. */
  ready?: { picture: Blob; small: string; note?: string }
  why?: string
  /** It could work another time. */
  again?: boolean
}

/** One as the field shows it. */
export interface Shown {
  /** Stays the same while it arrives, so that nothing jumps. */
  key: string
  name: string
  state: 'coming' | 'there' | 'refused'
  small?: string | undefined
  /** Its size and what was changed, or why it doesn't go. */
  says: string
  again: boolean
  /** Gives the whole of it, if this page still has it. */
  whole?: (() => Promise<Blob>) | undefined
}

export class Pictures {
  /** By the name of the draft that they are for. */
  #coming = $state.raw<Record<string, Coming[]>>({})
  /** What this page still has of those that Flab took, by their id. */
  #had = new Map<string, { key: string; file: Blob; picture: Blob }>()
  /** Changes when the next one is over. */
  #now = $state(Date.now())
  #timer: ReturnType<typeof setTimeout> | undefined
  /** One after the other: several large ones at once would fill the memory of a phone. */
  #last: Promise<unknown> = Promise.resolve()
  /** To stop the one that is on its way. */
  #onTheWay: { key: string; stop: AbortController } | undefined
  readonly #drafts: Drafts
  readonly #talks: () => Talks

  constructor(drafts: Drafts, talks: () => Talks) {
    this.#drafts = drafts
    this.#talks = talks
  }

  /** What the draft keeps, which a message can name. */
  kept(draft: string): readonly KeptPicture[] {
    return this.#drafts.of(draft)?.pictures ?? []
  }

  of(draft: string): Shown[] {
    const kept = this.kept(draft).map((one): Shown => {
      const had = this.#had.get(one.id)
      const over = isOver(one, this.#now)
      const { of } = one
      return {
        key: had?.key ?? one.id,
        name: nameOf(one),
        state: over ? 'refused' : 'there',
        small: one.small,
        says: over
          ? `${one.gone ? isGone : tooOld} ${had ? 'Try again, or take it out.' : 'Take it out, and add it again.'}`
          : [`${inPixels(one)}, ${sizeOf(one.bytes)}.`, one.note].filter(Boolean).join(' '),
        again: over && had !== undefined,
        whole: had
          ? async () => had.picture
          : of !== undefined
            ? () => this.#talks().picture(of, one.id)
            : undefined,
      }
    })
    const coming = (this.#coming[draft] ?? []).map(
      ({ key, name, state, ready, why = '', again = false }): Shown => ({
        key,
        name: nameOf({ name }),
        state: state === 'refused' ? 'refused' : 'coming',
        small: ready?.small,
        says: state === 'refused' ? why : 'On its way…',
        again,
        whole: ready && (async () => ready.picture),
      }),
    )
    return [...kept, ...coming]
  }

  /** Looks again when the next one of this draft is over. Gives back how to stop that. */
  watch(draft: string) {
    clearTimeout(this.#timer)
    const now = Date.now()
    const at = nextOver(this.kept(draft), now)
    if (!Number.isFinite(at)) return
    // The computer can have slept meanwhile, and then it comes later.
    this.#timer = setTimeout(() => (this.#now = Date.now()), at - now)
  }

  /** The person comes back, perhaps after days. */
  look() {
    this.#now = Date.now()
  }

  /** Adds as many as there is room for. Says how many that were. */
  add(draft: string, files: readonly File[]) {
    const there = this.kept(draft).length + (this.#coming[draft]?.length ?? 0)
    const taken = files.slice(0, Math.max(0, mostPictures - there))
    const coming = taken.map(
      (file): Coming => ({
        key: crypto.randomUUID(),
        name: file.name,
        file,
        state: 'waits',
      }),
    )
    this.#set(draft, [...(this.#coming[draft] ?? []), ...coming])
    for (const { key } of coming) this.#start(key)
    return taken.length
  }

  /** Tries one again that wasn't taken, or that is over. */
  again(draft: string, key: string) {
    const kept = this.kept(draft).find(({ id }) => this.#had.get(id)?.key === key)
    const had = kept && this.#had.get(kept.id)
    if (kept && had) {
      this.#had.delete(kept.id)
      this.#drafts.hide(draft, [kept.id])
      const { file } = had
      this.#set(draft, [
        ...(this.#coming[draft] ?? []),
        { key, name: kept.name ?? '', file, state: 'waits' },
      ])
    } else this.#change(key, { state: 'waits', why: '' })
    this.#start(key)
  }

  /** Takes it out. `isFree` if no message can be on its way with it, so Flab needn't keep it. */
  remove(draft: string, key: string, isFree: boolean) {
    if (this.#onTheWay?.key === key) this.#onTheWay.stop.abort()
    const coming = this.#coming[draft] ?? []
    if (coming.some((one) => one.key === key))
      return this.#set(
        draft,
        coming.filter((one) => one.key !== key),
      )
    const kept = this.kept(draft).find(({ id }) => id === key || this.#had.get(id)?.key === key)
    if (!kept) return
    this.#drafts.hide(draft, [kept.id])
    this.#had.delete(kept.id)
    if (isFree && kept.of === undefined && !isOver(kept, Date.now()))
      void this.#talks().dropPicture(kept.id)
  }

  /** Flab took a message with these. */
  sent(ids: readonly string[]) {
    for (const id of ids) this.#had.delete(id)
  }

  /** What is on its way for a new conversation is for the one that its first message made. */
  carry(to: string, from: string) {
    const coming = this.#coming[from]
    if (!coming?.length) return
    this.#set(from, [])
    this.#set(to, [...(this.#coming[to] ?? []), ...coming])
  }

  /** Flab didn't take the message. Marks the pictures that its reason names, and says if there were some. */
  refused(draft: string, reason: string) {
    this.look()
    const named = this.kept(draft).filter(({ id }) => reason.includes(id))
    if (named.length === 0) return false
    this.#drafts.lose(
      draft,
      named.map(({ id }) => id),
    )
    return true
  }

  #set(draft: string, coming: Coming[]) {
    this.#coming = { ...this.#coming, [draft]: coming }
  }

  #find(key: string) {
    for (const [draft, coming] of Object.entries(this.#coming)) {
      const one = coming.find((one) => one.key === key)
      if (one) return { draft, one }
    }
    return undefined
  }

  #change(key: string, parts: Partial<Coming>) {
    const found = this.#find(key)
    if (!found) return
    this.#set(
      found.draft,
      (this.#coming[found.draft] ?? []).map((one) =>
        one.key === key ? { ...one, ...parts } : one,
      ),
    )
  }

  #start(key: string) {
    this.#last = counted(this.#last.then(() => this.#bring(key)))
  }

  async #bring(key: string) {
    const mine = this.#find(key)?.one
    // Taken out before it was its turn.
    if (mine?.state !== 'waits') return
    this.#change(key, { state: 'sending' })
    let { ready } = mine
    if (!ready) {
      const made = await prepare(mine.file)
      if ('why' in made) return this.#change(key, { state: 'refused', why: made.why })
      ready = made
      this.#change(key, { ready })
    }
    if (!this.#find(key)) return
    const stop = new AbortController()
    this.#onTheWay = { key, stop }
    const signal = AbortSignal.any([stop.signal, AbortSignal.timeout(longest)])
    const added = await this.#talks().addPicture(mine.name, ready.picture, signal)
    this.#onTheWay = undefined
    this.#arrived(key, added)
  }

  #arrived(key: string, added: AddedPicture) {
    const found = this.#find(key)
    if (added.result !== 'done') {
      const why = added.reason ? visibly(added.reason) : noAnswer
      return this.#change(key, { state: 'refused', why, again: added.again })
    }
    const { picture } = added
    if (!found?.one.ready) return void this.#talks().dropPicture(picture.id)
    const { draft, one } = found
    const { small, note } = found.one.ready
    this.#had.set(picture.id, { key, file: one.file, picture: found.one.ready.picture })
    // With the name that Flab made of it, which the message has too.
    const kept = { ...picture, at: Date.now(), small, ...(note && { note }) }
    if (!this.#drafts.show(draft, kept)) {
      // Another tab added some to the same message meanwhile.
      this.#had.delete(picture.id)
      void this.#talks().dropPicture(picture.id)
      const why = `At most ${mostPictures} pictures go with a message.`
      return this.#change(key, { state: 'refused', why, again: true })
    }
    this.#set(
      draft,
      (this.#coming[draft] ?? []).filter((other) => other.key !== key),
    )
  }
}

/** Those of a message that was taken back. Flab has them, but only for this conversation. */
export const takenBack = (conversation: string, pictures: readonly Picture[] = []): KeptPicture[] =>
  pictures.map((one) => ({ ...one, of: conversation }))
