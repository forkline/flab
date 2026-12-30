/** What a person writes while the first message of a new conversation is still on its way. */
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { expect, test } from './base.ts'
import { choose, click, field, openTalk, press, status, strip, talk, write } from './talking.ts'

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
  await expect(strip(page).getByText('Sending…')).toBeVisible()
}

const drafts = (page: Page) =>
  page.evaluate(() =>
    Object.entries(localStorage)
      .filter(([name]) => name.startsWith('draft '))
      .map(([name, value]) => [name, JSON.parse(value).text]),
  )

const cursor = (page: Page) =>
  field(page).evaluate((one: HTMLTextAreaElement) => [one.selectionStart, one.selectionEnd])

/**
 * A tab on a new conversation that has all it chooses from. What arrives later gives the words
 * another key, and both tabs of a test count as the one in front.
 */
const settled = (page: Page) =>
  expect(strip(page).getByRole('radio', { name: 'A private copy' })).toBeChecked()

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
  await page.keyboard.type(' And why')
  for (let n = 0; n < 3; n++) await page.keyboard.press('ArrowLeft')
  const words = `${first} And why`
  const at = words.length - 3
  letGo('arrive')
  await made(page)
  await expect(field(page)).toHaveValue(words)
  await expect(field(page)).toBeFocused()
  expect(await cursor(page)).toEqual([at, at])
  await page.keyboard.type('!')
  await expect(field(page)).toHaveValue(`${words.slice(0, at)}!${words.slice(at)}`)
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveText(first)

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
  await page.keyboard.type(' And why')
  letGo('refuse')
  await expect(strip(page).getByRole('alert')).toContainText(/not now/i)
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue(`${first} And why`)
  await expect(field(page)).toBeFocused()
  expect(await drafts(page)).toEqual([['draft new', `${first} And why`]])
})

test('it waits there for somebody who went to another conversation', async ({ page, create }) => {
  const bench = await create({ talk: [answer] })
  const old = await bench.talk('Old one')
  await bench.serve()
  await openTalk(page, bench)
  const letGo = await hold(page)
  await sendWithEnter(page)
  await page.keyboard.type(' And why')
  await choose(page, 'Old one')
  await made(page)
  // Where the person is now, on something else than the field.
  const about = press(page, 'Place and permissions')
  await about.focus()
  letGo('arrive')
  await expect
    .poll(async () => (await drafts(page)).map(([name]) => name))
    .not.toContain('draft new')
  const [[name, text] = []] = await drafts(page)
  expect(name).not.toBe(`draft ${old}`)
  expect(text).toBe(`${first} And why`)
  await expect(field(page)).toHaveValue('')
  await expect(about).toBeFocused()

  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('')
  await choose(page, first)
  await expect(field(page)).toHaveValue(`${first} And why`)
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
  await expect(strip(page).getByText('Sending…')).toBeVisible()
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
  await page.keyboard.type(' And why')
  await expect(field(other)).toHaveValue(`${first} And why`)
  letGo('arrive')
  await made(page)
  await expect(field(page)).toHaveValue(`${first} And why`)
  await expect(field(other)).toHaveValue('')
  // Nothing of it is in the way of the next one.
  await write(other, 'Next')
  await expect(status(other)).toContainText('It’s your turn.')
})
