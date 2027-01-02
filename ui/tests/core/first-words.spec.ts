/** What a person writes while the first message of a new conversation is still on its way. */
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { expect, test } from './base.ts'
import {
  choice,
  choose,
  choosePlace,
  click,
  field,
  openTalk,
  press,
  rowOf,
  status,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'
import { add, choose as chooseItem, openWork } from './work.ts'

const first = 'Why is it wrong?'
const answer = [{ say: 'So once.' }]

/** Holds the first message until it is let go, or refused. */
async function hold(page: Page) {
  const { promise, resolve } = Promise.withResolvers<'arrive' | 'refuse'>()
  await page.route(/\/api\/conversations$/, async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    if ((await promise) === 'arrive') return route.continue()
    await route.fulfill({ status: 409, json: { error: 'not now' } })
  })
  return resolve
}

/** With the keyboard, which stays in the field then. */
async function sendWithEnter(page: Page) {
  await field(page).fill(first)
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(talk(page).locator('article.sending')).toContainText(first)
  await expect(field(page)).toHaveValue('')
}

const drafts = (page: Page) =>
  page.evaluate(() =>
    Object.entries(localStorage)
      .filter(([name]) => name.startsWith('draft '))
      .map(([name, value]) => [name, JSON.parse(value).text]),
  )

const cursor = (page: Page) =>
  field(page).evaluate((one: HTMLTextAreaElement) => [one.selectionStart, one.selectionEnd])

/** A tab on a new conversation that has all it chooses from. */
const settled = (page: Page) =>
  expect(press(page, 'Where it works: In a private copy')).toBeVisible()

const made = (page: Page) => expect(field(page)).toHaveAttribute('aria-label', 'Message')

test('it is in the field of the conversation that the message made, where it was', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await sendWithEnter(page)
  await page.keyboard.type('And why')
  for (let n = 0; n < 3; n++) await page.keyboard.press('ArrowLeft')
  const words = 'And why'
  const at = words.length - 3
  letGo('arrive')
  await made(page)
  await expect(field(page)).toHaveValue(words)
  await expect(field(page)).toBeFocused()
  expect(await cursor(page)).toEqual([at, at])
  await page.keyboard.type('!')
  await expect(field(page)).toHaveValue(`${words.slice(0, at)}!${words.slice(at)}`)
  await expect(wordsOf(talk(page).getByRole('article', { name: /^You, / }))).toHaveText(first)

  await command(page, 'New conversation')
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue('')
  expect((await drafts(page)).map(([name]) => name)).not.toContain('draft new')
})

test('it stays for the new one if the message is refused', async ({ page, create }) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await sendWithEnter(page)
  await page.keyboard.type('And why')
  letGo('refuse')
  await expect(strip(page).getByRole('alert')).toContainText(/not now/i)
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue(`${first}\n\nAnd why`)
  await expect(field(page)).toBeFocused()
  expect(await drafts(page)).toEqual([['draft new', `${first}\n\nAnd why`]])
})

test('it waits there for somebody who went to another conversation', async ({ page, create }) => {
  const bench = await create({ talk: [answer] })
  const old = await bench.talk('Old one')
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await sendWithEnter(page)
  await page.keyboard.type('And why')
  await choose(page, 'Old one')
  await made(page)
  // Where the person is now, on something else than the field.
  const engine = choice(page)
  await engine.focus()
  letGo('arrive')
  await expect
    .poll(async () => (await drafts(page)).map(([name]) => name))
    .not.toContain('draft new')
  const [[name, text] = []] = await drafts(page)
  expect(name).not.toBe(`draft ${old}`)
  expect(text).toBe('And why')
  await expect(field(page)).toHaveValue('')
  await expect(engine).toBeFocused()

  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('')
  await choose(page, first)
  await expect(field(page)).toHaveValue('And why')
})

test('a field follows another tab that chose another place before it wrote', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  const other = await context.newPage()
  await openTalk(other, bench)
  await settled(page)
  await settled(other)
  await field(other).blur()
  await field(page).fill(first)
  await expect(field(page)).toBeFocused()
  await expect(field(other)).toHaveValue(first)
  await choosePlace(other, /^In my own folder/)
  await field(page).blur()
  await field(other).fill('Something else')
  await expect(field(page)).toHaveValue('Something else')
})

test('what another tab writes meanwhile stays in its new one', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  const other = await context.newPage()
  await openTalk(other, bench)
  await settled(page)
  await settled(other)
  // Only the tab in front has the keyboard in a field.
  await field(other).blur()
  const letGo = await hold(page)
  await field(page).fill(first)
  await click(page, 'Send')
  await expect(talk(page).locator('article.sending')).toContainText(first)
  // Only the tab in front has the keyboard in a field.
  await field(page).blur()
  await expect(field(other)).toHaveValue(first)
  await field(other).fill('Something else')
  await expect(field(page)).toHaveValue('Something else')
  letGo('arrive')
  await made(page)
  await expect(field(page)).toHaveValue('')
  await expect(field(other)).toHaveValue('Something else')
  expect(await drafts(page)).toEqual([['draft new', 'Something else']])
})

