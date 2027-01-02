/** How it feels under the hands: where the keyboard is, and that no press is lost. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import {
  asks,
  choice,
  choose,
  ended,
  field,
  letItAsk,
  menu,
  openChoice,
  openList,
  openTalk,
  press,
  rowOf,
  strip,
  talk,
  talks,
  write,
} from './talking.ts'

/** Two that are there, and the list beside them. */
async function two(page: Page, bench: Bench) {
  await bench.serve()
  await talks(bench, [
    ['Sort the orders', [{ say: 'Sorted.' }], 'ready'],
    ['Test the cart', [{ say: 'Tested.' }], 'ready'],
  ])
  await openTalk(page, bench)
  await openList(page)
}
/** What goes there waits until it is let go, and then goes on or is lost. */
async function hold(page: Page, address: RegExp) {
  const { promise, resolve } = Promise.withResolvers<boolean>()
  await page.route(address, async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    if (await promise) return route.continue()
    await route.fulfill({ status: 400, json: { error: 'The engine is out of paper.' } })
  })
  return { goes: () => resolve(true), fails: () => resolve(false) }
}
const messages = /\/api\/conversations(\/[^/]+\/messages)?$/
/** The message on its way, which nobody takes for one that Flab has. */
const pale = (page: Page) => talk(page).locator('article.sending')
/** With Enter, as soon as the line below the field doesn't say any more that it has to wait. */
async function sendFirst(page: Page, words: string) {
  await expect(strip(page)).not.toContainText('Flab is loading')
  await field(page).fill(words)
  await page.keyboard.press('Enter')
}
const nowhere = (page: Page) =>
  page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())

test('the keyboard is in the field after a list, a dialog and a conversation that one chose', async ({
  page,
  create,
}) => {
  await two(page, await create({ talk: [[{ say: 'Hello.' }]] }))
  await choose(page, 'Sort the orders')
  await expect(field(page)).toBeFocused()

  // With keys too.
  await rowOf(page, 'Test the cart').focus()
  await expect(async () => {
    await page.keyboard.press('Enter')
    await expect(field(page)).toBeFocused({ timeout: 700 })
  }).toPass()
  await expect(talk(page).getByRole('article', { name: /^Answer/ })).toContainText('Tested.')

  await openChoice(page)
  await page.keyboard.press('Escape')
  await expect(menu(page)).toBeHidden()
  await expect(field(page)).toBeFocused()

  const title = slot(page, 'Conversation')
  await title.getByRole('button', { name: /^More about/ }).click()
  await page.getByRole('button', { name: 'About this conversation', exact: true }).click()
  await expect(page.getByRole('dialog', { name: /conversation/i })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(field(page)).toBeFocused()
})

test('a letter that nothing takes goes into the field', async ({ page, create }) => {
  await two(page, await create({ talk: [[{ say: 'Hello.' }]] }))
  await choose(page, 'Sort the orders')
  await nowhere(page)
  await page.keyboard.type('Now by date')
  await expect(field(page)).toHaveValue('Now by date')
  await expect(field(page)).toBeFocused()
  await field(page).fill('')

  // On a button too, which uses only Enter and the space.
  await choice(page).focus()
  await page.keyboard.press('Control+b')
  await page.keyboard.press('ArrowDown')
  await expect(field(page)).not.toBeFocused()
  await choice(page).focus()
  await page.keyboard.press('x')
  await expect(field(page)).toHaveValue('x')
  await field(page).fill('')

  // What takes letters keeps them.
  await openChoice(page)
  await page.keyboard.type('o')
  await expect(field(page)).toHaveValue('')
  await page.keyboard.press('Escape')
})

test('no letter comes from a tool, and none while something is asked', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('cargo test'), { say: 'Fine.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Try it')
  await expect(
    strip(page)
      .getByRole('button', { name: /^Allow/ })
      .first(),
  ).toBeVisible()
  await nowhere(page)
  await page.keyboard.type('no')
  await expect(field(page)).toHaveValue('')

  // Opened again, the keyboard is at what it asks.
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
  await openList(page)
  await choose(page, 'Try it')
  await expect(strip(page).getByRole('heading').first()).toBeFocused()
})

test('keys that were meant for the tool stay out of the field', async ({ page, create }) => {
  await two(page, await create({ talk: [[{ say: 'Hello.' }]] }))
  await choose(page, 'Sort the orders')
  // What was pressed there has the keyboard, and not mere text.
  await talk(page).getByRole('button', { name: 'Copy' }).first().click()
  await page.keyboard.type('ab')
  await expect(field(page)).toHaveValue('')
  // A press beside it is a person on Flab's own page.
  await rowOf(page, 'Test the cart').click()
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('cd')
  await expect(field(page)).toHaveValue('cd')
})

