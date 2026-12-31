/** The list beside the conversation: done, later and pinned, and what becomes new again. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asks, field, openList, openTalk, press, rowOf, talk, write } from './talking.ts'

const list = (page: Page) => slot(page, 'Conversations')
const group = (page: Page, name: string) => list(page).getByRole('list', { name, exact: true })
const said = (page: Page) => list(page).getByRole('status')
const more = (page: Page, title: string) =>
  list(page).getByRole('button', { name: `More about “${title}”` })
const item = (page: Page, name: string | RegExp) => page.getByRole('menuitem', { name })
const titles = (page: Page, name: string) => group(page, name).locator('strong')

/** One after the other, each with a first turn of its own. */
async function talks(bench: Bench, all: [title: string, turn: Step[], state: string][]) {
  const ids: string[] = []
  for (const [title, turn, state] of all) {
    bench.changeSettings({ engines: { opencode: bench.engine(`talk-${ids.length}`, [turn]) } })
    const id = await bench.talk(title)
    ids.push(id)
    const now = async () =>
      (await bench.flab('conversations')).conversations.find(
        (one: { ref: { id: string } }) => one.ref.id === id,
      )?.state
    await expect.poll(now).toBe(state)
  }
  return ids
}

/** A press right after another one counts for nothing. */
const settled = (page: Page) => page.waitForTimeout(600)

test('five states can be told apart, and each is done, put off or pinned, and taken back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await talks(bench, [
    ['An answer', [{ say: 'Yes.' }], 'ready'],
    ['A failure', [{ fail: 'the model is overloaded' }], 'ready'],
    ['A question', [asks('make'), 'answered'], 'asking'],
    ['Some work', ['until_cancelled'], 'working'],
  ])
  await bench.serve()
  await openTalk(page, bench)

  await expect(titles(page, 'Needs you')).toHaveText(['A question'])
  await expect(titles(page, 'New')).toHaveText(['A failure', 'An answer'])
  await expect(titles(page, 'At work')).toHaveText(['Some work'])
  await expect(rowOf(page, /^A question/)).toContainText('Asks you')
  await expect(rowOf(page, /^A failure/)).toContainText('Failed')
  await expect(rowOf(page, /^A failure/)).toHaveAttribute('title', /the model is overloaded/)
  // Nothing is to be done with while it asks or works.
  await expect(list(page).getByRole('button', { name: /^Done with/ })).toHaveCount(2)

  // Looking at it is enough, and only once somebody leaves it.
  await rowOf(page, /^An answer/).click()
  await expect(talk(page).getByText('Yes.')).toBeVisible()
  await expect(titles(page, 'New')).toHaveText(['A failure', 'An answer'])
  await rowOf(page, /^A failure/).click()
  await expect(titles(page, 'New')).toHaveText(['A failure'])
  await expect(titles(page, 'Earlier')).toHaveText(['An answer'])

  await rowOf(page, /^An answer/).hover()
  await list(page).getByRole('button', { name: 'Done with “An answer”' }).click()
  await expect(said(page)).toContainText('“An answer” is done.')
  await expect(rowOf(page, /^An answer/)).toHaveCount(0)
  await settled(page)
  await said(page).getByRole('button', { name: 'Undo' }).click()
  await expect(titles(page, 'Earlier')).toHaveText(['An answer'])
  await expect(rowOf(page, /^An answer/)).toBeFocused()

  await settled(page)
  await more(page, 'An answer').click()
  await item(page, /^Tomorrow/).click()
  await expect(said(page)).toContainText('“An answer” is put off until tomorrow 09:00.')
  const later = list(page).getByRole('button', { name: /^Later/ })
  await expect(later).toContainText('1')
  // It is kept, and not only on this page.
  await page.reload()
  await later.click()
  await expect(titles(page, 'Later')).toHaveText(['An answer'])
  await expect(rowOf(page, /^An answer/)).toContainText('Until tomorrow 09:00')
  await rowOf(page, /^An answer/).hover()
  await list(page).getByRole('button', { name: 'Bring back “An answer”' }).click()
  await expect(titles(page, 'Earlier')).toContainText(['An answer'])

  await settled(page)
  await more(page, 'Some work').click()
  await expect(page.getByRole('menuitem')).toHaveText(['Pin'])
  await item(page, 'Pin').click()
  await expect(titles(page, 'Pinned')).toHaveText(['Some work'])
  await expect(group(page, 'Pinned')).toContainText('Works')
})

