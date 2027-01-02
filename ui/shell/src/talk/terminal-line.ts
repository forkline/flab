/**
 * What goes between one terminal of the core and its screen: what was printed, what is typed, and how
 * large it is. See `docs/decisions/0110-a-terminal-is-a-part-of-flab.md`.
 */
import { Refusal } from '../api.ts'
import type { Outcome, Talks, Terminal, TerminalPiece, TerminalSize } from './source.ts'
import type { Screen } from './terminal-screen.ts'

/** Between two tries, in milliseconds. */
const waits = [250, 500, 1_000, 2_000, 4_000, 8_000, 15_000]
/** The core takes 64 KiB at once, and a letter has at most 3 bytes in it. */
const atOnce = 16_000
/** More than this isn't typed, and hardly meant to be pasted. */
const mostTyped = 1_000_000
/** What a screen that had too much to do waits at most before it reads on, in milliseconds. */
const longestRest = 250
/** A new one says something at once. If not, it still gets its size. */
const firstWord = 500

interface Hears {
  /** Its title, its size or whether it ended. */
  piece(piece: TerminalPiece): void
  /** It is closed, here or in another window. */
  gone(): void
  /** Why what was typed or asked for didn't arrive. Nothing once it does again. */
  problem(problem: string | undefined): void
}

export class TerminalLine {
  readonly screen: Screen
  readonly id: string
  /** When somebody last typed here. */
  typedAt = -Infinity
  readonly #talks: Talks
  readonly #hears: Hears
  /** The byte from which it reads on. */
  #next = 0
  #following: AbortController | undefined
  /** What a program asked before this page looked was answered then, or by nobody. */
  #isOld = false
  /** This page opened it, so what it asked before the first word is for this screen. */
  #isNew: boolean
  /** Of all windows that show it, one answers what a program asks. */
  #answers = false
  #typed = ''
  #isSending = false
  #size: TerminalSize
  #isSizing = false
  #isClosed = false

  constructor(talks: Talks, terminal: Terminal, screen: Screen, isNew: boolean, hears: Hears) {
    this.#talks = talks
    this.#hears = hears
    this.#isNew = isNew
    this.#size = { columns: terminal.columns, rows: terminal.rows }
    this.screen = screen
    this.id = terminal.id
    // What was printed was printed for this size.
    screen.resize(this.#size)
  }

  /** Reads on while somebody looks at it, and only then. */
  follow(isSeen: boolean) {
    if (isSeen === (this.#following !== undefined) || this.#isClosed) return
    if (!isSeen) {
      this.#following?.abort()
      this.#following = undefined
      return
    }
    const following = new AbortController()
    this.#following = following
    const { signal } = following
    this.#answerAlone(signal)
    setTimeout(() => signal.aborted || this.fit(), firstWord)
    void this.#read(signal)
  }

  #answerAlone(signal: AbortSignal) {
    const until = new Promise<void>((done) =>
      signal.addEventListener('abort', () => done(), { once: true }),
    )
    navigator.locks
      .request(`flab-terminal-${this.id}`, { signal }, async () => {
        this.#answers = true
        await until
        this.#answers = false
      })
      // Nobody looks at it any more, and it never was its turn.
      .catch(() => {})
  }

  async #read(signal: AbortSignal) {
    let failures = 0
    while (!signal.aborted && !this.#isClosed) {
      try {
        await this.#talks.followTerminal(this.id, this.#next, signal, async (piece) => {
          if (signal.aborted) return
          failures = 0
          await this.#show(piece, signal)
        })
      } catch (error) {
        if (signal.aborted) return
        if (error instanceof Refusal && error.status === 404) return this.#end()
      }
      await pause(waits[Math.min(failures++, waits.length - 1)] as number, signal)
    }
  }

  async #show(piece: TerminalPiece, signal: AbortSignal) {
    const isFirst = this.#next === 0
    this.#next = piece.next
    const began = performance.now()
    this.#isOld = piece.replay === true && !this.#isNew
    // A part is missing, so nothing that was open in it goes on: no colour, no half sequence.
    if (piece.skipped) void this.screen.write('\x18\x1b[0m')
    if (piece.data) await this.screen.write(bytesOf(piece.data))
    this.#isOld = false
    this.#isNew = false
    if (piece.closed) return this.#end()
    this.#hears.piece(piece)
    if (isFirst) this.fit()
    else if (!this.#isSizing && !isSame(piece, this.#size)) {
      // Another window made it larger or smaller.
      this.#size = { columns: piece.columns, rows: piece.rows }
      this.screen.resize(this.#size)
    }
    // While a program prints without an end, the rest of the page needs its time as well.
    await pause(Math.min(performance.now() - began, longestRest), signal)
  }

  #end() {
    if (this.#isClosed) return
    this.#isClosed = true
    this.#following?.abort()
    this.#hears.gone()
  }

  /** As many letters as there is room for, here and in the shell. */
  fit() {
    this.screen.fit()
    void this.#tellSize()
  }

  /** The last size counts, whatever was between. */
  async #tellSize() {
    if (this.#isSizing) return
    this.#isSizing = true
    while (!this.#isClosed && !isSame(this.screen.size, this.#size)) {
      this.#size = this.screen.size
      // If it doesn't arrive, the next change or the next look says it again.
      await this.#talks.sizeTerminal(this.id, this.#size)
    }
    this.#isSizing = false
  }

  type(data: string, isAnswer = false) {
    if (isAnswer) {
      if (this.#isOld || !this.#answers) return
    } else {
      this.typedAt = performance.now()
    }
    if (this.#typed.length + data.length > mostTyped) {
      // Half of a command is worse than none.
      this.#hears.problem('That is too long for a terminal, so none of it was typed.')
      return
    }
    this.#typed += data
    if (!this.#isSending) void this.#send()
  }

  /** One request at a time, or the shell would read them in another order. */
  async #send() {
    this.#isSending = true
    while (this.#typed && !this.#isClosed) {
      let end = Math.min(atOnce, this.#typed.length)
      // Not within a letter that takes two places.
      if (/[\uD800-\uDBFF]/.test(this.#typed[end - 1] ?? '') && end < this.#typed.length) end--
      const part = this.#typed.slice(0, end)
      this.#typed = this.#typed.slice(end)
      const done = await this.#talks.typeInto(this.id, part)
      this.#hears.problem(whyNot(done))
      // Flab may have got it, so nothing is sent twice, and what came after it isn't typed alone.
      if (done.result !== 'done') this.#typed = ''
    }
    this.#isSending = false
  }

  /** Only what is on this page. The shell goes on. */
  close() {
    this.#isClosed = true
    this.#following?.abort()
    this.screen.close()
  }
}

export function whyNot(done: Outcome<unknown>) {
  if (done.result === 'done') return
  return done.reason ?? 'Flab didn’t answer, so this may not have arrived.'
}

const isSame = (one: TerminalSize, other: TerminalSize) =>
  one.columns === other.columns && one.rows === other.rows

function bytesOf(data: string) {
  const text = atob(data)
  const bytes = new Uint8Array(text.length)
  for (let index = 0; index < text.length; index++) bytes[index] = text.charCodeAt(index)
  return bytes
}

function pause(time: number, signal: AbortSignal) {
  return new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer)
      signal.removeEventListener('abort', done)
      resolve()
    }
    const timer = setTimeout(done, signal.aborted ? 0 : time)
    signal.addEventListener('abort', done)
  })
}
