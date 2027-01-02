/**
 * What a person wrote and didn't send, and what was to go along with it, one for each conversation. It
 * stays in this browser.
 */

import type { Ref } from '@forkline/flab-tool'
import { isPictureKept, type KeptPicture, mostPictures, nameOf } from './kept-pictures.ts'
import type { Card } from './source.ts'
import { elsewhere } from './there.ts'

/** As many as one message can have. */
export const mostCards = 10

export interface Draft {
  text: string
  /** Stands for exactly this text, so that sending it again can't make two messages. */
  key: string
  /** The words for the tool that wrote it, or a part of it, until it is sent or emptied. */
  from?: string
  /** The cards that go with it. */
  along?: Card[]
  /** The pictures that go with it, which Flab has already. */
  pictures?: KeptPicture[]
  /** The question that the words answer. Without one they are a message. */
  instead?: string
}

const isCard = (card: unknown): card is Card =>
  typeof (card as Card | null)?.title === 'string' && typeof (card as Card).text === 'string'

const isSame = (a: Ref | undefined, b: Ref | undefined) =>
  a !== undefined && b?.connection === a.connection && b.kind === a.kind && b.id === a.id

/** For a conversation that doesn't exist yet. */
export const newOne = 'new'

const placeOf = (id: string) => `draft ${id}`

function read(kept: string | null): Draft | undefined {
  try {
    const { text, key, from, along, pictures, instead } = JSON.parse(kept ?? '{}')
    if (typeof text !== 'string' || typeof key !== 'string') return
    const cards = Array.isArray(along) ? along.filter(isCard) : []
    const shown = Array.isArray(pictures) ? pictures.filter(isPictureKept) : []
    return {
      text,
      key,
      ...(typeof from === 'string' && { from }),
      ...(cards.length > 0 && { along: cards }),
      ...(shown.length > 0 && { pictures: shown }),
      ...(typeof instead === 'string' && { instead }),
    }
  } catch {
    // Something else wrote there.
  }
}

const idsOf = (draft: Draft | undefined) => (draft?.pictures ?? []).map(({ id }) => id).join(' ')

const load = (id: string) => read(localStorage.getItem(placeOf(id)))

export class Drafts {
  #all = $state.raw<Record<string, Draft | undefined>>({})
  /** Where another tab was the last to change the words. */
  #theirs = new Set<string>()
  /** The browser doesn't keep them, for example because its storage is full. */
  lost = $state(false)
  /** How often another tab has changed what is in each field, so that the button there can wait. */
  taken = $state.raw<Record<string, number>>({})

  /**
   * Another tab has the same drafts. What is sent or written there goes from here too, so that nobody
   * sends it a second time. One that was changed here since stays.
   */
  constructor() {
    addEventListener('storage', ({ key, oldValue, newValue }) => {
      const id = key?.startsWith(placeOf('')) ? key.slice(placeOf('').length) : undefined
      if (id === undefined) return
      const before = read(oldValue)
      const here = id in this.#all ? this.#all[id] : before
      if (here?.key !== before?.key) return
      const next = read(newValue)
      const isSameMessage =
        !!next && JSON.stringify({ ...next, key: '' }) === JSON.stringify({ ...here, key: '' })
      // Not under somebody's fingers: from here on this one stays as it is. The same message with
      // another key changes nothing that they see, and both tabs go on having the same.
      const at = document.activeElement
      if (!isSameMessage && document.hasFocus() && at?.getAttribute('data-draft') === id) {
        this.#all = { ...this.#all, [id]: here }
        return
      }
      this.#all = { ...this.#all, [id]: next }
      if (next?.text === here?.text && idsOf(next) === idsOf(here)) return
      this.#theirs.add(id)
      this.taken = { ...this.taken, [id]: (this.taken[id] ?? 0) + 1 }
    })
  }

  of(id: string): Draft | undefined {
    return id in this.#all ? this.#all[id] : load(id)
  }

