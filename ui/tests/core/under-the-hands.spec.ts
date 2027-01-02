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
  await talk(page).getByText('Sorted.').click()
  await page.keyboard.type('ab')
  await expect(field(page)).toHaveValue('')
  // A press beside it is a person on Flab's own page.
  await rowOf(page, 'Test the cart').click()
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('cd')
  await expect(field(page)).toHaveValue('cd')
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
