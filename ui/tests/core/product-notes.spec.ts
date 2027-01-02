/**
 * The notes of products: files in the Flab repository that a person finds in Work and on the page of
 * a repository, and reads in full. See `docs/decisions/0106-notes-of-a-product.md`.
 */
import { readFileSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'
import { command, pressToOpen, resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, press, question, start, test, viewer } from './base.ts'
import { approve, type Bench, write } from './bench.ts'
import {
  asked,
  asks,
  click,
  field,
  letItAsk,
  more,
  openTalk,
  write as say,
  strip,
  talk,
} from './talking.ts'
import { add, choose, item, openWork } from './work.ts'

export const round = `---
title: Round once, at the total
about: [src/receipt.rs, 'src/tax/**']
from: [https://github.com/acme/shop/pull/7, github.com/acme/shop@4f1c2ab]
question: Where do we round?
options: [Each line, The total]
answer: The total
---

Rounding each line loses a cent on **long** receipts.
`

export function addNotes(bench: Bench) {
  bench.write('flab/products/shop/notes/round-once.md', round)
  bench.write(
    'flab/products/shop/notes/money.md',
    'Amounts are integers of the smallest unit. <img src=x onerror=alert(1)>\n',
  )
  bench.write('flab/products/shop/notes/old-orders.md', '---\ntags: [x]\nabout: src\n---\nx\n')
  bench.commit('flab')
}

/** The pictures, if somebody wants them: `PICTURES=<folder>`. */
export async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  // The frames are processes of their own, and paint a moment later.
  await page.waitForTimeout(1_000)
  await page.screenshot({ path: `${folder}/${name}.png` })
}

const notes = (page: Page) => tool(page, 'Product notes')
const note = (page: Page) => tool(page, 'Product note')
const rows = (page: Page) => notes(page).getByRole('list', { name: 'Notes' }).getByRole('listitem')

test('Work has no panel for notes while there are none', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)
  await expect(slot(page, 'Conversation')).toBeVisible()
  await expect(slot(page, 'Product notes')).toHaveCount(0)

  // One that was written in an editor comes by itself, and isn't committed yet.
  bench.write('flab/products/shop/notes/new.md', 'In cents.\n')
  await expect(rows(page)).toHaveText(/new.*shop.*Not committed/s)
})

test('a note that was written in an editor is found and read in Work', async ({ page, create }) => {
  const bench = await create()
  addNotes(bench)
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)

  await expect(rows(page)).toHaveCount(3)
  await expect(rows(page).filter({ hasText: 'Round once' })).toContainText('Decided: The total')
  await expect(rows(page).filter({ hasText: 'old-orders' })).toContainText('Mistakes')
  await picture(page, 'notes-in-work')

  // A word of its text, and one that no note has.
  const search = notes(page).getByRole('searchbox', { name: 'Search the notes' })
  await search.fill('long RECEIPTS')
  await expect(rows(page)).toHaveCount(1)
  await search.fill('euros')
  await expect(notes(page).getByText('No note has all of these words.')).toBeVisible()
  await search.fill('cent')
  await expect(rows(page)).toHaveCount(1)

  await rows(page)
    .getByRole('button', { name: /Round once/ })
    .click()
  await expect(note(page).getByRole('heading', { name: 'Round once, at the total' })).toBeVisible()
  await expect(note(page).getByText('The total (chosen)')).toBeVisible()
  await expect(note(page).getByText('src/tax/**', { exact: true })).toBeVisible()
  await expect(note(page).getByText('github.com/acme/shop@4f1c2ab')).toBeVisible()
  await expect(note(page).getByRole('region', { name: 'History' })).toContainText('Someone: Work')
  await picture(page, 'one-note')

  await search.fill('')
  await rows(page).getByRole('button', { name: /money/ }).click()
  // HTML in a note is text.
  await expect(note(page).getByText('<img src=x onerror=alert(1)>')).toBeVisible()
  await rows(page)
    .getByRole('button', { name: /old-orders/ })
    .click()
  await expect(note(page).getByText('It has mistakes, so no agent gets it.')).toBeVisible()
  await expect(note(page).getByText('Line 3: `about` should be a list.')).toBeVisible()
  await expect(note(page).getByRole('region', { name: 'Good to know' })).toContainText('`tags`')
})

