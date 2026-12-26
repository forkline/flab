/**
 * Today keeps still while it loads: from the moment in which a person sees a panel or a button, it
 * stays where it is, also when Flab answers slowly. Otherwise a press lands on something else.
 */
import type { Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expect, test } from './base.ts'
import { allLoaded, part, parts, writeDay, writeItem } from './today.ts'

const day = 86_400_000
/** How long each answer of Flab takes here. */
const slow = 400

interface Seen {
  __flab: {
    /** Where each was first seen. */
    panels: Record<string, number>
    moves: { at: number; what: string }[]
  }
}

/** Runs in every frame, and looks before each frame that is drawn. */
function watchPlaces() {
  const seen = { panels: {} as Record<string, number>, moves: [] as Seen['__flab']['moves'] }
  Object.assign(window, { __flab: seen })
  const first = new WeakMap<Element, string>()
  const isTop = window === window.top
  const look = () => {
    requestAnimationFrame(look)
    const today = '.workspace:not([hidden])'
    const all = isTop ? `${today} .slot, ${today} button, ${today} header a` : 'button'
    for (const element of document.querySelectorAll(all)) {
      const { x, y, width, height } = element.getBoundingClientRect()
      const asSeen = { opacityProperty: true, visibilityProperty: true }
      if (width === 0 || !element.checkVisibility(asSeen)) continue
      const isPanel = element.matches('.slot')
      const title = element.querySelector('iframe, h2')
      const name = isPanel
        ? (title?.getAttribute('title') ?? title?.textContent?.trim() ?? '')
        : element.getAttribute('aria-label') || element.textContent?.trim()
      // A panel may not change its height either, because what is below it would move.
      const place = (isPanel ? [x, y, width, height] : [x, y]).map(Math.round).join(' ')
      const before = first.get(element)
      if (before === undefined) {
        first.set(element, place)
        if (isPanel) seen.panels[name ?? ''] = Date.now()
      } else if (before !== place) {
        first.set(element, place)
        seen.moves.push({ at: Date.now(), what: `${name}: ${before} -> ${place}` })
      }
    }
  }
  requestAnimationFrame(look)
}

/** What moved after a person could see it. */
async function moved(page: Page) {
  const top = await page.evaluate(() => (window as unknown as Seen).__flab)
  const moves = top.moves.map(({ what }) => what)
  for (const frame of page.frames().slice(1)) {
    const title = await (await frame.frameElement()).getAttribute('title')
    const shown = top.panels[title ?? '']
    const inside = await frame.evaluate(() => (window as unknown as Seen).__flab.moves)
    // Before its panel is seen, nobody sees what is in it.
    moves.push(
      ...inside
        .filter(({ at }) => shown !== undefined && at > shown)
        .map(({ what }) => `in ${title}, ${what}`),
    )
  }
  return { moves, panels: Object.keys(top.panels) }
}

for (const [device, size] of [
  ['a desktop', { width: 1360, height: 820 }],
  ['a phone', { width: 390, height: 844 }],
] as const) {
  test(`nothing on Today moves while it loads, on ${device}`, async ({ page, create }) => {
    const bench = await create()
    writeDay(bench, '# Agenda\n09:00 Plan\n14:00 Review\n# Tasks\n- [ ] Order paper\n')
    for (const n of [1, 2, 3]) {
      writeItem(bench, `due-${n}`, `Due ${n}`, Date.now() - 9 * day, { look_again: '2026-01-01' })
    }
    writeItem(bench, 'old', 'Old', Date.now() - 60 * day)
    await bench.serve(undefined, [])
    await resize(page, size)
    let asked = Date.now()
    await page.route('**/api/**', async (route) => {
      asked = Date.now()
      await new Promise((done) => setTimeout(done, slow))
      // The page can be gone by then.
      await route.continue().catch(() => {})
    })
    await page.addInitScript(watchPlaces)
    await bench.openToday(page)
    await allLoaded(page)
    for (const name of Object.keys(parts) as (keyof typeof parts)[]) {
      await expect(part(page, name).locator('body')).toBeVisible()
    }
    // All of it came by itself, not because Flab stopped waiting for it.
    await expect(page.locator('.workspace:not([hidden]) [inert]')).toHaveCount(0, {
      timeout: 2_000,
    })
    await expect(page.getByRole('button', { name: 'Use my own', exact: true })).toBeVisible()
    // What comes late has come once nothing was asked for a while.
    await expect.poll(() => Date.now() - asked, { timeout: 60_000 }).toBeGreaterThan(5 * slow)

    const { moves, panels } = await moved(page)
    expect(panels).toEqual(expect.arrayContaining(Object.values(parts)))
    expect(moves).toEqual([])
  })
}
