/**
 * The notes of a goal on the page: a person writes them, lets a conversation write, sees what it
 * changed, and goes back.
 */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { resize, tool, untilItCounts } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { openList, strip, write } from './talking.ts'
import { asking, box, button, connect, Forkline, openThere, show } from './there.ts'
import { add, choose, item, itemTitle, openWork } from './work.ts'

test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

const pictures = process.env.PICTURES ?? 'test-results'
const dialog = (page: Page) => page.getByRole('dialog')
const news = (page: Page) => item(page).locator('#news')
const notes = (page: Page) => item(page).locator('#notes')
const inNotes = (page: Page, name: string | RegExp) =>
  notes(page).getByRole('button', { name, exact: typeof name === 'string' })
const typing = (page: Page) => dialog(page).getByRole('textbox', { name: 'Notes' })
const save = (page: Page) => dialog(page).getByRole('button', { name: 'Save', exact: true })

/** Opens Flab's form from the tool. */
async function openForm(page: Page, name: string) {
  await inNotes(page, name).click()
  await expect(dialog(page)).toBeVisible()
}

/** For the pictures: the first thing that a person sees at a goal. */
const top = (page: Page) =>
  item(page)
    .locator('header')
    .evaluate((one) => one.scrollIntoView())

/**
 * Starts a conversation on the goal, once the item shows what another place has changed. What comes
 * in above the button moves it, and a press that is on its way then does nothing.
 */
async function startOne(page: Page, shows: string) {
  await expect(notes(page)).toContainText(shows)
  // As long as a person holds a press.
  await item(page).getByRole('button', { name: 'Start one' }).click({ delay: 300 })
}

/** What a press would do counts only once the button was there to be read. */
async function ready(page: Page, name: string | RegExp) {
  const one = dialog(page).getByRole('button', { name })
  await expect(one).not.toHaveAttribute('aria-disabled', 'true')
  return one
}

/** As Flab's page does it, for what would take long with the mouse, or what another tab does. */
const post = (page: Page, path: string, body: object) =>
  page.evaluate(
    async ({ path, body }) => {
      const headers = {
        Authorization: `Bearer ${localStorage.getItem('key')}`,
        'Content-Type': 'application/json',
      }
      const answer = await fetch(path, { method: 'POST', headers, body: JSON.stringify(body) })
      if (!answer.ok) throw new Error(await answer.text())
      return answer.json()
    },
    { path, body },
  )

/** What an agent does that writes on this goal. */
const writes = (goal: string): Turns => [
  [
    {
      flab: [
        'write_notes',
        { goal, text: 'Euros first.\nTaxes come from the table of the shop.\n', revision: 1 },
      ],
    },
    {
      flab: [
        'add_below',
        { goal, title: 'Check the tax table', text: 'It has no row for Norway.' },
      ],
    },
    { say: 'I wrote it down.' },
  ],
]

/** With `writing`, the engine of the next conversation writes on the goal. */
async function begin(page: Page, bench: Bench, writing = false) {
  const goal = await add(bench, 'Move billing')
  if (writing) {
    // The script names the goal, whose id is known only now.
    const file = 'home/data/flab/settings.json'
    const { engines } = JSON.parse(readFileSync(bench.path(file), 'utf8'))
    bench.changeSettings({
      engines: { ...engines, opencode: bench.engine('talk', writes(goal)) },
    })
  }
  await bench.serve()
  await openWork(page, bench)
  await post(page, '/api/work', { text: 'Change the schema', product: 'shop', part_of: goal })
  await choose(page, /^Move billing/)
  await expect(notes(page)).toContainText('Nothing is written down yet.')
  return goal
}

