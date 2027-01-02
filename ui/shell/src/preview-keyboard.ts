/**
 * Previews open by themselves, also while somebody works elsewhere in Flab. This keeps the keyboard
 * where the person is, and tells a press in a preview from one beside it.
 *
 * Not every browser stops a page in a frame from taking the keyboard: in Firefox, one that nobody ever
 * clicked can take it. So what a preview takes from a field of Flab's goes back, and in Firefox also
 * what it takes from anywhere else. See `talk/keyboard.ts`, which does this for the field of a
 * conversation, and experiment 0092.
 *
 * In a tool that the person has, what they press happens at once. So the second part is for every tool.
 */
import { on } from 'svelte/events'
import { withKeyboard } from './frames.ts'
import { guardsKeyboard } from './offline.ts'
import {
  createKeyboardGuard,
  isBrought,
  pressedIn,
  rightOfClick,
  tookIt,
  wentIn,
} from './talk/keyboard.ts'

/** The frames of the open previews, with the place beside each where no key does anything. */
const open = new Map<Element, () => HTMLElement | undefined>()
let field: HTMLElement | undefined

const guard = createKeyboardGuard(() => open.get(withKeyboard() as Element)?.())

/** The last key or press on Flab's own page. */
let last = { time: -Infinity, isKey: false, isTab: false }
/** The last one in a tool, which the first script in the tool's page told. */
let inTool: { frame: Element; time: number } | undefined
/** The frames of all tools, previews or not. */
const noted = new Set<Element>()

function touch(event: Event) {
  const { target } = event
  const writes = target instanceof HTMLElement && target.matches('textarea, input, select')
  field = writes ? target : undefined
  if (writes) guard.touch(event)
  else guard.left()
  if (event.type !== 'focusin') note(event)
  // Then the Tab went to something of Flab's, and into no frame.
  else last.isTab = false
}

function note(event: Event) {
  const { key } = event as KeyboardEvent
  last = {
    time: event.timeStamp,
    isKey: key !== undefined,
    isTab: event.type === 'keydown' && key === 'Tab',
  }
  // Somebody who goes on typing after Flab put the keyboard aside was in no preview.
  if (put && last.isKey && document.activeElement === put.place) put.time = last.time
}

function onblur(event: Event) {
  // In Firefox, the frame only has it one task later.
  if (document.activeElement === document.body) setTimeout(() => goesInto(event))
  else goesInto(event)
}

function goesInto(event: Event) {
  const activeElement = withKeyboard()
  if (!activeElement || !open.has(activeElement)) return
  const isMeant = isBrought(activeElement)
  // A form that has just closed has no field to go back to.
  const isBack = field?.checkVisibility() && guard.takeBack(event)
  const isByTab = last.isTab && event.timeStamp - last.time < atOnce
  const isPressed = wentIn(activeElement, event.timeStamp, last.time)
  if (isMeant || isBack || isByTab || isPressed) before = { at: activeElement, wasActive: true }
  else if (!guardsKeyboard) watch()
}

let forgets: (() => void)[] = []

/**
 * So that {@link isPressedIn} can tell for this tool. What `hear` gets first has to be the port and the
 * secret of `server/first.js`, which runs before anything of the tool and keeps both to itself. Over
 * the port that script also gets the keys of Flab's actions, and says which one was pressed.
 *
 * It tells of a press with a mouse or a finger twice: over the port, and with a message to this window,
 * which `told` gets. In WebKit only the second is here before Flab would take the keyboard back. See
 * `docs/experiments/0155-the-words-typed-after-a-press-in-a-tool.md`.
 */