test('the page of a repository has the notes of its products', async ({ page, create }) => {
  const bench = await create({ products: ['shop', 'web'] })
  addNotes(bench)
  bench.write('flab/products/web/notes/other.md', 'Of another one.\n')
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#repository/example.com%2Fshop', page.url()).href)
  await expect(rows(page)).toHaveCount(3)
  await expect(notes(page).getByText('other')).toHaveCount(0)
})

const form = (page: Page) => page.getByRole('dialog', { name: /^(New note|Note )/ })
const plan = (page: Page) => page.getByRole('dialog', { name: /^Commit the note/ })
const log = (bench: Bench) => bench.git('flab', 'log', '-1', '--format=%s', '--name-only')

test('a note is written in the form, with the difference before the commit', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await command(page, 'New product note')
  await form(page).getByLabel('Title').fill('Round once, at the total')
  await expect(form(page).getByLabel('Name of the file')).toHaveValue('round-once-at-the-total')
  await form(page).getByLabel('Text').fill('Rounding each line loses a cent.')
  await expect(form(page).getByLabel('Question')).toBeHidden()
  await form(page).getByText('This is a decision').click()
  await form(page).getByLabel('Question').fill('Where do we round?')

  // Closed, and what was typed is still there.
  await form(page).getByRole('button', { name: 'Keep for later' }).click()
  await command(page, 'New product note')
  await expect(form(page).getByLabel('Question')).toHaveValue('Where do we round?')

  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await expect(plan(page)).toContainText('Add the note round-once-at-the-total of shop')
  await expect(plan(page)).toContainText('Rounding each line loses a cent.')
  await picture(page, 'form-new-with-difference')
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect(note(page).getByRole('heading', { name: 'Round once, at the total' })).toBeVisible()
  expect(log(bench)).toBe(
    'Add the note round-once-at-the-total of shop\n\nproducts/shop/notes/round-once-at-the-total.md',
  )

  // Somebody writes into the file while the form is open.
  await note(page).getByRole('button', { name: 'Edit' }).click()
  await expect(form(page).getByLabel('Question')).toHaveValue('Where do we round?')
  await form(page).getByLabel('Answer').fill('At the total')
  const file = 'flab/products/shop/notes/round-once-at-the-total.md'
  bench.write(file, '---\ntags: [money]\n---\nIn an editor.\n')
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  const both = page.getByRole('dialog', { name: 'The file has changed' })
  await expect(both).toContainText('In an editor.')
  await both.getByRole('button', { name: 'Take the file, and forget mine' }).click()
  await expect(form(page).getByLabel('Text')).toHaveValue('In an editor.\n')
  await form(page).getByLabel('Text').fill('In an editor, and in the form.\n')
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await expect(plan(page)).toContainText('and in the form.')
  await picture(page, 'form-change-with-difference')
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect(plan(page)).toBeHidden()
  await expect(form(page)).toBeHidden()
  expect(bench.git('flab', 'status', '--porcelain', '--', 'products/shop/notes')).toBe('')
  expect(readFileSync(bench.path(file), 'utf8')).toContain('tags: [money]')
})