test('what was written here leaves the new one of another tab too', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [answer, answer] })
  await bench.serve()
  await openTalk(page, bench)
  const other = await context.newPage()
  await openTalk(other, bench)
  await settled(page)
  await settled(other)
  await field(other).blur()
  const letGo = await hold(page)
  await sendWithEnter(page)
  await page.keyboard.type('And why')
  await expect(field(other)).toHaveValue('And why')
  letGo('arrive')
  await made(page)
  await expect(field(page)).toHaveValue('And why')
  await expect(field(other)).toHaveValue('')
  // Nothing of it is in the way of the next one.
  await write(other, 'Next')
  await expect(status(other)).toContainText('It’s your turn.')
})

test('what “Work on this” puts there meanwhile stays in the new one, and so do the words', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  bench.write('flab/products/shop/notes/money.md', 'Amounts are in cents.\n')
  bench.commit('flab')
  const goal = await add(bench, 'Move billing')
  await bench.serve()
  await openWork(page, bench)
  // With a part below it, it is a goal, and goes along.
  await page.evaluate(async (above) => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const body = JSON.stringify({ text: 'Change the schema', product: 'shop', part_of: above })
    const answer = await fetch('/api/work', { method: 'POST', headers, body })
    if (!answer.ok) throw new Error(await answer.text())
  }, goal)
  await chooseItem(page, /^Move billing/)
  await command(page, 'New conversation')
  await expect(strip(page)).toContainText('1 card goes along.')
  const letGo = await hold(page)
  await sendWithEnter(page)
  await command(page, 'New conversation on “Move billing”')
  // Its goal, and the notes anew for the work on it.
  await expect(strip(page)).toContainText('2 cards go along.')
  await field(page).press('End')
  await page.keyboard.type('And why')
  letGo('arrive')
  await expect(rowOf(page, first)).toBeVisible()
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue('And why')
  await expect(strip(page)).toContainText('2 cards go along.')
})

const second = `title: Second
layout:
  columns:
    - panels:
        - { id: talk, tool: flab/conversation }
`

test('somebody who writes another new one elsewhere keeps it under their fingers', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  bench.write('flab/workspaces/second.yaml', second)
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await sendWithEnter(page)
  await command(page, 'Go to Second')
  await expect(field(page)).toHaveValue('')
  await field(page).click()
  await field(page).press('End')
  await page.keyboard.type('And why')
  letGo('arrive')
  // Where it was sent from shows the made conversation now, out of sight.
  const there = page.getByRole('textbox', { name: 'Message', exact: true, includeHidden: true })
  await expect(there).toHaveValue('')
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue('And why')
  await expect(field(page)).toBeFocused()
})

for (const [where, control] of [
  ['“Send”', (page: Page) => press(page, 'Send')],
  ['a choice', (page: Page) => press(page, 'Where it works: In a private copy')],
] as const) {
  test(`and so does somebody whose keyboard is on ${where} there`, async ({ page, create }) => {
    const bench = await create({ talk: [answer] })
    bench.write('flab/workspaces/second.yaml', second)
    await bench.serve()
    await openTalk(page, bench)
    const letGo = await hold(page)
    await sendWithEnter(page)
    await command(page, 'Go to Second')
    await expect(field(page)).toHaveValue('')
    await field(page).press('End')
    await page.keyboard.type('And why')
    await control(page).focus()
    await expect(control(page)).toBeFocused()
    letGo('arrive')
    const there = page.getByRole('textbox', { name: 'Message', exact: true, includeHidden: true })
    await expect(there).toHaveValue('')
    await expect(field(page)).toHaveValue('And why')
    await expect(control(page)).toBeFocused()
  })
}

test('what Flab wrote is sent, and what the person wrote since is only theirs', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  // Flab makes the conversation, and the page hears of it late. The list has it by then.
  const { promise, resolve: arrive } = Promise.withResolvers<void>()
  await page.route(/\/api\/conversations$/, async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    const response = await route.fetch()
    await promise
    await route.fulfill({ response })
  })
  await click(page, 'Look at shop with me')
  await expect(strip(page)).toContainText('From Flab')
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('')
  await page.keyboard.type('And this')
  await choose(page, /A look at shop/)
  await made(page)
  await expect(field(page)).toHaveValue('')
  await field(page).fill('Mine')
  arrive()
  await expect(field(page)).toHaveValue('And this\n\nMine')
  await expect(strip(page)).not.toContainText('From Flab')
})

test('it says again that Flab wrote it, if it comes back', async ({ page, create }) => {
  const bench = await create({ talk: [answer] })
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await click(page, 'Look at shop with me')
  await expect(strip(page)).toContainText('From Flab')
  const words = await field(page).inputValue()
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('')
  await page.keyboard.type('And this')
  letGo('refuse')
  await expect(field(page)).toHaveValue(`${words.trim()}\n\nAnd this`)
  await expect(strip(page)).toContainText('From Flab')
})
