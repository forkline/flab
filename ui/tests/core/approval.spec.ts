/** What a person sees of an approval: where it is, what changes, and how much of it there is. */
import type { Locator } from '@playwright/test'
import { expect, test } from './base.ts'
import { askInShop as ask, edit, file, partOf, remove } from './questions.ts'
import { asks } from './talking.ts'

const numbers = (card: Locator) =>
  card.locator('.flab-line-number').filter({ visible: true }).allInnerTexts()

test('a change says its file once, from the folder on, with the numbers of the file', async ({
  page,
  create,
}) => {
  const { bench, card } = await ask(page, create, (bench) =>
    edit(bench.path('shop/src/receipt.ts'), file, file.replace('line 41', 'line 41, rounded'), {
      old_string: 'line 41',
      new_string: 'line 41, rounded',
      replace_all: false,
    }),
  )
  const text = await card.innerText()
  expect(text.split('receipt.ts')).toHaveLength(2)
  await expect(card.getByRole('heading')).toHaveText(/ change src\/receipt\.ts\?\s*$/)
  for (const word of [bench.path(''), 'replace_all', 'old_string', 'No line break', 'With'])
    expect(text).not.toContain(word)
  expect((await numbers(card)).join(' ')).toContain('41')
  expect((await numbers(card)).map((one) => one.trim())).not.toContain('1')
  await expect(card.getByRole('button', { name: 'Allow once' })).toBeEnabled()
})

test('all places that change are there, with a line between them, and the card says it', async ({
  page,
  create,
}) => {
  const { card } = await ask(page, create, (bench) =>
    edit(bench.path('shop/src/receipt.ts'), file, file.replaceAll('line 1', 'row 1'), {
      old_string: 'line 1',
      new_string: 'row 1',
      replace_all: true,
    }),
  )
  await expect(card).toContainText('Every place in the file with this text changes')
  await expect(card).not.toContainText('replace_all')
  await expect(card).toContainText('row 19')
  // One line around each place.
  await expect(card).toContainText('line 9')
  await expect(card).not.toContainText('line 8')
  // Far from every change.
  await expect(card).not.toContainText('line 40')
})

for (const [what, name] of [
  ['outside of the folder', 'another/settings.json'],
  ['behind a link that leads out of it', 'shop/linked/settings.json'],
] as const) {
  test(`a file ${what} never looks like one of the folder`, async ({ page, create }) => {
    const { bench, card } = await ask(page, create, (bench) =>
      edit(bench.path(name), '{}\n', '{ "on": true }\n'),
    )
    await expect(card.locator('h3 code')).toHaveText(bench.path(name))
    const notes = ['It is outside of the folder of this conversation.']
    if (name.startsWith('shop')) notes.push(`It leads to ${bench.path('another/settings.json')}`)
    for (const note of notes) {
      // Words for a screen reader alone are in a box of one pixel.
      const box = await card.getByText(note, { exact: true }).boundingBox()
      expect(box?.width, note).toBeGreaterThan(100)
      expect(box?.height, note).toBeGreaterThan(10)
    }
  })
}

test('a part of a file has no numbers, and the card says that nobody knows where it is', async ({
  page,
  create,
}) => {
  const { card } = await ask(page, create, (bench) => partOf(bench.path('shop/src/receipt.ts')))
  await expect(card).toContainText('Flab doesn’t know where in the file this is.')
  await expect(card).toContainText('two')
  await expect(card).not.toContainText('No line break')
  expect(await numbers(card)).toEqual([])
})

test('what Flab doesn’t know is in sight', async ({ page, create }) => {
  const { card } = await ask(page, create, (bench) =>
    edit(bench.path('shop/src/receipt.ts'), file, file.replace('line 41', 'x'), {
      old_string: 'line 41',
      new_string: 'x',
      preserve_mtime: true,
      description: 'A shorter line',
    }),
  )
  await expect(card.getByText('"preserve_mtime": true')).toBeVisible()
  await expect(card.getByText('"description": "A shorter line"')).toBeVisible()
})

test('a folder and a file in it that are deleted together are both named', async ({
  page,
  create,
}) => {
  const { bench, card } = await ask(page, create, (bench) =>
    remove(['shop', 'shop/src/receipt.ts'].map((name) => bench.path(name))),
  )
  await expect(card).toContainText('delete these files?')
  await expect(card.locator('pre')).toHaveText([bench.path('shop'), 'src/receipt.ts'])
  await expect(card).toContainText('It is the folder of this conversation.')
})

const name = `${'a-folder-with-a-long-name/'.repeat(8)}receipts.ts`

for (const [width, height] of [
  [1440, 900],
  [1024, 900],
  [1280, 560],
  [390, 844],
  [360, 640],
] as const) {
  test(`a very long change leaves half of the window, and shows that there is more, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const { card } = await ask(page, create, (bench) =>
      edit(bench.path(`shop/${name}`), null, file.repeat(5)),
    )
    const buttons = ['No', 'Allow once'].map((name) =>
      card.getByRole('button', { name, exact: true }),
    )
    const once = buttons[1] as Locator
    const look = () =>
      card.evaluate((article) => {
        const above = (article.closest('.above') as HTMLElement).getBoundingClientRect()
        const answers = article.querySelector('.answers') as HTMLElement
        const { opacity, content, height } = getComputedStyle(answers, '::before')
        return {
          part: above.height / innerHeight,
          // Nothing but a drawn fade has a height.
          fades: content !== 'none' && opacity !== '0' && Number.parseFloat(height) > 0,
        }
      })
    // The folder is part of the name, and the whole of it can be read.
    await expect(card.locator('h3 code')).toHaveText(name)
    await expect(card).toContainText('Scroll to its end to allow it')
    await expect.poll(async () => (await look()).fades).toBe(true)
    expect((await look()).part).toBeLessThanOrEqual(0.501)
    for (const button of buttons) await expect(button).toBeInViewport({ ratio: 1 })
    await expect(once).toHaveAttribute('aria-disabled', 'true')
    // Halfway, there still is more, and the answers are where they were.
    const before = await once.boundingBox()
    await card.hover({ position: { x: 20, y: 5 } })
    await page.mouse.wheel(0, 400)
    await expect.poll(() => card.evaluate((one) => one.closest('.above')?.scrollTop)).toBe(400)
    expect(await once.boundingBox()).toEqual(before)
    expect((await look()).fades).toBe(true)
    await expect(once).toHaveAttribute('aria-disabled', 'true')

    await card.evaluate((one) => one.closest('.above')?.scrollTo(0, 1e6))
    await expect(once).not.toHaveAttribute('aria-disabled', 'true')
    await expect.poll(async () => (await look()).fades).toBe(false)
    expect((await look()).part).toBeLessThanOrEqual(0.501)
    for (const button of buttons) await expect(button).toBeInViewport({ ratio: 1 })
  })
}

test('a command in the folder of the conversation doesn’t repeat its path', async ({
  page,
  create,
}) => {
  const { bench, card } = await ask(page, create, (bench) => asks('pnpm test', bench.path('shop')))
  await expect(card).toContainText('In the folder of this conversation')
  await expect(card).not.toContainText(bench.path('shop'))
  await expect(card.locator('pre')).toHaveText(['pnpm test'])
})

test('a command whose folder nobody knows says so', async ({ page, create }) => {
  const { card } = await ask(page, create, () => asks('pnpm test', 'unknown'))
  await expect(card).toContainText('Flab doesn’t know in which folder it runs.')
  await expect(card).not.toContainText('In the folder of this conversation')
})
