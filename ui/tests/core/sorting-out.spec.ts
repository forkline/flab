/** The list beside the conversation: done, later and pinned, and what becomes new again. */
import type { Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { asks, field, openList, openTalk, press, rowOf, talk, write } from './talking.ts'

const list = (page: Page) => slot(page, 'Conversations')
const group = (page: Page, name: string) => list(page).getByRole('list', { name, exact: true })
/** What the list says, and not what the panel around it does. */
const said = (page: Page) => list(page).locator('.listed').getByRole('status')
const more = (page: Page, title: string) =>
  list(page).getByRole('button', { name: `More about “${title}”` })
/** What a row can do is seen while the pointer or the keyboard is there. */
async function openMore(page: Page, title: string) {
  await list(page)
    .getByRole('listitem')
    .filter({ has: page.getByRole('button', { name: `More about “${title}”` }) })
    .hover()
  await more(page, title).click()
}
const item = (page: Page, name: string | RegExp) => page.getByRole('menuitem', { name })
const titles = (page: Page, name: string) => group(page, name).locator('strong')

type Talks = [title: string, turn: Step[], state: string][]

/** One after the other, each with a first turn of its own. */
async function talks(bench: Bench, all: Talks, product?: string) {
  const ids: string[] = []
  for (const [title, turn, state] of all) {
    bench.changeSettings({ engines: { opencode: bench.engine(`talk-${ids.length}`, [turn]) } })
    const id = await bench.talk(title, product)
    ids.push(id)
    const now = async () =>
      (await bench.flab('conversations')).conversations.find(
        (one: { ref: { id: string } }) => one.ref.id === id,
      )?.state
    await expect.poll(now).toBe(state)
  }
  return ids
}

/** Only one about a product works in a private copy. */
const talksWithCopies = (bench: Bench, all: Talks) => talks(bench, all, 'shop')

/** The last one is the newest. */
const answered = (bench: Bench, ...titles: string[]) =>
  talks(
    bench,
    titles.map((title) => [title, [{ say: 'Yes.' }], 'ready']),
  )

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

  // It just moved there, and a row that did takes no press.
  await settled(page)
  await rowOf(page, /^An answer/).hover()
  await list(page).getByRole('button', { name: 'Done with “An answer”' }).click()
  await expect(said(page)).toContainText('“An answer” is done.')
  await expect(rowOf(page, /^An answer/)).toHaveCount(0)
  await settled(page)
  await said(page).getByRole('button', { name: 'Undo' }).click()
  await expect(titles(page, 'Earlier')).toHaveText(['An answer'])
  await expect(rowOf(page, /^An answer/)).toBeFocused()

  await settled(page)
  await openMore(page, 'An answer')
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
  await openMore(page, 'Some work')
  await expect(page.getByRole('menuitem')).toHaveText(['Pin'])
  await item(page, 'Pin').click()
  await expect(titles(page, 'Pinned')).toHaveText(['Some work'])
  await expect(group(page, 'Pinned')).toContainText('Works')
})

test('“Done” removes a private copy only after saying what is in it', async ({ page, create }) => {
  const bench = await create()
  const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]
  const [first, second] = await talksWithCopies(bench, [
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

/**
 * Presses where `Done with “title”` and its row are now, in the moment in which `happens` moved the
 * rows: before anybody can have seen it. Says what is there then.
 */
async function pressAsRowsMove(page: Page, title: string, happens: () => Promise<unknown>) {
  const done = await list(page)
    .getByRole('button', { name: `Done with “${title}”` })
    .elementHandle()
  const pressed = page.evaluate(async (button) => {
    if (!button) throw new Error('there is no such button')
    const row = button.closest('li') as HTMLElement
    const places = [button, row.querySelector('strong') as HTMLElement].map((one) => {
      const { x, y, width, height } = one.getBoundingClientRect()
      return [x + Math.min(width / 2, 20), y + height / 2] as const
    })
    const top = () => (row.isConnected ? row.getBoundingClientRect().top : undefined)
    const before = top()
    while (top() === before) await new Promise((next) => requestAnimationFrame(next))
    const hits = places.map(([x, y]) => document.elementFromPoint(x, y)?.closest('li'))
    // A button that is only there while the pointer is on its row can be a frame late.
    for (const hit of new Set(hits))
      for (const one of hit?.querySelectorAll('.first, .open') ?? [])
        one.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, detail: 1 }))
    return hits.map((hit) => hit?.querySelector('strong')?.textContent)
  }, done)
  await happens()
  return pressed
}

