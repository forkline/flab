/** A conversation in which an agent hands over tools, and what a person does with their previews. */
import type { Locator, Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { type Bench, expect } from './base.ts'
import { approve, type Step } from './bench.ts'
import { goTo } from './forms.ts'
import { click, ended, field, talk as said, strip, write } from './talking.ts'

const workspace = `title: Morning
layout:
  columns:
    - width: 8
      panels:
        - { id: runs, tool: flab/run-list, title: Runs }
    - width: 5
      panels:
        - { id: talk, tool: flab/conversation }
`
export const shows = (name: string, files: Record<string, string>): Step => ({
  flab: ['show_tool', { name, files }],
})
type Create = (options: object) => Promise<Bench>

export const isFirefox = (page: Page) =>
  page.context().browser()?.browserType().name() === 'firefox'

/** A run waits for an answer, and an agent hands over one thing for each message. */
export async function begin(page: Page, create: Create, talk: Step[][], isPhone = false) {
  const bench = await create({ reviewer: approve(1), talk })
  bench.write('flab/workspaces/mine.yaml', workspace)
  bench.commit('flab')
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  await bench.serve(undefined, [])
  await bench.open(page)
  // Until somebody has read it, what Flab says about Firefox leaves a card on a phone no room.
  if (isFirefox(page)) await page.getByRole('button', { name: 'I understand' }).click()
  await goTo(page, 'mine')
  if (isPhone)
    await page
      .getByRole('group', { name: 'Panels' })
      .getByRole('button', { name: 'Conversation' })
      .click()
  await expect(field(page)).toBeVisible()
  await write(page, 'Show my runs as a factory floor')
  // Until then, what somebody types belongs to the conversation that isn't there yet.
  await expect(field(page)).toHaveAccessibleName('Message')
  return { bench, run }
}

/**
 * Until the page says so too. What it says then takes another line, so what is below it moves, also
 * from under a pointer that is about to press.
 */
export async function done(page: Page, bench: Bench, turns: number) {
  await ended(bench, turns)
  await expect(strip(page)).toContainText('No engine is running')
}

/** The address names the conversation, and with that it is shown. Nobody has to choose it. */
export async function isBack(page: Page) {
  await expect(page).toHaveURL(/#mine\/conversation\/\w+$/)
  await expect(
    said(page).getByRole('heading', { name: 'Show my runs as a factory floor', level: 1 }),
  ).toBeVisible()
}

/** Loads the page anew, which shows the same conversation again. */
export async function again(page: Page) {
  const address = page.url()
  await page.reload()
  await isBack(page)
  expect(page.url()).toBe(address)
}

/** Where Flab asks first with which data. */
export async function mine(page: Page) {
  if (isFirefox(page)) await click(page, 'With my work')
}

export const card = (page: Page, title: string) =>
  strip(page).getByRole('region', { name: `Preview of “${title}”` })
/** What Flab says over a preview that it would do. */
export const line = (page: Page) =>
  page.getByRole('status').filter({ hasText: 'A preview does nothing by itself.' })
/** Opens the page of the tool, and waits until the small preview is gone. It has the same name. */
export async function large(page: Page) {
  await click(page, /^Open .* large$/)
  await onlyLarge(page)
}
/** Until then the card can still be there, whose panel has the same name. */
export async function onlyLarge(page: Page) {
  await expect(page.getByRole('heading', { name: 'What the agent made' })).toBeVisible()
  await expect(page.locator('section[aria-label^="Preview of"] iframe')).toHaveCount(0)
}
/** The panel on the page of the tool, which is no card. */
export const shown = (page: Page, title: string) =>
  page.getByRole('region', { name: 'Preview', exact: true }).getByTitle(title).contentFrame()
export const crate = (page: Page) =>
  tool(page, 'Factory floor').getByRole('button', { name: /Round/ })

export async function pressable(page: Page, name: string) {
  const button = page.getByRole('main').getByRole('button', { name, exact: true })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  return button
}

/** Where it is once it stands still. What comes later around it moves it, and then a press misses it. */
export async function restingBox(of: Locator) {
  let box = await of.boundingBox()
  await expect(async () => {
    const before = box
    await of.page().waitForTimeout(1_000)
    box = await of.boundingBox()
    expect(box).toEqual(before)
  }).toPass()
  if (!box) throw new Error('It has no place on the screen.')
  return box
}
