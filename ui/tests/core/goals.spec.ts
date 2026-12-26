/** A work item with others below it, on the page: what is new, and who sees nothing of it. */
import type { Page } from '@playwright/test'
import { command, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, painted, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { field, write } from './talking.ts'
import { allow, asking, connect, Forkline } from './there.ts'
import { add, choose, item, items, itemTitle, openWork, row } from './work.ts'

test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

const dialog = (page: Page) => page.getByRole('dialog')
const map = (page: Page) => tool(page, 'Agents')
const around = (page: Page) => item(page).locator('#around')
const shows = async (page: Page, title: string) => {
  await expect(itemTitle(page)).toHaveText(title)
}

/** As Flab's page does it, for what would take long with the mouse. */
async function addBelow(page: Page, above: string, texts: [text: string, product: string][]) {
  await page.evaluate(
    async ({ above, texts }) => {
      const headers = {
        Authorization: `Bearer ${localStorage.getItem('key')}`,
        'Content-Type': 'application/json',
      }
      for (const [text, product] of texts) {
        const body = JSON.stringify({ text, product, part_of: above })
        const answer = await fetch('/api/work', { method: 'POST', headers, body })
        if (!answer.ok) throw new Error(await answer.text())
      }
    },
    { above, texts },
  )
}

async function serve(bench: Bench, page: Page) {
  await bench.serve(undefined, [])
  await openWork(page, bench)
}

test('somebody without such an item sees no new word, and finds the way in the commands', async ({
  page,
  create,
}) => {
  const bench = await create()
  await add(bench, 'Move billing')
  await add(bench, 'Something else')
  await serve(bench, page)
  await choose(page, 'Move billing')
  await shows(page, 'Move billing')
  const words = /\bbelow\b|Links|Who works on it|Part of/i
  // Only what is on the screen.
  await expect(item(page).locator('#item')).not.toContainText(words, { useInnerText: true })
  await expect(items(page).locator('body')).not.toContainText(words, { useInnerText: true })
  await item(page).getByRole('button', { name: 'Change', exact: true }).click()
  await expect(item(page).getByLabel('Part of')).toHaveCount(0)
  await item(page).getByRole('button', { name: 'Don’t save' }).click()

  await command(page, 'Add a work item below “Move billing”')
  await expect(dialog(page)).toContainText('It goes below “Move billing”.')
  await dialog(page).getByLabel('What is to be done?').fill('Change the schema')
  await dialog(page).getByRole('button', { name: /^Make/ }).click()
  await expect(dialog(page)).toHaveCount(0)
  await expect(around(page)).toContainText('Below: 0 of 1 closed')
  await expect(around(page)).toContainText('Change the schema')

  // From then on the item has the ways to add to it.
  await around(page).getByRole('button', { name: 'Add below' }).click()
  await dialog(page).getByLabel('What is to be done?').fill('Move the data')
  await dialog(page).getByRole('button', { name: /^Make/ }).click()
  await expect(around(page)).toContainText('Below: 0 of 2 closed')

  // The list shows how far it is, and folds what is below.
  await expect(row(page, /^Move billing/)).toContainText('0 of 2 below closed')
  await expect(row(page, /^Move the data/)).toHaveCount(0)
  await items(page).getByRole('button', { name: 'Show below: Move billing' }).click()
  await expect(row(page, /^Move the data/)).toContainText('Below “Move billing”')
  await items(page).getByRole('button', { name: 'Hide below: Move billing' }).click()
  await expect(row(page, /^Move the data/)).toHaveCount(0)

  // One below says what it is part of, and leads there.
  await around(page)
    .getByRole('button', { name: /^Move the data/ })
    .click()
  await shows(page, 'Move the data')
  await expect(item(page).locator('header')).toContainText('Part of “Move billing”')
  await expect(around(page).getByRole('button', { name: 'Add below' })).toBeHidden()
  await item(page).getByRole('button', { name: 'Close it' }).click()
  await item(page).getByRole('button', { name: 'Open it', exact: true }).click()
  await shows(page, 'Move billing')
  await expect(around(page)).toContainText('Below: 1 of 2 closed')

  // One that was there already goes below it with the form.
  await choose(page, 'Something else')
  await shows(page, 'Something else')
  await item(page).getByRole('button', { name: 'Change', exact: true }).click()
  await item(page).getByLabel('Part of').selectOption({ label: 'Move billing' })
  await item(page).getByRole('button', { name: 'Save', exact: true }).click()
  await expect(item(page).locator('header')).toContainText('Part of “Move billing”')
})

test('the links of an item, and a conversation that starts on it', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'On it.' }]] })
  await add(bench, 'Move billing')
  await serve(bench, page)
  await choose(page, 'Move billing')
  await shows(page, 'Move billing')

  await command(page, 'Links of “Move billing”')
  await dialog(page).getByLabel('Address').fill('javascript:alert(1)')
  await dialog(page).getByLabel('Title').fill('Billing docs')
  await dialog(page).getByRole('button', { name: 'Add the link' }).click()
  await expect(dialog(page).getByRole('alert')).toContainText('web address')
  // What was typed is still there after closing.
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await command(page, 'Links of “Move billing”')
  await expect(dialog(page).getByLabel('Title')).toHaveValue('Billing docs')
  await dialog(page).getByLabel('Address').fill('https://docs.example/billing')
  await dialog(page).getByRole('button', { name: 'Add the link' }).click()
  await expect(dialog(page).getByRole('list', { name: 'Links' })).toContainText('Billing docs')
  // What somebody would press next stays where it is, whatever their last press did.
  const places = () =>
    Promise.all(
      ['Close', 'Add the link', /Billing docs$/].map((name) =>
        dialog(page).getByRole('button', { name }).boundingBox(),
      ),
    )
  const before = await places()
  await dialog(page).getByRole('button', { name: 'Remove Billing docs' }).click()
  const back = dialog(page).getByRole('button', { name: 'Put back Billing docs' })
  await expect(back).toBeFocused()
  expect(await places()).toEqual(before)
  await back.click()
  await expect(dialog(page).getByRole('button', { name: 'Remove Billing docs' })).toBeFocused()
  expect(await places()).toEqual(before)
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await expect(around(page)).toContainText('Flab can’t see inside · https://docs.example/billing')

  await expect(around(page)).toContainText('No conversation here works on it yet.')
  await around(page).getByRole('button', { name: 'Start one' }).click()
  const strip = slot(page, 'Conversation')
  await expect(strip).toContainText('It works on “Move billing”.')
  await write(page, 'Split the billing')
  await expect(around(page)).toContainText('Split the billing')
  await expect(around(page).getByRole('button', { name: 'Start one' })).toHaveCount(0)

  // And it can be taken off again.
  await strip.getByRole('button', { name: 'Place and permissions' }).click()
  await strip.getByRole('button', { name: 'Not any more' }).click()
  await expect(around(page).getByRole('button', { name: 'Start one' })).toBeVisible()
})

