/** “Next step”: from a conversation to a work item, a branch or a run, on the page. */
import { readFileSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { fits, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import {
  asks,
  choose as fromList,
  letItAsk,
  more,
  openTalk,
  openWhere,
  press,
  status,
  strip,
  talk,
  write,
} from './talking.ts'

const form = (page: Page) => page.getByRole('dialog', { name: 'Next step' })
const text = (page: Page) => form(page).getByRole('textbox', { name: 'Text' })
const title = (page: Page) => form(page).getByRole('textbox', { name: /^(Title|Name)$/ })
const choose = (page: Page, name: string) => form(page).getByRole('radio', { name }).check()
const made = (page: Page) => strip(page).locator('.made')

/** A button of the form counts once it has been there for a moment. */
async function push(page: Page, name: string) {
  const button = form(page).getByRole('button', { name, exact: true })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await button.click()
}

async function open(page: Page) {
  await more(page, 'Next step…')
  await expect(title(page)).toBeVisible()
}

async function ready(
  page: Page,
  bench: Bench,
  message = 'Round once, at the total',
  { doesAsk = false } = {},
) {
  await openTalk(page, bench)
  if (doesAsk) await letItAsk(page)
  await write(page, message)
  await expect(status(page)).toContainText('It’s your turn.')
}

const works = async (bench: Bench) => (await bench.flab('work')).work ?? []

/** The line at the field that says what the private copy holds. */
const kept = (page: Page) =>
  strip(page)
    .locator('.one')
    .filter({ hasText: /changed|count/ })
const copyCount = /\/api\/conversations\/[^/]+\/copy$/

test('a work item is made with one button, links back, and is listed', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'So **once**.\u202e' }]] })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await expect(title(page)).toHaveValue('Round once, at the total')
  await expect(text(page)).toHaveValue(
    '## Your first message\n\nRound once, at the total\n\n## The engine’s last answer\n\nSo **once**.⟨202E⟩',
  )
  await expect(form(page)).toContainText('Flab put this together')
  await title(page).press('Enter')
  await expect(form(page)).toBeVisible()
  // Nothing opens over the form.
  await title(page).press('Control+k')
  await expect(page.getByRole('dialog')).toHaveCount(1)
  // The same button twice makes one thing.
  const button = form(page).getByRole('button', { name: 'Make the work item' })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await button.dblclick()
  await expect(form(page)).toHaveCount(0)
  await expect(strip(page).getByText('Made the work item.')).toBeVisible()
  await made(page).locator('summary').click()
  await expect(made(page)).toContainText('Round once, at the total')
  expect(await works(bench)).toHaveLength(1)

  await made(page).getByRole('button', { name: 'Round once, at the total' }).click()
  const item = page.frameLocator('iframe[title="Work item"]')
  await expect(item.getByText(/Made from a conversation, and Flab put its text/)).toBeVisible()
  // Another one is on the screen, so that the link has something to do.
  await command(page, 'New conversation')
  await expect(talk(page).getByRole('main')).toBeHidden()
  // Flab put the keyboard into the field, and keeps it there for some seconds.
  await page.waitForTimeout(6_500)
  await item.getByRole('button', { name: 'Open the conversation' }).click()
  await expect(talk(page).getByRole('article', { name: /^You, / })).toContainText('Round once')

  await page.waitForTimeout(600)
  await item.getByRole('button', { name: 'Start a run' }).click()
  await expect(page.getByRole('dialog')).toContainText('an engine may have written it')
})

test('the engine never replaces what the person wrote', async ({ page, create }) => {
  const bench = await create({
    talk: [
      [{ say: 'So once.' }],
      [Bench.until('go'), { say: 'Goal: round once.' }],
      [{ say: 'Goal: round once, again.' }],
    ],
  })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await push(page, 'Let the engine write it')
  await expect(form(page)).toContainText('The engine writes.')
  await text(page).fill('My own words')
  // Closed and opened again, nothing is gone.
  await push(page, 'Close')
  await open(page)
  await expect(text(page)).toHaveValue('My own words')
  bench.let('go')
  await expect(form(page).getByRole('region', { name: /wrote a text too/ })).toContainText(
    'Goal: round once.',
  )
  await expect(text(page)).toHaveValue('My own words')
  await push(page, 'Keep mine')
  await expect(text(page)).toHaveValue('My own words')
  // Asked again, it still asks, and can be taken.
  await push(page, 'Let the engine write it')
  await push(page, 'Use the engine’s')
  await expect(text(page)).toHaveValue('Goal: round once, again.')
  await expect(form(page)).toContainText('It is a proposal')
  expect(await works(bench)).toHaveLength(0)
})

