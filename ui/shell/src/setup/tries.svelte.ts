/** Tries of engines on a press: several at once, where none waits for the result of another. */
import { SvelteSet } from 'svelte/reactivity'
import { Refusal, sentence } from '../api.ts'

/** A browser opens few connections to one address, and the rest of the page needs some of them. */
const AT_ONCE = 4
/**
 * How often, and after how many milliseconds each, Flab is asked for the result of a try that began
 * elsewhere. Together that is longer than the 30 seconds that the core gives an engine.
 */
const LOOKS = 24
const LOOK_AFTER = 1_500

export class Tries {
  /** Those that are being tried, or are about to be. */
  readonly going = new SvelteSet<string>()
  /** Of those, the ones that another window or another part of Flab is trying. */
  readonly elsewhere = new SvelteSet<string>()
  /** All that were tried in this window. */
  readonly asked = new SvelteSet<string>()
  /** Why Flab couldn't try one, or couldn't use it, and when its last result was from by then. */
  #refused = $state.raw<Record<string, { words: string; at: string | undefined }>>({})
  readonly #tryOne: (name: string) => Promise<unknown>
  readonly #seen: () => Promise<void>
  readonly #at: (name: string) => string | undefined
  readonly #waiting: (() => void)[] = []
  #running = 0

  /**
   * `seen` reads what Flab knows now, so that a result is there before its try is over. `at` says when
   * the last result that was read is from.
   */
  constructor(
    tryOne: (name: string) => Promise<unknown>,
    seen: () => Promise<void>,
    at: (name: string) => string | undefined,
  ) {
    this.#tryOne = tryOne
    this.#seen = seen
    this.#at = at
  }

  /** One that is being tried already isn't asked again. The core gives each its time limit. */
  async start(name: string): Promise<void> {
    if (this.going.has(name)) return
    this.going.add(name)
    this.asked.add(name)
    this.allow(name)
    if (this.#running >= AT_ONCE)
      await new Promise<void>((resolve) => {
        this.#waiting.push(resolve)
      })
    else this.#running += 1
    let before = this.#at(name)
    let refused: unknown
    try {
      await this.#tryOne(name)
    } catch (error) {
      refused = error
    }
    // The next one takes its place.
    const next = this.#waiting.shift()
    if (next) next()
    else this.#running -= 1
    if (refused instanceof Refusal && refused.status === 409) {
      // What this window knew may be older than an earlier result of the other one.
      await this.#seen()
      before = this.#at(name)
      if (await this.#comes(name, before)) refused = undefined
    } else await this.#seen()
    if (refused !== undefined) this.refuse(name, refused, before)
    this.going.delete(name)
  }

  /** Whether the result of a try that began elsewhere came in. */
  async #comes(name: string, before: string | undefined) {
    this.elsewhere.add(name)
    try {
      for (let looks = 0; looks < LOOKS; looks++) {
        await new Promise((resolve) => setTimeout(resolve, LOOK_AFTER))
        await this.#seen()
        if (this.#at(name) !== before) return true
      }
      return false
    } finally {
      this.elsewhere.delete(name)
    }
  }

  /** Why Flab couldn't try it, or couldn't use it. A result that is newer than that takes its place. */
  why(name: string): string | undefined {
    const refused = this.#refused[name]
    return refused && refused.at === this.#at(name) ? refused.words : undefined
  }

  refuse(name: string, error: unknown, at = this.#at(name)) {
    const words = sentence(String(error instanceof Error ? error.message : error))
    this.#refused = { ...this.#refused, [name]: { words, at } }
  }

  allow(name: string) {
    const { [name]: _, ...others } = this.#refused
    this.#refused = others
  }

  /** The person has read them. */
  allowAll() {
    this.#refused = {}
  }
}