test('notes are written, a conversation may write them, and each change can be undone', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  const goal = await begin(page, bench, true)

  await inNotes(page, 'Write notes').click()
  await expect(typing(page)).toBeFocused()
  await typing(page).fill('Euros first.\n')
  // Closing loses nothing.
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await page.reload()
  await choose(page, /^Move billing/)
  await inNotes(page, 'Write notes').click()
  await expect(typing(page)).toHaveValue('Euros first.\n')
  await save(page).click()
  await expect(dialog(page).getByRole('status')).toHaveText('Saved.')

  await expect(dialog(page)).toContainText('Flab filters no secrets out')
  await expect(dialog(page)).toContainText('at most 30 changes and 20 items in an hour')
  await (await ready(page, 'Allow conversations on this goal to write')).click()
  await expect(dialog(page)).toContainText('may write these notes and add work items')
  await page.screenshot({ path: `${pictures}/notes-form.png` })
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await expect(notes(page)).toContainText('Euros first.')
  await expect(notes(page)).toContainText('by you.')
  // What the person wrote themselves is no news to them.
  await expect(news(page)).toBeHidden()

  // A new conversation on the goal gets it, and its notes, as cards that the person sees first.
  await item(page).getByRole('button', { name: 'Start one' }).click()
  await expect(strip(page)).toContainText('Work item: Move billing')
  await expect(strip(page)).toContainText('Notes of the goal: Move billing')
  await write(page, 'Look at the taxes')

  await expect(news(page)).toContainText('The notes changed once, by an agent in')
  await expect(news(page)).toContainText('Taxes come from the table of the shop.')
  await expect(news(page)).toContainText('An agent added a work item:')
  await expect(notes(page)).toContainText('by an agent in “Look at the taxes”')
  await top(page)
  await page.screenshot({ path: `${pictures}/notes-news.png` })
  // It stays after a reload, though the person has seen it now.
  await page.reload()
  await choose(page, /^Move billing/)
  await expect(news(page)).toContainText('The notes changed once')

  // The item says who added it, once, and leads there.
  await news(page).getByRole('button', { name: 'Check the tax table' }).click()
  await expect(itemTitle(page)).toHaveText('Check the tax table')
  await expect(item(page).locator('header')).toContainText(
    'Added by an agent in “Look at the taxes”',
  )
  await expect(item(page).locator('#item')).not.toContainText('Made from a conversation', {
    useInnerText: true,
  })
  await page.screenshot({ path: `${pictures}/notes-added.png` })
  await item(page).getByRole('button', { name: 'Open it', exact: true }).click()

  await inNotes(page, 'Versions').click()
  const versions = dialog(page).locator('.versions')
  await expect(versions.getByRole('listitem')).toHaveCount(2)
  await versions.getByText('What it changed').first().click()
  await expect(versions).toContainText('Taxes come from the table of the shop.')
  await page.screenshot({ path: `${pictures}/notes-versions.png` })
  await (await ready(page, 'Back to revision 1')).click()
  await expect(dialog(page).getByRole('status')).toContainText('as in revision 1 again')
  await expect(typing(page)).toHaveValue('Euros first.\n')

  // Somebody was faster: nothing that was typed goes, and both are there to see.
  await typing(page).fill('Euros first.\nAsk the bank about fees.\n')
  await post(page, `/api/work/${goal}/notes/change`, { text: 'Dollars first.\n', revision: 3 })
  await expect(dialog(page).getByRole('alert')).toContainText('nothing of yours is saved yet')
  await expect(typing(page)).toHaveValue('Euros first.\nAsk the bank about fees.\n')
  await expect(dialog(page)).toContainText('Dollars first.')
  await page.screenshot({ path: `${pictures}/notes-both.png` })
  await (await ready(page, 'Put mine in its place')).click()
  await expect(dialog(page).getByRole('status')).toHaveText('Saved.')

  await (await ready(page, 'Take it back')).click()
  await expect(dialog(page)).toContainText('Only you write these notes.')
  await dialog(page).getByRole('button', { name: 'Close' }).click()
  await expect(notes(page)).toContainText('Only you write these notes.')

  // Two days later, what was seen isn't new any more.
  await page.clock.install({ time: Date.now() + 2 * 86_400_000 })
  await page.reload()
  await choose(page, /^Move billing/)
  await expect(notes(page)).toContainText('Ask the bank about fees.')
  await expect(news(page)).not.toContainText('The notes changed')
})

