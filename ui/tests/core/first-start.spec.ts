/** A first start: empty places, and “Look at this repository with me”. See `docs/decisions/0102`. */
import { readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { allowIt, command, tool } from '../flab.ts'
import { expectReadable, lowControls } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { chooseAbout, click, field, more, openTalk, press, strip, talk } from './talking.ts'
import { connect, Forkline } from './there.ts'
import { items } from './work.ts'

const prompt = readFileSync(
  join(import.meta.dirname, '../../shell/src/talk/look.md'),
  'utf8',
).trim()
const button = 'Look at this repository with me'
/** The same, in the conversation, which knows which one it is. */
const look = 'Look at shop with me'
const lookAtOne = 'Look at a repository with me'
const choice = `\`\`\`flab\n${JSON.stringify({
  show: 'choice',
  label: 'What first?',
  options: [{ title: 'Explain the checks' }, { title: 'Fix the greeting' }],
})}\n\`\`\``
const answers = [[{ say: `A greeting and nothing else.\n\n${choice}` }], [{ say: 'They run cat.' }]]

const conversationsOf = async (bench: Bench) => (await bench.flab('conversations')).conversations

test('the button puts Flab’s words into the field, for a private copy, and you send them', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: answers })
  await bench.serve()
  await openTalk(page, bench)
  await click(page, look)
  await expect(field(page)).toHaveValue(prompt)
  await expect(field(page)).toBeFocused()
  await expect(strip(page)).toContainText('From Flab')
  await expect(press(page, /^Where it works: In a private copy/)).toBeVisible()
  // Nothing started by itself.
  expect(await conversationsOf(bench)).toEqual([])
  // It can be changed before it goes.
  await click(page, 'Send')

  // The choices are blocks in the answer, and a press puts its words into the field.
  const option = talk(page).getByRole('button', { name: 'Explain the checks' })
  await expect(option).toBeVisible()
  const [conversation] = await conversationsOf(bench)
  const shown = await bench.flab('show', conversation.ref.id)
  expect(shown.place.type).toBe('copy')
  // Sent as Flab wrote it, so it is named after what it is.
  expect(shown.title).toBe('A look at shop')
  await expect(async () => {
    await option.click()
    await expect(field(page)).toHaveValue('What first? Explain the checks', { timeout: 500 })
  }).toPass()
})

test('pressed before the products are there, it goes on when they are', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: answers })
  await bench.serve()
  const { promise, resolve: arrive } = Promise.withResolvers<void>()
  await page.route(/\/api\/products$/, async (route) => {
    await promise
    await route.continue()
  })
  await openTalk(page, bench)
  await strip(page).getByRole('button', { name: lookAtOne }).click()
  await expect(strip(page)).toContainText('Flab is still loading your products')
  arrive()
  await expect(field(page)).toHaveValue(prompt)
  expect(await conversationsOf(bench)).toEqual([])
})

test('words that somebody typed are never replaced', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await openTalk(page, bench)
  await field(page).fill('Why is the build slow?')
  // The offer makes room for them, so only the command is left.
  await expect(press(page, look)).toHaveCount(0)
  await command(page, button)
  await expect(strip(page)).toContainText('There are words in the field already')
  await expect(field(page)).toHaveValue('Why is the build slow?')
  await field(page).fill('')
  await click(page, look)
  await expect(field(page)).toHaveValue(prompt)
  // Asking for it again with its own words there is no complaint.
  await command(page, button)
  await expect(field(page)).toHaveValue(prompt)
  await expect(strip(page)).not.toContainText('There are words in the field already')
})

test('it is a command, and on the details of a product', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await command(page, button)
  await expect(field(page)).toHaveValue(prompt)
  await expect(field(page)).toBeFocused()

  await field(page).fill('')
  await more(page, 'This panel…')
  const menu = page.getByRole('dialog')
  await menu.getByRole('button', { name: 'Details' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: button }).click()
  await expect(field(page)).toHaveValue(prompt)
  expect(await conversationsOf(bench)).toEqual([])
})

test('with two products and none chosen, it asks which one and goes on', async ({
  page,
  create,
}) => {
  const bench = await create({ products: ['shop', 'mail'] })
  await bench.serve()
  await openTalk(page, bench)
  await click(page, lookAtOne)
  await expect(strip(page)).toContainText('Choose below which product')
  await expect(field(page)).toHaveValue('')
  await chooseAbout(page, 'mail')
  await expect(field(page)).toHaveValue(prompt)
  await expect(press(page, /^Where it works: In a private copy/)).toBeVisible()
})