const isOpen = (page: Page) => list(page).locator('[aria-current=true]')

test('a second press after “Done” does nothing to the one that moved up', async ({
  page,
  create,
}) => {
  const bench = await create()
  await answered(bench, 'One', 'Two', 'Three')
  await bench.serve()
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Three', 'Two', 'One'])
  await rowOf(page, /^Three/).hover()
  const hit = await pressAsRowsMove(page, 'Three', () =>
    list(page).getByRole('button', { name: 'Done with “Three”' }).click(),
  )
  expect(hit).toEqual(['Two', 'Two'])
  await expect(said(page)).toContainText('“Three” is done.')
  await settled(page)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
  await expect(isOpen(page)).toHaveCount(0)
  // Later, it counts.
  await rowOf(page, /^Two/).click()
  await expect(isOpen(page)).toHaveCount(1)
})

test('a press does nothing to a row that something else just moved there', async ({
  page,
  create,
}) => {
  const bench = await create()
  await answered(bench, 'One', 'Two')
  await bench.serve()
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
  await settled(page)
  // From another tab, it is as if the row went away by itself.
  const other = await page.context().newPage()
  await openTalk(other, bench)
  await rowOf(other, /^Two/).hover()
  const hit = await pressAsRowsMove(page, 'Two', () =>
    list(other).getByRole('button', { name: 'Done with “Two”' }).click(),
  )
  expect(hit).toEqual(['One', 'One'])
  await settled(page)
  await expect(titles(page, 'New')).toHaveText(['One'])
  await expect(isOpen(page)).toHaveCount(0)
})

test('a press does nothing to a row that moved there, however late it is drawn', async ({
  page,
  create,
}) => {
  const bench = await create()
  await answered(bench, 'One', 'Two')
  await bench.serve()
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
  await settled(page)
  const other = await page.context().newPage()
  await openTalk(other, bench)
  await rowOf(other, /^Two/).hover()
  // A busy computer: longer than a row waits passes between the change and the frame that shows it.
  await page.evaluate(() => {
    const rows = () => document.querySelectorAll('[data-id]').length
    const before = rows()
    new MutationObserver((_, watch) => {
      if (rows() === before) return
      watch.disconnect()
      const until = performance.now() + 900
      while (performance.now() < until);
    }).observe(document.body, { childList: true, subtree: true })
  })
  const hit = await pressAsRowsMove(page, 'Two', () =>
    list(other).getByRole('button', { name: 'Done with “Two”' }).click(),
  )
  expect(hit).toEqual(['One', 'One'])
  await settled(page)
  await expect(titles(page, 'New')).toHaveText(['One'])
  await expect(isOpen(page)).toHaveCount(0)
  // Later, it counts.
  await rowOf(page, /^One/).click()
  await expect(isOpen(page)).toHaveCount(1)
})

test('a press does nothing to a row that slides there because the list got shorter', async ({
  page,
  create,
}) => {
  const bench = await create()
  const all = ['One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight']
  await answered(bench, ...all)
  await bench.serve()
  await openTalk(page, bench)
  await rowOf(page, /^One/).hover()
  // "Done" is there from now on, so its heading moves nothing.
  await list(page).getByRole('button', { name: 'Done with “One”' }).click()
  await said(page).getByRole('button', { name: 'Hide' }).click()
  await resize(page, { width: 1440, height: 480 })
  const groups = list(page).locator('.groups')
  await groups.evaluate((all) => all.scrollTo(0, all.scrollHeight))
  expect(await groups.evaluate((all) => all.scrollTop)).toBeGreaterThan(60)
  await settled(page)
  const other = await page.context().newPage()
  await openTalk(other, bench)
  await rowOf(other, /^Two/).hover()
  const hit = await pressAsRowsMove(page, 'Three', () =>
    list(other).getByRole('button', { name: 'Done with “Two”' }).click(),
  )
  expect(hit).toEqual(['Four', 'Four'])
  await settled(page)
  await expect(titles(page, 'New')).toHaveText(all.slice(2).reverse())
  await expect(isOpen(page)).toHaveCount(0)
})

