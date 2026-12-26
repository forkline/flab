/**
 * The same tests for both servers of the page and the tools. In the project `sample` that is
 * Vite, with sample data. In the project `core` it is `flab serve`, with real runs that have the
 * same titles, and whoever opens the page is signed in.
 */
import type { Page } from '@playwright/test'
import { approve, Bench, write } from './core/bench.ts'
import { test as base } from './pressing.ts'

interface Real {
  bench: Bench
  url: string
  receipt: string
}

export const test = base.extend<
  { enter(page: Page): Promise<void>; receipt: string },
  { real: Real | undefined }
>({
  real: [
    // biome-ignore lint/correctness/noEmptyPattern: Playwright reads the names from the pattern
    async ({}, use, info) => {
      if (!info.project.metadata.core) return use(undefined)
      const bench = await Bench.create({
        builder: [[write('right')], [write('right')], [write('right')]],
        reviewer: approve(3),
      })
      const { url } = await bench.serve()
      const runs: string[] = []
      for (const title of ['Update dependencies', 'Split the currency module', 'Receipt total']) {
        const run = await bench.start(title)
        await bench.waitFor(run, 'waiting')
        runs.push(run)
      }
      await use({ bench, url, receipt: runs[2] as string })
      await bench.close()
    },
    { scope: 'worker', timeout: 60_000 },
  ],
  baseURL: async ({ baseURL, real }, use) => use(real?.url ?? baseURL),
  /** Signs a page in. Afterwards its browser is, until it closes. */
  enter: async ({ real }, use) =>
    use(async (page) => {
      if (!real) return
      await page.goto(await real.bench.link())
      await page.getByRole('heading', { level: 1, name: 'Today' }).waitFor()
    }),
  page: async ({ page, enter }, use) => {
    await enter(page)
    await use(page)
  },
  receipt: async ({ real }, use) => use(real?.receipt ?? 'receipt'),
})
