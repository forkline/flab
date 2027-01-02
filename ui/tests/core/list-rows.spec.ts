/** What a row of the list of conversations says, and what one does with it. */
import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import { change, talk as changes, fill } from './changing.ts'
import { choose, field, openTalk, rowOf, strip, talk, write } from './talking.ts'

const item = (page: Page, title: string) => rowOf(page, title).locator('xpath=ancestor::li')
const act = (page: Page, name: string | RegExp) => page.getByRole('menuitem', { name })

test('what was begun and not sent has a pen in its row', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.talk('The first')
  await bench.talk('The second')
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, 'The first')
  await field(page).fill('And then')
  await expect(item(page, 'The first')).not.toHaveAttribute('data-mark', 'draft')
  await choose(page, 'The second')
  await expect(item(page, 'The first')).toHaveAttribute('data-mark', 'draft')
  await expect(rowOf(page, 'The first')).toContainText('Draft')
  // One engine and one product say nothing that tells these two apart.
  await expect(rowOf(page, 'The second')).not.toContainText(/Your turn|OpenCode/)
  await choose(page, 'The first')
  await expect(field(page)).toHaveValue('And then')
  await field(page).fill('')
  await choose(page, 'The second')
  await expect(item(page, 'The first')).not.toHaveAttribute('data-mark', 'draft')
})

test('the other button of the mouse renames a conversation, or marks it as not read', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.talk('The first')
  await bench.talk('The second')
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, 'The first')
  await choose(page, 'The second')
  await rowOf(page, 'The first').click({ button: 'right' })
  await act(page, 'Mark as not read').click()
  await page.mouse.move(900, 400)
  await expect(item(page, 'The first')).toHaveAttribute('data-mark', 'new')
  // It is still so after the page is loaded again.
  await page.reload()
  await expect(item(page, 'The first')).toHaveAttribute('data-mark', 'new')

  await rowOf(page, 'The second').click({ button: 'right' })
  await act(page, 'Rename…').click()
  const name = page.getByRole('dialog').getByRole('textbox')
  await name.fill('Another name')
  await name.press('Enter')
  await expect(rowOf(page, 'Another name')).toBeVisible()
})

test('the rows stay under a pointer that goes through them', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.talk('The first')
  await bench.talk('The second')
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, 'The second')
  const other = await page.context().newPage()
  await other.goto(page.url())
  const place = async () => (await rowOf(page, 'The first').boundingBox())?.y
  const from = await place()
  const over = await rowOf(page, 'The first').boundingBox()
  if (!over) throw new Error("The row isn't there")
  // Somebody pins it elsewhere, which brings it to the top.
  await page.bringToFront()
  await page.mouse.move(over.x + 30, over.y + 10)
  const goes = setInterval(() => {
    void page.mouse.move(over.x + 30 + (Date.now() % 20), over.y + 10).catch(() => {})
  }, 300)
  try {
    await rowOf(other, 'The first').click({ button: 'right' })
    await act(other, /^Pin/).click()
    await expect(other.getByText('Pinned', { exact: true })).toBeVisible()
    await page.waitForTimeout(700)
    expect(await place()).toBe(from)
  } finally {
    clearInterval(goes)
  }
  await page.mouse.move(900, 400)
  await expect(page.getByText('Pinned', { exact: true })).toBeVisible()
})

test('a new conversation is the first command, and has keys, also in a tool', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: changes })
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Message 1')
  await expect(talk(page).getByText('Message 1').first()).toBeVisible()
  await page.keyboard.press('Control+k')
  const first = page.getByRole('dialog', { name: 'Commands' }).getByRole('option').first()
  await expect(first).toContainText('New conversation')
  await expect(first).toContainText('Ctrl+Shift+O')
  await page.keyboard.press('Escape')
  const title = page.getByRole('heading', { name: 'New conversation', exact: true })
  await expect(title).toHaveCount(0)
  await page.keyboard.press('Control+Shift+o')
  await expect(title).toBeVisible()
  await expect(field(page)).toBeFocused()

  await choose(page, /^Message 1/)
  await strip(page)
    .getByRole('button', { name: /files? changed$/ })
    .click()
  await change(page).getByRole('button', { name: 'All', exact: true }).click()
  await page.keyboard.press('Control+Shift+o')
  await expect(title).toBeVisible()
  await expect(field(page)).toBeFocused()
})
