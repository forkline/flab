/** A message that is written while the agent works: into the turn, or after it. */
import type { Page } from '@playwright/test'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { ended, field, openTalk, press, status, strip, talk, write } from './talking.ts'

const list = (page: Page) =>
  strip(page).getByRole('list', { name: 'Messages that wait to be sent' })
const later = (page: Page) => press(page, 'Let it wait')
const said = (page: Page, text: string) =>
  talk(page)
    .getByRole('article', { name: /^You, / })
    .filter({ hasText: text })

async function begin(
  page: Page,
  create: (engines: Record<string, Turns>) => Promise<Bench>,
  turns: Turns,
) {
  const bench = await create({ talk: turns })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  await expect(field(page)).toHaveAttribute('placeholder', 'Add something while it works')
  return bench
}

async function typed(page: Page, text: string) {
  await field(page).fill(text)
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
}

test('Enter adds to the turn, and Ctrl+Enter or “Let it wait” is for after it', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [
    [{ busy: true }, { say: 'One.' }, { until_added: 2 }, { say: 'Both.' }, Bench.until('go')],
    [{ say: 'Two.' }],
    [{ say: 'Three.' }],
  ])
  // Nothing moves when the words bring the second choice.
  const top = async () => (await field(page).boundingBox())?.y
  const before = await top()
  await expect(later(page)).toHaveCount(0)
  await typed(page, 'And the tests')
  await expect(later(page)).toBeVisible()
  expect(await top()).toBe(before)
  await expect(press(page, 'Send')).toHaveAttribute('title', 'Add to this turn (Enter)')
  await field(page).press('Enter')
  await expect(said(page, 'And the tests')).toContainText('Added while it worked.')
  await expect(list(page)).toHaveCount(0)

  await typed(page, 'With the keys')
  await field(page).press('Control+Enter')
  await expect(list(page).getByRole('listitem')).toHaveCount(1)
  await expect(list(page)).toContainText('Waits until it is done With the keys')
  await typed(page, 'With a press')
  await later(page).click()
  await expect(list(page).getByRole('listitem')).toHaveCount(2)
  // It goes past those that wait.
  await typed(page, 'And quickly')
  await field(page).press('Enter')
  await expect(said(page, 'And quickly')).toContainText('Added while it worked.')
  await expect(list(page).getByRole('listitem')).toHaveCount(2)
  await expect(talk(page).getByText('Both.')).toBeVisible()
  bench.let('go')
  await ended(bench, 3)
  await expect(said(page, 'With the keys')).not.toContainText('Added')
  await expect(talk(page).getByText('Three.')).toBeVisible()
})

test('what is for the next turn waits, and the page says why', async ({ page, create }) => {
  const bench = await begin(page, create, [
    [{ busy: true }, { say: 'One.' }, Bench.until('go')],
    [{ say: 'Two.' }],
    [{ say: 'Three.' }],
  ])
  await typed(page, '/review')
  // It waits anyway, so there is nothing to choose.
  await expect(later(page)).toHaveCount(0)
  await field(page).press('Escape')
  await field(page).press('Enter')
  await expect(list(page)).toContainText(
    'Waits until it is done a command begins a turn of its own',
  )
  await typed(page, 'Briefly')
  await expect(later(page)).toHaveCount(0)
  await field(page).press('Enter')
  await expect(list(page)).toContainText('it comes after another one that waits')
  bench.let('go')
  await ended(bench, 3)
})

test('after “Stop” a message says that the engine still has it', async ({ page, create }) => {
  await begin(page, create, [[{ busy: true }, { say: 'One.' }, 'until_cancelled']])
  await write(page, 'And the tests')
  await expect(said(page, 'And the tests')).toContainText('Added while it worked.')
  await press(page, 'Stop').click()
  await expect(said(page, 'And the tests')).toContainText('The engine still has this after “Stop”.')
  await expect(field(page)).toHaveValue('')
})

test('an engine that can’t add lets it wait, as ever', async ({ page, create }) => {
  const bench = await create({ talk: [['until_cancelled']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  await typed(page, 'Second')
  await expect(later(page)).toHaveCount(0)
  await expect(press(page, 'Send')).toHaveAttribute('title', 'Send (Enter)')
  await field(page).press('Enter')
  await expect(list(page)).toContainText('Waits until it is done Second')
})