test('a list that comes back takes a press on a row that stayed where it was', async ({
  page,
  create,
}) => {
  const bench = await create()
  await answered(bench, 'One', 'Two', 'Three')
  await bench.serve()
  const other = await page.context().newPage()
  await openTalk(other, bench)
  await resize(page, { width: 390, height: 844 })
  await openTalk(page, bench)
  // Something changes while the conversation is in front of the list.
  await expect(list(page)).toBeHidden()
  await rowOf(other, /^One/).hover()
  await list(other).getByRole('button', { name: 'Done with “One”' }).click()
  await expect(page.locator('.listed .fold')).toHaveCount(1)
  await openList(page)
  await expect(titles(page, 'New')).toHaveText(['Three', 'Two'])
  await settled(page)
  // The one below it goes away, and right then somebody presses the one above.
  const pressed = page.evaluate(async () => {
    const rows = () => [...document.querySelectorAll<HTMLElement>('[data-id]')]
    const before = rows().length
    while (rows().length === before) await new Promise((next) => requestAnimationFrame(next))
    const first = rows()[0]
    first?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, detail: 1 }))
    return first?.querySelector('strong')?.textContent
  })
  await rowOf(other, /^Two/).hover()
  await settled(other)
  await list(other).getByRole('button', { name: 'Done with “Two”' }).click()
  expect(await pressed).toBe('Three')
  // The conversation is in front of the list again.
  await expect(list(page)).toBeHidden()
  await expect(page.locator('.listed [aria-current=true]')).toContainText('Three')
})

test('“Undo” leaves what another tab did since', async ({ page, create }) => {
  const bench = await create()
  await answered(bench, 'One')
  await bench.serve()
  await openTalk(page, bench)
  await openMore(page, 'One')
  await item(page, /^Tomorrow/).click()
  await expect(said(page)).toContainText('is put off until')
  const other = await page.context().newPage()
  await openTalk(other, bench)
  await list(other)
    .getByRole('button', { name: /^Later/ })
    .click()
  await openMore(other, 'One')
  await item(other, /^Next week/).click()
  await list(page)
    .getByRole('button', { name: /^Later/ })
    .click()
  await expect(rowOf(page, /^One/)).toContainText('Mon')
  await said(page).getByRole('button', { name: 'Undo' }).click()
  await expect(said(page)).toContainText('“One” was changed again since')
  await expect(titles(page, 'Later')).toHaveText(['One'])
})

test('the keyboard stays where somebody went on to write', async ({ page, create }) => {
  const bench = await create()
  await answered(bench, 'One', 'Two')
  await bench.serve()
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Two', 'One'])
  const { promise: goesOn, resolve: goOn } = Promise.withResolvers<void>()
  await page.route('**/api/conversations/*/attention', async (route) => {
    await goesOn
    await route.continue()
  })
  await rowOf(page, /^Two/).hover()
  await list(page).getByRole('button', { name: 'Done with “Two”' }).click()
  await field(page).click()
  goOn()
  await expect(said(page)).toContainText('“Two” is done.')
  await expect(titles(page, 'New')).toHaveText(['One'])
  await expect(field(page)).toBeFocused()
})

test('nothing takes back a removal that has begun, and what became of it is always said', async ({
  page,
  create,
}) => {
  const bench = await create()
  const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]
  await talksWithCopies(bench, [
    ['One', change, 'ready'],
    ['Two', change, 'ready'],
    ['Three', [{ say: 'Yes.' }], 'ready'],
  ])
  await bench.serve()
  await openTalk(page, bench)
  let answer = Promise.withResolvers<object>()
  await page.route('**/api/conversations/*/remove-copy', async (route) => {
    if (!route.request().postDataJSON()?.sure) return route.continue()
    await route.fulfill({ json: await answer.promise })
  })
  const button = (name: string) => said(page).getByRole('button', { name, exact: true })
  const remove = async (title: string) => {
    await settled(page)
    await rowOf(page, new RegExp(`^${title}`)).hover()
    await list(page)
      .getByRole('button', { name: `Done with “${title}”` })
      .click()
    await button('Remove the copy').click()
    await expect(said(page)).toContainText('Flab is removing its private copy…')
    await expect(said(page).getByRole('button')).toHaveCount(0)
  }
  await remove('One')
  const left = [{ path: 'worktree/locked', why: 'Permission denied' }]
  answer.resolve({ done: false, left })
  await expect(said(page)).toContainText('Still there: worktree/locked (Permission denied).')
  await expect(said(page)).not.toContainText('is removed')

  answer = Promise.withResolvers()
  await remove('Two')
  await rowOf(page, /^Three/).hover()
  await list(page).getByRole('button', { name: 'Done with “Three”' }).click()
  await expect(said(page)).toContainText('“Three” is done.')
  answer.resolve({ done: true })
  await expect(said(page)).toContainText('“Two”: Its private copy is removed.')
  await expect(said(page)).toContainText('“Three” is done.')
})

