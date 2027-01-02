/** The menu in the field: the commands at a `/`, and files and conversations at an `@`. And files that are given. */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expect, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { offers } from './contexts.ts'
import { choosePictures, give } from './making-pictures.ts'
import { click, ended, field, openTalk, strip, talk, write } from './talking.ts'

const commands = (page: Page) => strip(page).getByRole('listbox', { name: /^Commands of / })
const things = (page: Page) => strip(page).getByRole('listbox', { name: 'Files and conversations' })
const options = (page: Page) => strip(page).getByRole('option')
const marked = (page: Page) => strip(page).getByRole('option', { selected: true })
const goes = (page: Page) => strip(page).getByRole('region', { name: 'What goes along' })
const prompts = (bench: Bench): string[] =>
  existsSync(bench.path('talk.json'))
    ? JSON.parse(readFileSync(bench.path('talk.json'), 'utf8')).prompts
    : []
const mine = (page: Page) => talk(page).getByRole('article', { name: /^You, / })

/** With the keyboard, and not right after something appeared. Then nothing counts yet. */
async function sends(page: Page) {
  await page.waitForTimeout(1_000)
  await field(page).press('Enter')
}

const long = 'Looks at every file that was changed, one after the other. '.repeat(8).trim()
const offered = offers([
  { name: 'preview', description: 'Shows it' },
  { name: 'review', description: long },
  { name: 'greet', description: '<b>Says</b> hello, see [this](https://example.com)' },
  { name: 'constructor' },
])

/** A conversation that had its first turn. */
async function begin(page: Page, create: (options: object) => Promise<Bench>, talks: Turns) {
  const bench = await create({ talk: talks })
  bench.write('shop/total.ts', '')
  bench.write('shop/src/total and more.ts', '')
  bench.write('shop/src/subtotal.ts', '')
  bench.write('shop/total.log', '')
  bench.write('shop/.gitignore', '*.log\n')
  await bench.serve()
  await openTalk(page, bench)
  return bench
}

test('a slash shows what each command does, and Enter chooses one and sends nothing', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [[{ say: 'One.' }, offered], [{ say: 'Two.' }]])
  // Before that, only the engine could say them.
  await field(page).pressSequentially('/')
  await expect(strip(page)).toContainText(
    'OpenCode says its commands once the conversation has begun.',
  )
  await expect(options(page)).toHaveCount(0)
  await field(page).press('Backspace')
  await write(page, 'Hello')
  await ended(bench, 1)

  await field(page).pressSequentially('/')
  // Text only: nothing in it is a link or bold.
  await expect(options(page)).toHaveText([
    '/preview Shows it',
    `/review ${long}`,
    '/greet <b>Says</b> hello, see [this](https://example.com)',
    '/constructor',
  ])
  await expect(options(page).locator('a, b')).toHaveCount(0)
  await expect(marked(page)).toContainText('/preview')
  await field(page).press('ArrowUp')
  await expect(marked(page)).toContainText('/constructor')
  await field(page).press('ArrowDown')
  await field(page).press('ArrowDown')
  await expect(marked(page)).toContainText('/review')
  const id = await marked(page).getAttribute('id')
  await expect(field(page)).toHaveAttribute('aria-activedescendant', id as string)
  // The name that begins with the letters comes before one that has them in the middle.
  await field(page).pressSequentially('re')
  await expect(options(page)).toHaveText([/^\/review/, /^\/preview/, /^\/greet/])
  await expect(marked(page)).toContainText('/review')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('/review ')
  await expect(commands(page)).toHaveCount(0)
  await expect(field(page)).not.toHaveAttribute('aria-activedescendant')
  await expect(mine(page)).toHaveCount(1)
  // The browser takes it back as it does with words.
  await field(page).press('ControlOrMeta+z')
  await expect(field(page)).toHaveValue('/re')

  await field(page).fill('')
  await field(page).pressSequentially('/review')
  await field(page).press('Tab')
  await expect(field(page)).toBeFocused()
  await field(page).pressSequentially('the sum')
  await sends(page)
  await ended(bench, 2)
  expect(prompts(bench)[1]).toBe('/review the sum')
})

test('it opens in the middle of a text too, and goes away when nobody means it', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [[{ say: 'One.' }, offered], [{ say: 'Two.' }]])
  await write(page, 'Hello')
  await ended(bench, 1)
  await field(page).fill('Please use  for it')
  await field(page).evaluate((one: HTMLTextAreaElement) => one.setSelectionRange(11, 11))
  await expect(commands(page)).toHaveCount(0)
  await field(page).pressSequentially('/gre')
  await expect(options(page)).toHaveCount(1)
  await expect(strip(page)).toContainText('Here it is a word for the agent.')
  await options(page).first().click()
  await expect(field(page)).toHaveValue('Please use /greet for it')
  await expect(field(page)).toBeFocused()
  await field(page).pressSequentially('now ')
  await expect(field(page)).toHaveValue('Please use /greet now for it')

  // Escape closes it for this word, and only the menu.
  await field(page).fill('')
  await field(page).pressSequentially('/re')
  await expect(commands(page)).toBeVisible()
  await field(page).press('Escape')
  await expect(commands(page)).toHaveCount(0)
  await field(page).pressSequentially('v')
  await expect(commands(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('/rev')
  // The next word is another one.
  await field(page).pressSequentially(' /')
  await expect(commands(page)).toBeVisible()
  // The caret leaves the word, or the keyboard the field.
  await field(page).press('Home')
  await expect(commands(page)).toHaveCount(0)
  await field(page).press('End')
  await field(page).pressSequentially('g')
  await expect(commands(page)).toBeVisible()
  await field(page).press('Shift+Tab')
  await expect(commands(page)).toHaveCount(0)
  // A path is no command, and what fits nothing is a message.
  await field(page).fill('')
  await field(page).pressSequentially('/home/me')
  await expect(options(page)).toHaveCount(0)
  await sends(page)
  await ended(bench, 2)
  expect(prompts(bench)[1]).toBe('/home/me')
})

