/** From a conversation to a pull request: what the page says before a press, and what becomes of it. */
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, resize } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut, unseen } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import { all, begin, button, dialog, giveRemote, open, press, view, way } from './outward.ts'
import { field, strip, talk } from './talking.ts'

const change: Step = { run: 'echo changed > greeting.txt' }
const wish = 'Round once, at the total'
const branch = 'flab/round-once-at-the-total'
const message = (page: Page) => dialog(page).getByRole('textbox', { name: 'Message' })
const copyOf = (id: string) => `home/data/flab/conversations/${id}/worktree`
const trouble = (page: Page) => dialog(page).getByRole('alert', { name: 'What went wrong' })

test('one press commits, pushes and opens the pull request, and what failed goes to the agent', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [change, { say: 'It rounds once now.' }],
      [Bench.until('go'), { say: 'I look at it.' }],
    ],
  })
  giveRemote(bench)
  const id = await begin(page, bench)
  const mine = bench.git('shop', 'rev-parse', 'HEAD')
  await expect(button(page)).toHaveAccessibleName('Commit')
  // Until somebody opens the dialog, only this computer is asked.
  expect(existsSync(bench.path('home/gh/asked'))).toBe(false)
  await open(page)
  await expect(dialog(page).getByRole('heading')).toBeFocused()
  await expect(way(page, 'Commit')).toHaveAccessibleName(`Commit to the new branch ${branch}`)
  await expect(way(page, 'Push')).toHaveAccessibleName(/to origin, .*served/)
  await expect(way(page, 'Pull request')).toHaveAccessibleName('Pull request into main')
  await expect(way(page, 'Pull request')).toBeChecked()
  await expect(message(page)).toHaveValue(wish)
  await expect(dialog(page).getByRole('checkbox', { name: 'greeting.txt' })).toBeChecked()
  await expect(dialog(page)).toContainText('From Someone <someone@example.com>.')
  await expect(dialog(page)).toContainText('The pull request is for acme/shop.')
  const body = dialog(page).getByRole('textbox', { name: 'Text' })
  await expect(body).toHaveValue('It rounds once now.')
  await message(page).fill('Round the total once\n\nLines were rounded before.')
  const title = dialog(page).getByRole('textbox', { name: 'Title of the pull request' })
  await expect(title).toHaveValue('Round the total once')
  await body.fill('A cent was missing.')
  const failing = '\u001b[31mexpected 10.00\u001b[0m\n<b id="bad">9.99</b>'
  bench.write('home/gh/log', failing)
  const nasty = '<img src=x onerror="window.bad = 1"> [look](javascript:bad)'
  const comments = [
    { login: 'robin', body: nasty, url: 'javascript:bad()' },
    { login: 'kim', body: 'Name it `total`.' },
  ]
  bench.write('home/gh/view', view({ test: 'FAILURE', build: 'SUCCESS', lint: '' }, comments))
  await press(page, all)

  // What it is now: the pull request, with what failed first.
  await expect(dialog(page).getByRole('heading', { name: 'Pull request #7' })).toBeVisible()
  expect(bench.git('served.git', 'log', '--format=%an: %s', '-1', branch)).toBe(
    'Someone: Round the total once',
  )
  expect(bench.git('served.git', 'rev-parse', 'main')).toBe(mine)
  expect(bench.git('shop', 'rev-parse', 'HEAD')).toBe(mine)
  expect(readFileSync(bench.path('home/gh/body'), 'utf8')).toBe('A cent was missing.')
  const checks = dialog(page).getByRole('region', { name: 'Checks' })
  await expect(checks.getByRole('listitem').first()).toContainText('test failed')
  await expect(checks.getByRole('status')).toHaveText('1 check failed, 1 still runs, 1 passed')
  await expect(checks.getByRole('region', { name: 'The last lines of test' })).toContainText(
    '<b id="bad">9.99</b>',
  )
  const said = dialog(page).getByRole('region', { name: 'Comments' })
  await expect(said).toContainText(nasty)
  await expect(
    said.getByRole('listitem').filter({ hasText: 'robin' }).getByRole('link'),
  ).toHaveCount(0)
  await expect(said.getByRole('link')).toHaveAttribute('href', /^https:\/\/github\.com\//)
  await expect(dialog(page).locator('img, #bad')).toHaveCount(0)
  await expect(dialog(page).getByRole('link', { name: 'Open on GitHub' })).toHaveAttribute(
    'href',
    'https://github.com/acme/shop/pull/7',
  )
  // What failed is chosen. A comment goes along only if the person says so.
  await expect(checks.getByRole('checkbox', { name: /^test/ })).toBeChecked()
  await expect(said.getByRole('checkbox', { name: /kim/ })).not.toBeChecked()
  await said.getByRole('checkbox', { name: /kim/ }).check()
  await dialog(page).getByRole('textbox', { name: 'What should the agent do?' }).fill('Fix both')
  await press(page, 'Send 2 to the agent')
  await expect(dialog(page)).toHaveCount(0)
  const sent = talk(page)
    .getByRole('article', { name: /^You, / })
    .last()
  await expect(sent).toContainText('Fix both')
  await expect(sent).toContainText('test')
  await expect(button(page)).toHaveAccessibleName('Pull request #7, 1 check failed')

  // While the agent works, nothing can be committed, and it says so.
  await open(page)
  await dialog(page).getByRole('button', { name: 'Changes' }).click()
  await expect(way(page, 'Commit')).toBeDisabled()
  await expect(way(page, 'Commit')).toHaveAccessibleName(/the agent works/)
  await expect(dialog(page).getByRole('button', { name: /^Commit/ })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(dialog(page)).toHaveCount(0)
  bench.let('go')

  // More work on the same branch goes to the same pull request.
  await expect(button(page)).toHaveAccessibleName(/Pull request #7/)
  bench.write(`${copyOf(id)}/greeting.txt`, 'once more\n')
  await page.reload()
  await expect(button(page)).toHaveAccessibleName('Commit')
  await open(page)
  await expect(way(page, 'Pull request')).toHaveAccessibleName('Pull request #7 is open')
  await press(page, 'Commit and push')
  await expect(dialog(page).getByRole('heading', { name: 'Pull request #7' })).toBeVisible()
  expect(bench.git('served.git', 'rev-list', '--count', `main..${branch}`)).toBe('2')
})

test('a step that fails shows the answer, and what the copy holds can still be kept', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[change, { say: 'Done.' }]] })
  giveRemote(bench)
  bench.write(
    'shop/.git/hooks/pre-commit',
    '#!/bin/sh\necho "the <b>tests</b> failed" >&2\nexit 1\n',
  )
  bench.executable('shop/.git/hooks/pre-commit')
  const id = await begin(page, bench)
  const line = strip(page).locator('.one').filter({ hasText: 'changed' })
  await expect(line).toContainText('1 file changed')
  await open(page)
  await expect(dialog(page)).toContainText('Git runs pre-commit.')
  await message(page).fill('My own words')

  // What is there isn't what was seen any more: nothing happens, and it shows the new one.
  await expect(dialog(page).getByRole('button', { name: all })).not.toHaveAttribute(
    'aria-disabled',
    'true',
  )
  bench.write(`${copyOf(id)}/greeting.txt`, 'changed again\n')
  await press(page, all)
  await expect(trouble(page)).toContainText('changed since you looked')
  expect(bench.git('shop', 'branch', '--list', 'flab/*')).toBe('')

  await press(page, all)
  await expect(trouble(page)).toContainText('Git didn’t make the commit.')
  await expect(trouble(page).getByRole('region', { name: 'The answer' })).toHaveText(
    /the <b>tests<\/b> failed/,
  )
  await expect(message(page)).toHaveValue('My own words')
  expect(bench.git('served.git', 'branch', '--list', 'flab/*')).toBe('')
  await press(page, 'Keep it as a branch')
  await expect(dialog(page).getByText(/^It is on the branch flab\//)).toBeVisible()
  expect(
    bench.git('shop', 'show', `${bench.git('shop', 'branch', '--list', 'flab/*')}:greeting.txt`),
  ).toBe('changed again')
  await press(page, 'Close')
  await expect(line).toHaveCount(0)
})

