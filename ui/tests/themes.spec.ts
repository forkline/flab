import { expect, type Frame, type Page } from '@playwright/test'
import { command, openRaw, openRuns, slot, tool } from './flab.ts'
import { expectReadable, frameOf } from './look.ts'
import { test } from './pressing.ts'

const themes = ['paper', 'night', 'ink', 'blueprint']
const names = ['Today', 'Queue', 'Work', 'Runs', 'Factories', 'Tools']

const look = (target: Page | Frame) =>
  target.evaluate(() => {
    const style = getComputedStyle(document.documentElement)
    return {
      id: document.documentElement.dataset.theme,
      scheme: style.colorScheme,
      text: style.getPropertyValue('--flab-text'),
      color: getComputedStyle(document.body).color,
      font: getComputedStyle(document.body).fontFamily.split(',')[0]?.replaceAll('"', ''),
      loaded: [...document.fonts].every(({ status }) => status === 'loaded'),
      families: [...new Set([...document.fonts].map(({ family }) => family.replaceAll('"', '')))],
    }
  })

const paper = {
  id: 'paper',
  scheme: 'light',
  text: '#111827',
  color: 'rgb(17, 24, 39)',
  font: 'Inter',
  loaded: true,
  families: ['Inter', 'JetBrains Mono'],
}
const night = {
  id: 'night',
  scheme: 'dark',
  text: '#e2ecf7',
  color: 'rgb(226, 236, 247)',
  font: 'Inter',
  loaded: true,
  families: ['Inter', 'JetBrains Mono'],
}
const ink = {
  id: 'ink',
  scheme: 'light',
  text: '#16181d',
  color: 'rgb(22, 24, 29)',
  font: 'Geist',
  loaded: true,
  families: ['Geist', 'JetBrains Mono'],
}

test('a new theme reaches open tools without reloading them', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await openRuns(page)
  const frames = [await frameOf(page, 'Runs'), await frameOf(page, 'Run')]
  await expect(tool(page, 'Run').getByText('$1.87')).toBeVisible()
  for (const frame of frames) await frame.evaluate(() => Object.assign(window, { same: true }))
  const everywhere = async (expected: typeof paper) => {
    for (const target of [page, ...frames]) await expect.poll(() => look(target)).toEqual(expected)
  }

  await everywhere(paper)
  // The system changes while Flab is open.
  await page.emulateMedia({ colorScheme: 'dark' })
  await everywhere(night)
  // A setting wins over the system, and stays.
  await command(page, 'Theme: Ink')
  await everywhere(ink)
  await page.emulateMedia({ colorScheme: 'light' })
  await everywhere(ink)
  for (const frame of frames) expect(await frame.evaluate(() => 'same' in window)).toBe(true)

  await page.reload()
  await expect.poll(() => look(page)).toEqual(ink)
  await command(page, 'Theme: follow the system')
  await expect.poll(() => look(page)).toEqual(paper)
})

test('a tool opened later has the theme too, and one that is hidden follows it', async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: 'light' })
  await openRuns(page)
  const runs = await frameOf(page, 'Runs')
  await command(page, 'Go to Today')
  await command(page, 'Theme: Night')
  await expect.poll(() => look(runs)).toEqual(night)
  // Longer than it takes to call a tool stuck.
  await page.waitForTimeout(5_000)
  await command(page, 'Go to Runs')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await slot(page, 'Run').getByRole('button', { name: 'Close Run' }).click()
  await command(page, 'Open Run')
  expect(await look(await frameOf(page, 'Run'))).toEqual(night)
})

test('typefaces reach a tool without a request', async ({ page }) => {
  const requests: string[] = []
  page.on('request', (request) => requests.push(request.url()))
  await openRuns(page)
  await frameOf(page, 'Run')
  await command(page, 'Theme: Blueprint')
  await expect.poll(async () => (await look(await frameOf(page, 'Run'))).font).toBe('Red Hat Text')
  const fonts = requests.filter((url) => url.includes('woff2')).map((url) => new URL(url).hostname)
  expect(fonts.length).toBeGreaterThan(0)
  expect(new Set(fonts)).toEqual(new Set(['localhost']))
  // The message has everything, for tools that don't use the library.
  const raw = await openRaw(page)
  const theme = await raw.evaluate(() => {
    const { id, scheme, variables, typefaces } = window.start.theme
    return {
      id,
      scheme,
      text: variables['--flab-text'],
      sizes: typefaces.map((t) => t.data.byteLength),
    }
  })
  expect(theme).toMatchObject({ id: 'blueprint', scheme: 'light', text: '#1c2430' })
  expect(theme.sizes).toHaveLength(6)
  for (const size of theme.sizes) expect(size).toBeGreaterThan(10_000)
})

test('Flab works when a typeface cannot be loaded', async ({ page }) => {
  await page.route('**/*.woff2', (route) => route.abort())
  await openRuns(page)
  await expect(tool(page, 'Run').getByText('$1.87')).toBeVisible()
})

test('the navigation can move, and stays there', async ({ page }) => {
  await openRuns(page)
  const nav = page.getByRole('navigation', { name: 'Workspaces' })
  const box = async () => (await nav.boundingBox()) ?? { x: 0, y: 0, width: 0, height: 0 }
  const { width, height } = page.viewportSize() ?? { width: 0, height: 0 }
  const frame = await frameOf(page, 'Run')
  await frame.evaluate(() => Object.assign(window, { same: true }))
  // Above it is only the strip that says that these are samples.
  const strip = await page.getByText('Sample data.').boundingBox()
  const top = (strip?.y ?? 0) + (strip?.height ?? 0)
  expect(await box()).toMatchObject({ x: 0, y: top, height: height - top })
  await command(page, 'Navigation: top')
  await expect.poll(box).toMatchObject({ x: 0, y: top, width })
  await command(page, 'Navigation: narrow bar')
  await expect.poll(async () => (await box()).width).toBeLessThan(100)
  await command(page, 'Navigation: dock')
  await expect.poll(async () => (await box()).y).toBeGreaterThan(height - 100)
  expect(await frame.evaluate(() => 'same' in window)).toBe(true)
  await page.reload()
  await expect.poll(async () => (await box()).y).toBeGreaterThan(height - 100)
})

for (const theme of themes) {
  test(`${theme}: everything on screen can be read`, async ({ page }) => {
    await page.addInitScript((theme) => localStorage.setItem('theme', theme), theme)
    await openRuns(page)
    await expect(tool(page, 'Run').getByText('$1.87')).toBeVisible()
    await tool(page, 'Run').getByRole('button', { name: 'build', exact: true }).click()
    await expect(tool(page, 'Run').getByText('expected 1234 cents')).toBeVisible()
    await expectReadable(await frameOf(page, 'Runs'))
    await expectReadable(await frameOf(page, 'Run'))
    for (const name of names) {
      await command(page, `Go to ${name}`)
      const heading = page.getByRole('heading', { name, level: 1, exact: true })
      // Queue and Work are one page, so their name is there for a screen reader only.
      if (name === 'Queue' || name === 'Work') {
        await expect(heading).toHaveCount(1)
        await expect(page.getByRole('region', { name: 'Conversation', exact: true })).toBeVisible()
      } else await expect(heading).toBeVisible()
      await expectReadable(page)
    }
    await command(page, 'Settings')
    await expect(page.getByRole('heading', { name: 'Settings', level: 1 })).toBeVisible()
    await expectReadable(page)
    await page.keyboard.press('Control+k')
    await expectReadable(page)
  })
}
