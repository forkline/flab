import { expect, type Page } from '@playwright/test'
import { command, openRuns, resize } from './flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from './look.ts'
import { test } from './pressing.ts'

const themes = ['paper', 'night', 'ink', 'blueprint']
const names = [
  'agents',
  'table',
  'list',
  'board',
  'number',
  'bars',
  'line',
  'timeline',
  'status',
  'text',
  'log',
  'diff',
  'form',
  'stages',
]

async function openBlocks(page: Page, theme: string) {
  await page.addInitScript((theme) => localStorage.setItem('theme', theme), theme)
  await openRuns(page)
  await command(page, 'Open Blocks')
  const frame = await frameOf(page, 'Blocks')
  await expect(frame.getByRole('heading', { name: 'stages', exact: true })).toBeAttached()
  await page.waitForTimeout(300)
  return frame
}

for (const theme of themes) {
  test(`${theme}: every block can be read in every state`, async ({ page }) => {
    const problems: string[] = []
    page.on('console', (message) => {
      if (message.type() === 'error') problems.push(message.text())
    })
    const frame = await openBlocks(page, theme)
    for (const name of names) {
      const section = frame.getByRole('region', { name, exact: true })
      await expect(section.locator('[data-state=ready]').first()).toBeAttached()
      await expect(section.locator('[data-state=loading] > .flab-message')).toHaveText('Loading…')
      await expect(section.locator('[data-state=empty] > .flab-message')).toHaveText(
        { status: 'No state', form: 'This form has no fields.' }[name] ?? 'Nothing here yet.',
      )
      const error = section.locator('[data-state=error]').getByRole('alert')
      await expect(error).toContainText("Flab can't read the data. Check that the cluster")
      await expect(error.getByRole('button', { name: 'Try again' })).toBeVisible()
    }
    // Blocks that are out of view aren't drawn, so look at one screen after the other.
    await resize(page, { width: 1360, height: 5_000 })
    const height = await frame.evaluate(() => document.documentElement.scrollHeight)
    for (let top = 0; top < height; top += 4_500) {
      await frame.evaluate((top) => scrollTo(0, top), top)
      await page.waitForTimeout(100)
      await expectReadable(frame)
    }
    expect(problems).toEqual([])
  })

  test(`${theme}: no block scrolls the page sideways at 390 px`, async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    const frame = await openBlocks(page, theme)
    expect(await sticksOut(frame)).toEqual(fits)
    // Links are part of a text, and a task in it can't be changed.
    const low = (await lowControls(frame)).filter((html) => !/^<a|disabled/.test(html))
    expect(low).toEqual([])
    // Only these may scroll sideways inside themselves. In a text it's a table or code.
    const scrolling = await frame.evaluate(() =>
      [...document.querySelectorAll('.place *')]
        .filter(
          (element) =>
            element.scrollWidth > element.clientWidth + 1 &&
            ['auto', 'scroll'].includes(getComputedStyle(element).overflowX),
        )
        .map((element) => {
          const block = element.closest('.flab-block')?.className.replace('flab-block flab-', '')
          // Of a board only the row with the names of its columns, never the cards.
          return block === 'board' ? `board ${element.className}` : block
        }),
    )
    expect(new Set(scrolling)).toEqual(new Set(['table', 'board flab-tabs', 'text', 'log', 'diff']))
  })
}

test('ten stages are readable at 390 px', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const frame = await openBlocks(page, 'paper')
  const cut = await frame.evaluate(() => {
    const card = document.querySelector('[data-caption="Ten stages"]') as HTMLElement
    const boxes = [...card.querySelectorAll('.flab-stage')]
    return {
      boxes: boxes.length,
      names: [...card.querySelectorAll<HTMLElement>('.flab-name')]
        .filter((name) => name.scrollWidth > name.clientWidth)
        .map((name) => name.textContent),
      // Words that don't fit into their box.
      full: boxes
        .filter((box) => box.scrollHeight > box.clientHeight)
        .map((box) => box.textContent),
    }
  })
  expect(cut).toEqual({ boxes: 12, names: [], full: [] })
})

test('the reference says what each block needs, and its example is what is shown', async ({
  page,
}) => {
  const frame = await openBlocks(page, 'paper')
  for (const name of names) {
    const code = await frame.getByRole('group', { name: `Example of ${name}` }).textContent()
    expect(code).toContain(`import { ${name} } from '@forkline/flab-tool'`)
    expect(code).toContain('document.body')
    expect(code).not.toMatch(/export default|return \w+\n?$/)
  }
})
