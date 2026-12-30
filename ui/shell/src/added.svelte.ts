/**
 * What the page knows of the extensions of others, and what it asked about them. It is kept here and
 * not in the page for adding, because getting one can take two minutes, and the person may go on.
 */
import type {
  Added,
  AddedList,
  AddedListed,
  AddedQuestion,
  AddedWish,
  Broken,
  Updated,
} from './added.ts'
import { sentence } from './api.ts'

export class Adding {
  list = $state.raw<AddedList>()
  problem = $state<string>()
  /** What Flab is doing for the person. Another press does nothing meanwhile. */
  busy = $state<string>()
  asked = $state.raw<{ question: AddedQuestion; isNew: boolean }>()
  broken = $state.raw<Broken[]>()
  /** How the last thing ended, or why it didn't happen. */
  said = $state<string>()
  /** What an update changed, with the way back. */
  updated = $state.raw<Updated[]>([])
  refused = $state<string>()
  /** What the person wrote into the field. */
  typed = $state('')
  /** What the person said "Not now" to, by name and commit. */
  #notNow = $state.raw(putOff())
  /** Those of the lists that wait for a yes. */
  waiting = $derived(
    this.list?.safe
      ? []
      : (this.list?.list ?? []).filter(({ state }) => state === 'new' || state === 'changed'),
  )
  /** One of them is one that the person didn't put off. */
  isNews = $derived(this.waiting.some((one) => !this.#notNow.includes(keyOf(one))))
  #api: Added

  constructor(api: Added) {
    this.#api = api
  }

  /** Only reads the lists. Nothing is fetched. */
  async read() {
    try {
      this.list = await this.#api.list()
      this.problem = undefined
    } catch (error) {
      this.problem = String(error)
    }
  }

  /** Goes to the one question for all that wait. */
  takeNew() {
    location.hash = 'tools/others'
    void this.ask({ do: 'new' }, gettingIt)
  }

  putOff() {
    this.#notNow = this.waiting.map(keyOf)
    localStorage.setItem(putOffKey, JSON.stringify(this.#notNow))
  }

  async ask(wish: AddedWish, words: string) {
    if (this.busy) return
    this.#forget()
    await this.#send(wish, words)
  }

  /** For exactly what is on the page. If that isn't how it is any more, Flab asks again. */
  async yes() {
    const { asked } = this
    if (!asked || this.busy) return
    await this.#send(asked.question.again, 'Working…', true)
  }

  no() {
    if (this.busy) return
    this.#forget()
  }

  #forget() {
    this.asked = undefined
    this.broken = undefined
    this.said = undefined
    this.updated = []
    this.refused = undefined
  }

  async #send(wish: AddedWish, words: string, agreed = false) {
    this.busy = words
    this.refused = undefined
    try {
      const answer = await this.#api.change(wish)
      this.asked =
        answer.result === 'asks' ? { question: answer.question, isNew: agreed } : undefined
      if (answer.result === 'broken') this.broken = answer.broken
      else if (answer.result === 'same') this.said = 'There is nothing new.'
      else if (answer.result === 'done') {
        this.said = done(wish, answer.names)
        this.updated = answer.updated ?? []
        if (wish.do === 'add') this.typed = ''
      }
    } catch (error) {
      this.asked = undefined
      this.refused = sentence(error instanceof Error ? error.message : String(error))
      // It isn't kept, and it isn't shown a second time.
      if (wish.do === 'add' && /:\/\/[^/]*@/.test(this.typed)) this.typed = ''
    } finally {
      this.busy = undefined
      await this.read()
    }
  }
}

export const gettingIt = 'Flab is getting it. That can take two minutes.'
const putOffKey = 'extensions-not-now'
const keyOf = ({ name, commit }: AddedListed) => `${name} ${commit}`

function putOff(): string[] {
  try {
    const kept: unknown = JSON.parse(localStorage.getItem(putOffKey) ?? '[]')
    return Array.isArray(kept) ? kept.map(String) : []
  } catch {
    return []
  }
}

function done(wish: AddedWish, names: string[]) {
  const all = names.join(', ')
  if (wish.do === 'update') return `${all} is in another version now.`
  if (wish.do === 'remove') return `${all} is removed.`
  if (wish.do === 'mine')
    return `${all} is copied into your Flab repository. Its tools are yours now.`
  return `Done: ${all}.`
}