test('a note says which files changed since it was confirmed, and one press ends it', async ({
  page,
  create,
}) => {
  const bench = await create()
  const shown = note(page).locator('body')
  bench.write('shop/src/tax.rs', 'fn tax() {}\n')
  bench.write('shop/src/sum.rs', 'fn sum() {}\n')
  bench.git('shop', 'add', '.')
  bench.git('shop', 'commit', '-qm', 'Add the sources')
  bench.write(
    'flab/products/shop/notes/round.md',
    '---\ntitle: Round once\nabout: [src/tax.rs, src/sum.rs, old/gone.rs]\n---\nRound once.\n',
  )
  bench.commit('flab')
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)
  await rows(page)
    .getByRole('button', { name: /Round once/ })
    .click()
  await expect(shown).toContainText('Nobody has confirmed it yet.')
  await expect(shown).toContainText('No file matches “old/gone.rs”.')

  const stillRight = note(page).getByRole('button', { name: 'Still right' })
  await stillRight.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByText('“Round once” is still right, and that is committed.')).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(shown).toContainText('No file that this is about changed since')
  await expect(stillRight).toHaveCount(0)
  expect(log(bench)).toBe('Confirm the note round of shop\n\nproducts/shop/notes/round.md')

  bench.write('shop/src/tax.rs', 'fn tax() { 1; }\n')
  bench.git('shop', 'mv', 'src/sum.rs', 'src/total.rs')
  bench.git('shop', 'commit', '-qam', 'Change them')
  await page.reload()
  await rows(page)
    .getByRole('button', { name: /Round once/ })
    .click()
  await expect(rows(page)).toContainText('2 files changed since confirmed')
  await expect(shown).toContainText('2 files that this is about changed since')
  await expect(shown).toContainText('src/sum.rs is now src/total.rs')
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      const frame = await frameOf(page, 'Product note')
      expect(await sticksOut(frame)).toEqual(fits)
      expect(await lowControls(frame)).toEqual([])
      await expectReadable(frame)
      await stillRight.scrollIntoViewIfNeeded()
      await picture(page, `outdated-${width}-${scheme}`)
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })

  // The form has the new name, and nothing is saved until the person agrees.
  await note(page).getByRole('button', { name: 'Use the new path' }).click()
  await expect(form(page).getByLabel('What it is about')).toHaveValue(
    'src/tax.rs\nsrc/total.rs\nold/gone.rs',
  )
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect(shown).toContainText('No file that this is about changed since')
})

test('a conversation ends as a note', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ say: 'We round once.' }], [{ say: 'Round at the total, never per line.' }]],
  })
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)
  const talk = tool(page, 'Conversation')
  await field(page).fill('How do we round?')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(talk.getByText('We round once.')).toBeVisible()

  await more(page, 'Next step…')
  const next = page.getByRole('dialog', { name: 'Next step' })
  await next.getByLabel('A note of a product').check()
  await expect(next.getByLabel('Text')).toHaveValue('We round once.')
  await next.getByRole('button', { name: 'Let the engine write it' }).click()
  await expect(next.getByLabel('Text')).toHaveValue('Round at the total, never per line.')
  await next.getByLabel('Title').fill('Rounding')
  await next.getByRole('button', { name: 'Go on to the note' }).click()

  await expect(form(page).getByLabel('Text')).toHaveValue('Round at the total, never per line.')
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect.poll(() => log(bench)).toContain('Add the note rounding of shop')
})

test('the form and the page of a note fit a phone and a wide screen', async ({ page, create }) => {
  const bench = await create()
  addNotes(bench)
  bench.write(
    'flab/products/shop/notes/long.md',
    `---\nfrom: ['https://github.com/acme/shop/pull/7#${'a'.repeat(120)}']\n---\nx\n`,
  )
  await bench.serve()
  await bench.openToday(page)
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await resize(page, { width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      await command(page, 'New product note')
      const dialog = form(page)
      await expect(dialog.getByRole('heading')).toBeInViewport()
      await expect(dialog.getByRole('button', { name: 'Show what changes' })).toBeInViewport()
      await expect(dialog.getByLabel('Title')).toBeFocused()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      for (const field of await dialog.locator('input, select, textarea, summary, button').all()) {
        if (await field.isVisible()) {
          expect((await field.boundingBox())?.height).toBeGreaterThanOrEqual(44)
        }
      }
      await picture(page, `form-${width}-${scheme}`)
      await dialog.getByText('This is a decision').click()
      await dialog.getByText('Where it came from').click()
      await dialog.getByLabel('Addresses, one on each line').scrollIntoViewIfNeeded()
      await expect(dialog.getByRole('heading')).toBeInViewport()
      await expect(dialog.getByRole('button', { name: 'Show what changes' })).toBeInViewport()
      await dialog.getByRole('button', { name: 'Throw away' }).click()
      await expect(dialog).toBeHidden()
    }
  }
})

