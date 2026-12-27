/** What Flab has and needs, read once for all of the page, and the changes that it asks for. */
import { sentence } from '../api.ts'
import type { Ready, ReadyPlan, ReadyState, Wish } from '../ready.ts'

export class ReadyNow {
  now = $state.raw<ReadyState>()
  /** Why there is nothing newer. */
  problem = $state<string>()
  readonly ready: Ready
  #going: Promise<void> | undefined
  #again = false

  constructor(ready: Ready) {
    this.ready = ready
  }

  /** Reads it again. Asked twice at once, it reads once more after the first. */
  read = (): Promise<void> => {
    this.#again = true
    this.#going ??= this.#run()
    return this.#going
  }

  async #run() {
    while (this.#again) {
      this.#again = false
      try {
        this.now = await this.ready.state()
        this.problem = undefined
      } catch (error) {
        this.problem = String(error)
      }
    }
    this.#going = undefined
  }
}

/** What a change would do, and where on the page it was asked for. */
export interface Asked {
  at: string
  wish: Wish
  plan: ReadyPlan
  /** It's another plan than the one that the person just agreed to. */
  isNew: boolean
  onDone: (factory: string | undefined) => void
}

/** Changes in two steps: Flab shows what it would do, and then does exactly that. */
export class Wisher {
  asked = $state.raw<Asked>()
  refused = $state.raw<{ at: string; words: string }>()
  busy = $state(false)
  readonly #ready: ReadyNow
  readonly #changed: () => void

  constructor(ready: ReadyNow, changed: () => void) {
    this.#ready = ready
    this.#changed = changed
  }

  fail(at: string, error: unknown) {
    const words = String(error instanceof Error ? error.message : error)
    this.refused = { at, words: sentence(words) }
  }

  forget() {
    this.asked = undefined
    this.refused = undefined
  }

  /** Shows what a wish would do. */
  async wish(at: string, wish: Wish, onDone: Asked['onDone'] = () => {}) {
    this.forget()
    try {
      const answer = await this.#ready.ready.change(wish)
      if (answer.result === 'plan')
        this.asked = { at, wish, plan: answer.plan, isNew: false, onDone }
      else await this.#done(answer.factory, onDone)
    } catch (error) {
      this.fail(at, error)
    }
  }

  async agree() {
    const asked = this.asked
    if (!asked || this.busy) return
    this.busy = true
    try {
      const answer = await this.#ready.ready.change(asked.wish, asked.plan.agree)
      if (answer.result === 'plan') this.asked = { ...asked, plan: answer.plan, isNew: true }
      else {
        this.asked = undefined
        await this.#done(answer.factory, asked.onDone)
      }
    } catch (error) {
      this.asked = undefined
      this.fail(asked.at, error)
      await this.#ready.read()
    } finally {
      this.busy = false
    }
  }

  async #done(factory: string | undefined, onDone: Asked['onDone']) {
    await this.#ready.read()
    this.#changed()
    onDone(factory)
  }
}
