/** What the installed engines say about themselves. Asking starts no server of any of them. */
import { SvelteSet } from 'svelte/reactivity'
import type { Says } from './says.ts'
import type { EngineCheck, Talks } from './source.ts'

/**
 * How long after a press Flab is asked again for a sign-in that it finds out after the press was
 * answered, in milliseconds. It takes about two seconds, and at most twenty.
 */
const AGAIN = [1_000, 2_000, 3_000, 5_000, 10_000]

export class Checks {
  /** The latest answer of each, by its name. */
  all = $state.raw<Record<string, EngineCheck>>({})
  readonly #asking = new SvelteSet<string>()
  /** Those that Flab knows no question for. */
  readonly #cannot = new SvelteSet<string>()
  /** Those whose last question got no answer. */
  readonly #unheard = new SvelteSet<string>()
  #isClosed = false
  readonly #going = new Map<string, Promise<void>>()
  /** The last press for each. */
  readonly #presses = new Map<string, number>()
  readonly #talks: Pick<Talks, 'engine'>
  readonly #again: number[]

  constructor(talks: Pick<Talks, 'engine'>, again = AGAIN) {
    this.#talks = talks
    this.#again = again
  }

  /** What there is to say of it now. Nothing if nobody asked yet. */
  of(name: string): Says | undefined {
    if (this.all[name]) return this.all[name]
    if (this.#cannot.has(name)) return 'cannot'
    if (this.#asking.has(name)) return 'asking'
    return this.#unheard.has(name) ? 'unheard' : undefined
  }

  /**
   * Asks one, unless it is being asked already. With `anew` it is then asked once more, because what
   * a person did meanwhile may not be in that answer.
   */
  ask(name: string, anew = false): Promise<void> {
    if (this.#isClosed) return Promise.resolve()
    const going = this.#going.get(name)
    if (going && !anew) return going
    const mine = (going ?? Promise.resolve()).then(() => this.#ask(name))
    this.#going.set(name, mine)
    this.#asking.add(name)
    return mine.finally(() => {
      if (this.#going.get(name) !== mine) return
      this.#going.delete(name)
      this.#asking.delete(name)
    })
  }

  async #ask(name: string) {
    let found: EngineCheck | null | undefined
    try {
      found = await this.#talks.engine(name)
    } catch {
      // Why is said when it starts. What it said before may not be so any more.
    }
    const { [name]: _, ...others } = this.all
    this.all = found ? { ...others, [name]: found } : others
    if (found === null) this.#cannot.add(name)
    else this.#cannot.delete(name)
    if (found === undefined) this.#unheard.add(name)
    else this.#unheard.delete(name)
  }

  /** After a press that the engine answered: asks until the sign-in is known, a few times at most. */
  async follow(name: string) {
    const mine = (this.#presses.get(name) ?? 0) + 1
    this.#presses.set(name, mine)
    await this.ask(name, true)
    for (const wait of this.#again) {
      if (this.#isClosed || this.all[name]?.signed_in !== null) return
      await new Promise((resolve) => setTimeout(resolve, wait))
      if (this.#presses.get(name) !== mine) return
      await this.ask(name, true)
    }
  }

  /** Nobody looks any more. */
  close() {
    this.#isClosed = true
    for (const [name, press] of this.#presses) this.#presses.set(name, press + 1)
  }
}