test('the page of a note has nothing wider than its panel', async ({ page, create }) => {
  const bench = await create()
  addNotes(bench)
  bench.write(
    'flab/products/shop/notes/round-once.md',
    round.replace('pull/7', `pull/7#${'a'.repeat(120)}`),
  )
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)
  await rows(page)
    .getByRole('button', { name: /Round once/ })
    .click()
  await expect(note(page).getByRole('heading', { name: 'Round once, at the total' })).toBeVisible()
  // Said once, at the option that it is.
  await expect(note(page).getByText('The total (chosen)')).toBeVisible()
  await expect(note(page).getByText('Answer:')).toHaveCount(0)
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await resize(page, { width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      const frame = await frameOf(page, 'Product note')
      expect(await sticksOut(frame)).toEqual(fits)
      expect(await lowControls(frame)).toEqual([])
      await expectReadable(frame)
      await note(page).getByText('Came from').scrollIntoViewIfNeeded()
      await picture(page, `note-${width}-${scheme}`)
    }
  }
})

const aboutReceipts = `---
title: Receipts add up
about: [greeting.txt]
---

Never round a line.
`

/** `greeting.txt` is a file of the product's repository. */
function addForAgents(bench: Bench) {
  bench.write('flab/products/shop/notes/receipts.md', aboutReceipts)
  bench.write('flab/products/shop/notes/money.md', 'Amounts are integers.\n')
  bench.commit('flab')
}

const run = (bench: Bench, id: string) =>
  JSON.parse(readFileSync(bench.path(`home/data/flab/runs/${id}/run.json`), 'utf8')) as {
    notes?: string
  }

test('the form for a run lists no notes if no agent works in the factory', async ({
  page,
  create,
}) => {
  const bench = await create({
    factory:
      "name: feature\nstart: build\nstages:\n  build: { run: 'true', next: { passed: done, failed: stopped } }\n",
  })
  addForAgents(bench)
  await bench.serve()
  await bench.open(page)
  const listed = page.waitForResponse(/\/api\/runs\/notes$/)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog', { name: 'Start a run' })
  await dialog.getByLabel('What to do').fill('Change greeting.txt')
  expect((await (await listed).json()).notes).toEqual([])
  await expect(dialog.getByRole('button', { name: 'Start the run' })).toHaveAttribute(
    'aria-disabled',
    'false',
  )
  await expect(dialog.getByText('Notes that go along')).toHaveCount(0)
})

