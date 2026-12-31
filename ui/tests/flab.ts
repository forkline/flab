import type { Theme } from '@forkline/flab-tool/protocol'
import { type BrowserContext, expect, type Frame, type Locator, type Page } from '@playwright/test'

/** The raw test tool puts these on its window. */
declare global {
  interface Window {
    port: MessagePort
    start: {
      theme: Theme
      inputs: Record<string, { binding: number; ref: { id: string } | null }>
    }
    received: { type: string; id?: number; value?: unknown; message?: string }[]
    ask(request: object): Promise<{ type: string; value?: unknown; message?: string }>
  }
}

/**
 * Lets the page copy, and the test read what it copied. WebKit has no permission to write: there a
 * press is what lets a page copy.
 */
export async function allowClipboard(context: BrowserContext) {
  const isWebKit = context.browser()?.browserType().name() === 'webkit'
  await context.grantPermissions(['clipboard-read', ...(isWebKit ? [] : ['clipboard-write'])])
}

/**
 * Why a test with a tool in a loop never runs in WebKit: the page and its tools share one process
 * there (experiment 81). The loop freezes the page, and one that sends messages fills the computer's
 * memory at about 500 MB a second, because nothing takes them.
 */
export const oneProcess =
  'WebKit runs a page and its tools in one process, so a loop can’t be stopped'

/**
 * Changes the size of a window that already shows something, and returns once the page has heard of
 * it. Until then CSS has the new size, and what a script places, such as the columns or what only a
 * phone has, still has the old one. A measurement right after `setViewportSize` can see that.
 */
export async function resize(page: Page, size: { width: number; height: number }) {
  await page.setViewportSize(size)
  // The browser runs the listeners of a new size before the frame that it draws next.
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  )
}

/**
 * Until a press on this button of Flab counts, which is a moment after it appeared or moved. The
 * page notices that it moved when it draws, so it draws first. On a busy computer a moment that a
 * test waits by itself can be shorter than the page's.
 */
export async function untilItCounts(button: Locator) {
  await button
    .page()
    .evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))))
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
}

export const slot = (page: Page, title: string) =>
  page.getByRole('region', { name: title, exact: true })

export const tool = (page: Page, title: string) => page.frameLocator(`iframe[title="${title}"]`)

/** The title of the run in the viewer. */
export const title = (page: Page) => tool(page, 'Run').getByRole('heading', { level: 1 })

/** Goes to the runs in a page that is signed in. */
export const goToRuns = (page: Page) => page.goto(new URL('/#runs', page.url()).href)

/** Opens Flab where the run list and the run viewer are. */
export const openRuns = (page: Page, query = '') => page.goto(`/${query}#runs`)

/** Selects a run in the list. */
export async function selectRun(page: Page, name: RegExp) {
  const button = tool(page, 'Runs').getByRole('button', { name })
  await button.click()
  await expect(button).toHaveAttribute('aria-current', 'true')
}

/**
 * Clicks a button that can go away by itself, because what it does may happen without it, until
 * `happened`. It isn't clicked again once it's gone, or while it waits for what the last click began,
 * which can take longer than one look.
 */
export async function pressUntil(button: Locator, happened: () => Promise<unknown>) {
  await expect(async () => {
    if ((await button.isVisible()) && (await button.isEnabled())) {
      await button.click({ timeout: 1_000 })
    }
    await happened()
  }).toPass()
}

/**
 * Presses until what the press opens is there, for where a press may not count. Once it is there, or
 * if the last press is only late, it isn't pressed again: what has opened can lie over the button or
 * take it away, and a press without a time of its own would wait for it until the test ends.
 */
export async function pressToOpen(button: Locator, opened: Locator, within?: { timeout: number }) {
  await expect(async () => {
    if (!(await opened.isVisible())) await button.click({ timeout: 5_000 })
    await expect(opened).toBeVisible({ timeout: 2_000 })
  }).toPass(within)
}

/**
 * Until a press on it counts, as somebody waits who sees that it is pale. A click of a test does that
 * by itself, and a key doesn't.
 */
export const counts = (button: Locator) =>
  expect(button).not.toHaveAttribute('aria-disabled', 'true')

/** Goes to the end of what Flab asks to run, as the yes waits for that. */
export const readIt = (page: Page) =>
  page
    .getByRole('dialog')
    .getByRole('region', { name: 'The command' })
    .evaluate((all) => {
      all.scrollTop = all.scrollHeight
    })

export async function allowIt(page: Page) {
  await readIt(page)
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
}

/** Runs a command from the palette. */
export async function command(page: Page, name: string) {
  await page.getByRole('button', { name: 'Commands' }).click()
  await page.getByRole('combobox', { name: 'Find a command' }).fill(name)
  // The tools of a Flab repository come a moment after the page.
  await expect(page.getByRole('option', { name }).first()).toBeVisible()
  await page.keyboard.press('Enter')
}

/** Opens another copy of the raw test tool and waits until it runs. */
export async function openRaw(page: Page): Promise<Frame> {
  // A copy from before can go at any moment, such as a moment after it navigated away. So the slots
  // that are there now are marked, and the new one is in the one without the mark.
  const slots = 'section[aria-label="Raw"]'
  await page.locator(slots).evaluateAll((before) => {
    for (const one of before) one.toggleAttribute('data-before', true)
  })
  const isOpen = await slot(page, 'Raw').count()
  await command(page, isOpen ? 'Another Raw' : 'Open Raw')
  const ready = page.locator(`${slots}:not([data-before]) iframe:not(.starting)`)
  await expect(ready).toHaveCount(1)
  const frame = await (await ready.elementHandle())?.contentFrame()
  if (!frame) throw new Error('The raw tool has no frame')
  return frame
}

export const run = (id: string) => ({ connection: 'local', kind: 'flab/run', id })

/**
 * Chooses a product at the top, where there are several repositories and so the list has both.
 * `Everything` is all of them.
 */
export async function chooseProduct(page: Page, name: string) {
  await page.locator('.workspace:visible button.where').click()
  const list = page.getByRole('dialog', { name: 'What to look at' })
  await list
    .getByRole('region', { name: 'Products' })
    .getByRole('button', { name, exact: true })
    .click()
}
