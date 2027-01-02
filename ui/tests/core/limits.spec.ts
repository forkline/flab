/** The quiet lines of a conversation about what its engine remembers and what it is limited to. */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expect, test } from './base.ts'
import { atThree, limited, summary, withClaudeAtItsLimit } from './limits.ts'
import { openTalk, rowOf, talk, write } from './talking.ts'

// So that the person's clock is the one in which a time is written here.
test.use({ locale: 'en-GB' })

const line = (page: Page, name: string) => talk(page).getByRole('article', { name, exact: true })
const lines = (page: Page) => talk(page).getByRole('article')
const wider = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - innerWidth)

test('a summary is one quiet line where it happened, also after a reload', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Before.' }, summary, { say: 'After.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How do we round?')
  await expect(talk(page).getByText('After.')).toBeVisible()

  const inOrder = async () => {
    await expect(line(page, 'Summarized here')).toHaveCount(1)
    await expect(lines(page)).toContainText([
      'How do we round?',
      'Before.',
      'Summarized here',
      'After.',
    ])
  }
  await inOrder()
  await page.reload()
  await inOrder()
  await resize(page, { width: 390, height: 844 })
  await expect(line(page, 'Summarized here')).toBeVisible()
  expect(await wider(page)).toBeLessThanOrEqual(0)
})

test('a limit with a time is said in your own clock, and your message stays unsent again', async ({
  page,
  create,
}) => {
  const bench = await create()
  withClaudeAtItsLimit(bench, atThree())
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How do we round?')

  const check = async () => {
    await expect(line(page, 'Limit until 15:00')).toBeVisible()
    await expect(rowOf(page, 'How do we round?')).toContainText('Limit until 15:00')
    await expect(talk(page).getByRole('article').getByText('How do we round?')).toBeVisible()
    // The line says it, so no other line says that it failed.
    await expect(talk(page).getByText(/^It failed/)).toHaveCount(0)
  }
  await check()
  await page.reload()
  await check()
  await resize(page, { width: 390, height: 844 })
  await expect(line(page, 'Limit until 15:00')).toBeVisible()
  expect(await wider(page)).toBeLessThanOrEqual(0)
  const got = readFileSync(bench.path('claude/got.jsonl'), 'utf8').split('\n')
  expect(
    got.filter((one) => one.startsWith('{"in":{') && one.includes('"type":"user"')),
  ).toHaveLength(1)
})

test('a limit without a time only says that it is reached', async ({ page, create }) => {
  const bench = await create()
  // Only one that answers as OpenCode does is read as one.
  const engine = [...bench.engine('opencode', [[limited]]), 'list:0']
  bench.changeSettings({ engines: { opencode: engine } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'How do we round?')
  await expect(line(page, 'Limit reached')).toBeVisible()
  await expect(rowOf(page, 'How do we round?')).toContainText('Limit reached')
  await expect(talk(page).getByText(/^It failed/)).toHaveCount(0)
})
