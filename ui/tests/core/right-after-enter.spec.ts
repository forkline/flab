/** Where the person goes while the first message of a conversation is still on its way. */
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { choose, field, openList, openTalk, press, rowOf, strip, talk, wordsOf } from './talking.ts'

const first = 'Look at the cart'
const second = 'Sort the orders'

/** The first message waits until it is let go, and what is sent after it doesn't. */
async function hold(page: Page) {
  const { promise, resolve } = Promise.withResolvers<boolean>()
  let count = 0
  await page.route(/\/api\/conversations$/, async (route) => {
    if (route.request().method() !== 'POST' || count++ > 0) return route.fallback()
    if (await promise) return route.continue()
    await route.fulfill({ status: 400, json: { error: 'The engine is out of paper.' } })
  })
  return { goes: () => resolve(true), fails: () => resolve(false) }
}

async function begin(page: Page, bench: Bench) {
  // With one there is a list.
  await bench.talk('Old one')
  await bench.serve()
  await openTalk(page, bench)
  await openList(page)
  const sent = await hold(page)
  await field(page).fill(first)
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(talk(page).locator('article.sending')).toContainText(first)
  return sent
}

const newOne = (page: Page) => page.getByRole('button', { name: 'New', exact: true }).click()
const isNew = (page: Page) => expect(field(page)).toHaveAttribute('aria-label', 'First message')
const mine = (page: Page) => wordsOf(talk(page).getByRole('article', { name: /^You, / }))
const notSent = (page: Page) => strip(page).getByRole('alert').filter({ hasText: 'wasn’t sent' })

test('the next task after “New conversation” is another conversation', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Sorted.' }], [{ say: 'Looked.' }]] })
  const sent = await begin(page, bench)
  await newOne(page)
  await expect(field(page)).toBeFocused()
  await expect(talk(page).locator('article.sending')).toHaveCount(0)
  await page.keyboard.type(second)
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveAttribute('aria-label', 'Message')
  await expect(mine(page)).toHaveText([second])
  sent.goes()
  await expect(rowOf(page, first)).toBeVisible()
  await expect(mine(page)).toHaveText([second])
  await expect(field(page)).toBeFocused()
  await choose(page, first)
  await expect(mine(page)).toHaveText([first])
})

test('what is typed in the new one stays there when the one before arrives', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Looked.' }]] })
  const sent = await begin(page, bench)
  await newOne(page)
  await page.keyboard.type('Sort the')
  sent.goes()
  await expect(rowOf(page, first)).toBeVisible()
  await page.keyboard.type(' orders')
  await isNew(page)
  await expect(field(page)).toHaveValue(second)
  await choose(page, first)
  await expect(mine(page)).toHaveText([first])
  await expect(field(page)).toHaveValue('')
  await newOne(page)
  await expect(field(page)).toHaveValue(second)
})

test('one that fails says so above the new one, and comes into the field with a press', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Looked.' }]] })
  const sent = await begin(page, bench)
  await newOne(page)
  await page.keyboard.type(second)
  sent.fails()
  await expect(notSent(page)).toContainText(`“${first}” wasn’t sent. The engine is out of paper.`)
  await expect(field(page)).toHaveValue(second)
  await page.reload()
  await expect(notSent(page)).toContainText('out of paper')
  await expect(field(page)).toHaveValue(second)
  await field(page).fill('')
  await press(page, 'Put it in the field').click()
  await expect(field(page)).toHaveValue(first)
  await expect(field(page)).toBeFocused()
  await expect(notSent(page)).toHaveCount(0)
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await press(page, 'Send').click()
  await expect(mine(page)).toHaveText([first])
})

test('a row pressed meanwhile stays open, and one that fails says where its words are', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Looked.' }]] })
  const sent = await begin(page, bench)
  await choose(page, 'Old one')
  await expect(field(page)).toHaveAttribute('aria-label', 'Message')
  await field(page).pressSequentially('And this')
  sent.fails()
  const said = page.getByRole('status').filter({ hasText: `“${first}” wasn’t sent.` })
  await expect(said).toBeVisible()
  await expect(field(page)).toHaveValue('And this')
  await expect(field(page)).toBeFocused()
  await said.getByRole('button', { name: 'Show it' }).click()
  await press(page, 'Put it in the field').click()
  await expect(field(page)).toHaveValue(first)
})

test('a second message that was sent before “New conversation” goes with the first', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Looked.' }], [{ say: 'Sorted.' }]] })
  const sent = await begin(page, bench)
  await page.keyboard.type('And the orders')
  await page.keyboard.press('Enter')
  await newOne(page)
  await expect(field(page)).toHaveValue('')
  await page.keyboard.type(second)
  sent.goes()
  await choose(page, first)
  await expect(mine(page)).toHaveText([first, 'And the orders'])
  await newOne(page)
  await expect(field(page)).toHaveValue(second)
})

test('another workspace keeps the person and what is typed there', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Looked.' }]] })
  bench.write(
    'flab/workspaces/second.yaml',
    'title: Second\nlayout:\n  columns:\n    - panels:\n        - { id: talk, tool: flab/conversation }\n',
  )
  const sent = await begin(page, bench)
  await command(page, 'Go to Second')
  await field(page).click()
  await page.keyboard.type(second)
  // No keyboard in the field, and still in sight.
  await field(page).blur()
  sent.fails()
  await expect(notSent(page)).toContainText(first)
  await isNew(page)
  await expect(field(page)).toHaveValue(second)
  await expect(page).toHaveURL(/second/)
})