export function notePresses(frame: Element, onAction: (action: string) => void) {
  if (noted.size === 0) {
    // What was pressed before nobody noted.
    last = { time: performance.now(), isKey: false, isTab: false }
    forgets = (['pointerdown', 'keydown', 'pointerup', 'keyup', 'click'] as const).map((type) =>
      on(window, type, note, { capture: true }),
    )
  }
  noted.add(frame)
  let port: MessagePort | undefined
  let secret: string | undefined
  /** Keys and their action in turn. */
  let keys: string[] = []
  // Each page has a clock of its own. The message that took the shortest tells best how far this
  // one is ahead, and never too little. So a press can seem later than it was only by that.
  let ahead = Infinity
  function learn(sent: number, pressed?: number, isPointer = false) {
    ahead = Math.min(ahead, performance.now() - sent)
    if (pressed === undefined) return
    const time = pressed + ahead
    if (!inTool || time > inTool.time) inTool = { frame, time }
    if (isPointer) pressedIn(frame, time)
  }
  return {
    hear(first: MessagePort, itsSecret: unknown) {
      if (port) return
      port = first
      if (typeof itsSecret === 'string' && itsSecret) secret = itsSecret
      port.onmessage = ({ data }: MessageEvent<string | [number, number?, boolean?]>) =>
        typeof data === 'string' ? onAction(data) : learn(...data)
      port.postMessage(keys)
    },
    keys(now: string[]) {
      keys = now
      port?.postMessage(keys)
    },
    /** Whether this message to the window is from the script. The tool can send any other. */
    told(data: unknown) {
      if (secret === undefined || !Array.isArray(data) || data[0] !== secret) return false
      learn(data[1], data[2], true)
      return true
    },
    forget() {
      port?.close()
      noted.delete(frame)
      if (inTool?.frame === frame) inTool = undefined
      if (noted.size > 0) return
      for (const forget of forgets) forget()
      forgets = []
    },
  }
}

/**
 * Whether the person pressed something in this tool in the last seconds. The browser only says that
 * somebody pressed something, and not where. The tool's page has a script of Flab's that says it. If
 * that was the last press anywhere in Flab, it's certain, but only where no frame can take the keyboard
 * from somebody who writes elsewhere. Everything else is `perhaps`, which is no yes.
 */
export function isPressedIn(frame: Element): boolean | 'perhaps' {
  if (withKeyboard() !== frame || !navigator.userActivation?.isActive) return false
  return isSurelyIn(frame) || 'perhaps'
}

function isSurelyIn(frame: Element) {
  if (!guardsKeyboard || inTool?.frame !== frame) return false
  return inTool.time > last.time && performance.now() - inTool.time < rightOfClick
}

/** As long as for the keyboard, which comes by another way too. */
const lateBy = 150
/** The press in a tool that opened an address last. */
let used: { frame: Element; time: number } | undefined

const isUsed = (frame: Element) =>
  used?.frame === frame && inTool?.frame === frame && inTool.time <= used.time

/**
 * Whether the last press in this tool hasn't opened anything yet. The browser lets each press open one
 * window, and knows nothing of what Flab opens in itself. The word of a new press can come a moment
 * later than what the tool wants.
 */
export async function isNewPress(frame: Element) {
  for (let waited = 0; isUsed(frame) && waited < lateBy; waited += pause)
    await new Promise((resolve) => setTimeout(resolve, pause))
  return !isUsed(frame)
}

/** Uses up the last press in this tool. False if it was before. */
export function takePress(frame: Element) {
  if (isUsed(frame)) return false
  if (inTool?.frame === frame) used = { frame, time: inTool.time }
  return true
}
/** A press in another tool can count first, and move the keyboard there some milliseconds later. */
const settles = 100

/**
 * Whether a press counts now. That somebody pressed something comes to this page by another way than
 * what the tool wants, and in Chromium often later. So this waits a moment for it. What comes in that
 * time counts only if the keyboard stays in this tool, and if nobody pressed anything on Flab's page.
 * See `docs/experiments/0098-four-more-page-tests-that-fail-now-and-then.md`.
 */
export async function isActivated(frame: Element) {
  const isActive = () => navigator.userActivation?.isActive === true
  const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))
  if (isActive()) {
    // That can be for an earlier press, and the tool's page has yet to tell of this one.
    for (let waited = 0; waited < lateBy; waited += pause) {
      if (!guardsKeyboard || isSurelyIn(frame)) break
      await wait(pause)
    }
    return true
  }
  const onPage = last
  const isStillIn = () => withKeyboard() === frame && last === onPage
  const until = performance.now() + lateBy
  while (isStillIn() && performance.now() < until) {
    await wait(pause)
    if (!isActive()) continue
    await wait(settles)
    return isStillIn() && isActive()
  }
  return false
}

