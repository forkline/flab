import { writeFileSync } from 'node:fs'
import { expect, type Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { test as base } from '../pressing.ts'
import { Bench } from './bench.ts'

/** Each test has a core and a home folder of its own, and leaves nothing behind. */
export const test = base.extend<{ create: typeof Bench.create }>({
  create: async ({ page }, use, testInfo) => {
    const benches: Bench[] = []
    const errors: string[] = []
    page.on('pageerror', (error) => errors.push(`The page threw: ${error.message}`))
    await use(async (options) => {
      const bench = await Bench.create(options)
      benches.push(bench)
      bench.standIn()
      return bench
    })
    // Before the benches close. That ends `flab serve`, and what Playwright keeps of the page by
    // itself is taken only after it, so it says that Flab isn't answering, whatever went wrong.
    if (testInfo.status !== testInfo.expectedStatus) {
      const shown = await page.ariaSnapshot({ mode: 'ai', timeout: 5_000 }).catch(String)
      const file = testInfo.outputPath('flab.txt')
      const served = benches.map((bench) => bench.report())
      const parts = [...served, ...errors, 'The page while Flab still ran:', shown]
      writeFileSync(file, parts.join('\n\n'))
      await testInfo.attach('flab', { path: file, contentType: 'text/plain' })
    }
    await Promise.all(benches.map((bench) => bench.close()))
  },
})
export { type Bench, expect }

/**
 * WebKit says this as if the page had thrown, when a size that a `ResizeObserver` watches changed
 * again in the frame in which it heard of one, and it hears of the new one in the next frame. In
 * another browser it still counts.
 */
const lateSize = 'ResizeObserver loop completed with undelivered notifications.'

/** What the page or a tool in it throws from now on. */
export function errorsOf(page: Page) {
  const errors: string[] = []
  const isWebKit = page.context().browser()?.browserType().name() === 'webkit'
  page.on('pageerror', ({ message }) => {
    if (!isWebKit || message !== lateSize) errors.push(message)
  })
  return errors
}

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

/** Holds back what Flab says about the products, until it is let through. */
export async function holdProducts(page: Page) {
  const gate = Promise.withResolvers<void>()
  await page.route('**/api/products', async (route) => {
    await gate.promise
    await route.continue()
  })
  return gate.resolve
}

/** Every run of this bench, as a command says it. */
// biome-ignore lint/suspicious/noExplicitAny: only a few fields are looked at
export const runsOf = async (bench: Bench): Promise<any[]> => {
  const answer = await bench.flab('list')
  return answer.runs ?? answer
}