test('a goal of eleven items in two products, and the map of all that works on it', async ({
  page,
  create,
}) => {
  const fake = new Forkline()
  stop = await fake.start()
  asking(fake)
  const bench = await create({
    talk: [[{ say: 'I will split it.' }]],
    products: ['shop', 'billing'],
  })
  connect(bench, fake)
  const goal = await add(bench, 'Move billing')
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await openWork(page, bench)
  await allow(page)
  await addBelow(
    page,
    goal,
    Array.from({ length: 11 }, (_, at) => [`Part ${at + 1}`, at % 2 ? 'billing' : 'shop']),
  )
  await choose(page, /^Move billing/)
  await expect(around(page)).toContainText('Below: 0 of 11 closed')

  await around(page)
    .getByRole('button', { name: /^Part 1 / })
    .click()
  await shows(page, 'Part 1')
  await item(page).getByRole('button', { name: 'Start a run' }).click()
  await page.getByRole('button', { name: 'Start the run' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await command(page, 'Go to Work')

  await item(page).getByRole('button', { name: 'Open it', exact: true }).click()
  await shows(page, 'Move billing')
  await command(page, 'New conversation on “Move billing”')
  await expect(field(page)).toBeFocused()
  await write(page, 'Split the billing')
  await expect(around(page)).toContainText('Split the billing')

  await command(page, 'Links of “Move billing”')
  await dialog(page).getByLabel('Address').fill('https://forkline.example/runs/r1')
  await dialog(page).getByLabel('Title').fill('Foreman')
  await dialog(page).getByRole('button', { name: 'Look at the connections' }).click()
  await dialog(page)
    .getByLabel('The same thing on a connection')
    .selectOption({ label: 'Make the receipts add up (Forkline)' })
  await dialog(page).getByRole('button', { name: 'Add the link' }).click()
  await expect(dialog(page)).toContainText('Its state is on the map.')
  await dialog(page).getByRole('button', { name: 'Close' }).click()

  await command(page, 'Map of what works on “Move billing”')
  const tree = (name: RegExp) => map(page).getByRole('treeitem', { name })
  await expect(tree(/Split the billing|^Main agent/).first()).toBeVisible()
  await expect(tree(/Part 1/).first()).toBeVisible()
  await expect(tree(/^Elsewhere: Make the receipts add up/).first()).toBeVisible()
  const pressed = map(page).getByRole('button', { name: 'This work item' })
  await expect(pressed).toHaveAttribute('aria-pressed', 'true')
  await page.screenshot({ path: `${process.env.PICTURES ?? 'test-results'}/goal-map.png` })
})

for (const theme of ['paper', 'night']) {
  test(`it can be read, and fits on a phone, in ${theme}`, async ({ page, create }) => {
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await create({ products: ['shop', 'billing'] })
    const goal = await add(bench, 'Move billing to the new service of the company')
    await bench.serve(undefined, [])
    await openWork(page, bench)
    await addBelow(page, goal, [
      ['Change the schema of the orders, which have their currency', 'shop'],
      ['Move the data', 'billing'],
    ])
    await choose(page, /^Move billing/)
    await expect(around(page)).toContainText('Below: 0 of 2 closed')
    await command(page, 'Links of “Move billing')
    await dialog(page)
      .getByLabel('Address')
      .fill('https://docs.example/a/very/long/address/without/any/space/in/it/at/all/billing')
    await dialog(page).getByLabel('Title').fill('Billing docs')
    await dialog(page).getByRole('button', { name: 'Add the link' }).click()
    await expect(dialog(page)).toContainText('Flab can’t see inside it.')
    const check = async (target: Parameters<typeof expectReadable>[0]) => {
      await expectReadable(target)
      expect(await lowControls(target)).toEqual([])
      expect(await sticksOut(target)).toEqual(fits)
    }
    const pictures = process.env.PICTURES ?? 'test-results'
    await check(page)
    await page.screenshot({ path: `${pictures}/goal-links-${theme}.png` })
    await dialog(page).getByRole('button', { name: 'Close' }).click()
    const one = await frameOf(page, 'Work item')
    await check(one)
    await check(await frameOf(page, 'Work items'))
    await page.screenshot({ path: `${pictures}/goal-${theme}.png` })

    await resize(page, { width: 390, height: 844 })
    const panels = page.getByRole('group', { name: 'Panels' })
    await panels.getByRole('button', { name: 'Work item', exact: true }).click()
    await check(one)
    await page.screenshot({ path: `${pictures}/goal-phone-item-${theme}.png` })
    await panels.getByRole('button', { name: 'Work items' }).click()
    await check(await frameOf(page, 'Work items'))
    await expect(row(page, /^Move billing/)).toBeInViewport()
    await painted(page)
    await page.screenshot({ path: `${pictures}/goal-phone-list-${theme}.png` })
    await panels.getByRole('button', { name: 'Conversation' }).click()
    await command(page, 'New conversation')
    await page.screenshot({ path: `${pictures}/goal-phone-talk-${theme}.png` })
  })
}

test('the parts of a goal with the keyboard alone', async ({ page, create }) => {
  const bench = await create()
  const goal = await add(bench, 'Move billing')
  await serve(bench, page)
  await addBelow(page, goal, [['Change the schema', 'shop']])
  await choose(page, /^Move billing/)
  await expect(around(page)).toContainText('Below: 0 of 1 closed')

  await around(page).getByRole('button', { name: 'Add below' }).focus()
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByLabel('What is to be done?')).toBeFocused()
  await page.keyboard.type('Move the data')
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  await expect(around(page)).toContainText('Below: 0 of 2 closed')

  await around(page).getByRole('button', { name: 'Change the links' }).focus()
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByLabel('Address')).toBeFocused()
  await page.keyboard.type('https://docs.example/billing')
  await page.keyboard.press('Tab')
  await page.keyboard.type('Billing docs')
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByRole('list', { name: 'Links' })).toContainText('Billing docs')
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toHaveCount(0)
  await expect(around(page)).toContainText('Billing docs')

  await around(page)
    .getByRole('button', { name: /^Change the schema/ })
    .focus()
  await page.keyboard.press('Enter')
  await shows(page, 'Change the schema')
})

