import { expect, type Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { test as base } from '../pressing.ts'
import { Bench } from './bench.ts'

/** Each test has a core and a home folder of its own, and leaves nothing behind. */
export const test = base.extend<{ create: typeof Bench.create }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names from the pattern
  create: async ({}, use) => {
    const benches: Bench[] = []
    await use(async (options) => {
      const bench = await Bench.create(options)
      benches.push(bench)
      return bench
    })
    await Promise.all(benches.map((bench) => bench.close()))
  },
})
export { type Bench, expect }

/**
 * Waits until the page would let itself be left: Flab has what it was sent. A test that reloads
 * right after a change would take the change along, because it answers the browser's question.
 */
export const saved = (page: Page) =>
  expect
    .poll(() =>
      page.evaluate(() => window.dispatchEvent(new Event('beforeunload', { cancelable: true }))),
    )
    .toBe(true)

export const viewer = (page: Page) => tool(page, 'Run')
export const list = (page: Page) => tool(page, 'Runs')
export const question = (page: Page) =>
  viewer(page).getByRole('region', { name: 'Ship waits for you' })
export const state = (page: Page) => viewer(page).locator('.state')
export const press = (page: Page, name: string) =>
  viewer(page).getByRole('button', { name, exact: true }).click()

/** Starts a run with the page. */
export async function start(page: Page, text: string) {
  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill(text)
  await page.getByRole('button', { name: 'Start the run' }).click()
}

/** Every run of this bench, as a command says it. */
// biome-ignore lint/suspicious/noExplicitAny: only a few fields are looked at
export const runsOf = async (bench: Bench): Promise<any[]> => {
  const answer = await bench.flab('list')
  return answer.runs ?? answer
}
