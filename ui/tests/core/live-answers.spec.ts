/**
 * Blocks of an answer with a `query`: Flab is asked while somebody looks, only for what it keeps
 * itself, and the agent gets none of it. The engine follows a script.
 */
import type { Locator, Page, Request } from '@playwright/test'
import { pressToOpen } from '../flab.ts'
import { expectReadable } from '../look.ts'
import { fence } from './answers.ts'
import { expect, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { openTalk, talk, write } from './talking.ts'
import { add } from './work.ts'

const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer, / })
const drawn = (page: Page, label: string) =>
  talk(page).getByRole('group', { name: `${label}, from Flab` })
const asOf = /^From Flab, as of \d\d:\d\d\. The answer was written at \d\d:\d\d\.$/

const open = {
  show: 'table',
  label: 'Open work',
  query: { from: 'flab/work', where: { state: 'open' }, sort: 'created' },
  columns: ['title', 'state'],
}
const byState = {
  show: 'bars',
  label: 'Work by state',
  query: { from: 'flab/work', group: 'state' },
}
const total = { show: 'numbers', label: 'All work', query: { from: 'flab/work', measure: 'count' } }

/**
 * Scrolls to a block until it shows this. The conversation follows its end while it still draws, and
 * can take the block out of sight again before it asked.
 */
async function see(block: Locator, shows: () => Promise<unknown>) {
  await expect(async () => {
    await block.evaluate((element) => {
      // WebKit doesn't scroll to what is inside of content that it skips, so to its entry first.
      element.closest('article')?.scrollIntoView()
      element.scrollIntoView({ block: 'center' })
    })
    await shows()
  }).toPass()
}

/**
 * `heard` gets what the page asks for from then on. Not before: on the way, the page shows Today,
 * whose tools ask for things by themselves, if they are fast enough.
 */
async function ask(page: Page, bench: Bench, heard?: (request: Request) => void) {
  await bench.serve()
  await openTalk(page, bench)
  if (heard) page.on('request', heard)
  await write(page, 'How is it?')
}

const answering = (create: typeof Bench.create, ...says: string[]) =>
  create({ talk: says.map((say) => [{ say }]) as Turns })

test('it shows what is so now, says from when, and follows what changes', async ({
  page,
  create,
}) => {
  const say = [fence(open), fence(byState), fence(total)].join('\n\n')
  const bench = await answering(create, `Here.\n\n${say}`)
  await add(bench, 'Fix the sign-in')
  const asked: string[] = []
  await ask(page, bench, (request) => {
    if (request.url().includes('/api/query')) asked.push(request.postData() ?? '')
  })

  // Each asks once it was in sight. The conversation follows its end, so the first one is above
  // what is in sight, and the second may be too before it asked.
  const bars = drawn(page, 'Work by state')
  await see(bars, () => expect(bars.getByRole('list')).toContainText('open', { timeout: 1_000 }))
  const table = drawn(page, 'Open work')
  await see(table, () =>
    expect(table.getByRole('table')).toContainText('Fix the sign-in', { timeout: 1_000 }),
  )
  await expect(table).toContainText('Asks Flab for your work items, where state is open.')
  await expect(table.getByText(asOf)).toBeVisible()
  // An answer can have two, and the third is code with the reason.
  await expect(answers(page)).toContainText(
    'An answer can have 2 blocks that ask Flab, and this is one more.',
  )
  await expect(drawn(page, 'All work')).toHaveCount(0)

  // Out of sight, a block keeps what it showed. This one is still in sight.
  await expect(table).toBeInViewport()
  await add(bench, 'Write the docs')
  await expect(table.getByRole('table')).toContainText('Write the docs')
  // Flab was only asked for what it keeps itself.
  expect(asked.length).toBeGreaterThan(0)
  for (const body of asked) expect(JSON.parse(body).query.from).toBe('flab/work')
})

test('what asks for anything else is shown as written, and nothing is asked', async ({
  page,
  create,
}) => {
  const tickets = { show: 'table', label: 'Tickets', query: { from: 'flab/ticket' } }
  const bench = await answering(create, fence(tickets))
  const asked: string[] = []
  await ask(page, bench, (request) => {
    if (/\/api\/(query|agents\/(look|of))/.test(request.url())) {
      asked.push(request.postData() ?? '')
    }
  })
  await expect(answers(page)).toContainText(
    "This couldn't be drawn: query: from should be flab/run, flab/work or flab/product.",
  )
  expect(asked.filter((body) => body.includes('flab/ticket'))).toEqual([])
})