test('an untouched text is replaced, and marked as the engine’s', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'So once.' }], [{ say: 'Goal: round once.' }]] })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await push(page, 'Let the engine write it')
  await expect(text(page)).toHaveValue('Goal: round once.')
  await expect(form(page)).toContainText('It is a proposal')
  await push(page, 'Make the work item')
  // The form goes when Flab has answered. Before that, the work item may not be there yet.
  await expect(form(page)).toHaveCount(0)
  const [item] = await works(bench)
  expect(item.source.wrote).toBe('engine')
})

test('a run from the copy shows what goes along and what stays', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ run: 'echo changed > greeting.txt' }, { say: 'Changed.' }]],
  })
  bench.write('shop/notes.txt', 'mine\n')
  bench.write('shop/other.txt', 'not taken\n')
  await bench.serve()
  await openTalk(page, bench)
  await (await openWhere(page)).getByRole('checkbox', { name: /notes\.txt/ }).check()
  await page.keyboard.press('Escape')
  await write(page, 'Change the greeting')
  await expect(status(page)).toContainText('It’s your turn.')
  await open(page)
  await choose(page, 'A run of a factory')
  await choose(page, 'From what is in the private copy, as a new branch')
  const copy = form(page).getByRole('region', { name: 'What the branch gets' })
  await expect(copy).toContainText('greeting.txt changed')
  await expect(copy).toContainText('notes.txt added, taken along')
  await expect(copy).toContainText('other.txt')
  await expect(copy).toContainText('It is one commit with these files.')
  await expect(copy).toContainText('which you took along, are part of that commit')
  expect(bench.git('shop', 'for-each-ref', 'refs/heads/flab')).toBe('')
  await push(page, 'Start the run')
  await expect(strip(page).getByText('Made the run.')).toBeVisible()
  expect(bench.git('shop', 'show', 'flab/change-the-greeting:greeting.txt')).toBe('changed')
  expect(bench.git('shop', 'status', '--porcelain')).toBe('?? notes.txt\n?? other.txt')
  await made(page).locator('summary').click()
  await expect(made(page).getByRole('listitem')).toHaveCount(3)
  await made(page).getByRole('listitem').filter({ hasText: /^Run/ }).getByRole('button').click()
  const run = page.frameLocator('iframe[title="Run"]')
  await expect(run.getByRole('button', { name: 'A conversation' })).toBeVisible()
  // For a moment after a press in Flab’s own part, a tool can’t have the keyboard. A person is
  // slower than that.
  await page.waitForTimeout(600)
  await run.getByRole('button', { name: 'A conversation' }).click()
  await expect(talk(page).getByRole('article', { name: /^You, / })).toContainText('Change the')
})

test('without an engine, a work item can be made, and the form says why nothing is written', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.changeSettings({ engines: { opencode: ['/there/is/no/engine'] } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Round once')
  await expect(status(page)).toContainText('can’t be sent')
  await open(page)
  await push(page, 'Let the engine write it')
  await expect(form(page).getByRole('alert')).toContainText('waits in the conversation')
  await expect(text(page)).toHaveValue('## Your first message\n\nRound once')
  await push(page, 'Make the work item')
  await expect(form(page)).toHaveCount(0)
  expect(await works(bench)).toHaveLength(1)
})

test('a press that comes too early makes nothing, and a question is said', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: 'So once.' }], [Bench.until('go'), asks('make'), 'answered']],
  })
  await bench.serve()
  await ready(page, bench, undefined, { doesAsk: true })
  await open(page)
  const button = form(page).getByRole('button', { name: 'Make the work item' })
  // As a double click that was meant for something else would.
  await choose(page, 'A run of a factory')
  await choose(page, 'A work item')
  await button.click({ force: true })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  expect(await works(bench)).toHaveLength(0)
  await expect(form(page)).toBeVisible()

  await push(page, 'Let the engine write it')
  bench.let('go')
  await expect(form(page)).toContainText('The engine asks you something')
  await push(page, 'Go to the question')
  await expect(press(page, 'Allow once')).toBeVisible()
  // A tool can't open it, and no command makes anything.
  await command(page, 'New conversation')
  expect(await works(bench)).toHaveLength(0)
})

