/** One setting that is saved at once: it says so, takes it back, and keeps why it couldn't. */
import { Refusal, sentence } from '../api.ts'

/** Takes a change back. */
export type Undo = () => unknown

export class Saving {
  saved = $state(false)
  /** What else the change did, in a sentence. */
  note = $state<string>()
  problem = $state<string>()
  /** How many changes wait or are being written. */
  #waiting = $state(0)
  #undo: Undo | undefined
  /** One after another, so that nothing that was chosen meanwhile is dropped. */
  #last: Promise<void> = Promise.resolve()

  save(change: () => Undo | Promise<Undo>) {
    return this.#after(async () => {
      this.saved = false
      this.note = undefined
      this.problem = undefined
      try {
        this.#undo = await change()
        this.saved = true
      } catch (error) {
        this.problem = sentence(String(error instanceof Error ? error.message : error))
      }
    })
  }

  undo() {
    return this.#after(async () => {
      const undo = this.#undo
      if (!undo) return
      this.problem = undefined
      try {
        await undo()
        this.saved = false
        this.note = undefined
        this.#undo = undefined
      } catch (error) {
        this.problem = sentence(String(error instanceof Error ? error.message : error))
        // Somebody changed it since, so there is nothing of this page's left to take back.
        if (error instanceof Refusal && error.status === 409) {
          this.saved = false
          this.note = undefined
          this.#undo = undefined
        }
      }
    })
  }

  get busy() {
    return this.#waiting > 0
  }

  /** Each step catches its own failure, so one never stops the next. */
  #after(step: () => Promise<void>) {
    this.#waiting += 1
    this.#last = this.#last.then(step).then(() => {
      this.#waiting -= 1
    })
    return this.#last
  }
}
