/** The button beside “Arrange” that says that you arranged this workspace, and what is in it. */
import { expect, type Page } from '@playwright/test'
import { slot } from '../flab.ts'
import { more } from './talking.ts'

const main = (page: Page) => page.locator('main .workspace:visible')

export const yours = (page: Page) =>
  main(page).getByRole('button', {
    name: /^(Arranged by you|The file changed|Flab’s own one is different now)$/,
  })

export const yoursMenu = (page: Page) => page.getByRole('dialog', { name: 'Your arrangement' })

/** One of the things that can be done about it, which takes a press to see and one to do. */
export async function doYours(page: Page, name: string) {
  await yours(page).click()
  await yoursMenu(page).getByRole('button', { name, exact: true }).click()
}

/**
 * In Work, which is joined, no row has these buttons: they are among what there is for the
 * conversation. This says whether somebody arranged it.
 */
export async function isArranged(page: Page, words = 'Arranged by you.') {
  const menu = slot(page, 'Conversation').getByRole('dialog', {
    name: 'More about this conversation',
  })
  await expect(async () => {
    await page.keyboard.press('Escape')
    await slot(page, 'Conversation')
      .getByRole('button', { name: 'More about this conversation' })
      .click()
    await expect(menu).toContainText(words, { timeout: 500 })
  }).toPass({ timeout: 10_000 })
  await page.keyboard.press('Escape')
  await expect(menu).toBeHidden()
}

export const keep = (page: Page) => more(page, 'Keep what is open here')
export const putBack = (page: Page) => more(page, 'Put back what was here')