test('the form for a run shows the notes that go along, and one can be taken off', async ({
  page,
  create,
}) => {
  const bench = await create()
  addForAgents(bench)
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog', { name: 'Start a run' })
  await dialog.getByLabel('What to do').fill('Change greeting.txt')
  await expect(dialog.getByText('Notes that go along: Receipts add up')).toBeVisible()
  await dialog.getByText('Notes that go along').click()
  await expect(dialog).toContainText('Of one more they get the name')
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      await dialog.getByLabel('Receipts add up').scrollIntoViewIfNeeded()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await picture(page, `start-${width}-${scheme}`)
    }
  }
  // In a window that changed its size, the first press doesn’t count, so it opens anew.
  await page.keyboard.press('Escape')
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.getByRole('button', { name: 'Start a run' }).click()
  await dialog.getByText('Notes that go along').click()
  await dialog.getByLabel('Receipts add up').uncheck()
  await expect(dialog.getByText('Notes that go along: none')).toBeVisible()
  const start = dialog.getByRole('button', { name: 'Start the run' })
  // It waits a moment after something came or moved.
  await expect(start).toHaveAttribute('aria-disabled', 'false')
  await start.click()
  await expect(dialog).toBeHidden()
  await expect.poll(async () => ((await bench.flab('list')).runs as unknown[]).length).toBe(1)
  const [started] = (await bench.flab('list')).runs as { ref: { id: string } }[]
  const notes = run(bench, started?.ref.id ?? '').notes
  expect(notes).toContain('- receipts: Receipts add up')
  expect(notes).not.toContain('Never round a line.')
})

test('a new conversation has the notes of its product on a card, which can be taken off', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Fine.' }]] })
  addForAgents(bench)
  await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL('/#work', page.url()).href)
  const card = page.getByText('Notes of shop')
  await expect(card).toBeVisible()
  await picture(page, 'talk-card')
  await field(page).fill('How do we round?')
  await page.getByRole('button', { name: 'Send' }).click()
  await expect(tool(page, 'Conversation').getByText('Fine.')).toBeVisible()
  await expect.poll(() => readFileSync(bench.path('talk.json'), 'utf8')).toContain('- money')
})

test('a run on what a stranger wrote takes no note unless it is ticked', async ({
  page,
  create,
}) => {
  const bench = await create()
  addForAgents(bench)
  await bench.serve()
  await bench.open(page)
  // What the core says then is tested with it. This is about the form.
  await page.route('**/api/runs/notes', async (route) => {
    const response = await route.fetch()
    const notes = [
      { name: 'money', title: 'money' },
      { name: 'receipts', title: 'Receipts add up' },
    ]
    await route.fulfill({ response, json: { notes, listed: 0, is_stranger: true, seen: 'x' } })
  })
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog', { name: 'Start a run' })
  await dialog.getByLabel('What to do').fill('Change greeting.txt')
  await dialog.getByText('Notes that go along: none').click()
  await expect(dialog).toContainText('has something of a stranger’s branch')
  await expect(dialog.getByLabel('money')).not.toBeChecked()
  await dialog.getByLabel('money').check()
  await expect(dialog.getByText('Notes that go along: money')).toBeVisible()
  await picture(page, 'start-stranger')
  const asked = page.waitForRequest(
    (request) => request.url().endsWith('/api/runs') && request.method() === 'POST',
  )
  const start = dialog.getByRole('button', { name: 'Start the run' })
  await expect(start).toHaveAttribute('aria-disabled', 'false')
  await start.click()
  expect((await asked).postDataJSON().notes).toEqual({ seen: 'x', ticked: ['money'] })
  await expect(dialog.getByRole('alert')).toContainText('Other notes of the product')
  // The page asks again by itself, and the core stops after the test.
  await page.unrouteAll({ behavior: 'wait' })
})

const attached = (page: Page) => page.getByRole('dialog', { name: /^Notes of products on/ })