test('a removal without a clear answer is followed by looking, and never sent again', async ({
  page,
  create,
}) => {
  const bench = await create()
  const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]
  await talksWithCopies(bench, [
    ['One', change, 'ready'],
    ['Two', change, 'ready'],
    ['Three', change, 'ready'],
    ['Four', [{ say: 'Yes.' }], 'ready'],
  ])
  await bench.serve()
  await openTalk(page, bench)
  /** What becomes of the press, and what the looks after it wait for. */
  let press: 'lost on the way back' | 'lost on the way there' | 'going on' = 'lost on the way back'
  let look: Promise<unknown> = Promise.resolve()
  let sent = 0
  await page.route(/\/api\/conversations\/[^/?]+$/, async (route) => {
    await look
    await route.fallback()
  })
  await page.route('**/api/conversations/*/remove-copy', async (route) => {
    sent++
    if (!route.request().postDataJSON()?.sure) return route.continue()
    if (press !== 'lost on the way there') await route.fetch()
    if (press === 'going on') return route.fulfill({ json: { done: false, going_on: true } })
    await route.abort()
  })
  const button = (name: string) => said(page).getByRole('button', { name, exact: true })
  const finish = async (title: string) => {
    await settled(page)
    await rowOf(page, new RegExp(`^${title}`)).hover()
    await list(page)
      .getByRole('button', { name: `Done with “${title}”` })
      .click()
    await expect(said(page)).toContainText(`“${title}” is done.`)
  }
  const remove = async (title: string) => {
    sent = 0
    await finish(title)
    await expect(button('Remove the copy')).toBeVisible()
    const { promise, resolve } = Promise.withResolvers<void>()
    look = promise
    await button('Remove the copy').click()
    return resolve
  }

  // Flab did it, and nobody heard of it.
  let goOn = await remove('One')
  await expect(said(page)).toContainText('it isn’t known yet if its private copy was removed')
  await expect(button('Undo')).toHaveCount(0)
  goOn()
  await expect(said(page)).toContainText('Its private copy is removed.')
  await expect(said(page)).not.toContainText('isn’t known')
  await expect(button('Undo')).toBeVisible()
  // What would be lost, and the press.
  expect(sent).toBe(2)

  // Flab never heard of it.
  press = 'lost on the way there'
  goOn = await remove('Two')
  await expect(said(page)).toContainText('it isn’t known yet if its private copy was removed')
  goOn()
  await expect(said(page)).toContainText('Its private copy wasn’t removed.')
  expect(sent).toBe(2)

  // It takes longer than an answer waits, and somebody goes on with another one.
  press = 'going on'
  goOn = await remove('Three')
  await expect(said(page)).toContainText('Flab goes on removing its private copy.')
  await finish('Four')
  goOn()
  await expect(said(page)).toContainText('“Three”: Its private copy is removed.')
  await expect(said(page)).toContainText('“Four” is done.')
})

test('after an error, the list says its reason and what is known, and doesn’t send the press again', async ({
  page,
  create,
}) => {
  const bench = await create()
  const change: Step[] = [{ run: 'echo changed > greeting.txt' }, { say: 'Done' }]
  const [, two, three, four] = await talksWithCopies(bench, [
    ['One', change, 'ready'],
    ['Two', change, 'ready'],
    ['Three', change, 'ready'],
    ['Four', change, 'ready'],
  ])
  await bench.serve()
  await openTalk(page, bench)
  let sent = 0
  let isLost = false
  await page.route('**/api/conversations/*/remove-copy', async (route) => {
    if (!route.request().postDataJSON()?.sure) return route.continue()
    sent++
    if (isLost) return route.abort()
    await route.fulfill({ status: 500, json: { error: 'the disk is full' } })
  })
  const button = (name: string) => said(page).getByRole('button', { name, exact: true })
  const remove = async (title: string) => {
    await settled(page)
    await rowOf(page, new RegExp(`^${title}`)).hover()
    await list(page)
      .getByRole('button', { name: `Done with “${title}”` })
      .click()
    await expect(said(page)).toContainText(`“${title}” is done.`)
    await button('Remove the copy').click()
  }
  await remove('One')
  await expect(said(page)).toContainText('Its private copy wasn’t removed. The disk is full.')
  await expect(said(page)).not.toContainText('didn’t answer')
  await expect(button('Undo')).toBeVisible()

  // It was decided before it failed, so a part can be gone already.
  await page.route(`**/api/conversations/${two}`, async (route) => {
    const response = await route.fetch()
    const json = { ...(await response.json()), closing: 'remove_copy' }
    await route.fulfill({ response, json })
  })
  await remove('Two')
  await expect(said(page)).toContainText(
    'Its private copy isn’t all removed. Flab tries again later. The disk is full.',
  )
  await expect(said(page)).not.toContainText('wasn’t removed')
  await expect(button('Undo')).toHaveCount(0)

  // Nobody says how far it got.
  await page.route(`**/api/conversations/${three}`, (route) => route.abort())
  await remove('Three')
  await expect(said(page)).toContainText(
    'It isn’t known if its private copy was removed. The disk is full.',
  )
  // Longer than the pause between two looks.
  await page.waitForTimeout(5_000)
  expect(sent).toBe(3)

  // The connection drops while Flab still looks at the copy, and it decides after the first look.
  isLost = true
  let looks = 0
  await page.route(`**/api/conversations/${four}`, async (route) => {
    const response = await route.fetch()
    const at = '2026-01-01T00:00:00Z'
    const json = await response.json()
    if (sent < 4 || looks++ === 0) return route.fulfill({ response, json })
    await route.fulfill({
      response,
      json: { ...json, closing: 'remove_copy', copy_removed: { at, files: 1 } },
    })
  })
  await remove('Four')
  await expect(said(page)).toContainText('it isn’t known yet if its private copy was removed')
  await expect(said(page)).toContainText('Its private copy is removed.')
  expect(sent).toBe(4)
})

