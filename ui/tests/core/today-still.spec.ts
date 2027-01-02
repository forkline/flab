/**
 * Today keeps still while it loads: from the moment in which a person sees a panel or a button, it
 * stays where it is, also when Flab answers slowly. Otherwise a press lands on something else.
 */
import type { Page } from '@playwright/test'
import { goToRuns, resize } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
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
      const sees = window.visibleToTests ?? element.checkVisibility
      if (width === 0 || !sees.call(element, asSeen)) continue
      const isPanel = element.matches('.slot')
      const inside = element.querySelector('.framed')?.shadowRoot
      const title = element.querySelector('h2') ?? inside?.querySelector('iframe')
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

/*
 * On a phone, two buttons stand before what Flab has yet to say something about. One answer is held
 * back, so that what comes with it surely comes after they are seen. At this width it would fit
 * beside them at first, also in a browser whose scrollbar takes room.
 */
for (const [title, held, role, late] of [
  ['Today', 'ready', 'link', /^Setup/],
  ['Runs', 'products', 'button', 'Start a run'],
] as const) {
  test(`on a phone, what comes late in the heading of ${title} pushes no button`, async ({
    page,
    create,
  }) => {
    const bench = await create()
    await bench.serve(undefined, [])
    await resize(page, { width: 430, height: 932 })
    await bench.openToday(page)
    if (title === 'Runs') await goToRuns(page)
    const gate = Promise.withResolvers<void>()
    await page.route(`**/api/${held}`, async (route) => {
      await gate.promise
      await route.continue().catch(() => {})
    })
    await page.reload()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText(title)
    const places = async () => {
      const names = ['New work item', 'Commands']
      const boxes = names.map((name) => page.getByRole('button', { name, exact: true }))
      return Promise.all(boxes.map((button) => button.boundingBox()))
    }
    const before = await places()
    gate.resolve()
    await expect(page.getByRole(role, { name: late })).toBeVisible()
    expect(await places()).toEqual(before)
  })
}

/** A connection to agents of which there is no news. Flab waits 10 s for it before it answers. */
function addSilentAgents(bench: Bench) {
  bench.write(
    'flab/connectors/silent/extension.yaml',
    'kind: connector\ntitle: Silent\nprovides: { flab/agent: { run: [bash, agents.sh] } }\n',
  )
  bench.write(
    'flab/connectors/silent/agents.sh',
    'for i in $(seq 3000); do test -e "$HOME/go" && break; sleep 0.02; done\n',
  )
  bench.write('flab/connections/silent.yaml', JSON.stringify({ uses: 'silent', title: 'Silent' }))
}

/** The person says yes to its command. */
const allowSilent = (page: Page) =>
  page.evaluate(async () => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const url = '/api/connections/silent'
    const question = await (await fetch(`${url}/question`, { headers })).json()
    const body = JSON.stringify({ content: question.content })
    const allowed = await fetch(`${url}/allow`, { method: 'POST', headers, body })
    if (!allowed.ok) throw new Error(await allowed.text())
  })

test('a panel that waits long holds up no other, and stays as high as it was', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await allLoaded(page)
  // From the next time on, “Needs you” waits for news of this one.
  addSilentAgents(bench)
  await allowSilent(page)
  await page.addInitScript(watchPlaces)
  await page.reload()
  const needs = part(page, 'needs').locator('body')
  const unseen = page.locator('.workspace:not([hidden]) .slot[inert]')
  for (const name of Object.keys(parts) as (keyof typeof parts)[]) {
    await expect(part(page, name).locator('body')).toBeVisible()
  }
  // Long before Flab would show them whatever is missing, and while the first one still waits.
  await expect(unseen).toHaveCount(0, { timeout: 4_000 })
  await expect(needs).toContainText('Loading…')
  // Its answer comes after 10 s. Until then nothing moves, also past the moment in which a tool
  // once said how high “Loading…” is. There is nothing to wait for, so the time has to pass.
  await page.waitForTimeout(6_000)
  const { moves, panels } = await moved(page)
  await expect(needs).toContainText('Loading…')
  expect(panels).toEqual(expect.arrayContaining(Object.values(parts)))
  expect(moves).toEqual([])
  bench.write('home/go', '')
})