test('without a product, it goes to adding one first, and then goes on', async ({
  page,
  create,
}) => {
  const bench = await create({ products: [] })
  bench.write('flab/README.md', 'Flab\n')
  bench.git('flab', 'init', '--quiet', '--initial-branch=main')
  bench.commit('flab')
  bench.settings({ flab_repository: bench.path('flab'), repositories: {} })
  await bench.serve()
  await bench.openToday(page)
  await command(page, button)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Setup')
  await expect(page.getByText('Flab goes on to the conversation')).toBeVisible()
  await expect(page.getByRole('combobox', { name: 'Folder of the product' })).toBeVisible()

  bench.write('shop/greeting.txt', 'hello\n')
  bench.git('shop', 'init', '--quiet', '--initial-branch=main')
  bench.commit('shop')
  bench.write('flab/products/shop/product.yaml', 'name: shop\nrepositories: [example.com/shop]\n')
  bench.commit('flab')
  bench.changeSettings({ repositories: { 'example.com/shop': bench.path('shop') } })
  await expect(async () => {
    // As when somebody comes back from their editor.
    await page.evaluate(() => window.dispatchEvent(new Event('focus')))
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work', { timeout: 1_000 })
  }).toPass()
  await expect(field(page)).toHaveValue(prompt)
})

test('without the program of the engine, it says what is missing', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({ engines: { opencode: ['flab-has-no-such-program', 'acp'] } })
  await bench.serve()
  await openTalk(page, bench)
  await expect(strip(page)).toContainText('Flab can’t find flab-has-no-such-program')
  await expect(press(page, 'Open Setup')).toBeVisible()
})

test('on a phone and with the keyboard', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 844 })
  await openTalk(page, bench)
  const offer = press(page, look)
  await offer.focus()
  await expect(offer).not.toHaveAttribute('aria-disabled', 'true')
  await page.keyboard.press('Enter')
  await expect(field(page)).toHaveValue(prompt)
  await expect(field(page)).toBeFocused()
  // A second Enter right away doesn't send it.
  await page.keyboard.press('Enter')
  await page.waitForTimeout(300)
  expect(await conversationsOf(bench)).toEqual([])
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
})

