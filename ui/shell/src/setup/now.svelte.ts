/** What Flab has and needs, read once for all of the page, and the changes that it asks for. */
import { sentence } from '../api.ts'
import type {
  NewSetting,
  Ready,
  ReadyPlan,
  ReadyState,
  SettingChange,
  SettingTo,
  Wish,
} from '../ready.ts'
import { Tries } from './tries.svelte.ts'

export class ReadyNow {
  now = $state.raw<ReadyState>()
  /** Why there is nothing newer. */
  problem = $state<string>()
  readonly ready: Ready
  /** Of all pages of this window, so that leaving one forgets no try that still goes on. */
  readonly tries: Tries
  #going: Promise<void> | undefined
  #again = false

  constructor(ready: Ready) {
    this.ready = ready
    this.tries = new Tries(
      (name) => ready.tryEngine(name),
      () => this.read(),
      (name) => this.now?.engines.find((one) => one.name === name)?.tried?.at,
    )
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
  readonly #settle: (wish: Wish) => void
  /** How often each form was edited. */
  readonly #edits: Record<string, number> = {}

  constructor(ready: ReadyNow, changed: () => void, settle: (wish: Wish) => void) {
    this.#ready = ready
    this.#changed = changed
    this.#settle = settle
  }

  /** The fields of this form say something else now, so a plan made from them isn't offered. */
  edited(at: string) {
    this.#edits[at] = (this.#edits[at] ?? 0) + 1
    if (this.asked?.at === at && !this.busy) this.asked = undefined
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
    // Enter in a field, while Flab does what was agreed to.
    if (this.busy && this.asked?.at === at) return
    this.forget()
    const edits = this.#edits[at]
    try {
      const answer = await this.#ready.ready.change(wish)
      if (answer.result !== 'plan') await this.#done(wish, answer.factory, onDone)
      else if (this.#edits[at] === edits)
        this.asked = { at, wish, plan: answer.plan, isNew: false, onDone }
    } catch (error) {
      this.fail(at, error)
    }
  }

  async agree() {
    const asked = this.asked
    if (!asked || this.busy) return
    this.busy = true
    const edits = this.#edits[asked.at]
    try {
      const answer = await this.#ready.ready.change(asked.wish, asked.plan.agree)
      if (answer.result !== 'plan') await this.#done(asked.wish, answer.factory, asked.onDone)
      else
        this.asked =
          this.#edits[asked.at] === edits ? { ...asked, plan: answer.plan, isNew: true } : undefined
    } catch (error) {
      this.asked = undefined
      this.fail(asked.at, error)
      await this.#ready.read()
    } finally {
      this.busy = false
    }
  }

  async #done(wish: Wish, factory: string | undefined, onDone: Asked['onDone']) {
    await this.#ready.read()
    // Only now, so that the form doesn't come back for a moment while the next step still waits.
    this.asked = undefined
    this.#changed()
    onDone(factory)
    this.#settle(wish)
  }
}

/** Takes a change of a setting back, with what was changed beside it, unless either changed since. */
export function takingBack(change: SettingChange): NewSetting {
  const back = ({ old, new: now }: SettingChange): SettingTo => ({
    ...(old.set ? { value: old.value } : { usual: true }),
    was: { set: now.set, value: now.value },
  })
  const { name, also } = change
  return { name, ...back(change), ...(also && { also: back(also) }) }
}