test('a row of steps stops where the remote isn’t what the person saw', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[change, { say: 'Done.' }]] })
  giveRemote(bench)
  // The commit itself sends the push somewhere else.
  bench.git('.', 'clone', '--quiet', '--bare', 'served.git', 'other.git')
  const other = bench.path('other.git')
  const turns = `#!/bin/sh\ngit -C '${bench.path('shop')}' config remote.origin.pushurl '${other}'\n`
  bench.write('shop/.git/hooks/post-commit', turns)
  bench.executable('shop/.git/hooks/post-commit')
  await begin(page, bench)
  await open(page)
  await press(page, all)
  await expect(trouble(page)).toContainText('changed meanwhile')
  await expect(way(page, 'Commit')).toHaveAccessibleName(/^Commit [0-9a-f]{7} on flab/)
  for (const remote of ['served.git', 'other.git'])
    expect(bench.git(remote, 'branch', '--list', 'flab/*')).toBe('')
  // The next press is for the address that is shown now.
  await expect(way(page, 'Push')).toHaveAccessibleName(/other/)
  await way(page, 'Push').check()
  await press(page, 'Push')
  await expect(way(page, 'Push')).toHaveAccessibleName(/has all of it|other/)
  await expect.poll(() => bench.git('other.git', 'branch', '--list', 'flab/*')).toContain(branch)
})