test('after a press on the text of the conversation, the next letter is in the field', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await two(page, bench)
  await choose(page, 'Sort the orders')
  const text = talk(page).getByText('Sorted.')
  await text.click()
  await expect(field(page)).toBeFocused()

  // What was selected is for copying, also after the first press of two.
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'])
  const selected = () => text.evaluate(() => String(getSelection()).trim())
  const box = await text.boundingBox()
  if (!box) throw new Error('The answer is not there.')
  const middle = box.y + box.height / 2
  // As a hand does it, with a moment between the two. Without one the browser itself may select nothing.
  await page.mouse.click(box.x + 10, middle)
  await page.waitForTimeout(120)
  await page.mouse.down({ clickCount: 2 })
  await page.mouse.up({ clickCount: 2 })
  await expect.poll(selected).toBe('Sorted')
  // Longer than Flab waits for a second press.
  await page.waitForTimeout(600)
  await expect(field(page)).not.toBeFocused()
  await page.keyboard.press('Control+c')
  await expect
    .poll(() => page.evaluate(() => navigator.clipboard.readText()))
    .toMatch(/^Sorted\s*$/)
  await page.mouse.click(box.x + box.width - 20, middle)
  await expect(field(page)).toBeFocused()
  await page.mouse.move(box.x + 1, middle)
  await page.mouse.down()
  await page.mouse.move(box.x + 30, middle, { steps: 4 })
  await page.mouse.up()
  await expect.poll(selected).not.toBe('')
  await page.waitForTimeout(600)
  await expect(field(page)).not.toBeFocused()
  await page.keyboard.type('x')
  await expect(field(page)).toHaveValue('')

  // Enter counts at once too, as after a press in the field. Last, because the answer moves the text.
  await page.mouse.click(box.x + box.width - 20, middle)
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('ab')
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveValue('')
  await expect(talk(page).getByText('ab', { exact: true })).toBeVisible()
  await ended(bench, 1)
})

test('after finding in the conversation, the next letter is in the field', async ({
  page,
  create,
}) => {
  await two(page, await create({ talk: [[{ say: 'Hello.' }]] }))
  await choose(page, 'Sort the orders')
  const words = talk(page).getByRole('textbox', { name: 'Find in this conversation' })
  const find = async () => {
    await page.keyboard.press('Control+f')
    await expect(words).toBeFocused()
    await words.fill('sorted')
  }
  await find()
  await page.keyboard.press('Escape')
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('ab')
  await expect(field(page)).toHaveValue('ab')
  await find()
  await talk(page).getByRole('button', { name: 'Close' }).click()
  await expect(field(page)).toBeFocused()
  await expect(field(page)).toHaveValue('ab')
})

test('after "Stop" one goes on writing', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ say: 'I begin.' }, Bench.until('over')], [{ say: 'Yes.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Begin')
  await expect(talk(page).getByText('I begin.')).toBeVisible()
  await nowhere(page)
  await expect(async () => {
    await press(page, 'Stop').click({ timeout: 700 })
    await expect(field(page)).toBeFocused({ timeout: 700 })
  }).toPass()
  await expect(press(page, 'Go on')).toBeVisible()
  await expect(async () => {
    await press(page, 'Go on').click({ timeout: 700 })
    await expect(field(page)).toBeFocused({ timeout: 700 })
    await expect(press(page, 'Go on')).toBeHidden({ timeout: 700 })
  }).toPass()
  await ended(bench, 2)
})

test('on a screen for fingers no keys open by themselves', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await bench.serve()
  await talks(bench, [['Sort the orders', [{ say: 'Sorted.' }], 'ready']])
  await openTalk(page, bench)
  await nowhere(page)
  await resize(page, { width: 390, height: 844 })
  await choose(page, 'Sort the orders')
  await expect(talk(page).getByText('Sorted.')).toBeVisible()
  await expect(field(page)).not.toBeFocused()
})

test('a row opens with a press, also if the rows move before it ends', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await two(page, bench)
  const row = rowOf(page, 'Sort the orders')
  await row.hover()
  await page.mouse.down()
  // Something else moves the rows, such as an answer in another tab.
  await talks(bench, [['A newer one', [{ say: 'Newer.' }], 'ready']])
  await expect(rowOf(page, 'A newer one')).toBeVisible()
  await page.mouse.up()
  await expect(row).toHaveAttribute('aria-current', 'true')
  await expect(field(page)).toBeFocused()

  // A hand that goes away from it presses nothing.
  await rowOf(page, 'Test the cart').hover()
  await page.mouse.down()
  await page.mouse.move(400, 500)
  await page.mouse.up()
  await expect(row).toHaveAttribute('aria-current', 'true')
})

