/**
 * No button does something else than the one that a person saw when they decided to press it. An
 * answer from another page, a new question or a tool can change what is on the screen in the last
 * moment. So a button does nothing until it has been on the screen for a while, at the same place and
 * with the same meaning. A click or a tap that comes too early starts the wait again.
 */

import { untrack } from 'svelte'
import { on } from 'svelte/events'

/** Longer than between seeing something and pressing it, and than between two clicks of a double click. */
export const settle = 500

export class Steady {
  /** Whether a press counts now. The buttons look like that, too. */
  ready = $state(false)
  /** When the last change was on the screen, in the time of events. */
  #since = Infinity
  #place = ''
  #turn = 0
  /** What counted before a wait that {@link goOn} can end. */
  #before: { since: number; place: string } | undefined
  readonly #placeNow: () => string
  readonly #refuses: (event: Event) => boolean

  /** `placeNow` says where it is on the screen. `refuses` is for what never counts, however late. */
  constructor(placeNow: () => string, refuses: (event: Event) => boolean) {
    this.#placeNow = placeNow
    this.#refuses = refuses
  }

  /** Something is new or different, so everything has to wait again. */
  touch(canGoOn = false) {
    const mine = ++this.#turn
    const before = { since: this.#since, place: this.#place }
    // Another reason to wait isn't over with this one.
    this.#before = canGoOn && this.ready ? before : undefined
    this.#since = Infinity
    this.ready = false
    // Not before a person can see it, however busy the page is, and not in a hidden tab.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (mine !== this.#turn) return
        this.#since = performance.now()
        this.#place = this.#placeNow()
        setTimeout(() => {
          // It can have slid here meanwhile, such as a panel that gets another place.
          if (mine === this.#turn) this.look()
          if (mine !== this.#turn) return
          this.ready = true
          this.#before = undefined
        }, settle)
      }),
    )
  }

  /**
   * The reason of the last `touch(true)` is over before its time, so what counted before it counts
   * again. Nothing that began another wait meanwhile is over.
   */
  goOn() {
    if (!this.#before) return
    this.#turn++
    this.#since = this.#before.since
    this.#place = this.#before.place
    this.#before = undefined
    this.ready = true
    this.look()
  }

  /**
   * For when something around it changed. If that moved it, the wait starts again now, and not only
   * at the next press, which would do nothing although the button looked ready.
   */
  look() {
    if (this.#since !== Infinity && this.#place !== this.#placeNow()) this.touch()
  }

  /** Whether this press was meant for what is there. The time is from when the finger moved. */
  allows(event: Event) {
    if (this.#refuses(event)) return false
    const { timeStamp } = event
    if (!this.ready || timeStamp < this.#since + settle) {
      // Somebody who clicks on and on, as a game in a tool can ask for, never gets one to count.
      if (event instanceof MouseEvent && event.detail > 0) this.touch()
      return false
    }
    if (this.#place === this.#placeNow()) return true
    // Something around it moved it.
    this.touch()
    return false
  }
}

/**
 * For a question in a dialog. A tool can have it open right under the pointer of somebody who clicks
 * there on and on. So a yes waits from when the dialog is there, and again when it moves: it is in the
 * middle, and grows with what is in it. Call it while the component is made. "No" doesn't wait.
 */
export function steadyIn(dialog: () => HTMLElement | undefined) {
  const steady = new Steady(
    () => {
      const { left, bottom } = dialog()?.getBoundingClientRect() ?? new DOMRect()
      return `${Math.round(left)} ${Math.round(bottom)}`
    },
    // A key that somebody holds was pressed for what was there before.
    (event) => event instanceof KeyboardEvent && event.repeat,
  )
  $effect(() => {
    const element = dialog()
    if (!element) return
    untrack(() => steady.touch())
    const sizes = new ResizeObserver(() => steady.look())
    sizes.observe(element)
    const off = on(window, 'resize', () => steady.look())
    return () => {
      sizes.disconnect()
      off()
    }
  })
  return steady
}