test('keys that were meant for a tool don’t open the form', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await ready(page, bench)
  await page.waitForTimeout(600)
  await talk(page).getByRole('main').click()
  // The first one opens the menu, and does nothing in it.
  const button = slot(page, 'Conversation').getByRole('button', { name: /^More about/ })
  await button.focus()
  await page.waitForTimeout(600)
  await button.press('Enter')
  await expect(form(page)).toHaveCount(0)
  await more(page, 'Next step…')
  await expect(form(page)).toBeVisible()
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

  test('the form fits, and a question comes before all of it', async ({ page, create }) => {
    const bench = await create({ talk: [[{ say: 'So once.' }], [asks('make'), 'answered']] })
    bench.write('shop/a-very-long-name-of-a-file-that-does-not-fit-on-a-phone.txt', 'x\n')
    await bench.serve()
    await ready(page, bench, undefined, { doesAsk: true })
    await open(page)
    await choose(page, 'A run of a factory')
    await expect(form(page)).toContainText('a-very-long-name')
    expect(await sticksOut(page)).toEqual(fits)
    await expect(form(page).getByRole('button', { name: 'Start the run' })).toBeInViewport({
      ratio: 1,
    })
    const answered = page.waitForResponse(
      (response) => response.request().method() === 'POST' && /\/next$/.test(response.url()),
    )
    await push(page, 'Start the run')
    // Flab makes the run before it answers, which takes a while on a busy computer.
    expect((await answered).ok()).toBe(true)
    // While the form is open, nothing behind it takes what is typed.
    await expect(form(page)).toHaveCount(0)
    await expect(made(page)).toBeVisible()
    await write(page, 'Once more')
    await expect(press(page, 'Allow once')).toBeVisible()
    await expect(made(page)).toHaveCount(0)
  })
})

test('the form shows the change before it asks, and proposes a short title', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ run: "printf 'a\\nb\\n' > new.txt; seq 200 > long.txt" }, { say: 'Done.' }]],
  })
  await bench.serve()
  await ready(page, bench, 'The total on a receipt is off by a cent. Find out why, and fix it.')
  await open(page)
  const change = form(page).getByRole('region', { name: '2 files changed' })
  await expect(change).toBeInViewport({ ratio: 1 })
  await expect(change).toContainText('long.txt')
  // With a long change, the question and the title are still in view.
  const question = form(page).getByRole('group', { name: 'What should this become?' })
  await expect(question).toBeInViewport({ ratio: 1 })
  await expect(title(page)).toBeInViewport({ ratio: 1 })
  const top = async (one: Locator) => (await one.boundingBox())?.y ?? 0
  expect(await top(change)).toBeLessThan(await top(question))
  await expect(title(page)).toHaveValue('The total on a receipt is off by a cent')
  // It is the same change for each thing that it can become.
  await choose(page, 'A run of a factory')
  await expect(change).toContainText('long.txt')
})

