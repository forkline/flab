/**
 * The browser stops a tool that takes the keyboard by itself, but not in the few seconds after a
 * click in it. Somebody who writes in Flab's part would go on writing into the tool. So Flab takes the
 * keyboard back, and stops a tool that does it again and again.
 */

/** Shorter than a person needs from a key to a click somewhere else. */
const letGo = 400
/*
 * Somebody who types slowly pauses for longer than that. So after typing, or entering a field, Flab
 * takes it back for as long as a click in the tool counts, unless its page tells of a press there. A page
 * may be too busy to tell, so it may have been the person all the same. The keyboard goes where no key
 * does anything then, and not back into the field.
 */
/** As long as a click counts. */
export const rightOfClick = 5_000
const mostTimes = 3

const stops = new WeakMap<Element, () => void>()
const times = new WeakMap<Element, number[]>()

/** Says how to stop the tool in this frame. */
export const mayStop = (frame: Element, stop: () => void) => void stops.set(frame, stop)

/** This one took the keyboard, and no person can have meant that. It is stopped if it goes on. */
export function tookIt(frame: Element, time: number) {
  const now = [...(times.get(frame) ?? []), time].filter((one) => one > time - rightOfClick)
  times.set(frame, now)
  if (now.length >= mostTimes) stops.get(frame)?.()
}

/** It was the person after all. */
const didNotTake = (frame: Element, time: number) =>
  void times.set(frame, times.get(frame)?.filter((one) => one !== time) ?? [])

/**
 * The tool that Flab last took the keyboard from although the person may have pressed something in it,
 * and the place where the keyboard went. The tool lost it only because of Flab.
 */
let taken: { frame: Element; place: HTMLElement; until: number } | undefined

/** Whoever does something in Flab isn't in the tool any more. */
function forget() {
  taken = undefined
  removeEventListener('keydown', forget, true)
  removeEventListener('pointerdown', forget, true)
}

function remember(frame: Element, place: HTMLElement, time: number) {
  taken = { frame, place, until: time + rightOfClick }
  addEventListener('keydown', forget, true)
  addEventListener('pointerdown', forget, true)
}

/**
 * Whether the person is in this tool, so that it may ask for what only Flab does. That is so where the
 * keyboard is, and also right after Flab put it aside: what they pressed there still counts.
 */
export function isIn(frame: Element) {
  const { activeElement } = document
  if (activeElement === frame) return true
  return taken?.frame === frame && activeElement === taken.place && performance.now() < taken.until
}

/** The last press with a mouse or a finger in a tool, as Flab's own script in the tool's page told. */
let pressed: { frame: Element; time: number } | undefined
/** What Flab took from a tool last. Says whether that press was the reason after all. */
let unsure: (() => void) | undefined
/** They want to know that the person is in the tool, although Flab wasn't sure at first. */
const whenIn = new Set<() => void>()

/** The keyboard goes there as soon as the finger is up again. */
const untilItGoes = 1_000

/**
 * A press with a mouse or a finger, and no key: who types while a tool takes the keyboard presses that
 * key in the tool.
 */
export function pressedIn(frame: Element, time: number) {
  // The word from another tool can come after a newer press here. From the same tool, a later word is
  // about the same press or a newer one, and knows better when it was.
  if (pressed && pressed.frame !== frame && pressed.time > time) return
  pressed = { frame, time }
  unsure?.()
}

/** Whether the keyboard went into this tool at that time because the person pressed something in it. */
export const wentIn = (frame: Element, time: number, since = -Infinity) =>
  pressed?.frame === frame &&
  pressed.time > Math.max(since, time - untilItGoes) &&
  // Another clock said when, so it can seem a bit later than it was.
  pressed.time < time + 100

/** Calls this when Flab learns a moment later that the person went into a tool. */
export function onIn(call: () => void) {
  whenIn.add(call)
  return () => void whenIn.delete(call)
}

