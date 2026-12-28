/** Nothing in Setup, in Settings or in their forms is cut off, covered or out of reach. */
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from '@playwright/test'
import { unseen } from '../look.ts'
import { states } from './setup-states.ts'

const SIZES = [
  [390, 844],
  [390, 500],
  [760, 620],
  [1360, 860],
  [1360, 560],
  [1920, 1080],
  [2560, 1440],
] as const

for (const [make, its] of Map.groupBy(states, ({ bench }) => bench)) {
  test(`all can be read and reached, with ${make.name} set up`, async ({ context }) => {
    test.setTimeout(300_000)
    const bench = await make()
    try {
      for (const [width, height] of SIZES) {
        // One for each size: WebKit blocks a page that goes to 200 addresses in a short time.
        const page = await context.newPage()
        await page.setViewportSize({ width, height })
        await bench.openToday(page)
        for (const { name, path, act } of its) {
          await page.evaluate((path) => {
            location.hash = 'today'
            location.hash = path
          }, path)
          await expect(page.locator('.flab-pages, .settings').first()).toBeVisible()
          await act?.(page, bench)
          await expect
            .poll(() => unseen(page), {
              message: `${name} at ${width} × ${height}`,
              timeout: 5_000,
            })
            .toEqual([])
          await page.keyboard.press('Escape')
        }
        await page.close()
      }
    } finally {
      await bench.close()
    }
  })
}

test('what is cut off, covered or out of reach is found', async ({ page }) => {
  await page.setViewportSize({ width: 600, height: 400 })
  await page.setContent(`
    <style>
      body { margin: 0 }
      main { height: 300px; overflow: auto; padding: 20px }
      p { margin: 0; font: 16px/20px sans-serif }
      .unseen { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%) }
    </style>
    <main>
      <p>Fine</p>
      <p style="height: 10px; overflow: hidden">Half of a line</p>
      <p style="margin-left: -200px">Too far left</p>
      <div style="position: relative">
        <p>Below a bubble</p><b style="position: absolute; inset: 0; background: red"></b>
      </div>
      <span class="unseen">Only heard</span>
      <form><p>With bubbles</p></form>
      <div style="height: 600px"></div>
      <p>Reached by scrolling</p>
    </main>
    <p style="position: fixed; top: 390px; left: 0">Under the window</p>`)
  expect(await unseen(page)).toEqual([
    'is cut off: Half of a line',
    'can’t be scrolled to: Too far left',
    'is outside of the window: Under the window',
    'is covered: Below a bubble',
    'has the bubbles of the browser: With bubbles',
  ])
})

/** A bubble of the browser covers what is around its field, and stays when the field scrolls away. */
test('no form leaves its mistakes to the browser', () => {
  const folder = join(import.meta.dirname, '../../shell/src')
  const without = readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((name) => name.endsWith('.svelte'))
    .flatMap((name) =>
      (readFileSync(join(folder, name), 'utf8').match(/<form\b[\s\S]*?[^=]>/g) ?? [])
        .filter((tag) => !/\bnovalidate\b/.test(tag))
        .map(() => name),
    )
  expect(without).toEqual([])
})
