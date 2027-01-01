/** The button beside “Arrange” that says that you arranged this workspace, and what is in it. */
import type { Page } from '@playwright/test'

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
