/**
 * Flab in a window of its own: a window that is opened on a folder, and what the page does
 * differently in the desktop app, whose engine is WebKit.
 */
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'
import { strip } from './talking.ts'
import { add, itemTitle, row } from './work.ts'

const openFolder = (page: Page, folder: string) =>
  goTo(page, `folder/${encodeURIComponent(folder)}`)
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const dialog = (page: Page) => page.getByRole('dialog')

/** The choice at the top: a list of its own, or a plain one while there is one repository. */
async function isChosenAtTop(page: Page, product: string) {
  const list = page.locator('button.where:visible')
  const plain = page.locator('label.product:visible select')
  await expect(list.or(plain)).toBeVisible()
  if (await plain.isVisible()) await expect(plain).toHaveValue(product)
  else await expect(list).toContainText(product)
}

/** The product is chosen for all that can be begun here. */
async function isAbout(page: Page, product: string) {
  await expect(page).toHaveTitle(`${product} · Flab`)
  await isChosenAtTop(page, product)
  await command(page, 'New work item')
  await expect(dialog(page).getByLabel('Product')).toHaveValue(product)
  await page.keyboard.press('Escape')
  await command(page, 'Start a run')
  await expect(dialog(page).getByLabel('Product')).toHaveValue(product)
  await page.keyboard.press('Escape')
  await command(page, 'New conversation')
  await expect(strip(page).getByLabel('About')).toHaveValue(product)
}

test('a window opened on a folder is about its product, also after a reload', async ({
  page,
  create,
}) => {
  const bench = await create({ products: ['cart', 'shop'] })
  bench.write('shop/src/deep/one.txt', 'one\n')
  await bench.serve()
  await bench.open(page)
  await openFolder(page, bench.path('shop/src/deep'))
  await expect(heading(page)).toHaveText('Work')
  expect(new URL(page.url()).hash).toBe('#work')
  await isAbout(page, 'shop')
  await page.reload()
  await expect(heading(page)).toHaveText('Work')
  await isAbout(page, 'shop')
})

test('two windows on two products don’t change each other', async ({ page, context, create }) => {
  const bench = await create({ products: ['cart', 'shop'] })
  await bench.serve()
  await bench.open(page)
  await openFolder(page, bench.path('shop'))
  await expect(page).toHaveTitle('shop · Flab')

  const other = await context.newPage()
  await bench.open(other)
  await openFolder(other, bench.path('cart'))
  await expect(other).toHaveTitle('cart · Flab')
  await expect(page).toHaveTitle('shop · Flab')
  await page.reload()
  await isAbout(page, 'shop')
  await other.reload()
  await isAbout(other, 'cart')
})

test('the work item of one window doesn’t follow into one about another product', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ products: ['cart', 'shop'] })
  await bench.serve()
  await add(bench, 'Pay twice', '--product', 'cart')
  await add(bench, 'Round the total', '--product', 'shop')
  await bench.open(page)
  await openFolder(page, bench.path('shop'))
  await row(page, /Round the total/).click()
  await expect(itemTitle(page)).toHaveText('Round the total')

  const other = await context.newPage()
  await bench.open(other)
  await openFolder(other, bench.path('cart'))
  await expect(other).toHaveTitle('cart · Flab')
  await expect(itemTitle(other)).toHaveText('Pay twice')
  await expect(itemTitle(page)).toHaveText('Round the total')
})

test('a folder that is no product leads to Setup, and the window becomes its product', async ({
  page,
  create,
}) => {
  test.setTimeout(150_000)
  // Another product, so that there is a choice at the top.
  const bench = await create({ products: ['cart'] })
  bench.write('new one/greeting.txt', 'hello\n')
  bench.write('new one/justfile', 'test:\n  true\n')
  bench.git('new one', 'init', '--quiet', '--initial-branch=main')
  bench.commit('new one')
  await bench.serve()
  await bench.openToday(page)
  await openFolder(page, bench.path('new one'))
  await expect(heading(page)).toHaveText('Setup')
  const form = page.getByRole('listitem', { name: 'Product', exact: true })
  const folder = form.getByRole('combobox', { name: 'Folder of a product to add' })
  await expect(folder).toHaveValue(bench.path('new one'))

  // It leads there once. Somebody who looks elsewhere stays there.
  await goTo(page, 'work')
  await page.reload()
  await expect(heading(page)).toHaveText('Work')
  await expect(page).toHaveTitle('Work · Flab')

  await goTo(page, `setup/add-product/${encodeURIComponent(bench.path('new one'))}`)
  await form.getByRole('button', { name: 'Look at the folder' }).click()
  await form.getByRole('button', { name: 'Show what Flab would add' }).click()
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  await plan.getByRole('button', { name: 'Do it' }).click()
  await expect(page).toHaveTitle('new-one · Flab')
  await goTo(page, 'work')
  await isAbout(page, 'new-one')
})

test('an address with a folder that can’t be read is only the page of Work', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'folder/%E0%A4')
  await expect(heading(page)).toHaveText('Work')
  await expect(page).toHaveTitle('Work · Flab')
})

test('Flab’s own window says nothing about the browser', async ({ page, create }) => {
  // What the app adds to the user agent. What Chromium has and WebKit doesn't is taken away too.
  await page.addInitScript(() => {
    const agent = `${navigator.userAgent} FlabApp/0.1.0`
    Object.defineProperty(Navigator.prototype, 'userAgent', { get: () => agent })
    delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
  })
  const bench = await create()
  const server = await bench.serve()
  await page.goto(server.url)
  await expect(page.getByText('It signs you in here.')).toBeVisible()
  await expect(page.getByText('signs this browser in')).toHaveCount(0)
  await bench.open(page)
  await expect(page.getByRole('note', { name: 'About this browser' })).toHaveCount(0)
})