test('the line at the field counts all that nobody has kept, until it is kept', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [{ run: "printf 'a\\nb\\n' > new.txt" }, { say: 'Done.' }],
      [{ say: 'Nothing to change.' }],
      [{ run: 'echo c >> new.txt' }, { say: 'One more.' }],
    ],
  })
  await bench.serve()
  await ready(page, bench, 'Add a file')
  const line = kept(page)
  const keep = line.getByRole('button', { name: 'Commit…' })
  await expect(line).toContainText('1 file changed +2 −0, in no branch of your repository')

  // A turn that changes nothing leaves it, and so does a reload.
  await write(page, 'Is that all?')
  await expect(talk(page).getByRole('main')).toContainText('Nothing to change.')
  await expect(keep).toBeVisible()
  await expect(line).toContainText('1 file changed +2 −0')
  await page.reload()
  await expect(line).toContainText('1 file changed +2 −0')

  await expect(keep).not.toHaveAttribute('aria-disabled', 'true')
  await keep.click()
  const commit = page.getByRole('dialog', { name: 'Commit and push' })
  const go = commit.getByRole('button', { name: 'Commit', exact: true })
  await expect(go).not.toHaveAttribute('aria-disabled', 'true')
  // Flab's next count is held back, so that the line is seen as it is until then.
  const { promise, resolve: release } = Promise.withResolvers<void>()
  await page.route(copyCount, async (route) => {
    await promise
    await route.continue()
  })
  await go.click()
  await expect(commit.getByText(/^Committed [0-9a-f]{7}\.$/)).toHaveCount(1)
  await page.keyboard.press('Escape')
  // It says nothing of where the file is, which the press has just changed.
  await expect(line).not.toContainText('branch')
  await expect(line).toContainText('1 file changed +2 −0')
  await expect(keep).toHaveCount(0)
  release()
  await expect(line).toHaveCount(0)

  // The next commit goes on top of this one, so only what is new since then is counted.
  await write(page, 'One more line')
  await expect(line).toContainText('1 file changed +1 −0, changed since the branch was made')
})

test('while turns follow each other, the line says that its numbers are older', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [{ run: 'echo a > new.txt' }, { say: 'One.' }],
      [Bench.until('go'), { run: 'echo b >> new.txt' }, { say: 'Two.' }],
      [Bench.until('more'), { say: 'Three.' }],
    ],
  })
  await bench.serve()
  await ready(page, bench, 'Add a file')
  const line = kept(page)
  await expect(line).toContainText('1 file changed +1 −0, in no branch of your repository')

  await write(page, 'Second')
  await expect(line).toContainText('1 file changed +1 −0 before this turn')
  // It can be looked at, and not kept.
  await expect(line.getByRole('button')).toHaveText(['1 file changed'])
  // This one waits, so no moment is between the two turns in which Flab could count.
  await write(page, 'Third')
  await expect(strip(page).getByText('Waits until it is done')).toBeVisible()
  bench.let('go')
  await expect(line).toContainText('1 file changed +1 −0 as of an earlier turn')

  // A page that was loaded during a turn knows no number, and says none.
  await page.reload()
  await expect(status(page)).toHaveText('It works.')
  await expect(line).toHaveCount(0)
  bench.let('more')
  await expect(line).toContainText('1 file changed +2 −0, in no branch of your repository')
})

test('a count that fails is said, and not taken for nothing', async ({ page, create }) => {
  const bench = await create({ talk: [[{ run: 'echo a > new.txt' }, { say: 'Done.' }]] })
  await bench.serve()
  await page.route(copyCount, (route) =>
    route.fulfill({ json: { files: 0, added: 0, removed: 0, problem: 'the copy is broken' } }),
  )
  await ready(page, bench, 'Add a file')
  await expect(kept(page)).toContainText(
    'Flab can’t count what changed in the private copy: the copy is broken',
  )
})

test('why no branch can be made is said, and not while that may be over', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [{ run: 'git init -q sub && echo a > sub/a' }, { say: 'One.' }],
      [Bench.until('go'), { say: 'Two.' }],
    ],
  })
  await bench.serve()
  await ready(page, bench, 'Add a part')
  const line = kept(page)
  const why = 'No branch can be made of it: "sub" is a repository of its own inside the copy'
  await expect(line).toContainText(why)
  // A repository inside the copy counts as a file, without lines.
  await expect(line).toContainText('1 file changed, in no branch of your repository')

  await write(page, 'Go on')
  await expect(line).toContainText('before this turn')
  await expect(line).not.toContainText('No branch can be made')
  bench.let('go')
  await expect(line).toContainText(why)
})