  #set(id: string, draft: Draft | undefined) {
    this.#all = { ...this.#all, [id]: draft }
    try {
      if (draft) localStorage.setItem(placeOf(id), JSON.stringify(draft))
      else localStorage.removeItem(placeOf(id))
      this.lost = false
    } catch {
      this.lost = true
    }
  }

  /**
   * Changes these parts. It gets a new key, because it is another message now, unless `key` says that
   * it stays the same one.
   */
  #make(id: string, parts: Partial<Omit<Draft, 'key'>>, key: string = crypto.randomUUID()) {
    const before = this.of(id)
    const { text = '', from, along = [], pictures = [], instead } = { ...before, ...parts }
    const has = text !== '' || along.length > 0 || pictures.length > 0
    const kept = {
      ...(from && text !== '' && { from }),
      ...(along.length > 0 && { along }),
      ...(pictures.length > 0 && { pictures }),
      ...(instead && text.trim() && { instead }),
    }
    this.#set(id, has ? { text, key, ...kept } : undefined)
  }

  /** The person changed it. What a tool wrote stays in it, so it goes on saying so. */
  write(id: string, text: string) {
    if (this.of(id)?.text === text) return
    this.#theirs.delete(id)
    this.#make(id, { text })
  }

  /** The words are for this question, or for none. They stay the same message, with the same key. */
  answers(id: string, instead: string | undefined) {
    const { instead: before, ...draft } = this.of(id) ?? { text: '', key: '' }
    if (before === instead || !draft.key) return
    this.#set(id, { ...draft, ...(instead && { instead }) })
  }

  /**
   * Adds these cards. One about the same thing takes the place of the earlier one. Says which ones
   * didn't fit. With `byItself`, Flab does it and not the person. So it stays their message, with its
   * key, and if it had arrived with other cards, Flab can say so.
   */
  attach(id: string, cards: readonly Card[], byItself = false): Card[] {
    const along = [...(this.of(id)?.along ?? [])]
    const left: Card[] = []
    for (const card of cards) {
      const at = along.findIndex((one) => isSame(one.about, card.about))
      if (at >= 0) along[at] = card
      else if (along.length < mostCards) along.push(card)
      else left.push(card)
    }
    this.#make(id, { along }, byItself ? this.of(id)?.key : undefined)
    return left
  }

  /** `byItself` is as for `attach`. */
  detach(id: string, at: number, byItself = false) {
    const along = this.of(id)?.along?.filter((_, one) => one !== at) ?? []
    this.#make(id, { along }, byItself ? this.of(id)?.key : undefined)
  }

  /** Adds a picture that Flab took. False if there is no room for it any more. */
  show(id: string, picture: KeptPicture) {
    const pictures = this.of(id)?.pictures ?? []
    if (pictures.length >= mostPictures) return false
    this.#make(id, { pictures: [...pictures, picture] })
    return true
  }

  /** Takes these pictures out. */
  hide(id: string, ids: readonly string[]) {
    const pictures = this.of(id)?.pictures ?? []
    const left = pictures.filter((one) => !ids.includes(one.id))
    if (left.length < pictures.length) this.#make(id, { pictures: left })
  }

  /** Flab doesn't have these any more. They stay in sight, and the message is still the same. */
  lose(id: string, ids: readonly string[]) {
    const draft = this.of(id)
    if (!draft?.pictures) return
    const pictures = draft.pictures.map((one) =>
      ids.includes(one.id) ? { ...one, gone: true } : one,
    )
    this.#set(id, { ...draft, pictures })
  }

  /**
   * A tool wants to say this. Only if there is nothing yet, or if the field still has exactly what
   * the same tool put there before (`instead`). It has no part in what goes along.
   */
  suggest(id: string, text: string, from: string, instead?: string) {
    const draft = this.of(id)
    if (draft?.text && !(draft.from === from && draft.text === instead)) return false
    this.#theirs.delete(id)
    this.#make(id, { text, from, instead: undefined })
    return true
  }

  /**
   * Puts these in front of what is there, and their cards with it. A card that is there about the
   * same thing is newer, so it stays. Gives back the titles of the cards that didn't come back: those
   * that a newer one replaces, and those that there is no room for, and the names of such pictures.
   */
  putBack(
    id: string,
    texts: readonly string[],
    along: readonly Card[] = [],
    pictures: readonly KeptPicture[] = [],
  ) {
    const now = this.of(id)?.text
    // A message can be only pictures.
    const written = texts.filter((text) => text !== '')
    if (written.length > 0) this.write(id, [...written, ...(now?.trim() ? [now] : [])].join('\n\n'))
    const newer = this.of(id)?.along ?? []
    const replaced: string[] = []
    let older: Card[] = []
    for (const card of along) {
      if (newer.some((one) => isSame(one.about, card.about))) replaced.push(card.title)
      // Of two from two messages, the later one is the newer one.
      else older = [...older.filter((one) => !isSame(one.about, card.about)), card]
    }
    const room = Math.max(0, mostCards - newer.length)
    const over = older.splice(0, Math.max(0, older.length - room)).map(({ title }) => title)
    if (older.length > 0) this.#make(id, { along: [...older, ...newer] })
    const shown = this.of(id)?.pictures ?? []
    const back = pictures.filter(({ id }) => !shown.some((one) => one.id === id))
    const unseen = back.splice(Math.max(0, mostPictures - shown.length)).map(nameOf)
    if (back.length > 0) this.#make(id, { pictures: [...back, ...shown] })
    return { replaced, over, unseen }
  }

  /**
   * Moves what is still in the field of a new conversation to `to`, which its first message made, so
   * that the next new one begins empty. Call it after `sent`. What another tab wrote is for its own
   * new one, and stays there, and so do the cards that `stays` names. Says which cards didn't fit,
   * like `putBack`.
   */
  carry(to: string, stays: (card: Card) => boolean, from = newOne) {
    const draft = this.of(from)
    if (!draft || this.#theirs.has(from)) return
    const { along: cards = [], pictures = [], ...words } = draft
    const along = cards.filter((card) => !stays(card))
    // Another tab may have kept another text meanwhile. That one stays.
    const kept = load(from)?.text
    if (kept !== undefined && kept !== draft.text) this.#all = { ...this.#all, [from]: undefined }
    else {
      const left = { along: cards.filter(stays), pictures: [] }
      this.#make(from, { text: '', from: undefined, ...left })
    }
    if (draft.text === '' && along.length === 0 && pictures.length === 0) return
    // Somebody may have found it in the list by now, and written there.
    if (!this.of(to)) {
      this.#set(to, {
        ...words,
        ...(along.length > 0 && { along }),
        ...(pictures.length > 0 && { pictures }),
      })
      return
    }
    const left = this.putBack(to, draft.text ? [draft.text] : [], along, pictures)
    // `putBack` keeps the mark of what is there. What came with these words goes on saying so too.
    const joined = this.of(to)
    if (joined && !joined.from && draft.from && draft.text)
      this.#set(to, { ...joined, from: draft.from })
    return left
  }

  /** Everything that this browser kept of a conversation that isn't there any more. */
  forget(id: string) {
    // Somebody can write an address with the name of another draft in the place of an id.
    if (id === newOne || id === elsewhere || id.includes(' ')) return
    for (const [name] of Object.entries(this.#all))
      if (name === id || name.startsWith(`${id} `)) this.#set(name, undefined)
    try {
      for (let at = localStorage.length - 1; at >= 0; at--) {
        const name = localStorage.key(at)
        if (name === placeOf(id) || name?.startsWith(placeOf(`${id} `)) || name === `next ${id}`)
          localStorage.removeItem(name)
      }
      if (sessionStorage.getItem('conversation') === id) sessionStorage.removeItem('conversation')
    } catch {
      this.lost = true
    }
  }

  /** The conversations that this browser keeps something of. */
  kept(): string[] {
    const ids = new Set<string>()
    for (let at = 0; at < localStorage.length; at++) {
      const [what, id] = localStorage.key(at)?.split(' ') ?? []
      // Not one to elsewhere: it isn't a conversation of Flab, so Flab can't say that it is gone.
      const isHere = id !== newOne && id !== elsewhere
      if ((what === 'draft' || what === 'next') && id && isHere) ids.add(id)
    }
    return [...ids]
  }

  /** The same text for something else, so it needs another key. */
  renew(id: string) {
    const draft = this.of(id)
    if (draft) this.#set(id, { ...draft, key: crypto.randomUUID() })
  }

  /** What was written for the questions of a conversation. They are kept as `<conversation> <question>`. */
  below(id: string) {
    const start = placeOf(`${id} `)
    const names = new Set<string>()
    for (let at = 0; at < localStorage.length; at++) {
      const name = localStorage.key(at)
      if (name?.startsWith(start)) names.add(name.slice(start.length))
    }
    for (const name of Object.keys(this.#all))
      if (name.startsWith(`${id} `)) names.add(name.slice(id.length + 1))
    return [...names].flatMap((name) => {
      const text = this.of(`${id} ${name}`)?.text
      return text ? { id: name, text } : []
    })
  }

  /**
   * This arrived. The field is only emptied if it holds exactly these words. A text that a person
   * typed since is left as it is, also if it begins with them.
   */
  sent(id: string, text: string, along: readonly Card[] = [], shown: readonly string[] = []) {
    const draft = this.of(id)
    if (!draft) return
    const gone = new Set(along.map((card) => JSON.stringify(card)))
    const cards = (draft.along ?? []).filter((card) => !gone.has(JSON.stringify(card)))
    const pictures = (draft.pictures ?? []).filter(({ id }) => !shown.includes(id))
    // Another tab may have kept another text meanwhile. That one isn't sent, so it stays.
    const kept = load(id)?.text
    if (draft.text === text && kept !== undefined && kept !== text)
      this.#all = { ...this.#all, [id]: undefined }
    else if (draft.text === text)
      this.#make(id, { text: '', from: undefined, along: cards, pictures })
    else if (
      cards.length < (draft.along?.length ?? 0) ||
      pictures.length < (draft.pictures?.length ?? 0)
    )
      this.#make(id, { along: cards, pictures })
  }
}
