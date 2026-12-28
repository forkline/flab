/**
 * Previews open by themselves, also while somebody works elsewhere in Flab. This keeps the keyboard
 * where the person is, and tells a press in a preview from one beside it.
 *
 * Not every browser stops a page in a frame from taking the keyboard: Firefox does it for one that
 * nobody ever clicked. So what a preview takes from a field of Flab's goes back. See
 * `talk/keyboard.ts`, which does this for the field of a conversation, and experiment 0092.
 */
import { on } from 'svelte/events'
import { guardsKeyboard } from './offline.ts'
import { createKeyboardGuard, isBrought, rightOfClick } from './talk/keyboard.ts'

/** The frames of the open previews, with the place beside each where no key does anything. */
const open = new Map<Element, () => HTMLElement | undefined>()
let field: HTMLElement | undefined

const guard = createKeyboardGuard(() => open.get(document.activeElement as Element)?.())

/**
 * The last key or press on Flab's own page, which counts as one for a frame too. The browser may count
 * from when it ended, and a little later than the event says.
 */
let last = { time: -Infinity, isTab: false }
/** Where the pointer was last seen. Inside of a frame nobody sees it. */
let pointer = { x: -1, y: -1 }
const surelyOver = rightOfClick + 1_000
/** The frame that the keyboard went into. */
let went: { frame: Element; time: number } | undefined
/** The frame that the pointer moved into. No tool can bring that about. */
let entered: { frame: Element; time: number } | undefined

function touch(event: Event) {
  const { target } = event
  const writes = target instanceof HTMLElement && target.matches('textarea, input, select')
  field = writes ? target : undefined
  if (writes) guard.touch(event)
  else guard.left()
  if (event.type !== 'focusin') note(event)
}

function note(event: Event) {
  last = { time: event.timeStamp, isTab: (event as KeyboardEvent).key === 'Tab' }
}

function follow({ type, target, timeStamp, clientX: x, clientY: y }: PointerEvent) {
  const isMoved = x !== pointer.x || y !== pointer.y
  pointer = { x, y }
  // When what covered a frame goes, the browser says that the pointer went in, and it only rests.
  if (type !== 'pointerover' || !isMoved || !(target instanceof Element)) return
  if (open.has(target)) entered = { frame: target, time: timeStamp }
}

function onblur(event: Event) {
  // In Firefox, the frame only has it one task later.
  if (document.activeElement === document.body) setTimeout(() => goesInto(event))
  else goesInto(event)
}

function goesInto(event: Event) {
  const { activeElement } = document
  if (!activeElement || !open.has(activeElement)) return
  if (!isBrought(activeElement)) went = { frame: activeElement, time: event.timeStamp }
  // A form that has just closed has no field to go back to.
  if (field?.checkVisibility()) guard.takeBack(event)
}

/**
 * Whether the person pressed something in this preview in the last seconds. The browser says that
 * somebody pressed something, also when it was beside the frame. So within a few seconds of such a
 * press, only what a tool can't do by itself shows that the person is in it: the pointer moved into
 * the frame, or the keyboard did where the browser guards it. Otherwise it's `perhaps`.
 */
export function isPressedIn(frame: Element): boolean | 'perhaps' {
  if (document.activeElement !== frame || !navigator.userActivation?.isActive) return false
  return isSurelyIn(frame) || 'perhaps'
}

function isSurelyIn(frame: Element) {
  if (performance.now() - last.time > surelyOver) return true
  if (entered?.frame === frame && entered.time > last.time) return true
  if (went?.frame !== frame || went.time < last.time) return false
  return guardsKeyboard || (last.isTab && went.time - last.time < 100)
}

let offs: (() => void)[] = []

/** For as long as the frame is there. */
export function guardAgainst(frame: Element, aside: () => HTMLElement | undefined) {
  if (open.size === 0) {
    // What was pressed before nobody noted.
    last = { time: performance.now(), isTab: false }
    offs = [
      ...(['pointerdown', 'keydown', 'focusin'] as const).map((type) =>
        on(window, type, touch, { capture: true }),
      ),
      ...(['pointerup', 'keyup', 'click'] as const).map((type) =>
        on(window, type, note, { capture: true }),
      ),
      ...(['pointermove', 'pointerover', 'pointerdown'] as const).map((type) =>
        on(window, type, follow, { capture: true, passive: true }),
      ),
      on(window, 'blur', onblur),
    ]
    const { activeElement } = document
    field = undefined
    if (activeElement instanceof HTMLElement && activeElement.matches('textarea, input, select')) {
      // It opened while the person was in a field.
      field = activeElement
      guard.brought(activeElement, performance.now())
    }
  }
  open.set(frame, aside)
  return () => {
    open.delete(frame)
    if (open.size > 0) return
    for (const off of offs) off()
    offs = []
    went = entered = undefined
  }
}
