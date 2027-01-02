/** The list of conversations keeps the open one in sight, and never moves under the pointer. */
import { slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import { openList, openTalk } from './talking.ts'

test('the list follows the open row, but not under the pointer', async ({ page, create }) => {
  const bench = await create({ talk: Array.from({ length: 12 }, () => [{ say: 'Yes.' }]) })
  await bench.serve()
  const ids: string[] = []
  for (let at = 1; at <= 7; at++) ids.push((await bench.flab('talk', `Number ${at}`)).ref.id)
  await page.setViewportSize({ width: 1440, height: 420 })
  await openTalk(page, bench)
  await openList(page)
  const list = slot(page, 'Conversations')
  const row = list.locator(`[data-id="${ids[0]}"]`)
  await row.click()
  await expect(row).toHaveAttribute('aria-current', 'true')
  await expect(row).toBeInViewport({ ratio: 1 })
  await page.mouse.move(900, 20)
  // A message brings it to the top, which is out of sight from where it was.
  await bench.flab('talk', ids[0] as string, 'Once more')
  await expect(list.locator('[data-id]').first()).toHaveAttribute('data-id', ids[0] as string)
  await expect(row).toBeInViewport({ ratio: 1 })

  // With the pointer on the list, nothing scrolls until it leaves.
  await row.hover()
  await bench.flab('talk', ids[3] as string, 'Above it')
  await list.locator(`[data-id="${ids[6]}"]`).hover()
  const scroller = list.locator('.groups')
  const at = () => scroller.evaluate((one) => one.scrollTop)
  const here = await at()
  await bench.flab('talk', ids[0] as string, 'And again')
  await page.waitForTimeout(1000)
  expect(await at()).toBe(here)
})
