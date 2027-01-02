/** "Done" opens the next conversation, and the magnifier finds one in the list. */
import type { Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { expectReadable, } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { field, openList, openTalk, rowOf, talk, talks } from './talking.ts'

const list = (page: Page) => slot(page, 'Conversations')
const said = (page: Page) => list(page).locator('.listed > [role=status]')
const open = (page: Page) => list(page).locator('.open[aria-current=true] strong')
const words = (page: Page) => list(page).getByRole('searchbox', { name: 'Words to find' })
const found = (page: Page) => list(page).getByRole('list', { name: 'Found' }).locator('strong')
/** A press on “Done” right after the rows moved counts for nothing. */
const settled = (page: Page) => page.waitForTimeout(600)

async function three(page: Page, bench: Bench) {
  await talks(bench, [
    ['Round the total', [{ say: 'Rounded to the cent.' }], 'ready'],
    ['Test the cart', [{ say: 'The cart has two tests.' }], 'ready'],
    ['Sort the orders', [{ say: 'Sorted by their day.' }], 'ready'],
  ])
  await bench.serve()
  await openTalk(page, bench)
  await openList(page)
  await expect(rowOf(page, /^Round the total/)).toBeVisible()
}
async function finish(page: Page, title: string) {
  await settled(page)
  await rowOf(page, new RegExp(`^${title}`)).hover()
  await list(page)
    .getByRole('button', { name: `Done with “${title}”` })
    .click()
  await expect(said(page)).toContainText(`“${title}” is done.`)
}

test('“Done” with the open one opens the next, and “Undo” opens it again', async ({
  page,
  create,
}) => {
  await three(page, await create())
  await rowOf(page, /^Test the cart/).click()
  await expect(talk(page).getByText('The cart has two tests.')).toBeVisible()

  await finish(page, 'Test the cart')
  await expect(open(page)).toHaveText('Round the total')
  await expect(talk(page).getByText('Rounded to the cent.')).toBeVisible()
  await expect(field(page)).toBeFocused()

  await settled(page)
  await said(page).getByRole('button', { name: 'Undo' }).click()
  await expect(open(page)).toHaveText('Test the cart')
  await expect(talk(page).getByText('The cart has two tests.')).toBeVisible()
  await expect(said(page)).toBeEmpty()

  // The last one is followed by the one above it, and the only one by the form for a new one.
  await rowOf(page, /^Round the total/).click()
  await finish(page, 'Round the total')
  await expect(open(page)).not.toHaveText('Round the total')
  await finish(page, (await open(page).textContent()) ?? '')
  await expect(open(page)).toHaveCount(1)
  await finish(page, (await open(page).textContent()) ?? '')
  await expect(open(page)).toHaveCount(0)
  await expect(page.getByText(/^What should be done/)).toBeVisible()
  await expect(said(page)).toContainText('is done.')
})

test('“Done” with another one changes nothing about the open one', async ({ page, create }) => {
  await three(page, await create())
  await rowOf(page, /^Test the cart/).click()
  await finish(page, 'Sort the orders')
  await expect(open(page)).toHaveText('Test the cart')
  await settled(page)
  await said(page).getByRole('button', { name: 'Undo' }).click()
  await expect(rowOf(page, /^Sort the orders/)).toBeVisible()
  await expect(open(page)).toHaveText('Test the cart')
})

test('the magnifier finds in the list, by title and by what was said', async ({ page, create }) => {
  await three(page, await create())
  const magnifier = list(page).getByRole('button', { name: 'Find a conversation' })
  await magnifier.click()
  await expect(words(page)).toBeFocused()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  // Without words, all of them stay.
  await expect(rowOf(page, /^Sort the orders/)).toBeVisible()

  await page.keyboard.type('the')
  await expect(found(page)).toHaveCount(3)
  const ids = await found(page).allTextContents()
  await expect(list(page).locator('.aimed strong')).toHaveText(ids[0] ?? '')
  await page.keyboard.press('ArrowDown')
  await expect(list(page).locator('.aimed strong')).toHaveText(ids[1] ?? '')
  await expect(words(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(open(page)).toHaveText(ids[1] ?? '')
  await expect(field(page)).toBeFocused()

  // Only in an answer, which the row shows.
  await words(page).fill('their day')
  await expect(found(page)).toHaveText(['Sort the orders'])
  await expect(list(page).locator('mark').first()).toHaveText('their')
  await rowOf(page, /^Sort the orders/).click()
  await expect(talk(page).getByText('Sorted by their day.')).toBeVisible()
  await expectReadable(page)

  await words(page).fill('no such thing')
  await expect(list(page).getByText('Nothing here has all of these words.')).toBeVisible()
  await words(page).press('Escape')
  await expect(words(page)).toHaveCount(0)
  await expect(magnifier).toBeFocused()
  await expect(rowOf(page, /^Round the total/)).toBeVisible()

  // The dialog, in which one can also delete, is in the menu.
  await command(page, 'Find or delete conversations')
  await expect(page.getByRole('dialog', { name: 'All conversations' })).toBeVisible()
})