test('the first press counts when the dialog moved after the button was ready', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  await begin(page, bench)
  await inNotes(page, 'Write notes').click()
  const yes = await ready(page, 'Allow conversations on this goal to write')
  // The dialog is in the middle, so it moves with the size of the window.
  await page.setViewportSize({ width: 1280, height: 800 })
  // A person presses after they saw it there, which takes longer than the wait.
  await untilItCounts(yes)
  await yes.click()
  await expect(dialog(page)).toContainText('may write these notes and add work items')
})

test('it says that it is saved once the form shows what was saved', async ({ page, create }) => {
  const bench = await create()
  await begin(page, bench)
  await inNotes(page, 'Write notes').click()
  await expect(typing(page)).toBeFocused()
  await typing(page).fill('Euros first.\n')
  // What Flab saved takes a while to be read again.
  const { promise, resolve: arrive } = Promise.withResolvers<void>()
  let reads = 0
  await page.route(/\/notes\?versions=true/, async (route) => {
    reads++
    await promise
    await route.continue()
  })
  await save(page).click()
  await expect.poll(() => reads).toBeGreaterThan(0)
  // "Saved." here would be next to what was there before, and the buttons would be switched off
  // again right after it, when the rest arrives.
  await expect(dialog(page).getByRole('status')).toHaveText('')
  arrive()
  await expect(dialog(page).getByRole('status')).toHaveText('Saved.')
  await expect(dialog(page)).toContainText('Last changed by you')
  await (await ready(page, 'Allow conversations on this goal to write')).click()
  await expect(dialog(page)).toContainText('may write these notes and add work items')
})

test('taking it back counts right after something wrote the notes', async ({ page, create }) => {
  const bench = await create()
  const goal = await begin(page, bench)
  await inNotes(page, 'Write notes').click()
  await (await ready(page, 'Allow conversations on this goal to write')).click()
  const back = await ready(page, 'Take it back')
  // Pressed in the moment in which the new revision shows, as with something that writes again and
  // again.
  await back.evaluate((button: HTMLButtonElement) => {
    const pressed = new Promise<void>((resolve) => {
      new MutationObserver((_, observer) => {
        if (!button.closest('dialog')?.textContent?.includes('Revision 1')) return
        observer.disconnect()
        button.click()
        resolve()
      }).observe(document.body, { subtree: true, childList: true, characterData: true })
    })
    Object.assign(window, { pressed })
  })
  await post(page, `/api/work/${goal}/notes/change`, { text: 'Euros first.\n', revision: 0 })
  await page.evaluate(() => (window as unknown as { pressed: Promise<void> }).pressed)
  await expect(dialog(page)).toContainText('Only you write these notes.')
  const allowed = await page.evaluate(async (goal) => {
    const headers = { Authorization: `Bearer ${localStorage.getItem('key')}` }
    return (await (await fetch(`/api/work/${goal}/notes`, { headers })).json()).allowed
  }, goal)
  expect(allowed).toBeFalsy()
})

test('a conversation is started also when the item hears late of what another place wrote', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  const goal = await begin(page, bench)
  const gate = Promise.withResolvers<void>()
  await page.route(/\/notes\?versions=true/, async (route) => {
    await gate.promise
    await route.continue()
  })
  await post(page, `/api/work/${goal}/notes/change`, { text: 'Euros first.\n', revision: 0 })
  // Flab's answer comes a second later, or as soon as the button is pressed.
  const button = item(page).getByRole('button', { name: 'Start one' })
  await button.evaluate((one) => {
    const pressed = new Promise((resolve) => one.addEventListener('pointerdown', resolve))
    Object.assign(window, { pressed })
  })
  void button
    .evaluate(() => (window as unknown as { pressed: Promise<unknown> }).pressed)
    .then(() => gate.resolve())
    .catch(() => {})
  setTimeout(gate.resolve, 1_000)
  await startOne(page, 'Euros first.')
  await expect(strip(page)).toContainText('Notes of the goal')
})