test('“Done” removes a private copy only after saying what is in it', async ({ page, create }) => {
  const bench = await create()
  const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]
  const [first, second] = await talks(bench, [
    ['Change it', change, 'ready'],
    ['And again', change, 'ready'],
  ])
  const copyOf = async (id: string | undefined) =>
    (await bench.flab('conversations')).conversations.find(
      (one: { ref: { id: string } }) => one.ref.id === id,
    )?.copy
  await bench.serve()
  await openTalk(page, bench)
  const finish = async (title: string) => {
    await rowOf(page, new RegExp(`^${title}`)).hover()
    await list(page)
      .getByRole('button', { name: `Done with “${title}”` })
      .click()
    await expect(said(page)).toContainText('Remove its private copy too?')
  }
  await finish('Change it')
  await expect(said(page)).toContainText('Kept as a patch: 1 changed file.')
  await said(page).getByRole('button', { name: 'Keep it' }).click()
  await expect(said(page)).not.toContainText('private copy')
  await expect(said(page).getByRole('button', { name: 'Undo' })).toBeVisible()
  expect(await copyOf(first)).toBeTruthy()

  await settled(page)
  await finish('And again')
  const remove = said(page).getByRole('button', { name: 'Remove the copy' })
  await expect(remove).not.toHaveAttribute('aria-disabled', 'true')
  await remove.click()
  await expect(said(page)).toContainText('Its private copy is removed.')
  await expect.poll(() => copyOf(second)).toBeFalsy()
  expect(await copyOf(first)).toBeTruthy()
})

test('a double click on “Done” is done with one, and not with the one below it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.serve()
  for (const title of ['One', 'Two', 'Three']) await bench.talk(title)
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveCount(3)
  await rowOf(page, /^Three/).hover()
  await list(page).getByRole('button', { name: 'Done with “Three”' }).dblclick()
  await expect(said(page)).toContainText('“Three” is done.')
  await expect(list(page).getByRole('button', { name: /^Done/ }).first()).toBeVisible()
  await settled(page)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
})

test('all of it works from the keyboard', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Yes.' }]] })
  await bench.serve()
  for (const title of ['One', 'Two']) await bench.talk(title)
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
  await rowOf(page, /^Two/).focus()
  await page.keyboard.press('ArrowDown')
  await expect(rowOf(page, /^One/)).toBeFocused()
  await more(page, 'One').focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('menuitem').first()).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('menu')).toHaveCount(0)
  await expect(more(page, 'One')).toBeFocused()
  await page.keyboard.press('Enter')
  await item(page, 'Pin').press('Enter')
  await expect(titles(page, 'Pinned')).toHaveText(['One'])
})

test('one that asks is in the list by itself, above all others', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('make'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Test it')
  await expect(press(page, 'Allow once')).toBeVisible()
  await command(page, 'New conversation')
  await expect(field(page)).toBeVisible()
  await bench.talk('Another one')
  await expect(rowOf(page, /^Another one/)).toContainText('Asks you')
  await expect(titles(page, 'Needs you')).toHaveText(['Another one', 'Test it'])
})

for (const theme of ['paper', 'night']) {
  test(`the list and its menu fit and can be read in ${theme}`, async ({ page, create }) => {
    const bench = await create()
    const long = 'A title that is much longer than what fits beside a conversation on any screen'
    await talks(bench, [
      ['An answer', [{ run: 'echo changed > greeting.txt' }, { say: 'Yes.' }], 'ready'],
      ['A failure', [{ fail: 'the model is overloaded' }], 'ready'],
      [long, [asks('make'), 'answered'], 'asking'],
    ])
    await bench.serve()
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    await openTalk(page, bench)
    for (const width of [1440, 1024, 390, 320]) {
      await resize(page, { width, height: 800 })
      await openList(page)
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await more(page, 'An answer').click()
      const menu = page.getByRole('menu')
      const box = await menu.boundingBox()
      expect(box && box.x >= 0 && box.x + box.width <= width && box.y >= 0).toBe(true)
      await expectReadable(page)
      await page.keyboard.press('Escape')
    }
  })
}

test.describe('with a finger', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })

  test('every button of the list is large enough, and there without pointing', async ({
    page,
    create,
    browserName,
  }) => {
    test.skip(browserName === 'firefox', 'It has no such pages')
    const bench = await create({ talk: [[{ say: 'Yes.' }]] })
    await bench.serve()
    await bench.talk('One')
    await openTalk(page, bench)
    await openList(page)
    await expect(list(page).getByRole('button', { name: 'Done with “One”' })).toBeInViewport()
    expect(await lowControls(page)).toEqual([])
  })
})