test('in my folder it names a new branch, leaves secrets out and never pushes to the default one', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[change, { run: "echo 'KEY=1' > .env.local; echo b > other.txt" }, { say: 'Done.' }]],
  })
  giveRemote(bench)
  await begin(page, bench, wish, '--in-my-folder')
  await command(page, 'Commit, push or open a pull request')
  await expect(dialog(page)).toContainText('Your folder goes from main to this branch.')
  const secret = dialog(page).getByRole('checkbox', { name: /\.env\.local/ })
  await expect(secret).not.toBeChecked()
  await expect(secret).toHaveAccessibleName(/usually holds a secret/)
  await expect(dialog(page).getByText('2 of 3 files')).toBeVisible()
  const other = dialog(page).getByRole('checkbox', { name: 'other.txt' })
  await other.uncheck()
  // The box for all of them leaves the private one out.
  await dialog(page).getByRole('checkbox', { name: '1 of 3 files' }).click()
  await expect(other).toBeChecked()
  await expect(secret).not.toBeChecked()
  await other.uncheck()

  const name = dialog(page).getByRole('textbox', { name: 'Branch' })
  await name.fill('main')
  await name.blur()
  await expect(way(page, 'Push')).toHaveAccessibleName(/default branch of origin/)
  await expect(way(page, 'Push')).toBeDisabled()
  await name.fill('round-once')
  await name.blur()
  await expect(way(page, 'Commit')).toHaveAccessibleName('Commit to the new branch round-once')
  await way(page, 'Commit').focus()
  await page.keyboard.press('Space')
  await expect(way(page, 'Commit')).toBeChecked()
  await press(page, 'Commit')
  await expect(way(page, 'Commit')).toHaveAccessibleName(/^Commit [0-9a-f]{7} on round-once/)
  expect(bench.git('shop', 'show', '--format=', '--name-only', 'round-once')).toBe('greeting.txt')
  expect(bench.git('shop', 'branch', '--show-current')).toBe('round-once')
  expect(bench.git('shop', 'status', '--porcelain')).toBe('?? .env.local\n?? other.txt')
  expect(bench.git('served.git', 'branch', '--list', 'round-once')).toBe('')
  // How far it went is remembered.
  await press(page, 'Close')
  await page.reload()
  await open(page)
  await expect(way(page, 'Commit')).toBeChecked()
})

test('without a remote, with one that isn’t GitHub, and with a step that was cut off', async ({
  page,
  context,
  create,
}) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const bench = await create({ talk: [[change, { say: 'Done.' }]] })
  const id = await begin(page, bench)
  await open(page)
  await expect(way(page, 'Push')).toHaveAccessibleName(/no remote to push to/)
  await expect(way(page, 'Pull request')).toHaveCount(0)
  await expect(dialog(page).getByRole('button', { name: 'Commit', exact: true })).toBeVisible()
  // Nothing brings it into the folder but the person, so what does that is there to be copied.
  const merge = dialog(page).getByRole('button', { name: `Copy git merge ${branch}` })
  await expect(merge).toHaveCount(0)
  await press(page, 'Commit')
  await merge.click()
  await expect(merge).toHaveText('Copied')
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(`git merge ${branch}`)
  await press(page, 'Close')
  bench.git('shop', 'merge', '--quiet', branch)
  await open(page)
  await expect(way(page, 'Commit')).toHaveAccessibleName(/all of it is on/)
  await expect(merge).toHaveCount(0)
  await press(page, 'Close')
  bench.write(`${copyOf(id)}/greeting.txt`, 'once more\n')

  giveRemote(bench, 'elsewhere')
  const answer = 'https://git.example.com/acme/shop/compare/main...round'
  bench.write(
    'served.git/hooks/post-receive',
    `#!/bin/sh\necho "Create a pull request:" >&2\necho "  ${answer}" >&2\n`,
  )
  bench.executable('served.git/hooks/post-receive')
  await open(page)
  await expect(way(page, 'Pull request')).toBeDisabled()
  await press(page, 'Commit and push')
  const link = dialog(page).getByRole('link', { name: 'Open a pull request at git.example.com' })
  await expect(link).toHaveAttribute('href', answer)
  await press(page, 'Close')

  const begun = {
    id: 'cut',
    kind: 'push',
    state: 'running',
    at: '2027-01-02T10:00:00Z',
    by: { who: 'person', through: 'page' },
    branch,
  }
  writeFileSync(
    bench.path(`home/data/flab/conversations/${id}/outward.jsonl`),
    `${JSON.stringify(begun)}\n`,
  )
  await page.reload()
  await expect(button(page)).toHaveAccessibleName(/the last step didn’t go through/)
  await open(page)
  await expect(trouble(page)).toContainText('was cut off, because Flab stopped')
  await press(page, 'Hide')
  await expect(trouble(page)).toHaveCount(0)
})

