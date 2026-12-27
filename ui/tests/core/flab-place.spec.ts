/** A conversation in your Flab repository, and asking an agent to set something up there. */
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { click, ended, field, openTalk, press, strip, write } from './talking.ts'

const about = (page: Page) => strip(page).getByLabel('About')
const place = (page: Page) => strip(page).locator('.place.small')
const conversations = async (bench: Bench) => (await bench.flab('conversations')).conversations

test('the engine works in the Flab repository, and says so also after a restart', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ run: 'echo one >> by-engine' }, { say: 'Done.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await about(page).selectOption({ label: 'Your Flab repository' })
  await expect(strip(page)).toContainText(
    'Change your factories, products and connections with an agent.',
  )
  await expect(strip(page)).toContainText(
    `The engine changes your own files in ${bench.path('flab')}, on the branch main.`,
  )
  // There is no private copy of it to choose.
  await expect(strip(page).getByRole('radio')).toHaveCount(0)
  await write(page, 'Go')
  await ended(bench, 1)
  const works = `Works in your Flab repository ${bench.path('flab')}`
  await expect(place(page)).toContainText(works)
  expect(bench.exists(bench.path('flab/by-engine'))).toBe(true)

  await server.stop()
  await bench.serve(server.port)
  await page.reload()
  await expect(place(page)).toContainText(works)
  await press(page, 'Place and permissions').click()
  await expect(strip(page)).toContainText(`Your Flab repository, ${bench.path('flab')}.`)
})

test('“Make a factory with an agent” puts words into the field and sends nothing', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'I read it.' }]] })
  await bench.serve()
  await bench.open(page)
  await command(page, 'Go to Factories')
  await page.getByRole('button', { name: 'Make a factory with an agent' }).click()
  await expect(field(page)).toHaveValue(
    /^This folder is my Flab repository\. Help me make a factory/,
  )
  await expect(about(page)).toHaveValue(':flab')
  await expect(strip(page)).toContainText('From Flab. Read it first.')
  expect(await conversations(bench)).toEqual([])

  await click(page, 'Send')
  await ended(bench, 1)
  const [made] = await conversations(bench)
  expect(made.title).toBe('A new factory')
  expect(made.folder).toBe(bench.path('flab'))
  expect(made.product).toBeUndefined()
  // The next one begins with the default again.
  await command(page, 'New conversation')
  await expect(about(page)).toHaveValue('shop')
})

test('one of Flab’s prompts gives way to another, and your words don’t', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await bench.serve()
  await bench.open(page)
  await command(page, 'Set up a product’s checks with an agent')
  await expect(field(page)).toHaveValue(/Help me set up the checks of a product/)
  await command(page, 'Start something by itself with an agent')
  await expect(field(page)).toHaveValue(/Help me have something start by itself/)
  await field(page).fill('Mine')
  await command(page, 'Make a factory with an agent')
  await expect(strip(page)).toContainText('There are words in the field already')
  await expect(field(page)).toHaveValue('Mine')
  expect(await conversations(bench)).toEqual([])
})

test('“Ask an agent” leaves your words and where they would work', async ({ page, create }) => {
  const bench = await create({ talk: [] })
  await bench.serve()
  await bench.open(page)
  await command(page, 'New conversation')
  await expect(about(page)).toHaveValue('shop')
  await field(page).fill('About the shop')
  await command(page, 'Make a factory with an agent')
  await expect(strip(page)).toContainText('There are words in the field already')
  await expect(field(page)).toHaveValue('About the shop')
  await expect(about(page)).toHaveValue('shop')
  await field(page).fill('')
  await command(page, 'Make a factory with an agent')
  await expect(about(page)).toHaveValue(':flab')
  await expect(field(page)).toHaveValue(/Help me make a factory/)
})

test('without a Flab repository it says so, and leads to Setup', async ({ page, create }) => {
  const bench = await create({ products: [] })
  bench.settings({ engines: { opencode: bench.engine('talk', []) } })
  await bench.serve()
  await bench.open(page)
  await command(page, 'Make a factory with an agent')
  await expect(strip(page)).toContainText('Flab can’t use your Flab repository')
  await expect(field(page)).toHaveValue('')
  await press(page, 'Open Setup').click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Setup')
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

  test('the Flab repository and Flab’s words fit', async ({ page, create }) => {
    const bench = await create({ talk: [] })
    await bench.serve()
    await bench.open(page)
    await command(page, 'Set up a product’s checks with an agent')
    await expect(field(page)).toHaveValue(/Help me set up the checks/)
    await expect(strip(page)).toContainText(
      'Change your factories, products and connections with an agent.',
    )
    expect(await sticksOut(page)).toEqual(fits)
    expect(await lowControls(page)).toEqual([])
    await expect(field(page)).toBeInViewport()
    // With all of Flab’s words in the field, it still says what they would change.
    await expect(strip(page).getByText('The engine changes your own files')).toBeInViewport()
    await command(page, 'Go to Factories')
    await expect(page.getByRole('button', { name: 'Make a factory with an agent' })).toBeVisible()
    expect(await sticksOut(page)).toEqual(fits)
    expect(await lowControls(page)).toEqual([])
  })
})
