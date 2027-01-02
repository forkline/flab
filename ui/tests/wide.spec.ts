/**
 * What acts on a text stands after it or below it, on a wide screen too. Sample data and a real
 * Flab, which has more of the buttons.
 */
import { expect, type Frame, type Page } from '@playwright/test'
import { test } from './base.ts'
import { command, resize, slot, tool } from './flab.ts'

/** How far a button may be from what it belongs to. */
const near = 120

/**
 * The buttons of one document that are further away than that. A button belongs to what is before it
 * in its line. One that begins a line belongs to what is above it. Buttons of a list that stand in one
 * column count from the widest text. Not measured are the navigation, the icons in the corner of a
 * panel, dialogs, rows of tabs, the row in the field of a conversation, where what a message goes to
 * stands beside “Send”, and buttons that are themselves a row of a list or a stage.
 */
function far(near: number) {
  const seen = (element: Element) => {
    const box = element.getBoundingClientRect()
    return box.width > 1 && box.height > 1 && getComputedStyle(element).visibility === 'visible'
  }
  const exempt = 'nav, dialog, fieldset, table, [role=listbox], .close, .menu, [data-field] > .row'
  const controls = 'button, a.button, header a, input, select, textarea, summary, label'
  const found: { words: string; gap: number; column: string }[] = []
  const lists = new Map<Element, number>()
  for (const button of document.querySelectorAll('button, a.button, header a')) {
    if (!seen(button) || !button.textContent?.trim() || button.closest(exempt)) continue
    if (button.matches('.flab-item, .flab-stage')) continue
    const own = button.getBoundingClientRect()
    const isBeside = (other: DOMRect) =>
      other.width > 1 &&
      other.top < own.bottom &&
      other.bottom > own.top &&
      other.right <= own.left + 1
    let gap: number | undefined
    let box = button.parentElement
    for (let up = 0; up < 4 && box && gap === undefined; up++, box = box.parentElement) {
      let right: number | undefined
      const take = (other: DOMRect) => {
        if (isBeside(other)) right = Math.max(right ?? other.right, other.right)
      }
      const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT)
      for (let text = walker.nextNode(); text; text = walker.nextNode()) {
        if (!text.textContent?.trim() || button.contains(text)) continue
        if (!text.parentElement || !seen(text.parentElement)) continue
        const range = document.createRange()
        range.selectNodeContents(text)
        for (const line of range.getClientRects()) take(line)
      }
      for (const other of box.querySelectorAll(controls))
        if (other !== button && seen(other)) take(other.getBoundingClientRect())
      if (right !== undefined) gap = own.left - right
      // What is beside a panel or a row is something else.
      if (box.matches('section, header, li')) break
    }
    // Nothing is before it: it is as far as it is from where its line begins.
    if (gap === undefined) {
      const parent = button.parentElement as HTMLElement
      const box = parent.getBoundingClientRect()
      // In the middle, below a text that is in the middle too.
      if (getComputedStyle(parent).justifyItems === 'center')
        gap = Math.abs(own.left + own.right - box.left - box.right) / 2
      const begin =
        parent.getBoundingClientRect().left +
        Number.parseFloat(getComputedStyle(parent).paddingLeft)
      gap ??= own.left - begin
    }
    const list = button.closest('ul, ol')
    let column = ''
    if (list) {
      if (!lists.has(list)) lists.set(list, lists.size)
      column = `${lists.get(list)} at ${Math.round(own.left)}`
    }
    found.push({ words: button.textContent.trim(), gap: Math.round(gap), column })
  }
  const nearest = new Map<string, number>()
  for (const { column, gap } of found)
    if (column) nearest.set(column, Math.min(gap, nearest.get(column) ?? gap))
  return found
    .filter(({ column, gap }) => (column ? (nearest.get(column) as number) : gap) > near)
    .map(({ words, gap }) => `${words}: ${gap} px`)
}

async function farButtons(page: Page) {
  const found: string[] = []
  for (const frame of page.frames()) {
    const element = frame === page.mainFrame() ? undefined : await frame.frameElement()
    // A panel that isn't seen has nothing to measure.
    if (element && !(await element.isVisible())) continue
    const title = await element?.getAttribute('title')
    for (const one of await (frame as Frame).evaluate(far, near))
      found.push(title ? `${title}: ${one}` : one)
  }
  return found
}

/** Each workspace, and what shows that it has all that it shows at first. */
const places: [string, (page: Page) => Promise<void>][] = [
  [
    'today',
    async (page) =>
      expect(tool(page, 'Needs you').getByText('Receipt total', { exact: false })).toBeVisible(),
  ],
  [
    'work',
    async (page) => expect(tool(page, 'Work items').getByRole('button').first()).toBeVisible(),
  ],
  ['runs', async (page) => expect(tool(page, 'Runs').getByRole('button').first()).toBeVisible()],
  ['factories', async (page) => expect(tool(page, 'File').getByText('No mistakes.')).toBeVisible()],
  [
    'tools',
    async (page) => expect(page.getByRole('button', { name: 'Open Agenda' })).toBeVisible(),
  ],
  ['settings', async (page) => expect(page.getByRole('radio', { name: 'Paper' })).toBeVisible()],
]

/** Only a real Flab has something to set up. */
const setup: (typeof places)[number] = [
  'setup',
  async (page) => expect(page.getByRole('list', { name: 'Steps' })).toBeVisible(),
]

/** The run that asks something has the most buttons. */
async function openRun(page: Page) {
  await tool(page, 'Runs')
    .getByRole('button', { name: /Receipt total/ })
    .click()
  await expect(tool(page, 'Run').getByRole('button', { name: 'Cancel run' })).toBeVisible()
}

const visit = (page: Page, id: string) => page.goto(`/#${id}`)

test('buttons are next to what they act on', async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 1080 })
  await visit(page, 'today')
  for (const width of [1920, 2560]) {
    await resize(page, { width, height: 1080 })
    for (const [id, ready] of test.info().project.metadata.core ? [...places, setup] : places) {
      await visit(page, id)
      await ready(page)
      await expect.poll(() => farButtons(page), `${id} at ${width}`).toEqual([])
    }
    await visit(page, 'runs')
    await openRun(page)
    await expect.poll(() => farButtons(page), `a run at ${width}`).toEqual([])
    // The sample data has no workspaces to order.
    if (!test.info().project.metadata.core) continue
    await command(page, 'Workspaces')
    const dialog = page.getByRole('dialog')
    await expect(dialog).toBeVisible()
    // A dialog is narrow, so its edge is near wherever a button is.
    expect((await dialog.boundingBox())?.width).toBeLessThan(760)
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)
  }
})

test('nothing scrolls sideways on a phone', async ({ browser, enter, baseURL }) => {
  const page = await browser.newPage({ baseURL, viewport: { width: 390, height: 844 } })
  await enter(page)
  const overflow = () =>
    page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  const pages = ['today', 'queue', 'work', 'runs', 'factories', 'tools', 'settings']
  for (const id of test.info().project.metadata.core ? [...pages, 'setup'] : pages) {
    await page.goto(`/#${id}`)
    // In Work, a conversation has the whole screen.
    if (id === 'work') await expect(slot(page, 'Conversation')).toBeVisible()
    else await expect(page.locator('main .workspace:visible h1')).toBeVisible()
    await expect.poll(overflow, id).toBe(0)
  }
  await page.close()
})
