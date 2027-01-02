/** The change of a conversation beside it: one turn, all of it, and how one reads it. */
import type { Page } from '@playwright/test'
import { slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import { change, fill, large, talk as turns } from './changing.ts'
import { choosePlace, ended, openTalk, strip, talk, write } from './talking.ts'

const opener = (page: Page) => strip(page).getByRole('button', { name: /^[\d,]+ files? changed$/ })
const files = (page: Page) => change(page).getByRole('region')
const file = (page: Page, name: string) => change(page).getByRole('region', { name })
const press = (page: Page, name: string) =>
  change(page).getByRole('button', { name, exact: true }).click()
const lines = (page: Page, kind: string) => change(page).locator(`.code.${kind}`)

/** A conversation that changed the shop in two turns. */
async function ready(page: Page, bench: Bench, count = 2) {
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  for (let turn = 1; turn <= count; turn++) {
    await write(page, `Message ${turn}`)
    await ended(bench, turn)
  }
}

test('one press shows what this turn changed, one more everything, and it follows', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: turns })
  await ready(page, bench, 1)
  await opener(page).click()
  // The first press: both files of the turn, open.
  await expect(files(page)).toHaveCount(2)
  await expect(file(page, 'src/cart.js')).toContainText('Rounded once, at the end')
  await expect(file(page, 'src/cart.test.js')).toContainText('the total is rounded once')
  await expect(lines(page, 'removed')).toHaveCount(2)
  // The newest turn takes its place, without a press.
  await write(page, 'Message 2')
  await expect(file(page, 'README.md')).toContainText('A total is rounded once')
  await expect(file(page, 'src/old-total.js')).toContainText('nobody uses this')
  await expect(files(page)).toHaveCount(2)
  // The second press.
  await press(page, 'All')
  await expect(files(page)).toHaveCount(4)
  await change(page).getByRole('combobox', { name: 'An earlier turn' }).selectOption('Turn 1')
  await expect(files(page)).toHaveCount(2)
  await expect(file(page, 'src/cart.js')).toBeVisible()
  // The same button again opens no second one.
  await opener(page).click()
  await expect(slot(page, 'Change')).toHaveCount(1)
})

test('a turn that works leaves the last change there, and says so', async ({ page, create }) => {
  const bench = await create({
    talk: [
      turns[0] ?? [],
      [Bench.until('go'), { run: 'echo more >> README.md' }, { say: 'More.' }],
      [{ say: 'Nothing to do.' }],
    ],
  })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(files(page)).toHaveCount(2)
  await write(page, 'Message 2')
  await expect(change(page).getByText('This turn still works.')).toBeVisible()
  await expect(files(page)).toHaveCount(2)
  bench.let('go')
  await expect(file(page, 'README.md')).toContainText('more')
  await expect(files(page)).toHaveCount(1)
  await write(page, 'Message 3')
  await expect(change(page).getByText('This turn changed no file.')).toBeVisible()
  await press(page, 'See all changes')
  await expect(files(page)).toHaveCount(3)
})

test('one reads it in two columns, without white space, and finds words', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        {
          run: "sed -i 's/^    this/        this/; s/return money(/return  money(/; s/one.product/line.product/' src/cart.js",
        },
        { say: 'Done.' },
      ],
    ],
  })
  await page.setViewportSize({ width: 1440, height: 900 })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(lines(page, 'added').first()).toBeVisible()
  const all = await lines(page, 'added').count()
  await press(page, 'Leave out white space')
  // Three lines have other words: two that look for a product, and none that only moved.
  await expect(lines(page, 'added')).toHaveCount(2)
  expect(all).toBeGreaterThan(2)

  await press(page, 'Two columns')
  const row = change(page).locator('.row').filter({ hasText: 'find(' })
  await expect(row.locator('.code.removed')).toContainText('one.product')
  await expect(row.locator('.code.added')).toContainText('line.product')
  // How somebody reads stays for the next time.
  await page.reload()
  await opener(page).click()
  await expect(change(page).getByRole('button', { name: 'Two columns' })).toHaveAttribute(
    'aria-pressed',
    'true',
  )

  await change(page).getByRole('main').press('Control+f')
  const find = change(page).getByRole('searchbox', { name: 'Find in the change' })
  await expect(find).toBeFocused()
  await find.fill('PRODUCT.ID')
  await expect(change(page).getByRole('status')).toHaveText('1 of 8')
  await find.press('Enter')
  await expect(change(page).getByRole('status')).toHaveText('2 of 8')
  await find.press('Shift+Enter')
  await expect(change(page).locator('mark.current')).toHaveText('product.id')
  await find.press('Escape')
  await expect(change(page).locator('mark')).toHaveCount(0)
})

test('files fold, and the list leads to one', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  await ready(page, bench)
  await opener(page).click()
  await press(page, 'All')
  await press(page, 'Fold all files')
  await expect(change(page).locator('.row:visible')).toHaveCount(0)
  await change(page)
    .getByRole('button', { name: /^4 files/ })
    .click()
  const list = change(page).getByRole('navigation', { name: 'Changed files' })
  await list.getByRole('button', { name: /cart\.test\.js/ }).click()
  await expect(file(page, 'src/cart.test.js').locator('.row').first()).toBeInViewport()
  await expect(change(page).locator('.file > .lines:visible')).toHaveCount(1)
})

test('in a narrow window the list gives way to it, and comes back', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  await page.setViewportSize({ width: 1440, height: 900 })
  await ready(page, bench, 1)
  await expect(slot(page, 'Conversations')).toBeVisible()
  await opener(page).click()
  await expect(slot(page, 'Change')).toBeVisible()
  await expect(slot(page, 'Conversations')).toBeVisible()
  await page.setViewportSize({ width: 1024, height: 768 })
  await expect(slot(page, 'Conversations')).toBeHidden()
  await expect(talk(page).getByRole('main')).toBeVisible()
  await expect(file(page, 'src/cart.js')).toBeVisible()
  await slot(page, 'Change').getByRole('button', { name: 'Close' }).click()
  await expect(slot(page, 'Conversations')).toBeVisible()
})

test('work in the folder itself has its change too', async ({ page, create }) => {
  const bench = await create({ talk: turns })
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'Message 1')
  await ended(bench, 1)
  await expect(opener(page)).toHaveText('2 files changed')
  await opener(page).click()
  await expect(files(page)).toHaveCount(2)
})

test('a change of 10,000 lines opens at once', async ({ page, create }) => {
  const bench = await create({ talk: [[large(10_000), { say: 'Done.' }]] })
  await ready(page, bench, 1)
  await opener(page).click()
  await expect(files(page)).toHaveCount(10)
  // Only what is near is there, and the last line is where it belongs.
  expect(await change(page).locator('.row').count()).toBeLessThan(1_000)
  await change(page).getByRole('main').press('End')
  await expect(change(page).getByText('rate10_1000')).toBeInViewport()
})
