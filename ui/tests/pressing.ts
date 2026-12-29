/**
 * Every press of a test waits until the browser has drawn what it presses at its place, in a tool or
 * on Flab's own page.
 *
 * The browser sends a press to the frame that it drew last at that point. Playwright asks the page
 * where the button is, and the page knows it before anything is drawn. So a press right after a
 * change of workspace went to the page around the tool: nothing happened, and nothing said so. A
 * person can't be that early, because they see the tool in the same moment in which it can be
 * pressed. See `docs/experiments/0072-presses-before-a-tool-is-drawn.md`.
 *
 * The same takes a press on Flab's page into a tool: what is below a tool moves up when the tool gets
 * lower, such as the field and its buttons while a conversation is set up, and for a moment the tool
 * is still drawn there.
 *
 * Only moves of the pointer are sent again, never a press. So one that is lost for another reason
 * still fails the test.
 *
 * Both also look anew for what they are for if it has gone out of sight before anything was
 * pressed. Playwright holds on to the element that it found first. A row that goes to another group of its list, such as a run that now
 * waits, stays behind in the page, hidden, so Playwright would wait for it until the time is over.
 */
import { test as base, errors, expect, type Frame, type Locator, type Page } from '@playwright/test'
import { asOldest } from './oldest.ts'

type Options = Parameters<Locator['click']>[0]

/** Room for a busy computer. */
const longest = 20_000

/**
 * After this, a move or a press looks anew for what it is for. In a tab that isn't in front, the
 * browser takes seconds for each of them, and one that is cut off and begun again never gets
 * through. So this is far longer than that.
 */
const anew = 10_000

/**
 * Whether what Playwright says of a press means that it reached the page. It says that it presses
 * also where something else had come under the point by then: it holds that press back, says what
 * was in the way, and tries again.
 */
function isSent(log: string) {
  const [, ...after] = log.split(/performing \w+ action/)
  const last = after.at(-1)
  return last !== undefined && !last.includes('intercepts pointer events')
}

/** The test puts this on the window of a tool. */
declare global {
  interface Window {
    /** What the pointer was last moved on. */
    pointed?: EventTarget | null
  }
}

/**
 * The frame in which a press on this arrives. Nothing if the page has no other one, so that none can
 * be drawn in the way.
 */
async function frameUnder(target: Locator, timeout: number) {
  const element = await target.elementHandle({ timeout })
  const inside = await element?.contentFrame()
  const frame = inside ?? (await element?.ownerFrame())
  return frame && target.page().frames().length > 1 ? { frame, isAnywhere: !!inside } : undefined
}

const listen = (frame: Frame) =>
  frame.evaluate(() => {
    if (window.pointed === undefined)
      addEventListener('pointermove', ({ target }) => (window.pointed = target), true)
    window.pointed = null
  })

/** Whether the last move arrived on this, and not on what was drawn there before. */
const isPointed = (target: Locator, timeout: number) =>
  target.evaluate(
    (element) => {
      const { pointed } = window
      if (!(pointed instanceof Node)) return false
      const label = pointed instanceof Element && pointed.closest('label')
      return element.contains(pointed) || (label && label.control === element)
    },
    undefined,
    { timeout },
  )

/** On the page, right next to the middle of what can be seen of it in its frame. */
async function besideMiddle(target: Locator, timeout: number) {
  const box = await target.boundingBox({ timeout })
  const { x, y } = await target.evaluate(
    (element) => {
      const { left, right, top, bottom } = element.getBoundingClientRect()
      const middle = (from: number, to: number, end: number) =>
        (Math.max(from, 0) + Math.min(to, end)) / 2 - from
      return { x: middle(left, right, innerWidth), y: middle(top, bottom, innerHeight) }
    },
    undefined,
    { timeout },
  )
  return box && { x: box.x + x + 1, y: box.y + y }
}

async function untilDrawn(target: Locator, options: Options) {
  const until = Date.now() + (options?.timeout || longest)
  // Never so little that a step says it had no time, instead of what is said below.
  const left = () => Math.max(1_000, until - Date.now())
  const under = await frameUnder(target, left())
  if (!under) return
  const { frame, isAnywhere } = under
  const position = options?.position
  for (;;) {
    await listen(frame)
    // Playwright chooses the same point for the press.
    const moved = await target.hover({ position, timeout: Math.min(left(), anew) }).then(
      () => true,
      (error) => {
        if (!(error instanceof errors.TimeoutError) || Date.now() >= until) throw error
        return false
      },
    )
    if (!moved) continue
    const arrived = isAnywhere
      ? await frame.evaluate(() => !!window.pointed)
      : await isPointed(target, left())
    if (arrived) return
    if (Date.now() > until) throw new Error(`No move of the pointer arrives on ${target}.`)
    // To the same point again would be no move.
    const beside = await besideMiddle(target, left())
    if (beside) await target.page().mouse.move(beside.x, beside.y)
  }
}

const isChanged = new WeakSet<object>()

/** All locators of this process, because a test gets them in many ways. */
function change(page: Page) {
  const every: Locator = Object.getPrototypeOf(page.locator('html'))
  if (isChanged.has(every)) return
  isChanged.add(every)
  for (const name of ['click', 'dblclick', 'check', 'uncheck', 'tap'] as const) {
    const press = every[name]
    every[name] = async function (this: Locator, options?: Options) {
      // One that is forced is meant to come whatever is there.
      if (options?.force || options?.trial) return press.call(this, options)
      // Without a time of its own, the test's is the end.
      const until = options?.timeout ? Date.now() + options.timeout : Number.POSITIVE_INFINITY
      for (;;) {
        await untilDrawn(this, options)
        const timeout = Math.max(1, Math.min(anew, until - Date.now()))
        try {
          return await press.call(this, { ...options, timeout })
        } catch (error) {
          // A press that arrived is never sent again.
          if (!(error instanceof errors.TimeoutError) || isSent(error.message)) throw error
          if (Date.now() >= until) throw error
        }
      }
    }
  }
}

declare global {
  interface Window {
    /** The test hears from it that a tool of Flab's own shows an error. */
    toolFailed?: (what: string) => Promise<void>
  }
}

/** Runs in Flab's page, and tells the test each error that one of its own tools shows. */
function watchTools() {
  if (window !== window.top) return
  const told = new Set<string>()
  new MutationObserver(() => {
    for (const note of document.querySelectorAll<HTMLElement>('.note[data-from="flab"]')) {
      const error = note.querySelector('.error pre')?.textContent
      if (!error) continue
      const what = `${note.dataset.tool}: ${error}`
      if (told.has(what)) continue
      told.add(what)
      void window.toolFailed?.(what)
    }
  }).observe(document, { subtree: true, childList: true, characterData: true })
}

/**
 * A test fails if a tool of Flab's own shows an error, whatever the test is about. In the project
 * `webkit`, the browser also lacks what the oldest WebKitGTK of the app lacks.
 */
export const test = base.extend({
  context: async ({ context }, use, info) => {
    const errors: string[] = []
    await context.exposeBinding('toolFailed', (_, what: string) => void errors.push(what))
    await context.addInitScript(watchTools)
    if (info.project.name === 'webkit') await context.addInitScript(asOldest)
    await use(context)
    expect(errors, 'Tools of Flab’s own that showed an error').toEqual([])
  },
  page: async ({ page }, use) => {
    change(page)
    await use(page)
  },
})