test('a note is put on a work item with the keyboard, and its agents get it in full', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Fine.' }]] })
  addForAgents(bench)
  const id = await add(bench, 'Say something nice', '--product', 'shop')
  await bench.serve(undefined, [])
  await openWork(page, bench)
  await choose(page, 'Say something nice')
  const press = item(page).getByRole('button', { name: 'Put notes on it' })
  await press.press('Enter')
  await expect(attached(page).getByLabel('Note')).toBeFocused()
  await attached(page).getByLabel('Note').selectOption({ label: 'money (shop)' })
  await page.keyboard.press('Tab')
  await expect(attached(page).getByRole('button', { name: 'Put it on' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(attached(page).getByRole('list', { name: 'Notes on it' })).toContainText('money')
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      await expect(attached(page).getByRole('button', { name: 'Close' })).toBeInViewport()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      for (const field of await attached(page).locator('select, button').all()) {
        expect((await field.boundingBox())?.height).toBeGreaterThanOrEqual(44)
      }
      await picture(page, `attach-${width}-${scheme}`)
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })
  await page.keyboard.press('Escape')
  await expect(item(page).getByRole('button', { name: 'Change the notes on it' })).toBeVisible()
  await expect(item(page).getByRole('list', { name: 'Notes of products' })).toContainText('money')
  await picture(page, 'work-item-notes')

  // A new conversation on it has the note on a card of its own, to take off.
  await command(page, 'New conversation on “Say something nice”')
  await expect(page.getByText('Note of shop: money')).toBeVisible()
  await expect(page.getByText('Notes of shop')).toBeVisible()
  await picture(page, 'talk-item-notes')

  // The form for a run shows it too.
  await command(page, 'Go to Work')
  await item(page).getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog', { name: 'Start a run' })
  await expect(dialog.getByText('Notes that go along: money')).toBeVisible()
  await dialog.getByText('Notes that go along').click()
  await dialog.getByLabel('Note to add').selectOption({ label: 'Receipts add up (shop)' })
  await dialog.getByRole('button', { name: 'Add' }).click()
  await expect(dialog.getByText('Notes that go along: money, Receipts add up')).toBeVisible()
  await picture(page, 'start-added')
  const start = dialog.getByRole('button', { name: 'Start the run' })
  await expect(start).toHaveAttribute('aria-disabled', 'false')
  await start.click()
  await expect(dialog).toBeHidden()
  await expect.poll(async () => ((await bench.flab('list')).runs as unknown[]).length).toBe(1)
  const [started] = (await bench.flab('list')).runs as { ref: { id: string } }[]
  const notes = run(bench, started?.ref.id ?? '').notes
  expect(notes).toContain('Amounts are integers.')
  expect(notes).toContain('Never round a line.')
  expect(readFileSync(bench.path(`home/data/flab/work/${id}.jsonl`), 'utf8')).toContain(
    '"product_notes":["shop/money"]',
  )
})

test('a first message waits for the card with the notes', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Fine.' }]] })
  addForAgents(bench)
  await bench.serve()
  await bench.openToday(page)
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route('**/api/along', async (route) => {
    await held
    await route.continue()
  })
  await page.goto(new URL('/#work', page.url()).href)
  await field(page).fill('How do we round?')
  const send = page.getByRole('button', { name: 'Send' })
  await expect(page.getByText('Flab is loading the choices')).toBeVisible()
  await expect(send).toHaveAttribute('aria-disabled', 'true')
  release()
  await expect(page.getByText('Notes of shop')).toBeVisible()
  await expect(send).toHaveAttribute('aria-disabled', 'false')
  await send.click()
  await expect(tool(page, 'Conversation').getByText('Fine.')).toBeVisible()
  await expect.poll(() => readFileSync(bench.path('talk.json'), 'utf8')).toContain('- money')
})

/** Right after somebody typed in Flab itself, a press in a tool doesn’t count for a moment. */
async function openFrom(page: Page, button: Locator) {
  await pressToOpen(button, form(page), { timeout: 30_000 })
}

/** What a note says it came from, and no id of Flab’s. */
const file = (bench: Bench, name: string) =>
  readFileSync(bench.path(`flab/products/shop/notes/${name}.md`), 'utf8')

