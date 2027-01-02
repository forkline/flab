/** The list of tasks that an agent keeps, in the field of a conversation. */
import type { Locator, Page } from '@playwright/test'
import { resize, untilItCounts } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import {
  asked,
  asks,
  choose,
  ended,
  field,
  letItAsk,
  openTalk,
  press,
  talk,
  write,
} from './talking.ts'
import { few, heard, many, plans, tasksButton, tasksList } from './tasks.ts'

const sizes = [
  [1280, 800],
  [390, 844],
  [320, 640],
] as const

const boxes = (...all: Locator[]) => Promise.all(all.map((one) => one.boundingBox()))

const wider = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - innerWidth)

for (const [width, height] of sizes)
  test(`at ${width} px, a list comes, grows and ends without moving the field or the answers of a question`, async ({
    page,
    create,
  }) => {
    const bench = await create({
      talk: [
        [
          { say: 'I start.' },
          Bench.until('come'),
          plans(...few),
          Bench.until('grow'),
          plans(...many),
          Bench.until('ask'),
          asks('just test'),
          Bench.until('more'),
          plans(...few),
          Bench.until('end'),
          plans(),
          'answered',
        ],
      ],
    })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await resize(page, { width, height })
    await write(page, 'Plan the work')
    await expect(press(page, 'Stop')).toBeVisible()
    await expect(talk(page).getByText('I start.')).toBeVisible()
    // With words in the field, both are there.
    await field(page).fill('And then')
    await untilItCounts(press(page, 'Send'))

    const writing = await boxes(field(page), press(page, 'Stop'), press(page, 'Send'))
    await expect(tasksButton(page)).toHaveCount(0)
    bench.let('come')
    await expect(tasksButton(page)).toHaveAccessibleName('Tasks: 1 of 3 done')
    await expect(tasksButton(page)).toBeInViewport({ ratio: 1 })
    await expect(heard(page)).toHaveCount(1)
    expect(await boxes(field(page), press(page, 'Stop'), press(page, 'Send'))).toEqual(writing)
    bench.let('grow')
    await expect(tasksButton(page)).toHaveAccessibleName('Tasks: 1 of 25 done')
    expect(await boxes(field(page), press(page, 'Stop'), press(page, 'Send'))).toEqual(writing)
    expect(await wider(page)).toBeLessThanOrEqual(0)

    await field(page).fill('')
    bench.let('ask')
    await asked(bench)
    const allow = press(page, 'Allow once')
    await expect(allow).toBeVisible()
    // Where the field is one line beside a question, there is no room for the button.
    await expect(tasksButton(page)).toBeVisible({ visible: width >= 760 })
    const asking = await boxes(field(page), allow)
    bench.let('more')
    await expect(heard(page)).toHaveCount(1)
    bench.let('end')
    await expect(heard(page)).toHaveCount(0)
    await expect(tasksButton(page)).toHaveCount(0)
    expect(await boxes(field(page), allow)).toEqual(asking)
  })

test('a press or a key shows the list, which keeps its size while the list changes', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        plans(...few, ['Wait for the bank', 'blocked']),
        Bench.until('grow'),
        plans(...many),
        Bench.until('empty'),
        plans(),
        Bench.until('again'),
        plans(...few),
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Plan the work')

  const button = tasksButton(page)
  const list = tasksList(page)
  await expect(button).toHaveAccessibleName('Tasks: 1 of 4 done')
  await button.focus()
  await page.keyboard.press('Enter')
  await expect(list).toBeFocused()
  await expect(list.getByRole('listitem')).toHaveCount(5)
  await expect(list.getByRole('listitem').nth(0)).toContainText('Done')
  await expect(list.getByRole('listitem').nth(1)).toContainText('In progress')
  await expect(list.getByRole('listitem').nth(2)).toContainText('To do')
  await expect(list.getByRole('listitem').nth(3)).toContainText('Cancelled')
  await expect(list.getByRole('listitem').nth(4)).toContainText('blocked')
  const size = await list.boundingBox()

  bench.let('grow')
  await expect(list.getByRole('listitem')).toHaveCount(26)
  expect(await list.boundingBox()).toEqual(size)
  // The keyboard reads all of it.
  await page.keyboard.press('End')
  await expect(list.getByRole('listitem').last()).toBeInViewport()
  await page.keyboard.press('Escape')
  await expect(list).toHaveCount(0)
  await expect(field(page)).toBeFocused()

  await button.click()
  const long = await list.boundingBox()
  const first = page.viewportSize() ?? { width: 0, height: 0 }
  for (const [width, height] of [
    [390, 844],
    [320, 640],
  ] as const) {
    await resize(page, { width, height })
    await expect(list).toBeInViewport({ ratio: 1 })
    expect(await list.evaluate((it) => it.scrollWidth - it.clientWidth)).toBeLessThanOrEqual(0)
    expect(await wider(page)).toBeLessThanOrEqual(0)
  }
  await resize(page, first)
  await expect.poll(() => list.boundingBox()).toEqual(long)

  bench.let('empty')
  await expect(list).toContainText('The list is empty now')
  expect(await list.boundingBox()).toEqual(long)
  await list.focus()
  await page.keyboard.press('Escape')
  await expect(button).toHaveCount(0)
  await expect(field(page)).toBeFocused()

  bench.let('again')
  await ended(bench, 1)
  await expect(button).toHaveAccessibleName('Tasks: 1 of 3 done')
})

test('the list is there after a reload and after a restart of Flab', async ({ page, create }) => {
  const bench = await create({ talk: [[plans(...few), { say: 'Planned.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Plan the work')
  await ended(bench, 1)
  await expect(tasksButton(page)).toHaveAccessibleName('Tasks: 1 of 3 done')

  await page.reload()
  await choose(page, /Plan the work/)
  await expect(tasksButton(page)).toHaveAccessibleName('Tasks: 1 of 3 done')

  await server.stop()
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, /Plan the work/)
  await expect(tasksButton(page)).toHaveAccessibleName('Tasks: 1 of 3 done')
})