test('an at sign finds files of the folder, then conversations', async ({ page, create }) => {
  const bench = await begin(page, create, [[{ say: 'The sum is 5.' }], [{ say: 'Two.' }]])
  await write(page, 'How is the total made?')
  await ended(bench, 1)
  await openTalk(page, bench)
  // For a new one these are the files of its product. What Git ignores isn't there.
  await field(page).pressSequentially('Look at @tot')
  await expect(options(page)).toHaveText([
    'total.ts',
    'total and more.ts src',
    'subtotal.ts src',
    'How is the total made? Conversation',
  ])
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('Look at @total.ts ')
  await field(page).pressSequentially('and @and')
  await expect(options(page)).toHaveCount(1)
  await field(page).press('Tab')
  await expect(field(page)).toHaveValue('Look at @total.ts and @"src/total and more.ts" ')
  await field(page).pressSequentially('@how')
  await expect(options(page)).toHaveCount(1)
  await field(page).press('Enter')
  // It goes along as a card, so nothing of it stays in the text.
  await expect(field(page)).toHaveValue('Look at @total.ts and @"src/total and more.ts" ')
  await expect(goes(page).getByRole('button', { name: /^Conversation: How is/ })).toBeVisible()
  await expect(things(page)).toHaveCount(0)
  await sends(page)
  await expect(goes(page).getByRole('listitem')).toHaveCount(0)
  // The first one is that of the conversation before.
  await expect.poll(() => prompts(bench)).toHaveLength(2)
  const got = prompts(bench)[1] as string
  expect(got).toContain('Look at @total.ts and @"src/total and more.ts"')
  expect(got).toContain('How is the total made?')
  expect(got).toContain('The sum is 5.')
})

test('the menu stays at the field and in the window', async ({ page, create }) => {
  const bench = await begin(page, create, [[{ say: 'One.' }, offered]])
  await write(page, 'Hello')
  await ended(bench, 1)
  for (const [width, height] of [
    [1440, 900],
    [1024, 768],
    [390, 844],
    [320, 568],
  ] as const) {
    await resize(page, { width, height })
    for (const sign of ['/', '@']) {
      await field(page).fill('')
      await field(page).pressSequentially(sign)
      await expect(options(page).first()).toBeInViewport({ ratio: 1 })
      for (let row = (await options(page).count()) - 1; row > 0; row -= 1) {
        await field(page).press('ArrowUp')
        await expect(marked(page)).toBeInViewport({ ratio: 1 })
      }
      const list = strip(page).getByRole('listbox')
      const box = await list.boundingBox()
      const around = await strip(page).locator('[data-field]').boundingBox()
      if (!box || !around) throw new Error('no place')
      expect(box.x, `${width}`).toBeGreaterThan(around.x)
      expect(box.x + box.width).toBeLessThan(around.x + around.width)
      expect(box.y + box.height).toBeLessThanOrEqual(around.y + 1)
      expect(await list.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
    }
  }
})

test('a file with text goes along as a card, and others say why not', async ({ page, create }) => {
  const bench = await begin(page, create, [[{ say: 'One.' }]])
  const text = (name: string, text: string | Buffer, mimeType = 'text/plain') => ({
    name,
    mimeType,
    buffer: Buffer.from(text),
  })
  await field(page).fill('Read these')
  await choosePictures(page, [text('notes.md', 'The sum is wrong.\n', '')])
  await expect(goes(page).getByRole('button', { name: /^File: notes\.md/ })).toBeVisible()
  await expect(goes(page).getByRole('listitem')).toHaveCount(1)
  // Flab cuts a long one in the middle, in whole characters, and the core takes it only like that.
  const big = `begin\n${'é€𝄞 '.repeat(4000)}\nend`
  const files = [
    text('big.txt', big),
    text('a.zip', Buffer.from([80, 75, 3, 4, 0, 255]), ''),
    text('none', ''),
  ]
  expect(await give(page, 'drop', { files, at: '[data-field] textarea' })).toBe(true)
  await expect(goes(page).getByRole('listitem')).toHaveCount(2)
  await expect(strip(page)).toContainText('“a.zip” is neither a picture nor text')
  await expect(strip(page)).toContainText('“none” is empty')
  await give(page, 'drop', {
    files: [text('huge.log', `first\n${'é'.repeat(150_000)}\nlast`)],
    at: '[data-field] textarea',
  })
  await expect(goes(page).getByRole('listitem')).toHaveCount(3)
  await click(page, 'Send')
  await expect.poll(() => prompts(bench)).toHaveLength(1)
  const got = prompts(bench)[0] as string
  for (const part of [
    'File: notes.md',
    'The sum is wrong.',
    'File: big.txt',
    'begin',
    'File: huge.log',
  ])
    expect(got).toContain(part)
})