test('where it isn’t known whether a branch has it, the line says so', async ({ page, create }) => {
  const bench = await create({ talk: [[{ run: 'echo a > new.txt' }, { say: 'Done.' }]] })
  await bench.serve()
  await page.route(copyCount, (route) =>
    route.fulfill({ json: { files: 1, added: 1, removed: 0, unsure: 'it can’t be read' } }),
  )
  await ready(page, bench, 'Add a file')
  await expect(kept(page)).toContainText(
    '1 file changed +1 −0, and Flab can’t tell whether a branch has it',
  )
})

test('a count that arrives late is not shown for another conversation', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ run: 'echo a > new.txt' }, { say: 'Done.' }], [{ say: 'Nothing.' }]],
  })
  await bench.serve()
  // Says when the page has done with the late answer. A timer runs after all that waited for it.
  await page.addInitScript(() => {
    const read = Response.prototype.json
    Response.prototype.json = async function () {
      const answer = await read.call(this)
      if (answer?.files === 7) setTimeout(() => (document.documentElement.dataset.late = 'done'))
      return answer
    }
  })
  const asked = Promise.withResolvers<void>()
  const held = Promise.withResolvers<void>()
  let isFirst = true
  await page.route(copyCount, async (route) => {
    if (!isFirst) return route.continue()
    isFirst = false
    asked.resolve()
    await held.promise
    // Numbers that no other count here has.
    await route.fulfill({ json: { files: 7, added: 7, removed: 0 } })
  })
  await ready(page, bench, 'Add a file')
  await asked.promise

  await command(page, 'New conversation')
  await write(page, 'Change nothing')
  await expect(talk(page).getByRole('main')).toContainText('Nothing.')
  await expect(status(page)).toContainText('It’s your turn.')
  held.resolve()
  await expect(page.locator('html')).toHaveAttribute('data-late', 'done')
  await expect(kept(page)).toHaveCount(0)

  await fromList(page, /Add a file/)
  await expect(kept(page)).toContainText('1 file changed +1 −0, in no branch of your repository')
})

test('a lost answer and a reload don’t make a second thing', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await page.route('**/api/conversations/*/next', async (route) => {
    if (route.request().method() !== 'POST') return route.continue()
    await route.fetch()
    await route.abort()
  })
  await push(page, 'Make the work item')
  await expect(form(page)).toContainText('Pressing again can’t make it twice.')
  await page.unrouteAll()
  await page.reload()
  await open(page)
  await push(page, 'Make the work item')
  await expect(form(page)).toHaveCount(0)
  expect(await works(bench)).toHaveLength(1)
})

test('the first press on “Next step” counts when the tool’s frame came after the button', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await ready(page, bench)
  // The tools are held, so the strip is there without the frame of the tool above it.
  let release = () => {}
  const held = new Promise<void>((done) => {
    release = done
  })
  await page.route('**/api/tools', async (route) => {
    await held
    await route.continue()
  })
  await page.reload()
  release()
  await expect(talk(page).getByRole('main')).toBeVisible()
  await more(page, 'Next step…')
  await expect(title(page)).toBeVisible()
})

test('while it isn’t known what a press did, nothing turns it into another wish', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: 'So once.' }], [Bench.until('go'), { say: 'Goal: once.' }]],
  })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await push(page, 'Let the engine write it')
  await expect(form(page)).toContainText('The engine writes.')
  let answer = () => {}
  const held = new Promise<void>((done) => {
    answer = done
  })
  await page.route('**/api/conversations/*/next', async (route) => {
    if (route.request().method() !== 'POST') return route.continue()
    await held
    await route.abort()
  })
  await push(page, 'Make the work item')
  await expect(form(page).getByRole('radio', { name: 'A run of a factory' })).toBeDisabled()
  answer()
  await expect(form(page)).toContainText('Pressing again can’t make it twice.')
  const before = await text(page).inputValue()
  bench.let('go')
  await expect(status(page)).toContainText('It’s your turn.')
  // What the engine wrote waits: it would make another wish of this one.
  await page.waitForTimeout(1500)
  await expect(text(page)).toHaveValue(before)
  // A choice does that too, and then nothing is said about the earlier press.
  await choose(page, 'A run of a factory')
  await choose(page, 'A work item')
  await expect(form(page)).not.toContainText('can’t make it twice')
  await expect(text(page)).toHaveValue('Goal: once.')
})

