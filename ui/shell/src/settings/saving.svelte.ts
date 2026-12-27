/** One setting that is saved at once: it says so, takes it back, and keeps why it couldn't. */
import { Refusal, sentence } from '../api.ts'

/** Takes a change back. */
export type Undo = () => unknown

export class Saving {
  saved = $state(false)
  problem = $state<string>()
  busy = $state(false)
  #undo: Undo | undefined

  async save(change: () => Undo | Promise<Undo>) {
    if (this.busy) return
    this.busy = true
    this.saved = false
    this.problem = undefined
    try {
      this.#undo = await change()
      this.saved = true
    } catch (error) {
      this.problem = sentence(String(error instanceof Error ? error.message : error))
    }
    this.busy = false
  }

  async undo() {
    const undo = this.#undo
    if (this.busy || !undo) return
    this.busy = true
    this.problem = undefined
    try {
      await undo()
      this.saved = false
      this.#undo = undefined
    } catch (error) {
      this.problem = sentence(String(error instanceof Error ? error.message : error))
      // Somebody changed it since, so there is nothing of this page's left to take back.
      if (error instanceof Refusal && error.status === 409) {
        this.saved = false
        this.#undo = undefined
      }
    }
    this.busy = false
  }
}