/** The tool that Flab itself brings the keyboard to now. */
let meant: HTMLIFrameElement | undefined

/** Flab puts the keyboard into this tool now, and nobody pressed anything in it. */
export function brings(frame: HTMLIFrameElement | undefined) {
  meant = frame
  setTimeout(() => {
    if (meant === frame) meant = undefined
  }, 100)
}

/** For who pressed something of Flab's beside a tool, and goes on in it. No guard takes that back. */
export function bringTo(frame: HTMLIFrameElement | undefined) {
  brings(frame)
  frame?.contentWindow?.focus()
  // In Firefox, that does nothing when what had the keyboard goes in the same moment.
  setTimeout(() => {
    if (meant === frame && document.activeElement === document.body) frame?.focus()
  }, 20)
}

export const isBrought = (frame: Element) => frame === meant

/** What a guard did about a `blur`. Another one that hears of the same leaves it at that. */
const answered = new WeakMap<Event, 'back' | 'aside'>()

/** `aside` is the place where no key does anything. */
export function createKeyboardGuard(aside: () => HTMLElement | undefined) {
  let last = -Infinity
  let place: HTMLElement | undefined
  /** The last thing here was to type, or to go where one types. */
  let writes = false
  return {
    /** The person did something here. */
    touch(event: Event) {
      // Shift+Tab goes to the tool, and that is meant.
      const leaves = event instanceof KeyboardEvent && event.key === 'Tab'
      last = leaves ? -Infinity : event.timeStamp
      place = event.target instanceof HTMLElement ? event.target : undefined
      writes = !leaves && place?.matches('textarea, input') === true
    },
    /** The person did something elsewhere on Flab's page, so nobody writes here any more. */
    left() {
      ;[last, writes] = [-Infinity, false]
    },
    /**
     * Flab itself put the keyboard into a field. Nobody did that with a key or a press, so a tool that
     * gets the keyboard right after it may have been clicked into, and it goes `aside`.
     */
    brought(field: HTMLElement, time: number) {
      ;[place, last, writes] = [field, time - letGo - 1, true]
    },
    /**
     * For `blur` of the window. If the keyboard comes back now: `back` to where it was, because a
     * tool took it, or `aside`, because nobody knows whether the person wanted to be in the tool. After
     * a press in the tool it stays there.
     */
    takeBack(event: Event): 'back' | 'aside' | undefined {
      const known = answered.get(event)
      if (known) return known
      const { timeStamp } = event
      const frame = document.activeElement
      const since = timeStamp - last
      if (!(frame instanceof HTMLIFrameElement) || frame === meant) return
      if (since > (writes ? rightOfClick : letGo)) return
      if (wentIn(frame, timeStamp, last)) return
      // Only what no person can have meant counts against the tool.
      if (since <= letGo) tookIt(frame, timeStamp)
      const isAtOnce = since <= letGo
      const quiet = isAtOnce ? undefined : aside()
      const [back, then, didWrite] = [quiet ?? place, last, writes]
      let isMoved = false
      if (quiet) remember(frame, quiet, timeStamp)
      // The browser is still handing it over, and would go on with that.
      const timer = setTimeout(() => {
        isMoved = true
        window.focus()
        back?.focus({ preventScroll: true })
        // Giving it back is nothing that the person did, so the time goes on from their key.
        ;[place, last, writes] = [back, then, didWrite]
      })
      // The tool's page can tell of the press a moment later than the browser of the keyboard. It isn't
      // worth waiting for, because a tool would have the keyboard for as long.
      unsure = () => {
        // Who did something in Flab since then is there.
        if (last !== then || !wentIn(frame, timeStamp, then)) return
        unsure = undefined
        clearTimeout(timer)
        if (isAtOnce) didNotTake(frame, timeStamp)
        if (isMoved) bringTo(frame)
        for (const call of whenIn) call()
      }
      answered.set(event, isAtOnce ? 'back' : 'aside')
      return isAtOnce ? 'back' : 'aside'
    },
  }
}
