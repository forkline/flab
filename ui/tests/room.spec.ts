/** What a person reads first has room: the titles of the panels, and the panels of a workspace. */
import { expect, type Page } from '@playwright/test'
import { command, slot, tool } from './flab.ts'
import { test } from './pressing.ts'

/** Whether all of the text of an element is seen, and none of it is cut. */
const isWhole = (page: Page, panel: string, selector: string) =>
  slot(page, panel)
    .locator(selector)
    .evaluate((element) => element.clientWidth > 0 && element.scrollWidth <= element.clientWidth)

for (const width of [1360, 1920]) {
  test(`at ${width}, the title of a narrow panel is whole`, async ({ page }) => {
    await page.setViewportSize({ width, height: 820 })
    await page.goto('/#work')
    await expect(tool(page, 'Work items').getByRole('button').first()).toBeVisible()
    expect(await isWhole(page, 'Work items', 'h2')).toBe(true)
    // What it is about is whole where there is room, and next to the list too if it is seen.
    expect(await isWhole(page, 'Conversation', '.subject > span')).toBe(true)
    const about = slot(page, 'Work items').locator('.subject > span')
    if (await about.isVisible()) expect((await about.boundingBox())?.width).toBeGreaterThan(40)
  })
}

for (const width of [1280, 1360]) {
  test(`at ${width}, the three panels of Factories are next to each other`, async ({ page }) => {
    await page.setViewportSize({ width, height: 720 })
    await page.goto('/#factories')
    await expect(tool(page, 'File').getByText('No mistakes.')).toBeVisible()
    await expect(slot(page, 'File').getByRole('button', { name: 'Close File' })).toBeInViewport({
      ratio: 1,
    })
    await expect(tool(page, 'File').getByRole('button', { name: /Save/ })).toBeInViewport({
      ratio: 1,
    })
    // More of them than fit still scroll, and none gets too narrow to read.
    await command(page, 'Open Cost by factory')
    await command(page, 'Another Cost by factory')
    const widths = await page
      .locator('.slot')
      .evaluateAll((slots) => slots.map((slot) => slot.getBoundingClientRect().width))
    expect(Math.min(...widths)).toBeGreaterThanOrEqual(300)
    await expect(slot(page, 'Factories')).not.toBeInViewport()
  })
}

test('closing a panel leaves the keyboard on the page', async ({ page }) => {
  await page.goto('/#work')
  for (const [name, next] of [
    ['Work items', 'Conversation'],
    ['Work item', 'Conversation'],
  ]) {
    await slot(page, name as string)
      .getByRole('button', { name: `Close ${name}`, exact: true })
      .press('Enter')
    await expect(slot(page, next as string)).toBeFocused()
  }
  await page.getByRole('button', { name: 'Close Conversation' }).press('Enter')
  await expect(page.getByRole('button', { name: 'Open a tool' })).toBeFocused()
})