test('one put off comes back also if it is older than all that the list reads', async ({
  page,
  create,
}) => {
  const bench = await create()
  await answered(bench, 'One', 'Two')
  await bench.serve()
  // As if 500 others had begun since.
  await page.route(/\/api\/conversations\?limit=/, async (route) => {
    const response = await route.fetch()
    const all = await response.json()
    all.conversations = all.conversations.filter((one: { title: string }) => one.title !== 'One')
    await route.fulfill({ response, json: all })
  })
  const { conversations } = await bench.flab('conversations')
  const old = conversations.find((one: { title: string }) => one.title === 'One')
  await openTalk(page, bench)
  await expect(titles(page, 'New')).toHaveText(['Two'])
  const until = new Date(Date.now() + 8_000).toISOString()
  const status = await page.evaluate(
    async ([id, seen, until]) => {
      const answer = await fetch(`/api/conversations/${id}/attention`, {
        method: 'POST',
        headers: {
          Authorization: `Bearer ${localStorage.getItem('key')}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({ later: { seen, until } }),
      })
      return answer.status
    },
    [old.ref.id, old.mark, until],
  )
  expect(status).toBe(200)
  await expect(list(page).getByRole('button', { name: /^Later/ })).toBeVisible()
  await expect(titles(page, 'New')).toHaveText(['One', 'Two'], { timeout: 20_000 })
})

test('all of it works from the keyboard', async ({ page, create }) => {
  const bench = await create()
  await answered(bench, 'One', 'Two')
  await bench.serve()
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
  // An engine's script is over after its last turn, so this one has its own.
  const other = bench.engine('other', [[asks('make'), 'answered']])
  bench.changeSettings({ engines: { opencode: other } })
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
      await openMore(page, 'An answer')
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
    // The list is narrowest in windows of a middle width.
    for (const width of [320, 820, 1024]) {
      await resize(page, { width, height: 800 })
      await openList(page)
      const done = list(page).getByRole('button', { name: 'Done with “One”' })
      await expect(done).toBeInViewport({ ratio: 1 })
      expect(await lowControls(page)).toEqual([])
      expect(await sticksOut(page)).toEqual(fits)
    }
  })

  test('one tap finishes a conversation, and one opens what else can be done', async ({
    page,
    create,
    browserName,
  }) => {
    test.skip(browserName === 'firefox', 'It has no such pages')
    const bench = await create()
    await talks(bench, [
      ['One', [{ say: 'Yes.' }], 'ready'],
      ['Two', [{ say: 'Yes.' }], 'ready'],
    ])
    await bench.serve()
    await openTalk(page, bench)
    await openList(page)
    await settled(page)
    await list(page).getByRole('button', { name: 'Done with “One”' }).tap()
    await expect(said(page)).toContainText('“One” is done.')
    await expect(titles(page, 'New')).toHaveText(['Two'])
    await settled(page)
    await more(page, 'Two').tap()
    await expect(item(page, 'Pin')).toBeVisible()
  })
})