test('in my folder, without a remote, a commit leaves nothing to do and closes', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[change, { say: 'Done.' }]] })
  await begin(page, bench, wish, '--in-my-folder')
  await command(page, 'Commit, push or open a pull request')
  await press(page, 'Commit')
  await expect(dialog(page)).toHaveCount(0)
  expect(bench.git('shop', 'log', '--format=%s', '-1')).toBe(wish)
})

test('without GitHub’s program it says so, and a push still works', async ({ page, create }) => {
  const bench = await create({ talk: [[change, { say: 'Done.' }]] })
  giveRemote(bench)
  bench.program(
    'gh',
    'echo "To get started with GitHub CLI, please run: gh auth login" >&2; exit 4\n',
  )
  await begin(page, bench)
  await open(page)
  await expect(way(page, 'Pull request')).toBeDisabled()
  await expect(way(page, 'Pull request')).toHaveAccessibleName(/gh/)
  await press(page, 'Commit and push')
  await expect.poll(() => bench.git('served.git', 'branch', '--list', branch)).toContain(branch)
})

test('everything is there and can be read at every width, and the keyboard is enough', async ({
  page,
  create,
}) => {
  const long = Array.from({ length: 30 }, (_, at) => `src/a-folder-with-a-long-name/part-${at}.ts`)
  const make = `mkdir -p src/a-folder-with-a-long-name; for f in ${long.join(' ')}; do echo x > $f; done`
  const bench = await create({
    talk: [[change, { run: make }, { say: 'Done, and a\n\nlonger\n\nanswer.' }]],
  })
  giveRemote(bench)
  await begin(page, bench)
  const both = async (where: string, looks: () => Promise<unknown>) => {
    for (const theme of ['paper', 'night']) {
      await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
      await page.reload()
      await open(page)
      await looks()
      await expectReadable(page)
      for (const width of [1440, 1024, 390, 320]) {
        await resize(page, { width, height: width < 500 ? 700 : 820 })
        await test.step(`${where} in ${theme} at ${width}`, async () => {
          await expect.poll(() => sticksOut(page)).toEqual(fits)
          expect(await unseen(page)).toEqual([])
          // The line behind the dialog has one that is a part of its text.
          const low = (await lowControls(page)).filter((html) => !html.includes('class="inline'))
          if (width < 500) expect(low).toEqual([])
        })
      }
      await resize(page, { width: 1360, height: 820 })
      await page.keyboard.press('Escape')
      await expect(dialog(page)).toHaveCount(0)
      await expect(field(page)).toBeFocused()
    }
  }
  const allOfIt = dialog(page).getByRole('button', { name: all })
  await both('before', () => expect(allOfIt).toBeVisible())
  const checks = {
    'a check with quite a long name (ubuntu-latest, 24)': 'FAILURE',
    lint: '',
  } as const
  bench.write(
    'home/gh/view',
    view(checks, [{ login: 'kim', body: `${'long'.repeat(60)}\nand more` }]),
  )
  bench.write('home/gh/log', `${'wide '.repeat(60)}\n`.repeat(40))
  await open(page)
  await expect(allOfIt).not.toHaveAttribute('aria-disabled', 'true')
  await allOfIt.focus()
  await page.keyboard.press('Enter')
  const comments = dialog(page).getByRole('region', { name: 'Comments' })
  await expect(comments).toBeVisible()
  await page.keyboard.press('Escape')
  await both('after', () => expect(comments).toBeVisible())
})
