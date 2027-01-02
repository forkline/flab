/** One conversation after the other, in Flab's own Queue. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asks, field, press, strip, type Talks, talk, talks } from './talking.ts'

const edge = (page: Page) => slot(page, 'Queue')
const titles = (page: Page, name: string) =>
  edge(page).getByRole('list', { name, exact: true }).locator('strong')
const rowIn = (page: Page, title: string) => edge(page).getByRole('button', { name: title })
/** Which one is in the middle. */
const heading = (page: Page, name: string) =>
  slot(page, 'Conversation').getByRole('heading', { name, exact: true })

/** A press right after something new came counts for nothing. */
const settled = (page: Page) => page.waitForTimeout(700)

const say = (text: string): Step[] => [{ say: text }]
const five: Talks = [
  ['Round the totals', say('They are rounded.'), 'ready'],
  ['Name the menu', say('Call it Season.'), 'ready'],
  ['Sort the index', say('It is sorted.'), 'ready'],
  ['Read the letter', say('It is friendly.'), 'ready'],
  ['Fix the login', [asks('make'), 'answered'], 'asking'],
]

/** Whatever they get after the first turn keeps them at work. */
const after: Step[][] = Array.from({ length: 9 }, () => ['until_cancelled'])

async function begin(page: Page, bench: Bench, all: Talks) {
  const ids = await talks(bench, all, undefined, after)
  await bench.serve()
  await bench.open(page)
  await command(page, 'Go to Queue')
  return ids
}

test('five are gone through with the keyboard alone, and a screen reader hears which and why', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begin(page, bench, five)
  await expect(titles(page, 'Needs you')).toHaveText([
    'Fix the login',
    'Round the totals',
    'Name the menu',
    'Sort the index',
    'Read the letter',
  ])
  await expect(page.getByText('5 need you', { exact: true })).toBeVisible()

  const login = heading(page, 'Fix the login')
  await expect(login).toBeFocused()
  await expect(login).toHaveAccessibleDescription('It asks and can’t go on')
  await expect(rowIn(page, 'Fix the login')).toHaveAttribute('aria-current', 'true')
  await settled(page)
  // To its question, and with the next key to the answer.
  await page.keyboard.press('Enter')
  await expect(strip(page).getByRole('heading', { name: /run this command/ })).toBeFocused()
  const allow = press(page, 'Allow once')
  await expect(allow).not.toHaveAttribute('aria-disabled', 'true')
  await allow.focus()
  await page.keyboard.press('Enter')
  // Nothing else is asked, so the next one comes by itself.
  const totals = heading(page, 'Round the totals')
  await expect(totals).toBeFocused()
  await expect(totals).toHaveAccessibleDescription('It came back')
  await expect(talk(page).getByText('They are rounded.')).toBeVisible()

  await settled(page)
  await page.keyboard.press('Enter')
  await expect(field(page)).toBeFocused()
  await settled(page)
  await page.keyboard.type('Also the tax')
  await page.keyboard.press('Enter')
  await expect(heading(page, 'Name the menu')).toBeFocused()
  await expect(titles(page, 'At work')).toContainText(['Round the totals'])

  await settled(page)
  await page.keyboard.press('j')
  await expect(heading(page, 'Sort the index')).toBeFocused()
  await settled(page)
  await page.keyboard.press('k')
  await expect(heading(page, 'Name the menu')).toBeFocused()
  await settled(page)
  await page.keyboard.press('d')
  // Back where they were.
  await expect(heading(page, 'Sort the index')).toBeFocused()
  await settled(page)
  await page.keyboard.press('d')
  await expect(heading(page, 'Read the letter')).toBeFocused()
  await settled(page)
  await page.keyboard.press('d')
  // Its command has run since, so it waits again, behind those that waited longer.
  await expect(login).toBeFocused()
  await expect(login).toHaveAccessibleDescription('It came back')
  await settled(page)
  await page.keyboard.press('d')
  await expect(edge(page).getByText('Nothing right now.')).toBeVisible()
  await expect(strip(page).getByText(/^Nothing needs you\./)).toBeVisible()
  await expect(field(page)).toHaveAccessibleName('First message')
  // What was done is done in every list.
  const all = (await bench.flab('conversations')).conversations
  expect(all).toHaveLength(5)
  await page.reload()
  await expect(edge(page).getByText('Nothing right now.')).toBeVisible()
})