test('a look at a copy that a work item doesn’t take from starts no new wait', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: 'So once.' }], [Bench.until('go'), { say: 'Goal: once.' }]],
  })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  // The look after the engine began says that the copy can't be taken now. It is held until the
  // button counts.
  let release = () => {}
  const held = new Promise<void>((done) => {
    release = done
  })
  await page.route('**/api/conversations/*/next', async (route) => {
    if (route.request().method() === 'GET') await held
    await route.continue()
  })
  await push(page, 'Let the engine write it')
  await expect(form(page)).toContainText('The engine writes.')
  const button = form(page).getByRole('button', { name: 'Make the work item' })
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await button.evaluate((element) => {
    new MutationObserver(() => {
      if (element.getAttribute('aria-disabled') === 'true') element.dataset.waited = 'again'
    }).observe(element, { attributeFilter: ['aria-disabled'] })
  })
  const looked = page.waitForResponse(
    (answer) => answer.request().method() === 'GET' && /\/next$/.test(answer.url()),
  )
  release()
  await (await looked).finished()
  // The page has taken it in by the time that it has drawn twice.
  await page.evaluate(
    () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
  )
  await expect(button).not.toHaveAttribute('data-waited')
})

test('a press on the engine’s text that comes as it appears takes nothing', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: 'So once.' }], [Bench.until('go'), { say: 'Goal: once.' }]],
  })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await push(page, 'Let the engine write it')
  await text(page).fill('My own words')
  // Pressed from within the page, as soon as the button is in the document. A press that is sent
  // from here can come on a busy computer when the button counts already.
  await page.evaluate(() => {
    const seen = window as unknown as { pressed: Promise<void> }
    seen.pressed = new Promise((done) => {
      const observer = new MutationObserver(() => {
        const use = [...document.querySelectorAll('button')].find(
          (button) => button.textContent?.trim() === 'Use the engine’s',
        )
        if (!use) return
        observer.disconnect()
        // As a mouse does it: Flab counts such a press differently from one of a key.
        use.dispatchEvent(new MouseEvent('click', { bubbles: true, detail: 1 }))
        done()
      })
      observer.observe(document.body, { childList: true, subtree: true })
    })
  })
  bench.let('go')
  await page.evaluate(() => (window as unknown as { pressed: Promise<void> }).pressed)
  const use = form(page).getByRole('button', { name: 'Use the engine’s' })
  await expect(use).not.toHaveAttribute('aria-disabled', 'true')
  await expect(text(page)).toHaveValue('My own words')
  await use.click()
  await expect(text(page)).toHaveValue('Goal: once.')
})

test('names of files can’t say something about themselves, and the text field grows', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  bench.write('shop/a\nb added, taken along.txt', 'x\n')
  bench.write('shop/a⟨000A⟩b added, taken along.txt', 'y\n')
  await bench.serve()
  await openTalk(page, bench)
  const boxes = (await openWhere(page)).getByRole('checkbox', { name: /taken along/ })
  await expect(boxes).toHaveCount(2)
  for (const box of await boxes.all()) await box.check()
  await page.keyboard.press('Escape')
  await write(page, 'Round once')
  await expect(status(page)).toContainText('It’s your turn.')
  await open(page)
  const height = () => text(page).evaluate((field) => field.getBoundingClientRect().height)
  const small = await height()
  await text(page).fill('line\n'.repeat(8))
  const grown = await height()
  expect(grown).toBeGreaterThan(small)
  await text(page).fill('line\n'.repeat(80))
  const most = await height()
  expect(most).toBeGreaterThan(grown)
  expect(most).toBeLessThan(12 * 30 + 30)

  await choose(page, 'A run of a factory')
  await choose(page, 'From what is in the private copy, as a new branch')
  const copy = form(page).getByRole('region', { name: 'What the branch gets' })
  await expect(copy.getByRole('listitem').filter({ hasText: 'a⟨000A⟩b added' })).toHaveCount(2)
})

