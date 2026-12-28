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

export const lowControls = (target: Page | Frame) =>
  target.evaluate(() =>
    [...document.querySelectorAll('a, button, input, summary, [role=option]')]
      .filter((element) => {
        const sees = window.visibleToTests ?? element.checkVisibility
        return sees.call(element, { opacityProperty: true })
      })
      // A round button is as easy to hit as the line it is on.
      .map((element) => {
        const tick = element.matches('[type=checkbox]') && (element as HTMLInputElement).labels?.[0]
        return tick || (element.closest('label') ?? element)
      })
      .filter((element) => element.getBoundingClientRect().height < 44)
      .map((element) => element.outerHTML.slice(0, 80)),
  )
