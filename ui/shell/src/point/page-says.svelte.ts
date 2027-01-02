/**
 * Asks the shown page what is at a place, if it has the script for it (`page-helper.js`). The page is a
 * stranger's. It gets a place and nothing else, answers only what was asked, and can begin nothing.
 */
import { type Box, type Part, readPart, type View } from './spot.ts'

/** A page that is busy gets this long. Then the place counts without its word. */
const patience = 400
/** So many messages that nobody asked for, and Flab doesn't listen any more. */
const mostUnasked = 20

export class PageSays {
  /** It has the script. */
  isHere = $state(false)
  /** It told so, or had its time to do it. */
  readonly known: Promise<void>
  #tell = () => {}
  readonly #port: MessagePort
  readonly #view: () => View
  /** How often it was asked, and how many messages came. */
  #number = 0
  #heard = 0
  #waiting: { number: number; done(part: Part | undefined): void } | undefined

  /** `origin` is the server that was opened, so nobody else gets to hear of it. */
  constructor(page: Window, origin: string, view: () => View) {
    const { port1, port2 } = new MessageChannel()
    this.#port = port1
    this.#view = view
    this.known = new Promise((done) => {
      this.#tell = done
      setTimeout(done, patience)
    })
    port1.onmessage = (event) => this.#hear(event)
    page.postMessage({ flab: 'point' }, origin, [port2])
  }

  #hear({ data }: MessageEvent<unknown>) {
    if (++this.#heard > this.#number + mostUnasked) return this.close()
    if (data === 'here' && !this.isHere) {
      this.isHere = true
      return this.#tell()
    }
    const waiting = this.#waiting
    if (waiting && Array.isArray(data) && data[0] === waiting.number) {
      this.#waiting = undefined
      waiting.done(readPart(data[1], this.#view()))
    }
  }

  /** The next question takes the place of one that still waits, which gets no answer then. */
  #ask(what: string, ...how: readonly (number | string)[]): Promise<Part | undefined> {
    this.#waiting?.done(undefined)
    this.#waiting = undefined
    if (!this.isHere) return Promise.resolve(undefined)
    const number = ++this.#number
    return new Promise((done) => {
      const late = setTimeout(() => {
        if (this.#waiting?.number === number) this.#waiting = undefined
        done(undefined)
      }, patience)
      this.#waiting = {
        number,
        done: (part) => {
          clearTimeout(late)
          done(part)
        },
      }
      this.#port.postMessage([number, what, ...how])
    })
  }

  at = (box: Box) => this.#ask('at', ...box)
  next = (step: 1 | -1) => this.#ask('next', step)
  find = (selector: string) => this.#ask('find', selector)
  scroll = (x: number, y: number, right: number, down: number) =>
    this.#ask('scroll', x, y, right, down)

  close() {
    this.#waiting?.done(undefined)
    this.#waiting = undefined
    this.isHere = false
    this.#port.close()
  }
}
