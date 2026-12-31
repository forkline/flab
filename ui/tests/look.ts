/** What the tests look at on the screen itself: contrast, and what fits. */
import { expect, type Frame, type Page } from '@playwright/test'
import { type Color, contrast, over } from './contrast.ts'

export async function frameOf(page: Page, title: string): Promise<Frame> {
  const frame = await (
    await page.waitForSelector(`iframe[title="${title}"]:not(.starting)`)
  ).contentFrame()
  if (!frame) throw new Error(`${title} has no frame`)
  return frame
}

/** Text that is on screen, with its colour and everything painted behind it. */
export const painted = (target: Page | Frame) =>
  target.evaluate(() => {
    const context = new OffscreenCanvas(1, 1).getContext('2d') as OffscreenCanvasRenderingContext2D
    // Every way of writing a colour becomes four numbers.
    const read = (color: string) => {
      context.clearRect(0, 0, 1, 1)
      context.fillStyle = color
      context.fillRect(0, 0, 1, 1)
      const [red, green, blue, alpha] = context.getImageData(0, 0, 1, 1).data
      return [red, green, blue, (alpha ?? 0) / 255] as [number, number, number, number]
    }
    const root = document.querySelector('dialog[open]') ?? document.body
    const found = []
    for (const element of [root, ...root.querySelectorAll('*')]) {
      const words = [...element.childNodes]
        .filter((node) => node.nodeType === Node.TEXT_NODE)
        .map((node) => node.textContent?.trim())
        .join(' ')
        .trim()
      const sees = window.visibleToTests ?? element.checkVisibility
      if (!words || !sees.call(element, { opacityProperty: true })) continue
      if (['STYLE', 'SCRIPT'].includes(element.tagName)) continue
      const layers = []
      for (let at: Element | null = element; at; at = at.parentElement) {
        layers.unshift(read(getComputedStyle(at).backgroundColor))
      }
      found.push({ words, text: read(getComputedStyle(element).color), layers })
    }
    return found
  })

/** `least` is how many texts have to be there, so that an empty page isn't fine too. */
export async function expectReadable(target: Page | Frame, least = 3) {
  const found = await painted(target)
  expect(found.length).toBeGreaterThanOrEqual(least)
  const white: Color = [255, 255, 255, 1]
  const weak = found
    .map(({ words, text, layers }) => ({
      words,
      ratio: contrast(
        text,
        layers.reduce((below, layer) => over(layer, below), white),
      ),
    }))
    .filter(({ ratio }) => ratio < 4.5)
  expect(weak).toEqual([])
}

/** Elements that stick out of the page, unless something around them scrolls. */
export const sticksOut = (target: Page | Frame) =>
  target.evaluate(() => {
    const width = document.documentElement.clientWidth
    const scrolls = (element: Element) => {
      for (let at = element.parentElement; at && at !== document.body; at = at.parentElement) {
        if (getComputedStyle(at).overflowX !== 'visible' && at.tagName !== 'MAIN') return true
      }
      return false
    }
    const wide = [...document.body.querySelectorAll('*')].filter((element) => {
      const { left, right, width: own } = element.getBoundingClientRect()
      return own > 0 && (left < -0.5 || right > width + 0.5) && !scrolls(element)
    })
    const page = document.scrollingElement as Element
    return {
      page: page.scrollWidth - page.clientWidth,
      main:
        [...document.querySelectorAll('main')].map((m) => m.scrollWidth - m.clientWidth)[0] ?? 0,
      wide: wide.map((element) => element.outerHTML.slice(0, 80)),
    }
  })
export const fits = { page: 0, main: 0, wide: [] }

/** What a mouse needs, by WCAG 2.2. On a wide screen with one, Flab's own controls are lower. */
export const forMouse = 24
/** Controls that somebody can miss: with a finger, unless `least` says something else. */
export const lowControls = (target: Page | Frame, least = 44) =>
  target.evaluate(
    (least) =>
      [...document.querySelectorAll('a, button, input, summary, [role=option]')]
        .filter((element) => {
          const sees = window.visibleToTests ?? element.checkVisibility
          return sees.call(element, { opacityProperty: true })
        })
        // A round button is as easy to hit as the line it is on.
        .map((element) => {
          const tick =
            element.matches('[type=checkbox]') && (element as HTMLInputElement).labels?.[0]
          return tick || (element.closest('label') ?? element)
        })
        .filter((element) => element.getBoundingClientRect().height < least)
        .map((element) => element.outerHTML.slice(0, 80)),
    least,
  )