test('a run says what its workers got of the goal', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  const goal = await begin(page, bench)
  await post(page, `/api/work/${goal}/notes/change`, { text: 'Euros first.\n', revision: 0 })
  // It moves what is below when the item hears of it.
  await expect(notes(page)).toContainText('Euros first.')
  await item(page)
    .locator('#around')
    .getByRole('button', { name: /^Change the schema/ })
    .click()
  await expect(itemTitle(page)).toHaveText('Change the schema')
  await item(page).getByRole('button', { name: 'Start a run' }).click()
  await page.getByRole('button', { name: 'Start the run' }).click()
  const run = tool(page, 'Run')
  await run.getByText('What its workers got of the goal “Move billing”').click()
  await expect(run.getByRole('region', { name: 'The goal as the workers got it' })).toContainText(
    'Euros first.',
  )
  await expect(run.locator('body')).toContainText('revision 1 of the notes')
  await run
    .getByRole('region', { name: 'The goal as the workers got it' })
    .evaluate((element) => element.scrollIntoView({ block: 'end' }))
  await page.screenshot({ path: `${pictures}/notes-run.png` })
})

test('a foreman elsewhere gets the goal and its notes into the field', async ({ page, create }) => {
  const fake = new Forkline()
  stop = await fake.start()
  asking(fake, {})
  fake.set('r1', 'completed')
  const bench = await create()
  connect(bench, fake)
  const goal = await add(bench, 'Move billing')
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await openThere(page, bench)
  await post(page, `/api/work/${goal}/change`, {
    revision: 1,
    links: [
      { url: 'https://forkline.example/runs/r1', title: 'Foreman', connection: 'fl', id: 'r1' },
    ],
  })
  await post(page, '/api/work', { text: 'Change the schema', part_of: goal })
  await post(page, `/api/work/${goal}/notes/change`, { text: 'Euros first.\n', revision: 0 })
  await show(page, 'r1')
  await button(page, 'Put them into the field').click()
  await expect(box(page)).toHaveValue(/goal that the work is for[\s\S]*Move billing/)
  await expect(box(page)).toHaveValue(/<notes-[0-9a-f]{8}>\nEuros first\.\n<\/notes-/)
  expect(fake.posted).toEqual([])
  await page.screenshot({ path: `${pictures}/notes-there.png` })
})

test.describe('with a finger', () => {
  test.use({ hasTouch: true })
  for (const theme of ['paper', 'night']) {
    test(`notes can be read, and fit, in ${theme}`, async ({ page, create }) => {
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await page.setViewportSize({ width: 1440, height: 900 })
      const bench = await create()
      const goal = await begin(page, bench, true)
      await post(page, `/api/work/${goal}/notes/change`, { text: 'Euros first.\n', revision: 0 })
      await post(page, `/api/work/${goal}/notes/allow`, {})
      await startOne(page, 'may write these notes')
      await expect(strip(page)).toContainText('Notes of the goal')
      await write(page, 'Look at the taxes')
      await expect(news(page)).toContainText('The notes changed once')
      // For 5 seconds after somebody sent something, Flab does no action that a tool asks for.
      await page.waitForTimeout(5_500)

      const check = async (target: Parameters<typeof expectReadable>[0]) => {
        await expectReadable(target)
        expect(await lowControls(target)).toEqual([])
        expect(await sticksOut(target)).toEqual(fits)
      }
      const panels = page.getByRole('group', { name: 'Panels' })
      for (const [width, height] of [
        [1440, 900],
        [1280, 720],
        [390, 844],
      ] as const) {
        await resize(page, { width, height })
        const isPhone = width < 500
        if (isPhone) await openList(page)
        if (isPhone) await panels.getByRole('button', { name: 'Work item', exact: true }).click()
        const one = await frameOf(page, 'Work item')
        await top(page)
        await check(one)
        await page.screenshot({ path: `${pictures}/goal-${theme}-${width}.png` })
        await inNotes(page, 'Versions').scrollIntoViewIfNeeded()
        await page.screenshot({ path: `${pictures}/goal-${theme}-${width}-notes.png` })
        await openForm(page, 'Write notes')
        await expect(typing(page)).toBeVisible()
        await check(page)
        await page.screenshot({ path: `${pictures}/form-${theme}-${width}.png` })
        await typing(page).fill('Euros first.\nMine.\n')
        const now = await page.evaluate(async (goal) => {
          const headers = { Authorization: `Bearer ${localStorage.getItem('key')}` }
          return (await fetch(`/api/work/${goal}/notes`, { headers })).json()
        }, goal)
        await post(page, `/api/work/${goal}/notes/change`, {
          text: `${now.text}Theirs at ${width}.\n`,
          revision: now.revision,
        })
        await expect(dialog(page).getByRole('alert')).toBeVisible()
        await check(page)
        await page.screenshot({ path: `${pictures}/both-${theme}-${width}.png` })
        await dialog(page).getByRole('button', { name: 'Take theirs' }).click()
        await dialog(page).getByRole('button', { name: 'Close' }).click()
        await openForm(page, 'Take back the yes')
        await check(page)
        await page.screenshot({ path: `${pictures}/writers-${theme}-${width}.png` })
        await dialog(page).getByRole('button', { name: 'Close' }).click()
      }
    })
  }
})