test('an answered question of a run is kept as a decision, and a run as a note', async ({
  page,
  create,
}) => {
  const bench = await create({
    builder: [[write('right'), { say: 'Amounts are cents now. Keep them so.' }]],
    reviewer: approve(1),
  })
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  await expect(question(page)).toBeVisible()
  await viewer(page).getByLabel('Message for the next worker').fill('Round at the total.')
  await press(page, 'Accept')
  await viewer(page).getByText('Who decided what').click()

  await press(page, 'Keep as a decision')
  await expect(form(page).getByLabel('Question')).toHaveValue('Accept this change?')
  await expect(form(page).getByLabel('Options, one on each line')).toHaveValue('accept\nreject')
  await expect(form(page).getByLabel('Answer. Without one, it is still open')).toHaveValue('accept')
  await expect(form(page).getByLabel('Text')).toHaveValue('Round at the total.')
  await expect(form(page).getByLabel('Addresses, one on each line')).toHaveValue(
    /^example\.com\/shop@[0-9a-f]{40}$/,
  )
  for (const [width, height] of [
    [1440, 900],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const scheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme: scheme })
      await form(page).locator('#note-answer').scrollIntoViewIfNeeded()
      await picture(page, `decision-${width}-${scheme}`)
    }
  }
  await page.setViewportSize({ width: 1440, height: 900 })
  await page.emulateMedia({ colorScheme: 'light' })
  // Nothing is saved without the form.
  await form(page).getByRole('button', { name: 'Throw away' }).click()
  expect(bench.git('flab', 'status', '--porcelain', '--', 'products/shop/notes')).toBe('')
  expect(() => file(bench, 'accept-this-change')).toThrow()

  await press(page, 'Keep as a decision')
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect(form(page)).toBeHidden()
  const decided = file(bench, 'accept-this-change')
  expect(decided).toContain('question: "Accept this change?"')
  expect(decided).toContain('answer: "accept"')
  expect(decided).toContain('"example.com/shop@')
  // The run stays in front, and the note is said in a line.
  const line = page.getByRole('status').filter({ hasText: 'is committed.' })
  await expect(line).toContainText('The note shop/accept-this-change is committed.')

  await command(page, 'Go to Runs')
  await openFrom(page, viewer(page).getByRole('button', { name: 'Keep as a note' }))
  await expect(form(page).getByLabel('Title')).toHaveValue('Answer right')
  await expect(form(page).getByLabel('Text')).toHaveValue('Looks good.\n\nOutcome: approved')
  await form(page).getByRole('button', { name: 'Show what changes' }).click()
  await plan(page).getByRole('button', { name: 'Commit it' }).click()
  await expect(form(page)).toBeHidden()
  await expect(line).toContainText('The note shop/answer-right is committed.')
  await expect(viewer(page).getByRole('button', { name: 'Keep as a note' })).toBeVisible()
  await line.getByRole('button', { name: 'Open it' }).click()
  await expect(page.locator('main .workspace:visible iframe[title="Product note"]')).toBeVisible()
})

test('a permission that was refused is kept as a decision', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('cargo publish'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await say(page, 'Publish it')
  await asked(bench)
  await click(page, 'No')
  await expect(strip(page).getByRole('article')).toHaveCount(0)
  // The button is quiet until somebody looks at that line, and each press begins with that.
  const line = talk(page).getByRole('article', { name: /^You didn’t allow/ })
  await expect(async () => {
    if (await form(page).isVisible()) return
    await line.hover({ timeout: 5_000 })
    await line.getByRole('button', { name: 'Keep as a decision' }).click({ timeout: 5_000 })
    await expect(form(page)).toBeVisible({ timeout: 2_000 })
  }).toPass({ timeout: 30_000 })
  await expect(form(page).getByLabel('Question')).toHaveValue(/^Allow this: .+\?$/)
  await expect(form(page).getByLabel('Options, one on each line')).toHaveValue('Allow\nDon’t allow')
  await expect(form(page).getByLabel('Answer. Without one, it is still open')).toHaveValue(
    'Don’t allow',
  )
  await expect(form(page).locator('#note-from')).toHaveValue('')
  await form(page).getByRole('button', { name: 'Throw away' }).click()
  expect(bench.git('flab', 'status', '--porcelain')).not.toContain('notes/')
})