test('what one wrote goes with Enter at once, and right after “New” too', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }], [{ say: 'Again.' }]] })
  await two(page, bench)
  for (const words of ['First of all', 'Then this', 'And that']) {
    await command(page, 'New conversation')
    await expect(field(page)).toBeFocused()
    await expect(strip(page)).not.toContainText('Flab is loading')
    await page.evaluate((text) => document.execCommand('insertText', false, text), words)
    await page.keyboard.press('Enter')
    await expect(rowOf(page, words)).toBeVisible()
  }
  const all = (await bench.flab('conversations')).conversations
  expect(all).toHaveLength(5)
})

test('Enter waits if a question has just begun to take the words', async ({ page, create }) => {
  const bench = await create({
    talk: [
      [{ say: 'I begin.' }, Bench.until('asks'), asks('cargo test'), { say: 'Fine.' }],
      [{ say: 'The docs then.' }],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Try it')
  await expect(talk(page).getByText('I begin.')).toBeVisible()
  await field(page).focus()
  // In the same moment in which it is there, as somebody who was about to write does.
  const sent = page.evaluate(async () => {
    const field = document.querySelector<HTMLTextAreaElement>('textarea[data-draft]')
    while (!field?.closest('.strip')?.textContent?.includes('cargo test'))
      await new Promise((next) => requestAnimationFrame(next))
    field.focus()
    document.execCommand('insertText', false, 'also the docs')
    field.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }),
    )
  })
  bench.let('asks')
  await sent
  await page.waitForTimeout(300)
  await expect(field(page)).toHaveValue('also the docs')
  await expect(strip(page)).toContainText('cargo test')
  await expect(strip(page)).toContainText('A question came just now, and takes these words')
  // Seen and meant, it is the answer.
  await page.waitForTimeout(600)
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveValue('')
  await expect(talk(page).getByText('also the docs')).toBeVisible()
})

test('a message is there before Flab answers, pale until it has it', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }], [{ say: 'Again.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const first = await hold(page, messages)
  await sendFirst(page, 'Look at the cart')
  await expect(pale(page)).toContainText('Look at the cart')
  await expect(pale(page).getByText('Sending…', { exact: true })).toBeVisible()
  await expect(field(page)).toHaveValue('')
  const top = async () => (await field(page).boundingBox())?.y ?? 0
  // It goes there in 150 ms, and then it stays.
  await page.waitForTimeout(400)
  const at = await top()
  first.goes()
  await expect(talk(page).getByText('Hello.')).toBeVisible()
  await expect(pale(page)).toHaveCount(0)
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveCount(1)
  expect(await top()).toBe(at)
  await expect(field(page)).toBeFocused()
  await ended(bench, 1)

  // The next one goes as soon as the one before it is there, and what one writes meanwhile stays.
  await page.unrouteAll()
  const second = await hold(page, messages)
  await page.keyboard.type('And the orders')
  await page.keyboard.press('Enter')
  await expect(pale(page)).toContainText('And the orders')
  await page.keyboard.type('Half a th')
  await expect(field(page)).toHaveValue('Half a th')
  second.goes()
  await expect(talk(page).getByText('Again.')).toBeVisible()
  await expect(pale(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('Half a th')
})

test('Enter on the next one, while the first is on its way, counts too', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }], [{ say: 'Again.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const sent = await hold(page, messages)
  await sendFirst(page, 'Look at the cart')
  await expect(pale(page)).toBeVisible()
  await page.keyboard.type('And the orders')
  await page.keyboard.press('Enter')
  await expect(strip(page)).toContainText('It goes as soon as Flab has the one before it.')
  await expect(field(page)).toHaveValue('And the orders')
  sent.goes()
  await expect(talk(page).getByText('Again.')).toBeVisible()
  await expect(field(page)).toHaveValue('')
  const all = (await bench.flab('conversations')).conversations
  expect(all).toHaveLength(1)
})

test('a message that fails is in the field again, and nowhere else', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const sent = await hold(page, messages)
  await sendFirst(page, 'Look at the cart')
  await expect(pale(page)).toBeVisible()
  await page.keyboard.type('And the orders')
  sent.fails()
  await expect(field(page)).toHaveValue('Look at the cart\n\nAnd the orders')
  await expect(strip(page).getByRole('alert')).toContainText('out of paper')
  await expect(pale(page)).toHaveCount(0)
  await page.reload()
  await expect(field(page)).toHaveValue('Look at the cart\n\nAnd the orders')
})

test('a message on its way is in the field again after a reload', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await hold(page, messages)
  await sendFirst(page, 'Look at the cart')
  await expect(pale(page)).toBeVisible()
  await page.reload()
  await expect(field(page)).toHaveValue('Look at the cart')
  await expect(pale(page)).toHaveCount(0)
})
