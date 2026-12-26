import type { Evidence, EvidenceRef, View } from '@forkline/flab-tool'
// More than this is only read if somebody wants it.
import { atOnce, Newest } from './newest.ts'

/** Evidence that may still grow, for a component to watch. */
export class Live {
  /** Goes up with each part that arrives. */
  parts = $state(0)
  problem = $state<string>()
  readonly newest: Newest

  constructor(ref: EvidenceRef) {
    this.newest = new Newest(ref)
  }

  async read(view: View) {
    this.problem = undefined
    try {
      await this.newest.read(view, () => this.parts++)
      // Also if it's empty so far.
      this.parts++
    } catch (error) {
      this.problem = (error as Error).message
    }
  }
}

/** The text of some evidence, read in parts. */
export class Text {
  pieces = $state.raw<string[]>([])
  /** Where to go on, if there is more. */
  next = $state<number>()
  size = $state(0)
  problem = $state<string>()
  key: string
  readonly #ref: EvidenceRef

  constructor(ref: EvidenceRef) {
    this.#ref = ref
    this.key = keyOf(ref)
  }

  async read(view: View) {
    this.problem = undefined
    const from = this.next ?? 0
    const pieces = from === 0 ? [] : [...this.pieces]
    try {
      let next: number | undefined = from
      while (next !== undefined && next - from < atOnce) {
        const part: Evidence = await view.read(this.#ref, next)
        pieces.push(part.type === 'diff' ? part.patch : part.type === 'log' ? part.text : part.log)
        this.size = part.size
        next = part.next
      }
      this.next = next
      this.pieces = pieces
    } catch (error) {
      this.problem = (error as Error).message
    }
    return this
  }

  /** Whether this is the complete answer for some evidence. */
  isFor(ref: EvidenceRef) {
    return this.key === keyOf(ref) && this.problem === undefined
  }

  /** Whether both say the same, such as the diffs of two stages when the second changed nothing. */
  equals(other: Text) {
    const [mine, theirs] = [this, other].map((text) => text.pieces.join(''))
    return this.size === other.size && this.next === other.next && mine === theirs
  }
}

/** Another one means that it has to be read again. */
const keyOf = (ref: EvidenceRef) => JSON.stringify(ref)