test('a conversation that is there already goes on a work item, and on another one', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'On it.' }]] })
  await add(bench, 'Move billing')
  await bench.flab('close', await add(bench, 'Move the mail'))
  await add(bench, 'Fix the login')
  await serve(bench, page)
  await command(page, 'New conversation')
  await write(page, 'Split the billing')
  const strip = slot(page, 'Conversation')
  await expect(strip).toContainText('Works in')

  await strip.getByRole('button', { name: 'Place and permissions' }).click()
  await expect(strip).toContainText('It works on no work item.')
  await strip.getByRole('button', { name: 'Put it on a work item…' }).click()
  const form = dialog(page)
  await expect(form.getByRole('searchbox', { name: 'Search by title' })).toBeFocused()
  // The closed one is last.
  await expect(form.getByRole('radio')).toHaveCount(3)
  await expect(form.getByRole('radio').last()).toHaveAccessibleName(/^Move the mail closed/)
  const buttons = () =>
    Promise.all(
      ['Close', 'Work on it'].map((name) => form.getByRole('button', { name }).boundingBox()),
    )
  const before = await buttons()
  await form.getByRole('searchbox').fill('the BILL')
  await expect(form.getByRole('radio')).toHaveCount(0)
  await form.getByRole('searchbox').fill('BILL move')
  await expect(form.getByRole('radio')).toHaveCount(1)
  await page.keyboard.press('Enter')
  await expect(form).toBeVisible()
  await form.getByRole('radio', { name: /^Move billing/ }).check()
  await expect(form).toContainText('It will work on “Move billing”.')
  expect(await buttons()).toEqual(before)
  await form.getByRole('button', { name: 'Work on it' }).click()
  await expect(form).toHaveCount(0)
  await expect(strip).toContainText('It works on “Move billing”.')

  await command(page, 'Put this conversation on a work item')
  await expect(form).toContainText('It works on “Move billing” now.')
  await expect(form.getByRole('radio', { name: /^Move billing/ })).toHaveCount(0)
  await form.getByRole('radio', { name: /^Fix the login/ }).check()
  await expect(form).toContainText('“Fix the login” takes the place of “Move billing”.')
  await form.getByRole('button', { name: 'Work on it' }).click()
  await expect(strip).toContainText('It works on “Fix the login”.')
  await choose(page, 'Fix the login')
  await expect(around(page)).toContainText('Split the billing')
})

test('right after writing to the engine, “Open it” opens the item above', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const goal = await add(bench, 'Move billing')
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await openWork(page, bench)
  await addBelow(page, goal, [['Part 1', 'shop']])
  await choose(page, /^Move billing/)
  await around(page)
    .getByRole('button', { name: /^Part 1 / })
    .click()
  await shows(page, 'Part 1')
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
  await field(page).pressSequentially('Go')
  // As long as a hand needs from the keys to the mouse.
  await page.waitForTimeout(1_000)
  await item(page).getByRole('button', { name: 'Open it', exact: true }).click()
  await shows(page, 'Move billing')
})
