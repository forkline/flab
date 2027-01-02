/**
 * The browser stops a tool that takes the keyboard by itself, but not in the few seconds after a
 * click in it. Somebody who writes in Flab's part would go on writing into the tool. So Flab takes the
 * keyboard back, and stops a tool that does it again and again.
 */
import { withKeyboard } from '../frames.ts'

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
/** So soon after Flab took the keyboard out of a tool, no hand has pressed there once more. */
const noHand = 50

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
  const activeElement = withKeyboard()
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
  const had = withKeyboard()
  frame?.contentWindow?.focus()
  // In Firefox, that does nothing when what had the keyboard goes in the same moment, and in WebKit
  // not from a frame in one shadow tree into a frame in another one.
  setTimeout(() => {
    const isStuck = had !== frame && withKeyboard() === had
    if (meant === frame && (document.activeElement === document.body || isStuck)) frame?.focus()
  }, 20)
}

export const isBrought = (frame: Element) => frame === meant

/**
 * So long Flab waits for the word of a press before it takes the keyboard out of a tool. Nearly always
 * the word comes some milliseconds after the keyboard went there, and in Chromium too late for a
 * timer that is due at once. The keyboard would go out and back, and a key in between would be lost. See
 * `docs/experiments/0162-the-first-letter-after-a-press-in-a-tool.md`.
 */
const wordIsDue = 50

/** A tool has the keyboard only until then, unless Flab hears of a press. */
let waiting: { until: number; over: Promise<void>; end(): void } | undefined

/**
 * Resolves when Flab has decided whether the keyboard stays where it is. Until then, that a tool has it
 * doesn't say that the person is there.
 */
export async function isDecided() {
  while (waiting) await waiting.over
}

/** Calls this when the word of a press is due. Gives back what ends the wait before that. */
function waitForWord(then: () => void) {
  const now = performance.now()
  // A tool can take the keyboard again and again meanwhile, and gets no more time by that.
  const until = waiting?.until ?? now + wordIsDue
  waiting?.end()
  let resolve = () => {}
  const over = new Promise<void>((done) => {
    resolve = done
  })
  const end = () => {
    clearTimeout(timer)
    if (waiting === mine) waiting = undefined
    resolve()
  }
  const timer = setTimeout(() => {
    then()
    end()
  }, until - now)
  const mine = { until, over, end }
  waiting = mine
  return end
}

/** What a guard did about a `blur`. Another one that hears of the same leaves it at that. */
const answered = new WeakMap<Event, 'back' | 'aside'>()

/** `aside` is the place where no key does anything. */
export function createKeyboardGuard(aside: () => HTMLElement | undefined) {
  let last = -Infinity
  let place: HTMLElement | undefined
  /** The last thing here was to type, or to go where one types. */
  let writes = false
  /** The `last` after which Flab has waited for the word of a press already. */
  let waitedAfter: number | undefined
  /** What this took the keyboard from last. */
  let lost: { from: Element; time: number } | undefined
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
      const frame = withKeyboard()
      const since = timeStamp - last
      if (!(frame instanceof HTMLIFrameElement) || frame === meant) return
      if (since > (writes ? rightOfClick : letGo)) return
      if (wentIn(frame, timeStamp, last)) {
        waiting?.end()
        return
      }
      const isAtOnce = since <= letGo
      // Only what no person can have meant counts against the tool.
      const counts = isAtOnce || (lost?.from === frame && timeStamp - lost.time < noHand)
      if (counts) tookIt(frame, timeStamp)
      const quiet = isAtOnce ? undefined : aside()
      const [back, then, didWrite] = [quiet ?? place, last, writes]
      // One wait for each key or press here. A tool that takes the keyboard again and again would have
      // it nearly all the time otherwise, and get what the person types.
      const waits = !isAtOnce && (waitedAfter !== last || waiting !== undefined)
      if (waits) waitedAfter = last
      /** The tool that it was taken from, and when. That can be another one than it went into first. */
      let moved: { from: Element; time: number } | undefined
      if (quiet) remember(frame, quiet, timeStamp)
      const move = () => {
        const at = withKeyboard()
        // Who went on in Flab while it waited is there, and so is who Flab brought to a tool. A tool
        // can only give the keyboard back to the page, and then nothing in it has it.
        const isInTool = at instanceof HTMLIFrameElement && at !== meant
        if (!isAtOnce && !isInTool && at !== document.body) return
        const now = performance.now()
        // The person pressed in another tool meanwhile, and no `blur` of this window tells of that.
        if (isInTool && at !== frame && wentIn(at, now, then)) {
          unsure = undefined
          for (const call of whenIn) call()
          return
        }
        moved = { from: isInTool ? at : frame, time: now }
        lost = moved
        if (quiet && taken?.frame === frame) remember(moved.from, quiet, timeStamp)
        window.focus()
        back?.focus({ preventScroll: true })
        // Giving it back is nothing that the person did, so the time goes on from their key.
        ;[place, last, writes] = [back, then, didWrite]
      }
      // Right after a key it can't have been the person, and the next key may come at any moment. So
      // that waits only until the browser has handed it over, because it would go on with that.
      const timer = waits ? undefined : setTimeout(move)
      const end = waits ? waitForWord(move) : () => clearTimeout(timer)
      // The tool's page can still tell of the press after that.
      unsure = () => {
        // Who did something in Flab since then is there.
        if (last !== then) return
        const isHere = wentIn(frame, timeStamp, then)
        if (!isHere && !(moved && wentIn(moved.from, moved.time, then))) return
        unsure = undefined
        end()
        if (isHere && counts) didNotTake(frame, timeStamp)
        if (moved) bringTo(isHere ? frame : (moved.from as HTMLIFrameElement))
        for (const call of whenIn) call()
      }
      answered.set(event, isAtOnce ? 'back' : 'aside')
      return isAtOnce ? 'back' : 'aside'
    },
  }
}
