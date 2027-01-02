/**
 * The commands that prepare a private copy: the question before they run, the step that failed, and
 * the branch that a copy starts from.
 */
import { readFileSync, writeFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { type Bench, expect, test } from './base.ts'
import { click, ended, field, openTalk, openWhere, press, strip, talk, write } from './talking.ts'

const product = 'flab/products/shop/product.yaml'

function prepares(bench: Bench, command: string) {
  const text = readFileSync(bench.path(product), 'utf8')
  bench.write(product, `${text}prepare: { commands: [${JSON.stringify(command)}] }\n`)
}

/** The folder of the only conversation, which has its copy in `worktree`. */
async function folder(bench: Bench) {
  const [first] = (await bench.flab('conversations')).conversations
  return `${bench.data}/conversations/${first.ref.id}`
}

const question = (page: Page) =>
  strip(page).getByText('Allow these to run in each private copy of shop?')
const card = (page: Page) => strip(page).getByRole('region', { name: 'The copy isn’t prepared' })

async function pressIn(page: Page, name: string) {
  const button = card(page).getByRole('button', { name })
  await expect(button).toHaveAttribute('aria-disabled', 'false')
  await button.click()
}

test('a person allows them above the field, once', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  prepares(bench, 'echo ran > ../ran')
  await bench.serve()
  await openTalk(page, bench)
  await expect(question(page)).toBeVisible()
  await expect(strip(page).getByRole('region', { name: 'The commands' })).toContainText(
    'echo ran > ../ran',
  )
  await click(page, 'Allow')
  await expect(question(page)).toHaveCount(0)
  await expect(await openWhere(page)).toContainText('Before the agent begins, it runs')
  await page.keyboard.press('Escape')

  await write(page, 'Go')
  await ended(bench, 1)
  expect(bench.exists(`${await folder(bench)}/ran`)).toBe(true)
  // Its output is one folded step.
  await expect(talk(page).getByText('Prepare the copy')).toBeVisible()
})

test('without the yes, this one goes on without them', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  prepares(bench, 'echo ran > ../ran')
  await bench.serve()
  await openTalk(page, bench)
  await press(page, 'Don’t allow').click()
  await expect(strip(page)).toContainText('This one begins without the commands')
  await write(page, 'Go')
  await ended(bench, 1)
  expect(bench.exists(`${await folder(bench)}/ran`)).toBe(false)
})

test('a failed command says which it was, and can be tried again', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  prepares(bench, 'echo nearly there; test -e ../fixed')
  await bench.serve()
  await openTalk(page, bench)
  await click(page, 'Allow')
  await expect(question(page)).toHaveCount(0)
  await write(page, 'Go')

  await expect(card(page)).toContainText('A command that prepares the copy failed')
  await expect(card(page)).toContainText('`echo nearly there; test -e ../fixed` ended with code 1')
  await expect(card(page).getByRole('region', { name: 'Its last lines' })).toHaveText(
    'nearly there',
  )
  // The agent didn't start by itself.
  expect(bench.exists(bench.path('talk.json'))).toBe(false)

  writeFileSync(`${await folder(bench)}/fixed`, '')
  await pressIn(page, 'Try again')
  await ended(bench, 1)
  await expect(card(page)).toHaveCount(0)
})

test('after a failed command a person can go on anyway', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  prepares(bench, 'exit 7')
  await bench.serve()
  await openTalk(page, bench)
  await click(page, 'Allow')
  await expect(question(page)).toHaveCount(0)
  await write(page, 'Go')
  await expect(card(page)).toContainText('`exit 7` ended with code 7')
  await pressIn(page, 'Go on anyway')
  await ended(bench, 1)
  await expect(card(page)).toHaveCount(0)
  await expect(field(page)).toBeVisible()
})

test('a copy can start from a branch that is only on the remote', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  bench.git('shop', 'checkout', '--quiet', '-b', 'theirs')
  bench.write('shop/greeting.txt', 'theirs\n')
  bench.git('shop', 'commit', '--quiet', '--all', '--message=Theirs')
  bench.git('shop', 'update-ref', 'refs/remotes/origin/theirs', 'HEAD')
  bench.git('shop', 'checkout', '--quiet', 'main')
  bench.git('shop', 'branch', '--quiet', '-D', 'theirs')
  await bench.serve()
  await openTalk(page, bench)

  const from = press(page, /^The branch it starts from: /)
  await expect(from).toContainText('from main')
  await from.click()
  const branches = strip(page).getByRole('dialog', { name: 'The branch it starts from' })
  await expect(branches).toContainText('Only on the remote, as it was last fetched')
  await branches.getByRole('radio', { name: /origin\/theirs/ }).check()
  await page.keyboard.press('Escape')
  await expect(from).toContainText('from origin/theirs, only on the remote')

  await write(page, 'Go')
  await ended(bench, 1)
  expect(readFileSync(`${await folder(bench)}/worktree/greeting.txt`, 'utf8')).toBe('theirs\n')
})