test('empty places say what belongs there, and one button fills them', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const now = tool(page, 'Now')
  await expect(now.locator('body')).toContainText('Write down what is to be done')
  await expect(now.getByRole('button')).toHaveCount(1)
  await now.getByRole('button', { name: 'New work item' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  // Nothing can be done for these, so they have no button.
  await expect(tool(page, 'Needs you').getByRole('button')).toHaveCount(0)

  await command(page, 'Go to Work')
  await expect(strip(page).getByRole('heading', { name: 'What should be done?' })).toBeVisible()
  await expect(strip(page).getByRole('button', { name: look })).toBeVisible()
  await command(page, 'Open Work items')
  await expect(items(page).getByText('No work items yet.')).toBeVisible()
  const dialog = page.getByRole('dialog')
  await items(page).getByRole('button', { name: 'New work item' }).click()
  await expect(dialog).toBeVisible()
  await dialog.getByRole('textbox').first().fill('Greet in two languages')
  await page.keyboard.press('Control+Enter')
  await expect(items(page).getByRole('button', { name: 'New work item' })).toBeHidden()
})

/**
 * The focus of a tool comes from its process by another way than its message, so either can be first.
 * After this, the test says with `data-keyboard` on the page which is late: `late` gives the tool
 * "Now" the keyboard a little after a message that asks for a form, and `before` holds the message
 * back until Flab has done what it does when a tool gets the keyboard.
 */
const holdBack = (page: Page) =>
  page.addInitScript(() => {
    if (window !== top) return
    const own = Object.getOwnPropertyDescriptor(MessagePort.prototype, 'onmessage')
    Object.defineProperty(MessagePort.prototype, 'onmessage', {
      ...own,
      set(hear: (event: MessageEvent) => void) {
        own?.set?.call(this, (event: MessageEvent) => {
          const asks = ['commands', 'new-work'].includes(event.data?.type)
          const { keyboard } = document.body.dataset
          if (asks && keyboard === 'before') return setTimeout(() => hear.call(this, event), 30)
          hear.call(this, event)
          if (!asks || keyboard !== 'late') return
          const frame = [...document.querySelectorAll('.framed')]
            .map((place) => place.shadowRoot?.querySelector<HTMLElement>('iframe[title="Now"]'))
            .find((one) => one)
          setTimeout(() => frame?.focus(), 30)
        })
      },
    })
  })

test('a tool’s form opens also when the keyboard arrives after the message', async ({
  page,
  create,
}) => {
  await holdBack(page)
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const now = tool(page, 'Now').getByRole('button', { name: 'New work item' })
  await expect(now).toBeVisible()
  // Neither of these gives the tool the keyboard.
  const press = () => now.evaluate((element: HTMLElement) => element.click())
  const keys = () =>
    now.evaluate((element) => {
      const key = { key: 'k', ctrlKey: true, bubbles: true }
      element.dispatchEvent(new KeyboardEvent('keydown', key))
    })
  const dialog = page.getByRole('dialog')

  // A tool that asks without it is refused.
  await press()
  await keys()
  await page.waitForTimeout(500)
  await expect(dialog).toHaveCount(0)

  await page.evaluate(() => (document.body.dataset.keyboard = 'late'))
  for (const ask of [keys, press]) {
    await ask()
    await expect(dialog).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(dialog).toHaveCount(0)
    await page.evaluate(() => (document.activeElement as HTMLElement).blur())
  }
})

test('a press in a tool right after typing opens its form', async ({ page, create }) => {
  await holdBack(page)
  const bench = await create()
  await bench.serve()
  await openTalk(page, bench)
  await command(page, 'Open Work items')
  await field(page).click()
  await field(page).pressSequentially('Mine')
  const now = items(page).getByRole('button', { name: 'New work item' })
  // Without the keyboard, it is refused while somebody types elsewhere.
  await now.evaluate((element: HTMLElement) => element.click())
  await page.waitForTimeout(500)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  // Later than a tool that takes the keyboard by itself, so Flab only puts it aside.
  await page.evaluate(() => (document.body.dataset.keyboard = 'before'))
  await now.click()
  await expect(page.getByRole('dialog')).toBeVisible()
})

// With a factory, the list chooses the first one by itself. Only without any does nothing stay chosen.
test('a Flab without a factory says so, and offers nothing to choose', async ({ page, create }) => {
  const bench = await create()
  rmSync(bench.path('flab/factories'), { recursive: true })
  bench.commit('flab')
  await bench.serve()
  await bench.openToday(page)
  await command(page, 'Go to Factories')
  await expect(tool(page, 'Factories').getByText('No factories yet.')).toBeVisible()
  await expect(tool(page, 'File').getByText('No factory yet')).toBeVisible()
  await expect(tool(page, 'Drawing').getByText('No factory yet')).toBeVisible()
  // With nothing chosen, there is no run to choose either.
  await expect(tool(page, 'Drawing').getByLabel('Run')).toBeHidden()
})

test('after allowing agents, it says where they are', async ({ page, create }) => {
  const fake = new Forkline()
  const stop = await fake.start()
  try {
    const bench = await create()
    connect(bench, fake)
    await bench.serve()
    await bench.open(page)
    await page.goto(new URL('/#tools/connect', page.url()).href)
    await page.getByRole('button', { name: 'Allow Forkline' }).click()
    await allowIt(page)
    const where = page.getByRole('status').filter({ hasText: 'are on the map of agents' })
    await expect(where).toContainText('None are there now.')
    await where.getByRole('button', { name: 'Agents on Forkline' }).click()
    await expect(
      tool(page, 'Agents').getByText('Nothing is open there, and nothing ended lately.'),
    ).toBeVisible()
  } finally {
    await stop()
  }
})

test('words that were changed name the conversation as any message does', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: answers })
  await bench.serve()
  await openTalk(page, bench)
  await click(page, look)
  await field(page).fill(`Speak plainly. ${prompt}`)
  await click(page, 'Send')
  await expect.poll(async () => (await conversationsOf(bench)).length).toBe(1)
  const [conversation] = await conversationsOf(bench)
  expect(conversation.title).toMatch(/^Speak plainly\./)
})

test('before the first conversation, all of the offer is seen on a phone', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 800 })
  await openTalk(page, bench)
  for (const part of [
    strip(page).getByRole('heading', { name: 'What should be done?' }),
    strip(page).getByText('An agent works on it, in a copy of your files.'),
    press(page, look),
    field(page),
    press(page, 'Send'),
  ]) {
    await expect(part).toBeInViewport({ ratio: 1 })
  }
  // Nothing of the offer is cut by what scrolls around it.
  await expect(async () => {
    const hidden = await strip(page)
      .getByText('An agent works on it, in a copy of your files.')
      .evaluate((hint) => {
        const box = hint.closest('.above')?.getBoundingClientRect()
        return hint.getBoundingClientRect().bottom - (box?.bottom ?? 0)
      })
    expect(hidden).toBeLessThanOrEqual(0)
  }).toPass()
  // One heading is enough.
  await expect(strip(page).getByRole('heading')).toHaveCount(1)
})