test('the version of the factory that is shown is the one that is sent', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  let answer = () => {}
  const held = new Promise<void>((done) => {
    answer = done
  })
  await page.route('**/api/products/shop/place', async (route) => {
    await held
    await route.continue()
  })
  await choose(page, 'A run of a factory')
  // Nothing says where it starts before that is known, and nothing starts.
  await expect(form(page)).not.toContainText('From your commit .')
  await expect(form(page)).not.toContainText('It starts from your commit')
  await expect(form(page).getByRole('button', { name: 'Start the run' })).toHaveAttribute(
    'aria-disabled',
    'true',
  )
  answer()
  const shown = await form(page)
    .getByRole('combobox', { name: 'Factory' })
    .locator('option:checked')
    .innerText()
  const answered = page.waitForResponse(
    (response) => response.request().method() === 'POST' && /\/next$/.test(response.url()),
  )
  await push(page, 'Start the run')
  // With the answer the runner is at work, so the end of the test waits for its run.
  const response = await answered
  expect(response.ok()).toBe(true)
  const { factory } = response.request().postDataJSON() as { factory: string }
  expect(factory).toContain('@')
  const [name, version = ''] = factory.split('@')
  expect(shown).toContain(`${name} (${version.slice(0, 7)})`)
})

test('the form doesn’t come back by itself in a conversation that was left', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await ready(page, bench)
  await open(page)
  await title(page).fill('Kept')
  // Something other than a press of the person shows a new one, and then this one again. That button
  // is behind the form, so only a script gets there.
  const another = page.locator('button.new-talk')
  await another.evaluate((button: HTMLButtonElement) => button.click())
  await expect(form(page)).toHaveCount(0)
  await fromList(page, /Round once/)
  await expect(form(page)).toHaveCount(0)
  await open(page)
  await expect(title(page)).toHaveValue('Kept')
})

const noteFor = (bench: Bench, text: string) => {
  bench.write('flab/products/shop/notes/words.md', `---\nabout: [greeting.txt]\n---\n${text}\n`)
  bench.commit('flab')
}

test('a run from “Next step” shows the notes that go along, and starts with no others', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Fine.' }]] })
  noteFor(bench, 'Always polite.')
  await bench.serve()
  await ready(page, bench, 'Change greeting.txt')
  await open(page)
  await choose(page, 'A run of a factory')
  const going = form(page).getByText('Notes that go along: words')
  await expect(going).toBeVisible()
  await going.click()
  await expect(form(page).getByLabel('words')).toBeChecked()
  for (const [width, height] of [
    [390, 844],
    [1360, 820],
  ] as const) {
    await page.setViewportSize({ width, height })
    await form(page).getByLabel('words').scrollIntoViewIfNeeded()
    expect(await sticksOut(page)).toEqual(fits)
  }
  // Somebody commits another text meanwhile.
  noteFor(bench, 'Never polite.')
  await push(page, 'Start the run')
  await expect(form(page).getByRole('alert')).toContainText('Other notes of the product')
  expect(await works(bench)).toHaveLength(0)
  await form(page).getByLabel('words').uncheck()
  await expect(form(page).getByText('Notes that go along: none')).toBeVisible()
  await expect(async () => {
    // Flab says a moment later which ones there are now. A form that is only late in closing has
    // no button any more that could be pressed.
    const start = form(page).getByRole('button', { name: 'Start the run', exact: true })
    if (await start.isVisible()) await start.click({ timeout: 5_000 })
    await expect(form(page)).toHaveCount(0, { timeout: 2_000 })
  }).toPass()
  const { runs } = (await bench.flab('list')) as { runs: { ref: { id: string } }[] }
  expect(runs).toHaveLength(1)
  const file = bench.path(`home/data/flab/runs/${runs[0]?.ref.id}/run.json`)
  const { notes } = JSON.parse(readFileSync(file, 'utf8')) as { notes: string }
  expect(notes).toContain('- words (about greeting.txt)')
  expect(notes).not.toContain('polite')
})