test('the notes with the keyboard alone', async ({ page, create }) => {
  const bench = await create()
  await begin(page, bench)
  await inNotes(page, 'Write notes').focus()
  await page.keyboard.press('Enter')
  await expect(typing(page)).toBeFocused()
  await page.keyboard.type('Euros first.')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Tab')
  await expect(save(page)).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByRole('status')).toHaveText('Saved.')
  const yes = await ready(page, 'Allow conversations on this goal to write')
  await yes.focus()
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toContainText('may write these notes')
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toHaveCount(0)

  // Where somebody comes to say yes or no, nothing is pressed by accident.
  await inNotes(page, 'Take back the yes').focus()
  await page.keyboard.press('Enter')
  await expect(dialog(page).getByRole('heading', { name: 'Who can write' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(await ready(page, 'Take it back')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(dialog(page)).toContainText('Only you write these notes.')
  await page.keyboard.press('Escape')

  await inNotes(page, 'Versions').focus()
  await page.keyboard.press('Enter')
  await expect(dialog(page).locator('summary', { hasText: 'Versions' })).toBeFocused()
})

test('what is selected in the notes of a goal is kept in the product', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create()
  await begin(page, bench)
  await inNotes(page, 'Write notes').click()
  await typing(page).fill('Euros first.\nTaxes come from the table.\n')
  await save(page).click()
  await expect(dialog(page).getByRole('status')).toHaveText('Saved.')
  // Also what is read again after the save is there, so the selection stays.
  await expect(dialog(page)).toContainText('Revision 1')
  await typing(page).evaluate((field: HTMLTextAreaElement) => field.setSelectionRange(13, 39))
  const keep = dialog(page).getByRole('button', { name: 'Keep in the product' })
  await keep.focus()
  await page.keyboard.press('Enter')

  const form = page.getByRole('dialog', { name: 'New note' })
  await expect(form.getByLabel('Text')).toHaveValue('Taxes come from the table.')
  await expect(form.getByLabel('Title')).toHaveValue('Move billing')
  await form.getByLabel('Product').selectOption('shop')
  await form.getByRole('button', { name: 'Show what changes' }).click()
  await page
    .getByRole('dialog', { name: /^Commit the note/ })
    .getByRole('button', { name: 'Commit it' })
    .click()
  await expect(form).toBeHidden()
  await expect(dialog(page)).toContainText('Kept as the note shop/move-billing.')
  const note = readFileSync(bench.path('flab/products/shop/notes/move-billing.md'), 'utf8')
  expect(note).toBe('---\ntitle: "Move billing"\n---\n\nTaxes come from the table.\n')
})
