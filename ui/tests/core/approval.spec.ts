/** What a person sees of an approval: where it is, what changes, and how much of it there is. */
import { readFileSync, symlinkSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asked, asks, choosePlace, ended, openTalk, readAll, strip, write } from './talking.ts'

const lines = Array.from({ length: 60 }, (_, at) => `line ${at + 1}`)
const file = `${lines.join('\n')}\n`

/** As the adapter for Claude Code asks for a change to one file. */
const edit = (path: string, before: string | null, after: string, input: object = {}): Step => ({
  request: {
    toolCallId: '1',
    name: 'Edit',
    kind: 'edit',
    title: `Edit ${path}`,
    locations: [{ path }],
    rawInput: { file_path: path, ...input },
    content: [
      {
        type: 'diff',
        path,
        newText: after,
        ...(before !== null && { oldText: before }),
        _meta: { 'flab/part': false },
      },
    ],
  },
})

/**
 * A conversation in the person's own folder `shop`, which asks for this in each of its turns. Gives
 * the card of the first one.
 */
async function ask(
  page: Page,
  create: typeof Bench.create,
  step: (bench: Bench) => Step,
  turns = 1,
) {
  const bench = await create({ talk: [['answered']] })
  bench.write('shop/src/receipt.ts', file)
  bench.write('another/settings.json', '{}\n')
  symlinkSync(bench.path('another'), bench.path('shop/linked'))
  const settings = JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  bench.changeSettings({
    engines: {
      ...settings.engines,
      opencode: bench.engine('talk', Array(turns).fill([step(bench), 'answered'])),
    },
  })
  await bench.serve(undefined, [])
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'Change it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toBeVisible()
  return { bench, card }
}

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
  await expect(card.locator('pre').first()).toHaveText('src/receipt.ts')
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
  await expect(card).toContainText('line 7')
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
    await expect(card.locator('pre').first()).toHaveText(bench.path(name))
    await expect(card).toContainText('It is outside of the folder of this conversation.')
    if (name.startsWith('shop'))
      await expect(card).toContainText(`It leads to ${bench.path('another/settings.json')}`)
  })
}

test('a part of a file has no numbers, and the card says that nobody knows where it is', async ({
  page,
  create,
}) => {
  const { card } = await ask(page, create, (bench) => {
    const path = bench.path('shop/src/receipt.ts')
    const input = { file_path: path, old_string: 'one', new_string: 'two' }
    const content = [{ type: 'diff', path, oldText: 'one', newText: 'two' }]
    const call = { toolCallId: '1', name: 'Edit', kind: 'edit', title: 'Edit', content }
    return { request: { ...call, locations: [{ path }], rawInput: input } }
  })
  await expect(card).toContainText('Flab doesn’t know where in the file this is.')
  await expect(card).toContainText('two')
  await expect(card).not.toContainText('No line break')
  expect(await numbers(card)).toEqual([])
})

test('what Flab doesn’t know is in sight, and what changes nothing is one press away', async ({
  page,
  create,
}) => {
  const { card } = await ask(page, create, (bench) =>
    edit(bench.path('shop/src/receipt.ts'), file, file.replace('line 41', 'x'), {
      old_string: 'line 41',
      new_string: 'x',
      preserve_mtime: true,
      description: 'A shorter line',
    }),
  )
  await expect(card.getByText('"preserve_mtime": true')).toBeVisible()
  const words = card.getByText('"description": "A shorter line"')
  await expect(words).toBeHidden()
  const more = card.getByText('More words of the engine, which change nothing')
  await more.scrollIntoViewIfNeeded()
  await expect(more).toBeInViewport({ ratio: 1 })
  await more.click()
  await expect(words).toBeVisible()
  const once = card.getByRole('button', { name: 'Allow once' })
  // What is below it moved, so the buttons wait for a moment.
  await expect(once).toHaveAttribute('aria-disabled', 'true')
  await readAll(page)
  await once.click()
  await expect(card).toHaveCount(0)
})

test('a folder and a file in it that are deleted together are both named', async ({
  page,
  create,
}) => {
  const { bench, card } = await ask(page, create, (bench) => {
    const locations = ['shop', 'shop/src/receipt.ts'].map((name) => ({ path: bench.path(name) }))
    return {
      request: { toolCallId: '1', name: 'remove', kind: 'delete', title: 'remove', locations },
    }
  })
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
    await expect(card.locator('pre').first()).toHaveText(name)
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

const several = Array.from({ length: 8 }, (_, at) => `shop/src/receipt-${at + 1}.ts`)
const long: [string, (bench: Bench) => Step][] = [
  [
    'a long change',
    (bench) => edit(bench.path('shop/new.ts'), null, `${lines.slice(0, 18).join('\n')}\n`),
  ],
  [
    'several files',
    (bench) => {
      const locations = several.map((name) => ({ path: bench.path(name) }))
      return {
        request: { toolCallId: '1', name: 'remove', kind: 'delete', title: 'remove', locations },
      }
    },
  ],
  [
    'fields that Flab doesn’t know',
    (bench) => {
      const cwd = bench.path('shop')
      const input = { command: 'pnpm test', cwd, args: lines.slice(0, 14), env: { CI: '1' } }
      const call = { toolCallId: '1', name: 'run', kind: 'execute', title: 'run', rawInput: input }
      return { request: call }
    },
  ],
]

for (const [what, step] of long) {
  test(`the line about scrolling keeps no end of ${what} out of sight, and the end has to be seen`, async ({
    page,
    create,
  }) => {
    const size = (height: number) =>
      page.setViewportSize({ width: 1024, height: Math.ceil(height) })
    await size(1800)
    const { bench, card } = await ask(page, create, step, 3)
    const once = card.getByRole('button', { name: 'Allow once' })
    const waits = card.getByText('Scroll to its end to allow it')
    // All of it is in sight, so there is no such line, and this is the room that it needs.
    await expect(once).not.toHaveAttribute('aria-disabled', 'true')
    await expect(waits).toHaveCount(0)
    const need = await card.evaluate(
      (one) => (one.closest('.above') as HTMLElement).getBoundingClientRect().height,
    )
    // The layout for low windows is another one, and needs less.
    expect(need).toBeGreaterThan(350)
    const again = async (turn: number) => {
      await card.getByRole('button', { name: 'No', exact: true }).click()
      await ended(bench, turn)
      await size(2 * (need - 60))
      await write(page, 'Again')
      await asked(bench)
      await expect(waits).toBeVisible()
      await expect(once).toHaveAttribute('aria-disabled', 'true')
    }

    await again(1)
    // Half of it is enough for all of it, and not for the line too.
    await size(2 * (need + 10))
    await expect(waits).toHaveCount(0)
    await expect(once).not.toHaveAttribute('aria-disabled', 'true')

    await again(2)
    // A little less than all of it.
    await size(2 * (need - 12))
    await page.waitForTimeout(1_000)
    await expect(waits).toBeVisible()
    await expect(once).toHaveAttribute('aria-disabled', 'true')
    await readAll(page)
    await once.click()
    await expect(card).toHaveCount(0)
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