test('nothing changes in the middle while you write, whatever comes', async ({ page, create }) => {
  const bench = await create()
  await begin(page, bench, five.slice(0, 2))
  await expect(heading(page, 'Round the totals')).toBeFocused()
  await settled(page)
  await field(page).click()
  const before = await strip(page).boundingBox()
  await page.keyboard.type('Also ', { delay: 30 })
  const more = talks(bench, [five[4] as Talks[number]])
  const words = 'for every line of the bill, and say which ones were wrong'
  for (const letter of words) await page.keyboard.type(letter, { delay: 60 })
  await more
  await expect(titles(page, 'Needs you')).toHaveText([
    'Fix the login',
    'Round the totals',
    'Name the menu',
  ])
  await expect(edge(page).getByText('“Fix the login”: It asks and can’t go on.')).toBeAttached()
  await page.keyboard.type('!')
  await expect(field(page)).toBeFocused()
  await expect(field(page)).toHaveValue(`Also ${words}!`)
  await expect(heading(page, 'Round the totals')).toBeVisible()
  expect(await strip(page).boundingBox()).toEqual(before)
  await expect(strip(page).getByText('Then: Fix the login.')).toBeVisible()
})

test('what you type on after Enter arrives nowhere, and no press counts in the first moment', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begin(page, bench, five.slice(0, 4))
  await expect(heading(page, 'Round the totals')).toBeFocused()
  await settled(page)
  await field(page).click()
  await page.keyboard.type('Also the tax')
  await expect(press(page, 'Send and go on')).toBeVisible()
  await page.keyboard.press('Enter')
  // Each of the keys of the queue is among them.
  await page.keyboard.type('jdk and dad jokes', { delay: 90 })
  await expect(heading(page, 'Name the menu')).toBeFocused()
  await expect(titles(page, 'Needs you')).toHaveText([
    'Name the menu',
    'Sort the index',
    'Read the letter',
  ])
  await expect(field(page)).toHaveValue('')
  await settled(page)
  await rowIn(page, 'Round the totals').click()
  await expect(field(page)).toHaveValue('')

  // Back from there. The second click of a double click lands on what came.
  await settled(page)
  await press(page, /^Next/).dblclick()
  await expect(heading(page, 'Name the menu')).toBeFocused()
  await settled(page)
  await expect(heading(page, 'Name the menu')).toBeVisible()
  await press(page, /^Done/).dblclick()
  await expect(heading(page, 'Sort the index')).toBeVisible()
  await page.keyboard.press('d')
  await settled(page)
  await expect(titles(page, 'Needs you')).toHaveText(['Sort the index', 'Read the letter'])
})

test('skipped ones come back only if you say so, and a draft stays on the way to Work and back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begin(page, bench, five.slice(0, 2))
  await expect(heading(page, 'Round the totals')).toBeFocused()
  await settled(page)
  await press(page, /^Skip/).click()
  await expect(heading(page, 'Name the menu')).toBeVisible()
  await settled(page)
  await press(page, /^Skip/).click()
  await expect(strip(page).getByText('You skipped all that are left.')).toBeVisible()
  await expect(heading(page, 'Name the menu')).toBeVisible()
  await settled(page)
  await press(page, 'Begin again').click()
  await expect(heading(page, 'Round the totals')).toBeVisible()

  await settled(page)
  await field(page).fill('Also the tax')
  await command(page, 'Go to Work')
  const inWork = page.getByRole('region', { name: 'Conversations' }).filter({ visible: true })
  await expect(inWork).toBeVisible()
  await command(page, 'Go to Queue')
  await expect(heading(page, 'Round the totals')).toBeVisible()
  await expect(field(page)).toHaveValue('Also the tax')
  // Looking at it isn't all that it needed.
  await expect(titles(page, 'Needs you')).toHaveText(['Round the totals', 'Name the menu'])
})

test('it begins with what you wanted last, and shows all of it when you ask', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [say('The cent is in the tax.'), say('It is repaired.')] })
  const id = await bench.talk('A missing cent')
  const state = async () => (await bench.flab('conversations')).conversations[0]
  await expect.poll(async () => (await state())?.state).toBe('ready')
  await bench.flab('talk', id, 'Repair it', '--no-wait')
  await expect.poll(async () => (await state())?.came).toBe('It is repaired.')
  await bench.serve()
  await bench.open(page)
  await command(page, 'Go to Queue')
  const said = talk(page).getByRole('main')
  await expect(said.getByText('It is repaired.')).toBeVisible()
  await expect(said.getByText('Repair it')).toBeVisible()
  await expect(said.getByText('The cent is in the tax.')).toBeHidden()
  await talk(page).getByRole('button', { name: 'Show all of it' }).click()
  await expect(said.getByText('The cent is in the tax.')).toBeVisible()
  await expect(talk(page).getByRole('button', { name: 'Show all of it' })).toBeHidden()
})

test('on a phone, everything of it can be reached and nothing is cut', async ({ page, create }) => {
  const bench = await create()
  await begin(page, bench, five.slice(0, 2))
  await expect(heading(page, 'Round the totals')).toBeVisible()
  await resize(page, { width: 390, height: 844 })
  await expect(press(page, /^Done/)).toBeVisible()
  await expect(press(page, /^Skip/)).toBeVisible()
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await settled(page)
  await press(page, /^Done/).click()
  await expect(heading(page, 'Name the menu')).toBeVisible()
})
