/** Tries of engines on a press: several at once, where none waits for the result of another. */
import { SvelteSet } from 'svelte/reactivity'
import { sentence } from '../api.ts'

/** A browser opens few connections to one address, and the rest of the page needs some of them. */
const AT_ONCE = 4

export class Tries {
  /** Those that are being tried, or are about to be. */
  readonly going = new SvelteSet<string>()
  /** All that were tried since this page is open. */
  readonly asked = new SvelteSet<string>()
  /** Why Flab couldn't try one, or couldn't use it, until the next press. */
  refused = $state.raw<Record<string, string>>({})
  readonly #tryOne: (name: string) => Promise<unknown>
  readonly #seen: () => Promise<void>
  readonly #waiting: (() => void)[] = []
  #running = 0

  /** `seen` reads what Flab knows now, so that a result is there before its try is over. */
  constructor(tryOne: (name: string) => Promise<unknown>, seen: () => Promise<void>) {
    this.#tryOne = tryOne
    this.#seen = seen
  }

  /** One that is being tried already isn't asked again. The core gives each its time limit. */
  async start(name: string): Promise<void> {
    if (this.going.has(name)) return
    this.going.add(name)
    this.asked.add(name)
    if (this.#running >= AT_ONCE)
      await new Promise<void>((resolve) => {
        this.#waiting.push(resolve)
      })
    else this.#running += 1
    try {
      await this.#tryOne(name)
      this.allow(name)
    } catch (error) {
      this.refuse(name, error)
    }
    // The next one takes its place.
    const next = this.#waiting.shift()
    if (next) next()
    else this.#running -= 1
    await this.#seen()
    this.going.delete(name)
  }

  refuse(name: string, error: unknown) {
    const words = sentence(String(error instanceof Error ? error.message : error))
    this.refused = { ...this.refused, [name]: words }
  }

  allow(name: string) {
    const { [name]: _, ...others } = this.refused
    this.refused = others
  }
}
