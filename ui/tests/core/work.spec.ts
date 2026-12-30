/** Work items: the field that makes one, the Work workspace, and what a tool can do to one. */
import type { Page } from '@playwright/test'
import { chooseProduct, command, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, forMouse, frameOf, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, question, runsOf, state, test, viewer } from './base.ts'
import { approve, type Turns, write } from './bench.ts'
import {
  add,
  addMany,
  choose,
  chosen,
  dayIn,
  goToWork,
  item,
  items,
  itemTitle,
  openWork,
  press,
  row,
  which,
} from './work.ts'

const dialog = (page: Page) => page.getByRole('dialog')
const field = (page: Page) => dialog(page).getByLabel('What is to be done?')
const read = (page: Page) => dialog(page).getByRole('status')
const make = (page: Page) => dialog(page).getByRole('button', { name: /^Make/ })
const workOf = async (bench: Bench) => (await bench.flab('work', '--all')).work
const fact = (page: Page, name: string) => item(page).locator(`dt:text-is("${name}") + dd`)
const history = (page: Page) => item(page).locator('#history')

async function serve(create: () => Promise<Bench>, page: Page) {
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.open(page)
  return bench
}

test('one line makes a work item, with the date that it says', async ({ page, create }) => {
  const bench = await serve(create, page)
  await page.getByRole('button', { name: 'New work item' }).first().click()
  await field(page).fill('Fix the rounding tomorrow at 10')
  await expect(read(page)).toContainText('Flab reads “tomorrow at 10” as')
  await expect(read(page)).toContainText('10:00')
  await expect(read(page)).toContainText('The item says “Fix the rounding”')
  await expect(dialog(page).getByLabel('Day')).toHaveValue(dayIn(1))
  await expect(dialog(page).getByLabel('Time')).toHaveValue('10:00')
  expect(await workOf(bench)).toEqual([])
  await make(page).click()
  await expect(dialog(page)).toHaveCount(0)
  const said = page.getByRole('status').filter({ hasText: 'is in your work' })
  await expect(said).toContainText('“Fix the rounding” is in your work. Look at it again on')
  const [made] = await workOf(bench)
  expect(made).toMatchObject({ text: 'Fix the rounding', created_by: { who: 'person' } })
  expect(made.look_again).toContain(`${dayIn(1)}T10:00:00`)
  expect(made).not.toHaveProperty('source')

  await said.getByRole('button', { name: 'Open it' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')
  await expect(itemTitle(page)).toHaveText('Fix the rounding')
  await expect(row(page, 'Fix the rounding')).toHaveAttribute('aria-current', 'true')
})

test('the date can be corrected or removed, and Flab never guesses one', async ({
  page,
  create,
}) => {
  const bench = await serve(create, page)
  const open = () => page.keyboard.press('Control+i')
  const day = dialog(page).getByLabel('Day')
  const time = dialog(page).getByLabel('Time')
  const last = async () => (await workOf(bench))[0]

  await open()
  await field(page).fill('Call Kim tomorrow at 10')
  await expect(day).toHaveValue(dayIn(1))
  await day.fill('2027-01-05')
  await time.fill('16:30')
  await expect(read(page)).toHaveText(/Tue,? 5 Jan 2027, 16:30\. The item says “Call Kim”\./)
  await make(page).click()
  await expect(dialog(page)).toHaveCount(0)
  expect(await last()).toMatchObject({ text: 'Call Kim' })
  expect((await last()).look_again).toContain('2027-01-05T16:30:00')

  await open()
  await field(page).fill('Read this again tomorrow at 10')
  await expect(day).not.toHaveValue('')
  await dialog(page).getByRole('button', { name: 'No date' }).click()
  await expect(day).toHaveValue('')
  await make(page).click()
  await expect(dialog(page)).toHaveCount(0)
  expect((await last()).text).toBe('Read this again tomorrow at 10')
  expect(await last()).not.toHaveProperty('look_again')

  // What isn't clear has a reason, and the person chooses.
  await open()
  await field(page).fill('Send the report tomorrow at 3')
  await expect(read(page)).toContainText('No date yet: 3 can be')
  await expect(day).toHaveValue('')
  await expect(make(page)).toHaveText('Make it without a date')
  await time.fill('15:00')
  await make(page).click()
  await expect(dialog(page).getByRole('alert')).toHaveText('Choose the day too.')
  await day.fill('2027-01-06')
  await make(page).click()
  await expect(dialog(page)).toHaveCount(0)
  expect((await last()).text).toBe('Send the report tomorrow at 3')
  expect((await last()).look_again).toContain('2027-01-06T15:00:00')

  await open()
  await make(page).click()
  await expect(dialog(page).getByRole('alert')).toHaveText('Say what to do first.')
  await field(page).fill('tomorrow at 10')
  await expect(read(page)).toContainText('Flab reads')
  await make(page).click()
  await expect(dialog(page).getByRole('alert')).toContainText('This only says when.')
  expect(await workOf(bench)).toHaveLength(3)
})

test('a date that nobody has seen yet is shown first', async ({ page, create }) => {
  const bench = await serve(create, page)
  let answer = () => {}
  const held = new Promise<void>((resolve) => {
    answer = resolve
  })
  await page.route('**/api/work/read-line', async (route) => {
    await held
    await route.continue()
  })
  await page.keyboard.press('Control+i')
  await page.keyboard.type('Fix the rounding tomorrow at 10')
  await page.keyboard.press('Enter')
  await expect(make(page)).toHaveAttribute('aria-disabled', 'true')
  answer()
  await expect(read(page)).toContainText('Flab reads “tomorrow at 10”')
  await expect(make(page)).toHaveAttribute('aria-disabled', 'false')
  expect(await workOf(bench)).toEqual([])
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  expect(await workOf(bench)).toHaveLength(1)
})

test('the key works in a tool, and what was written stays', async ({ page, create }) => {
  const bench = await create()
  await add(bench, 'Answer the letter')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await choose(page, 'Answer the letter')
  await row(page, 'Answer the letter').focus()
  await page.keyboard.press('Control+i')
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('Water the plants')
  // Another command doesn't throw it away, and neither does closing.
  await page.keyboard.press('Control+k')
  await expect(field(page)).toHaveValue('Water the plants')
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toHaveCount(0)
  await expect(row(page, 'Answer the letter')).toBeFocused()
  await page.keyboard.press('Control+i')
  await expect(field(page)).toHaveValue('Water the plants')
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toHaveCount(0)
  await expect(row(page, 'Water the plants')).toBeVisible()
  // Making one doesn't take away what you look at.
  await expect(itemTitle(page)).toHaveText('Answer the letter')
})

test('no work items, and one', async ({ page, create }) => {
  const bench = await create()
  await bench.serve(undefined, [])
  await openWork(page, bench)
  // Nothing is there that would be empty, until somebody opens it.
  await expect(page.getByText('What should be done?')).toBeVisible()
  await expect(slot(page, 'Work items')).toHaveCount(0)
  await command(page, 'Open Work items')
  await command(page, 'Open Work item')
  await expect(items(page).getByText('No work items yet. Press Ctrl+I')).toBeVisible()
  // There is no list to choose from yet.
  await expect(item(page).getByText('to write down the first one')).toBeVisible()
  await add(bench, 'Only this one')
  await expect(row(page, 'Only this one')).toBeVisible()
  await expect(chosen(page)).toHaveText('Open 1')
})

test('1,000 work items', async ({ page, create }) => {
  const bench = await create()
  addMany(bench, 1_000)
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await expect(chosen(page)).toHaveText('Open 1000')
  await expect(row(page, /^Item/)).toHaveCount(200)
  await expect(items(page).getByText('These are the first 200 of 1000.')).toBeVisible()
  await expect(itemTitle(page)).toHaveText('Item 1000')
  await items(page).getByLabel('Find a work item').fill('item 77')
  await expect(row(page, /^Item/)).toHaveCount(19)
  await items(page).getByLabel('Find a work item').fill('item 77 nothing')
  await expect(items(page).getByText('Nothing here has these words.')).toBeVisible()
})

test('the filters, and what comes first', async ({ page, create }) => {
  const bench = await create({ products: ['shop', 'billing'] })
  const change = (id: string, ...what: string[]) => bench.flab('change', id, ...what)
  await add(bench, 'Old and quiet')
  await change(await add(bench, 'Wait for the price'), '--wait-for-person', 'Kim')
  await change(await add(bench, 'Renew the certificate'), '--look-again', '2026-01-01')
  await change(await add(bench, 'Much later'), '--look-again', '2099-01-01')
  await change(await add(bench, 'The day is there'), '--wait-until', dayIn(0))
  await add(bench, 'For the shop', '--product', 'shop')
  await add(bench, 'For billing', '--product', 'billing')
  await bench.flab('close', await add(bench, 'Done long ago'))
  await bench.serve(undefined, [])
  await openWork(page, bench)
  const titles = items(page).getByRole('listitem').locator('.flab-title')
  await expect(titles).toHaveText([
    'The day is there',
    'Renew the certificate',
    'For billing',
    'For the shop',
    'Much later',
    'Old and quiet',
    'Wait for the price',
  ])
  await which(page).selectOption('Look at now 2')
  await expect(titles).toHaveText(['The day is there', 'Renew the certificate'])
  await which(page).selectOption('Waiting 2')
  await expect(titles).toHaveText(['The day is there', 'Wait for the price'])
  await expect(row(page, /Wait for the price/)).toContainText('Waits for Kim')
  await which(page).selectOption('Closed 1')
  await expect(titles).toHaveText(['Done long ago'])

  // One without a product stays, and Flab says how many others there are.
  await which(page).selectOption('open')
  await chooseProduct(page, 'shop')
  await expect(chosen(page)).toHaveText('Open 6')
  await expect(row(page, /For billing/)).toHaveCount(0)
  await expect(items(page).getByText('1 more belongs to other products.')).toBeVisible()
})

test('one item from its first step to closing it', async ({ page, create }) => {
  const builder: Turns = [[write('right')]]
  const bench = await create({ builder, reviewer: approve(1) })
  await add(bench, 'Answer right\n\nThe answer is wrong since Monday.')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await expect(itemTitle(page)).toHaveText('Answer right')
  await expect(item(page).getByText('The answer is wrong since Monday.')).toBeVisible()

  await press(page, 'Change')
  const form = item(page).getByRole('form', { name: 'Change the work item' })
  await form.getByLabel('Next step').fill('Ask Kim')
  await form.getByLabel('Waits for').selectOption('A person')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(form.getByText('Say what it waits for.')).toBeVisible()
  await form.getByLabel('Who or what').fill('Kim')
  await form.getByLabel('Look at it again').fill('tomorrow at 3')
  await form.getByLabel('Product').selectOption('shop')
  await form.getByRole('button', { name: 'Save' }).click()
  // A date that isn't clear is refused with the reason, and nothing is lost.
  await expect(form.getByRole('alert')).toContainText('Flab can’t read the date “tomorrow at 3”: 3')
  await expect(form.getByLabel('Next step')).toHaveValue('Ask Kim')
  await form.getByLabel('Look at it again').fill('tomorrow at 15:00')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(form).toHaveCount(0)
  await expect(fact(page, 'Next step')).toHaveText('Ask Kim')
  await expect(fact(page, 'Waiting for')).toHaveText('Kim')
  await expect(fact(page, 'Look again')).toContainText('15:00')
  await expect(fact(page, 'Product')).toHaveText('shop')

  await press(page, 'Change')
  await form.getByLabel('Who or what').fill('')
  await form.getByLabel('Look at it again').fill('')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(fact(page, 'Waiting for')).toHaveCount(0)
  await expect(fact(page, 'Look again')).toHaveCount(0)
  await history(page).locator('summary').click()
  await expect(history(page).getByRole('listitem')).toHaveCount(3)
  await expect(history(page)).toContainText('Waiting for: nothing, before: Kim')
  await expect(history(page)).toContainText('on this page')

  // Starting a run is Flab's own form, with the text of the item.
  await press(page, 'Start a run')
  await expect(dialog(page).getByLabel('What to do')).toHaveValue(/^Answer right/)
  await expect(dialog(page).getByLabel('What to do')).not.toBeEditable()
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await expect(dialog(page)).toHaveCount(0)
  expect(await runsOf(bench)).toEqual([])
  await press(page, 'Start a run')
  await dialog(page).getByRole('button', { name: 'Start the run' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await expect(question(page)).toBeVisible()
  await goToWork(page)
  await expect(row(page, /Answer right/)).toContainText('Needs you')
  const run = item(page).getByRole('list', { name: 'Runs of this work item' }).getByRole('button')
  await expect(run).toContainText('Accept this change?')
  await run.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  const accept = viewer(page).getByRole('button', { name: 'Accept', exact: true })
  await accept.click()
  await expect(state(page)).toHaveText(/succeeded/i)

  // Flab never closes it by itself.
  await goToWork(page)
  await expect(row(page, /Answer right/)).toContainText('Run succeeded')
  await expect(item(page).getByText('Its last run succeeded.')).toBeVisible()
  expect((await workOf(bench))[0].state).toBe('open')
  await press(page, 'Close the work item')
  await expect(item(page).locator('.label')).toHaveText('Closed')
  await expect(item(page).getByText('Its last run succeeded.')).toBeHidden()
  await press(page, 'Open again')
  await expect(item(page).locator('.label')).toBeHidden()
  await expect(history(page).getByRole('listitem').first()).toContainText('Opened again')
})

test('the same item in two tabs: nothing goes away without a word', async ({
  page,
  context,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the rounding')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  const other = await context.newPage()
  await openWork(other, bench)
  const formOf = (page: Page) => item(page).getByRole('form', { name: 'Change the work item' })
  for (const one of [page, other]) await press(one, 'Change')

  // Different fields don't disturb each other.
  await formOf(other).getByLabel('Next step').fill('Ask Kim')
  await formOf(other).getByRole('button', { name: 'Save' }).click()
  await expect(formOf(other)).toHaveCount(0)
  await formOf(page).getByLabel('Look at it again').fill('2099-01-01')
  await formOf(page).getByRole('button', { name: 'Save' }).click()
  await expect(formOf(page)).toHaveCount(0)
  await expect(fact(page, 'Next step')).toHaveText('Ask Kim')
  await expect(fact(other, 'Look again')).toHaveText(/1 Jan 2099/)

  // The same one does, and then the person sees both.
  await press(page, 'Change')
  await formOf(page).getByLabel('Next step').fill('Ask Ana')
  await formOf(page).getByLabel('Who or what').fill('Ana')
  await bench.flab('change', id, '--next', 'Ask Bo', '--product', 'shop')
  await formOf(page).getByRole('button', { name: 'Save' }).click()
  const alert = item(page).getByRole('alert').filter({ hasText: 'at the same time' })
  await expect(alert).toContainText('nothing was saved yet. Next step is now “Ask Bo”.')
  await expect(formOf(page).getByLabel('Next step')).toHaveValue('Ask Ana')
  // What they left alone is as the other one wrote it, so saving doesn't take that back.
  await expect(formOf(page).getByLabel('Product')).toHaveValue('shop')
  expect((await workOf(bench))[0].next_step).toBe('Ask Bo')
  await formOf(page).getByRole('button', { name: 'Save' }).click()
  await expect(formOf(page)).toHaveCount(0)
  await expect(fact(other, 'Next step')).toHaveText('Ask Ana')
  expect((await workOf(bench))[0]).toMatchObject({
    next_step: 'Ask Ana',
    product: 'shop',
    waiting_for: { type: 'text', text: 'Ana' },
  })
})

/**
 * A bench with one item and its page, where what Flab's page reads about work items can be held back.
 * `deliver` lets through what waits, as it was when it was read.
 */
async function held(page: Page, create: () => Promise<Bench>) {
  const bench = await create()
  const id = await add(bench, 'Fix the rounding')
  await bench.serve(undefined, [])
  let isHolding = false
  const waiting: (() => Promise<void>)[] = []
  await page.route(/\/api\/work(\/|\?|$)/, async (route) => {
    if (!isHolding || route.request().method() !== 'GET') return route.continue()
    // A read can still be on its way when the test is over, and Flab gone.
    const response = await route.fetch().catch(() => undefined)
    if (!response) return route.abort().catch(() => {})
    waiting.push(() => route.fulfill({ response }))
  })
  await openWork(page, bench)
  await expect(itemTitle(page)).toHaveText('Fix the rounding')
  const form = item(page).getByRole('form', { name: 'Change the work item' })
  const alert = item(page).getByRole('alert').filter({ hasText: 'at the same time' })
  const deliver = async () => {
    for (const one of waiting.splice(0)) await one()
  }
  return {
    bench,
    id,
    form,
    alert,
    deliver,
    /** From now on. */
    hold: () => {
      isHolding = true
    },
    isWaiting: () => expect.poll(() => waiting.length).toBeGreaterThan(0),
    /** Lets through what waits and what is read after it, until the check holds. */
    deliverUntil: (check: () => Promise<void>) =>
      expect(async () => {
        await deliver()
        await check()
      }).toPass(),
    /** Presses “Save”, and waits until Flab has refused it. */
    async refused() {
      const answer = page.waitForResponse((response) => response.url().endsWith('/change'))
      await form.getByRole('button', { name: 'Save' }).click()
      expect((await answer).status()).toBe(409)
    },
  }
}

// The answer to a change and the news about what others did don't come in any fixed order.
for (const when of ['before Save', 'after Flab refused']) {
  test(`what another tab changed is said, also when older news comes ${when}`, async ({
    page,
    create,
  }) => {
    const { bench, id, form, alert, ...news } = await held(page, create)
    // A change of something else, which the form doesn't know of when it opens.
    news.hold()
    await bench.flab('change', id, '--product', 'shop')
    await news.isWaiting()
    await press(page, 'Change')
    await form.getByLabel('Next step').fill('Ask Ana')
    if (when === 'before Save') {
      await news.deliverUntil(() =>
        expect(history(page)).toContainText('2 entries', { timeout: 100 }),
      )
    }
    await bench.flab('change', id, '--next', 'Ask Bo')
    await news.refused()
    await news.deliverUntil(() =>
      expect(alert).toContainText('Next step is now “Ask Bo”.', { timeout: 100 }),
    )
    await expect(form.getByLabel('Product')).toHaveValue('shop')
    await expect(form.getByLabel('Next step')).toHaveValue('Ask Ana')
  })

  test(`changed and changed back, with the first news ${when}`, async ({ page, create }) => {
    const { bench, id, form, alert, ...news } = await held(page, create)
    await press(page, 'Change')
    await form.getByLabel('Next step').fill('Ask Ana')
    news.hold()
    await bench.flab('change', id, '--next', 'Ask Bo')
    await news.isWaiting()
    // Only the first of the two changes is in what waits.
    if (when === 'before Save') {
      await news.deliverUntil(() =>
        expect(history(page)).toContainText('2 entries', { timeout: 100 }),
      )
    }
    await bench.flab('change', id, '--next', '')
    await news.refused()
    if (when === 'after Flab refused') await news.deliver()
    // Nothing is said before all that it was refused against has been read.
    await expect(alert).toHaveCount(0)
    await news.deliverUntil(() =>
      expect(alert).toContainText('Next step is now nothing.', { timeout: 100 }),
    )
  })
}

test('what another tab changed and changed back is said too', async ({ page, create }) => {
  const bench = await create()
  const id = await add(bench, 'Fix the rounding')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  const form = item(page).getByRole('form', { name: 'Change the work item' })
  await press(page, 'Change')
  await form.getByLabel('Next step').fill('Ask Ana')
  await bench.flab('change', id, '--next', 'Ask Bo')
  await bench.flab('change', id, '--next', '')
  await form.getByRole('button', { name: 'Save' }).click()
  const alert = item(page).getByRole('alert').filter({ hasText: 'at the same time' })
  await expect(alert).toContainText('Next step is now nothing.')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(fact(page, 'Next step')).toHaveText('Ask Ana')
})

test('what changes while the notice stands is not overwritten unseen', async ({ page, create }) => {
  const { bench, id, form, alert, ...news } = await held(page, create)
  await press(page, 'Change')
  await form.getByLabel('Next step').fill('Ask Ana')
  await bench.flab('change', id, '--next', 'Ask Bo')
  await news.refused()
  await expect(alert).toContainText('Next step is now “Ask Bo”.')

  // Another change, of which no news arrives before the next press.
  news.hold()
  await bench.flab('change', id, '--next', 'Ask Cy')
  await news.isWaiting()
  await news.refused()
  expect((await workOf(bench))[0].next_step).toBe('Ask Cy')
  await news.deliverUntil(() =>
    expect(alert).toContainText('Next step is now “Ask Cy”.', { timeout: 100 }),
  )
  await expect(form.getByLabel('Next step')).toHaveValue('Ask Ana')
  await news.deliver()
  await form.getByRole('button', { name: 'Save' }).click()
  await news.deliverUntil(() => expect(form).toHaveCount(0, { timeout: 100 }))
  expect((await workOf(bench))[0].next_step).toBe('Ask Ana')
})

test('what is written and not saved waits for the person', async ({ page, create }) => {
  const bench = await create()
  await add(bench, 'First')
  await add(bench, 'Second')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await choose(page, 'First')
  await expect(itemTitle(page)).toHaveText('First')
  await press(page, 'Change')
  const form = item(page).getByRole('form', { name: 'Change the work item' })
  await form.getByLabel('Next step').fill('Half a thought')
  await choose(page, 'Second')
  await expect(itemTitle(page)).toHaveText('Second')
  await expect(form).toHaveCount(0)
  await choose(page, 'First')
  await expect(form.getByLabel('Next step')).toHaveValue('Half a thought')
  await press(page, 'Don’t save')
  await expect(form).toHaveCount(0)
  await expect(fact(page, 'Next step')).toHaveCount(0)
})

test('what is written is still there after a reload, and can be got back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await add(bench, 'First')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await choose(page, 'First')
  await expect(itemTitle(page)).toHaveText('First')
  await press(page, 'Change')
  const form = item(page).getByRole('form', { name: 'Change the work item' })
  const next = form.getByLabel('Next step')
  // Flab keeps what is written a moment later, so a reload waits until it has.
  const stored = () =>
    page.waitForResponse(
      (answer) => answer.url().includes('/api/stored/') && answer.request().method() === 'POST',
    )
  let saved = stored()
  await next.fill('Half a thought')
  await saved

  await page.reload()
  await goToWork(page)
  await choose(page, 'First')
  await expect(next).toHaveValue('Half a thought')

  saved = stored()
  await press(page, 'Don’t save')
  await expect(form).toHaveCount(0)
  await saved
  const back = item(page).getByRole('button', { name: 'Get it back' })
  await expect(back).toBeVisible()
  await page.reload()
  await goToWork(page)
  await choose(page, 'First')
  await back.click()
  await expect(next).toHaveValue('Half a thought')
  await item(page).getByRole('button', { name: 'Save', exact: true }).click()
  await expect(fact(page, 'Next step')).toHaveText('Half a thought')
  await expect(back).toHaveCount(0)
})

test('a date from another time zone', async ({ browser, create }) => {
  const bench = await create()
  bench.variables = { TZ: 'Europe/Madrid' }
  const { ref } = await bench.flab('add', 'Call the supplier', '--as-is')
  await bench.flab('change', ref.id, '--look-again', '2099-07-01 at 23:30')
  const { url } = await bench.serve(undefined, [])
  const context = await browser.newContext({ timezoneId: 'Asia/Tokyo', baseURL: url })
  const page = await context.newPage()
  await openWork(page, bench)
  // In Tokyo it is on the next day, and both are there.
  await expect(fact(page, 'Look again')).toHaveText(
    /2 Jul 2099, 06:30 \(.*1 Jul 2099, 23:30 in Europe\/Madrid\)/,
  )
  await page.keyboard.press('Control+i')
  await field(page).fill('Write to them tomorrow at 9:00')
  await expect(dialog(page).getByLabel('Day')).toHaveValue(dayIn(1, 'Asia/Tokyo'))
  await make(page).click()
  await expect(dialog(page)).toHaveCount(0)
  const [made] = await workOf(bench)
  expect(made.look_again).toBe(`${dayIn(1, 'Asia/Tokyo')}T09:00:00+09:00[Asia/Tokyo]`)
  // Opening the form and saving something else leaves the date in its own zone.
  await press(page, 'Change')
  await item(page).getByLabel('Next step').fill('Find the number')
  await item(page).getByRole('button', { name: 'Save', exact: true }).click()
  await expect(fact(page, 'Next step')).toHaveText('Find the number')
  const { look_again } = await bench.flab('show', ref.id)
  expect(look_again).toBe('2099-07-01T23:30:00+02:00[Europe/Madrid]')
  await context.close()
})

test('titles from strangers are only text', async ({ page, create }) => {
  const bench = await create()
  const bad = '<img src=x onerror="document.title=1"><b>Bold</b>'
  await add(bench, 'x'.repeat(5_000))
  await add(bench, '\u202e gnisrever')
  const id = await add(bench, `${bad}\n\n${bad} ![x](https://example.com/x.png)`)
  await bench.flab('change', id, '--next', bad, '--wait-for', bad)
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await choose(page, /^<img/)
  await expect(itemTitle(page)).toHaveText(bad)
  await expect(fact(page, 'Next step')).toHaveText(bad)
  for (const target of [items(page), item(page)]) {
    await expect(target.locator('img, b')).toHaveCount(0)
  }
  for (const title of ['Work items', 'Work item']) {
    expect(await sticksOut(await frameOf(page, title))).toEqual(fits)
  }
  await choose(page, /^xxx/)
  await expect(itemTitle(page)).toHaveText(/^x{5000}$/)
  expect(await sticksOut(await frameOf(page, 'Work item'))).toEqual(fits)
})

test('a tool of the person changes a work item with one press, and starts nothing', async ({
  page,
  create,
}) => {
  const bench = await create()
  const id = await add(bench, 'Fix the rounding')
  const asks = (requests: string) => `kind: tool
title: Changer
reads: [flab/work]
requests: [${requests}]
`
  bench.write(
    'flab/tools/changer/extension.yaml',
    asks('flab/work.change, flab/work.close, flab/work.reopen, flab/run.start'),
  )
  bench.write(
    'flab/tools/changer/main.ts',
    `import { connect, type Ref } from '@forkline/flab-tool'
const flab = await connect()
const work: Ref<'flab/work'> = { connection: 'local', kind: 'flab/work', id: '${id}' }
const said = document.createElement('output')
const button = (words: string, ask: () => Promise<object>) => {
  const element = document.createElement('button')
  element.textContent = words
  element.onclick = async () => {
    said.textContent = ''
    said.textContent = JSON.stringify(await ask())
  }
  document.body.append(element)
}
button('Next', () => flab.request('flab/work.change', work, { revision: 1, next_step: 'Give in' }))
button('Bad date', () => flab.request('flab/work.change', work, { revision: 1, look_again: 'soon' }))
button('Close', () => flab.request('flab/work.close', work))
button('Start', () => flab.request('flab/run.start', work))
button('Show', async () => ({ shown: await flab.show(work) }))
document.body.append(said)
`,
  )
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Changer')
  const changer = tool(page, 'Changer')
  const button = (name: string) => changer.getByRole('button', { name, exact: true })
  const click = (name: string) => button(name).click()
  // A tool does two things in three seconds at most, so each step here takes its time.
  const does = async (name: string, answer: string) => {
    await page.waitForTimeout(3_100)
    await click(name)
    await expect(changer.locator('output')).toContainText(answer)
    await expect(dialog(page)).toHaveCount(0)
  }
  // Flab's own page was pressed a moment ago, and that press isn't for the tool.
  await page.waitForTimeout(6_500)
  await does('Bad date', 'Flab can’t read the date “soon”')
  expect((await workOf(bench))[0].revision).toBe(1)
  await does('Next', '{"result":"done"}')
  await expect(page.getByText('“Fix the rounding” was changed.')).toBeVisible()
  // The tool saw an older one.
  await bench.flab('change', id, '--next', 'Go on')
  await does('Next', '"result":"outdated"')
  expect((await workOf(bench))[0]).toMatchObject({ next_step: 'Go on', revision: 3 })
  await does('Close', '{"result":"done"}')
  expect((await workOf(bench))[0]).toMatchObject({
    state: 'closed',
    changed_by: { who: 'tool', claimed_name: 'local/changer' },
  })
  // A run starts only in Flab's own form.
  await page.waitForTimeout(3_100)
  await click('Start')
  await dialog(page).getByRole('button', { name: 'Close', exact: true }).click()
  await expect(changer.locator('output')).toHaveText('{"result":"declined"}')
  await click('Show')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')
  await expect(itemTitle(page)).toHaveText('Fix the rounding')
  await expect(item(page).locator('.label')).toHaveText('Closed')
})

test('the whole workspace with the keyboard alone', async ({ page, create }) => {
  const bench = await create()
  await add(bench, 'Fix the rounding')
  await add(bench, 'Answer the letter')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await expect(itemTitle(page)).toHaveText('Answer the letter')
  const tabTo = async (target: ReturnType<typeof row>) => {
    for (let n = 0; n < 60; n++) {
      if (await target.evaluate((element) => element === document.activeElement)) return
      await page.keyboard.press('Tab')
      // Between the page and a tool the focus takes a moment.
      await page.waitForTimeout(30)
    }
    throw new Error('Tab never got there')
  }
  const button = (name: string) => item(page).getByRole('button', { name, exact: true })
  await tabTo(row(page, 'Fix the rounding'))
  await page.keyboard.press('Enter')
  await expect(itemTitle(page)).toHaveText('Fix the rounding')
  await tabTo(button('Change'))
  await page.keyboard.press('Enter')
  await expect(item(page).getByLabel('What is to be done')).toBeFocused()
  await page.keyboard.press('Tab')
  await page.keyboard.type('Ask Kim')
  await page.keyboard.press('Enter')
  await expect(fact(page, 'Next step')).toHaveText('Ask Kim')
  await expect(button('Change')).toBeFocused()
  await tabTo(button('Close it'))
  await page.keyboard.press('Enter')
  await expect(item(page).locator('.label')).toHaveText('Closed')
  expect((await workOf(bench)).map(({ state }: { state: string }) => state).toSorted()).toEqual([
    'closed',
    'open',
  ])
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test.describe(`in ${theme}`, () => {
    const begin = async (page: Page, create: () => Promise<Bench>) => {
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const bench = await create()
      const id = await add(bench, 'Fix the rounding\n\nIt is one cent off.', '--product', 'shop')
      await bench.flab('change', id, '--next', 'Ask Kim', '--look-again', '2026-01-01')
      await bench.serve(undefined, [])
      await openWork(page, bench)
      await expect(itemTitle(page)).toHaveText('Fix the rounding')
      await history(page).locator('summary').click()
      return { list: await frameOf(page, 'Work items'), one: await frameOf(page, 'Work item') }
    }
    const checkOf = (least?: number) => async (target: Parameters<typeof expectReadable>[0]) => {
      await expectReadable(target)
      expect(await lowControls(target, least)).toEqual([])
      expect(await sticksOut(target)).toEqual(fits)
    }

    test('everything can be read', async ({ page, create }) => {
      const { list, one } = await begin(page, () => create({ products: ['shop', 'billing'] }))
      const check = checkOf(forMouse)
      for (const target of [page, list, one]) await check(target)
      await press(page, 'Change')
      await check(one)
    })

    test.describe('on a phone', () => {
      test.use({ hasTouch: true })

      test('everything can be read, and fits', async ({ page, create }) => {
        const { list, one } = await begin(page, () => create({ products: ['shop', 'billing'] }))
        const check = checkOf()
        const panel = (name: string) =>
          page
            .getByRole('group', { name: 'Panels' })
            .getByRole('button', { name, exact: true })
            .click()
        await resize(page, { width: 390, height: 844 })
        // The conversation has the whole screen until somebody leaves it.
        await slot(page, 'Conversation').getByRole('button', { name: 'All conversations' }).click()
        await panel('Work item')
        await expect(slot(page, 'Work item')).toBeVisible()
        await check(one)
        await press(page, 'Change')
        await check(one)
        await press(page, 'Don’t save')
        await check(one)
        await panel('Work items')
        await check(list)
        await command(page, 'New work item')
        await field(page).fill('Send the report tomorrow at 3')
        await expect(read(page)).toContainText('No date yet')
        await check(page)
        await field(page).fill('Send the report tomorrow at 15:00')
        await expect(read(page)).toContainText('Flab reads')
        await check(page)
      })
    })
  })
}
