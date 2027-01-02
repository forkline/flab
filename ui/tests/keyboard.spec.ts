import { expect, type Page } from '@playwright/test'
import { openRaw, openRuns, slot, title, tool } from './flab.ts'
import { test } from './pressing.ts'

/** The element with the keyboard, also inside a tool, and whether you can see that. */
async function focused(page: Page) {
  const read = () => {
    const at = document.activeElement
    const element = (at?.shadowRoot?.activeElement ?? at) as HTMLElement | null
    if (!element || element === document.body) return
    if (element instanceof HTMLIFrameElement) return 'frame'
    const { outlineStyle, outlineWidth } = getComputedStyle(element)
    return {
      name: (
        element.getAttribute('aria-label') ??
        (element as HTMLTextAreaElement).labels?.[0]?.textContent ??
        element.textContent
      )
        .replace(/\s+/g, ' ')
        .trim(),
      visible: outlineStyle !== 'none' && Number.parseFloat(outlineWidth) >= 2,
    }
  }
  const outside = await page.evaluate(read)
  if (outside !== 'frame') return outside
  const title = await page.evaluate(() =>
    document.activeElement?.shadowRoot?.activeElement?.getAttribute('title'),
  )
  const frame = await (await page.$(`iframe[title="${title}"]`))?.contentFrame()
  const inside = await frame?.evaluate(read)
  return inside === 'frame' ? undefined : inside
}

test('every control can be reached with Tab, and shows it', async ({ page }) => {
  await openRuns(page)
  await expect(tool(page, 'Run').getByText('$1.87')).toBeVisible()
  const reached: string[] = []
  for (let n = 0; n < 60; n++) {
    await page.keyboard.press('Tab')
    // Between the page and a tool the focus takes a moment.
    await page.waitForTimeout(30)
    const at = await focused(page)
    if (!at) continue
    expect(at, at.name).toMatchObject({ visible: true })
    reached.push(at.name)
    if (at.name === 'Skip the navigation' && reached.length > 1) break
  }
  const expected = [
    'Start a run',
    'Skip the navigation',
    'Today',
    'Queue',
    'Work',
    'Runs 1 needs you',
    'Factories',
    'Tools',
    'Commands',
    'Settings',
    'Close Runs',
    'Receipt total is one cent off',
    'Split the currency module by region',
    'Update dependencies',
    'Pin',
    'Close Run',
    'Cancel run',
    'Message for the next worker, if you like',
    'Accept',
    'Reject',
    'build builder passed',
    'build 2',
    'Diff',
  ]
  const missing = expected.filter(
    (name) => !reached.some((other) => other.toLowerCase().startsWith(name.toLowerCase())),
  )
  expect(missing, `reached: ${reached.join(', ')}`).toEqual([])
})

test('a run can be found and a theme chosen without a mouse', async ({ page }) => {
  await page.goto('/#today')
  const tab = async (name: string) => {
    for (let n = 0; n < 40; n++) {
      await page.keyboard.press('Tab')
      await page.waitForTimeout(30)
      if ((await focused(page))?.name.startsWith(name)) return
    }
    throw new Error(`Tab never reached "${name}"`)
  }
  await tab('Runs')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await expect(tool(page, 'Runs').getByRole('button')).toHaveCount(3)
  await tab('Update dependencies')
  await page.keyboard.press('Enter')
  await expect(title(page)).toHaveText('Update dependencies')

  // The keys also work from inside a tool, and Escape goes back to the same place.
  await page.keyboard.press('Control+k')
  const search = page.getByRole('combobox', { name: 'Find a command' })
  await expect(search).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect.poll(async () => (await focused(page))?.name).toMatch(/^Update dependencies/)

  await page.keyboard.press('Control+k')
  await expect(search).toBeFocused()
  await page.keyboard.type('blue')
  await page.keyboard.press('Enter')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'blueprint')

  await page.keyboard.press('Control+k')
  await expect(search).toBeFocused()
  await page.keyboard.type('go to')
  for (const key of ['ArrowDown', 'ArrowDown', 'ArrowUp', 'Enter']) await page.keyboard.press(key)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Queue')
  await expect(page.getByRole('main')).toBeFocused()

  await page.keyboard.press('Control+k')
  await expect(search).toBeFocused()
  await page.keyboard.type('settings')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Settings')
  await expect(page.getByRole('main')).toBeFocused()
  // Tab goes to the parts and then to the chosen theme, and the arrows choose another.
  await page.keyboard.press('Tab')
  await expect(page.getByRole('link', { name: 'Appearance' })).toBeFocused()
  const theme = page.getByRole('radio', { name: 'Blueprint' })
  for (let part = 0; part < 6; part++) {
    if (await theme.evaluate((one) => one === document.activeElement)) break
    await page.keyboard.press('Tab')
  }
  await expect(theme).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ink')
})

test('the palette says when nothing matches', async ({ page }) => {
  await page.goto('/#today')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await page.keyboard.press('Control+k')
  await page.keyboard.type('xyzzy')
  await expect(page.getByRole('dialog').getByRole('status')).toHaveText(
    'Flab found no command and no conversation with all of these words. Try fewer.',
  )
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toBeVisible()
})

test('a tool cannot take the keyboard or keep the palette open', async ({ page }) => {
  // The page's clock, which the test sets further down.
  await page.clock.install()
  await openRuns(page)
  const raw = await openRaw(page)
  await page.getByRole('link', { name: 'Runs' }).focus()
  await raw.evaluate(() => {
    setInterval(() => window.port.postMessage({ type: 'commands' }), 20)
  })
  await page.waitForTimeout(500)
  await expect(page.getByRole('dialog')).toHaveCount(0)

  // Once you are in the tool it can ask, but you have time to close it. It gets two questions in
  // three seconds, so from here time only passes when the test says so, however slow the computer.
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 60_000))
  await tool(page, 'Raw').getByText('Raw tool').click()
  for (let n = 0; n < 2; n++) {
    // Flab waits a moment before it opens what a tool asks for, and the clock has to pass it.
    await expect
      .poll(async () => {
        await page.clock.runFor(10)
        return page.getByRole('dialog').isVisible()
      })
      .toBe(true)
    await page.keyboard.press('Escape')
  }
  await page.clock.runFor(50)
  await slot(page, 'Raw').getByRole('button', { name: 'Close Raw' }).click()
  await expect(slot(page, 'Raw')).toHaveCount(0)
  await page.clock.runFor(3_200)
  await expect(page.getByRole('dialog')).toHaveCount(0)
})