/**
 * Text and controls that nobody can read or press, although they are shown: cut off by what is
 * around them, outside of what can be scrolled to, at the very edge of the window, or below
 * something else. Forms that let the browser put its own bubble over the page are named too.
 */
export const unseen = (page: Page) =>
  page.evaluate(() => {
    const root = document.querySelector('dialog[open]') ?? document.body
    const found = new Set<string>()
    const say = (what: string, element: Element) =>
      found.add(`${what}: ${(element.textContent || element.outerHTML).trim().slice(0, 60)}`)
    const scrolls = (value: string) => value === 'auto' || value === 'scroll'
    /** Only for a screen reader, and so of no size on purpose. */
    const isHidden = (element: Element) => {
      for (let at: Element | null = element; at; at = at.parentElement) {
        const { clipPath, position } = getComputedStyle(at)
        if (clipPath !== 'none' && position === 'absolute') return true
      }
      return element.closest('svg, [aria-hidden=true]') !== null
    }

    /** Whether all of it can be brought into the window. */
    const reach = (from: Element | null, box: DOMRect) => {
      let { left, top, right, bottom } = box
      for (let at = from; at; at = at.parentElement) {
        const { overflowX, overflowY, position } = getComputedStyle(at)
        if (at === document.documentElement || at === document.body) break
        const around = at.getBoundingClientRect()
        const [x, y] = [around.left + at.clientLeft, around.top + at.clientTop]
        if (scrolls(overflowY)) {
          const down = top - y + at.scrollTop
          if (down < -1 || down + bottom - top > at.scrollHeight + 1) return 'can’t be scrolled to'
          if (at.scrollHeight - down - (bottom - top) < 4) return 'touches the lower edge'
          ;[top, bottom] = [y, y + Math.min(bottom - top, at.clientHeight)]
        } else if (overflowY !== 'visible' && (top < y - 2 || bottom > y + at.clientHeight + 2))
          return 'is cut off'
        if (scrolls(overflowX)) {
          const along = left - x + at.scrollLeft
          if (along < -1 || along + right - left > at.scrollWidth + 1) return 'can’t be scrolled to'
          ;[left, right] = [x, x + Math.min(right - left, at.clientWidth)]
        } else if (overflowX !== 'visible' && (left < x - 1 || right > x + at.clientWidth + 1))
          return 'is cut off'
        if (position === 'fixed') break
      }
      const isInside = left > -1 && right < innerWidth + 1 && top > -1 && bottom < innerHeight + 1
      return isInside ? undefined : 'is outside of the window'
    }

    const shown = (element: Element) =>
      (window.visibleToTests ?? element.checkVisibility).call(element, { opacityProperty: true })
    const seen: Element[] = []
    for (const element of root.querySelectorAll('*')) {
      if (!shown(element) || isHidden(element)) continue
      const control = element.matches('input, select, textarea, button, a')
      const own = control ? [element.getBoundingClientRect()] : []
      const its: DOMRect[] = []
      for (const node of element.childNodes) {
        if (node.nodeType !== Node.TEXT_NODE || !node.textContent?.trim()) continue
        const range = document.createRange()
        range.selectNodeContents(node)
        its.push(...range.getClientRects())
      }
      const isThere = ({ width, height }: DOMRect) => width > 0 && height > 0
      const faults = [
        // Its words can be cut off by itself, and its box only by what is around it.
        ...its.filter(isThere).map((box) => reach(element, box)),
        ...own.filter(isThere).map((box) => reach(element.parentElement, box)),
      ]
      if (faults.length > 0) seen.push(element)
      for (const fault of faults) if (fault) say(fault, element)
    }

    // What is above it, once it is in sight.
    for (const element of seen) {
      element.scrollIntoView({ block: 'nearest', inline: 'nearest' })
      const { left, top, width, height } = element.getBoundingClientRect()
      const [x, y] = [left + width / 2, top + Math.min(height / 2, innerHeight / 2)]
      const above = document.elementFromPoint(x, y)
      if (!above || above.contains(element) || element.contains(above)) continue
      // A list that somebody opened is above everything for as long as it is open.
      if (above.closest('[popover]')) continue
      // A control over its own label or picture is one thing.
      if (above.closest('label, button, a')?.contains(element)) continue
      say('is covered', element)
    }
    for (const form of root.querySelectorAll('form'))
      if (shown(form) && !form.noValidate) say('has the bubbles of the browser', form)
    return [...found]
  })
