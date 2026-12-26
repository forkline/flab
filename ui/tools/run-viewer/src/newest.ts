/**
 * Follows some evidence that may still grow. It reads only what it hasn't read, and keeps the newest
 * part, so what is on the screen stays where it is.
 */
import type { Evidence, EvidenceRef, View } from '@forkline/flab-tool'

/** Enough for a diff of about 400,000 lines. */
export const atOnce = 32 * 1024 * 1024

export class Newest {
  pieces: string[] = []
  /** How many pieces were let go from the front. */
  dropped = 0
  /** Where to go on, in bytes. Missing before the first read. */
  end: number | undefined
  size = 0
  /** The start was too long ago to read. */
  isCut = false
  /** How often it was read anew, because it got shorter. */
  restarts = 0
  #length = 0
  readonly #ref: EvidenceRef
  readonly #most: number

  constructor(ref: EvidenceRef, most = atOnce) {
    this.#ref = ref
    this.#most = most
  }

  /** Reads what is new, and calls `more` for each part. */
  async read(view: Pick<View, 'read'>, more: () => void = () => {}) {
    for (;;) {
      const from = this.end
      const part = (await view.read(this.#ref, from ?? 0)) as Evidence
      // Another call was faster.
      if (this.end !== from) return
      if (from !== undefined && part.size < this.size) {
        this.#forget()
        continue
      }
      this.size = part.size
      if (from === undefined && part.size > this.#most) {
        this.isCut = true
        this.end = part.size - this.#most
        continue
      }
      let text = part.type === 'diff' ? part.patch : part.type === 'log' ? part.text : part.log
      this.end = part.next ?? part.size
      // Only a part of the last character may be there yet. It's read again with the rest of it.
      if (part.next === undefined && text.endsWith('\uFFFD')) {
        const whole = text.replace(/\uFFFD+$/, '')
        // Where a long one was cut, each byte of half a character has arrived as one sign.
        const half = this.isCut && this.pieces.length === 0 ? /^\uFFFD*/.exec(whole)?.[0].length : 0
        const rest = whole.slice(half)
        // Bytes that are not text each arrived as a sign of three bytes, so they can't be counted.
        // Then it goes on at the end.
        if (!rest.includes('\uFFFD')) {
          text = whole
          this.end = part.offset + (half ?? 0) + new TextEncoder().encode(rest).length
        }
      }
      if (text) this.#add(text)
      more()
      if (part.next === undefined) return
    }
  }

  #forget() {
    this.pieces = []
    this.dropped = 0
    this.#length = 0
    this.end = undefined
    this.isCut = false
    this.restarts++
  }

  #add(text: string) {
    this.pieces.push(text)
    this.#length += text.length
    while (this.#length > this.#most && this.pieces.length > 1) {
      this.#length -= (this.pieces.shift() as string).length
      this.dropped++
    }
  }
}