// Where a frame can take the keyboard at any time

/** Often enough that hardly a key of somebody who types goes to the wrong place. */
const pause = 10
/** The browser can say a moment later that somebody pressed something. */
const patience = 30
/** So long after a Tab, the keyboard goes where that Tab went. */
const atOnce = 150
/** After Flab put the keyboard aside, somebody who types goes on, and notices. */
const quiet = 1_000

/** The frame that the pointer is over, also if it only rests there. */
let under: Element | undefined
/** What had the keyboard when this last looked, and whether a press counted then. */
let before: { at: Element | null; wasActive: boolean } | undefined
/** When Flab last put it aside, and what had it. */
let put: { time: number; place: Element | undefined } | undefined
/** Since when a frame has it without a press. The browser can say of the press a moment later. */
let doubt: { frame: Element; since: number } | undefined

function over(event: PointerEvent) {
  const [target] = event.composedPath()
  under = target instanceof Element && open.has(target) ? target : undefined
}

/**
 * No event says that the keyboard went from one frame to another. So this looks again and again who
 * has it. A preview keeps it only if the person can have pressed something in it.
 */
function watch() {
  const at = withKeyboard()
  const isActive = navigator.userActivation?.isActive === true
  const [was, wasActive] = [before?.at ?? null, before?.wasActive ?? false]
  // Nobody has it while the person is in another window.
  if (!document.hasFocus()) return
  if (at && at !== was && open.has(at) && !isBrought(at)) {
    const now = performance.now()
    if (doubt?.frame !== at) doubt = { frame: at, since: now }
    // Who was in another tool can type its next key at any moment, and that would look like a press in
    // this one. So it goes back there at once.
    const wasInTool = was instanceof HTMLIFrameElement && !open.has(was)
    if (!isActive && under === at && !wasInTool && now - doubt.since < patience) return
    doubt = undefined
    // Nobody pressed anything, or the pointer is somewhere else.
    if (!isActive || under !== at) return giveBack(at, was)
    // Somebody pressed something. It can have been in the tool where the keyboard was, or a key here.
    const isAgain = put !== undefined && now - put.time < quiet
    if (((wasInTool || last.isKey) && wasActive) || isAgain) return putAside(at)
  }
  before = { at, wasActive: isActive }
}

function giveBack(frame: Element, was: Element | null) {
  tookIt(frame, performance.now())
  if (was instanceof HTMLIFrameElement && was.isConnected) return was.contentWindow?.focus()
  window.focus()
  if (was instanceof HTMLElement && was !== document.body && was.isConnected)
    was.focus({ preventScroll: true })
  else (frame as HTMLElement).blur()
}

/** Where no key does anything, since nobody knows whether the person wanted to be in the preview. */
function putAside(frame: Element) {
  const place = open.get(frame)?.()
  put = { time: performance.now(), place }
  window.focus()
  place?.focus({ preventScroll: true })
  before = { at: place ?? null, wasActive: true }
}

let offs: (() => void)[] = []

/** For as long as the frame is there. */
export function guardAgainst(frame: Element, aside: () => HTMLElement | undefined) {
  if (open.size === 0) {
    offs = [
      ...(['pointerdown', 'keydown', 'focusin'] as const).map((type) =>
        on(window, type, touch, { capture: true }),
      ),
      on(window, 'blur', onblur),
      ...(guardsKeyboard ? [] : looksAgain()),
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
    before = under = put = doubt = undefined
  }
}

function looksAgain() {
  const timer = setInterval(watch, pause)
  before = { at: withKeyboard(), wasActive: navigator.userActivation?.isActive === true }
  return [
    ...(['pointerover', 'pointerdown'] as const).map((type) =>
      on(window, type, over, { capture: true, passive: true }),
    ),
    // The page has it again, whoever gave it back.
    on(window, 'focus', () => setTimeout(watch)),
    () => clearInterval(timer),
  ]
}