test('it asks only once it is in sight, and an old answer only after a press', async ({
  page,
  create,
}) => {
  const long = Array.from({ length: 40 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  const more = Array.from({ length: 20 }, (_, n) => [{ say: `Then ${n}.` }, { run: 'true' }])
  const bench = await create({
    talk: [
      [{ say: `${fence(open)}\n\n${long}` }],
      [...more.flat(), { say: 'That was all.' }],
    ] as Turns,
  })
  await add(bench, 'Fix the sign-in')
  const asked: string[] = []
  await ask(page, bench, (request) => {
    if (request.url().includes('/api/query')) asked.push(request.url())
  })
  await expect(talk(page).getByText('Paragraph 39.')).toBeInViewport()
  const block = drawn(page, 'Open work')
  await expect(block).toContainText('Not asked yet')
  expect(asked).toEqual([])
  await see(block, () =>
    expect(block.getByRole('table')).toContainText('Fix the sign-in', { timeout: 1_000 }),
  )

  await write(page, 'Go on')
  await expect(talk(page).getByText('That was all.')).toBeVisible()
  await page.reload()
  await expect(talk(page).getByText('That was all.')).toBeVisible()
  const older = talk(page).getByRole('button', { name: /older/ })
  if (await older.count()) await older.first().click()
  const count = asked.length
  const press = block.getByRole('button', { name: 'Show how it is now' })
  await see(block, () => expect(press).toBeVisible({ timeout: 1_000 }))
  await expect(block).toContainText('older than the last 20')
  expect(asked.length).toBe(count)
  // The button is gone while the block asks.
  await pressToOpen(press, block.getByRole('table'), { timeout: 20_000 })
  await expect(block.getByRole('table')).toContainText('Fix the sign-in')
})

test('a panel can be made of it, and only you save it', async ({ page, create }) => {
  const bench = await answering(create, fence(byState))
  await add(bench, 'Fix the sign-in')
  await ask(page, bench)
  const block = drawn(page, 'Work by state')
  await expect(block.getByRole('list')).toContainText('open')
  const keep = block.getByRole('button', { name: 'Make a panel of it' })
  await pressToOpen(keep, page.getByRole('heading', { name: 'Make a panel' }), { timeout: 20_000 })
  await expect(page.getByRole('textbox', { name: 'Title' })).toHaveValue('Work by state')
  await expect(page.getByRole('combobox', { name: 'Show', exact: true })).toHaveValue('flab/work')
  await expect(page.getByRole('combobox', { name: 'Group by' })).toHaveValue('state')
  await expect(page.frameLocator('iframe[title="Work by state"]').getByRole('list')).toContainText(
    'open',
  )
})

for (const theme of ['paper', 'night']) {
  test(`${theme}: on a phone it can be read`, async ({ page, create }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await answering(create, `Here it is.\n\n${fence(open)}\n\n${fence(byState)}`)
    await add(bench, 'Fix the sign-in')
    await add(bench, 'Write the docs')
    await ask(page, bench)
    // A phone doesn't show both at once, and each asks once it was in sight.
    const table = drawn(page, 'Open work')
    await see(table, () =>
      expect(table.getByRole('table')).toContainText('Write the docs', { timeout: 1_000 }),
    )
    const bars = drawn(page, 'Work by state')
    await see(bars, () => expect(bars.getByRole('list')).toContainText('open', { timeout: 1_000 }))
    const main = talk(page).getByRole('main')
    expect(await main.evaluate((main) => main.scrollWidth - main.clientWidth)).toBe(0)
    const frame = await (
      await page.locator('iframe[title="Conversation"]').elementHandle()
    )?.contentFrame()
    if (!frame) throw new Error('No frame')
    await expectReadable(frame)
    if (process.env.PICTURES) {
      await page.setViewportSize({ width: 900, height: 900 })
      await page.screenshot({ path: `${process.env.PICTURES}/live-${theme}.png` })
    }
  })
}
