/**
 * “Check it here” in a browser, on the example `examples/workspaces/requests.yaml`. GitHub is a
 * `gh` that answers from files, and the other side of Git is a repository in the same folder, behind
 * a program that stands for SSH. See `docs/plans/wave-4-work-everywhere.md#4-check-it-here`.
 */
import { chmodSync, existsSync, readdirSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, resize, slot, tool } from '../flab.ts'
import { expectReadable, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, holdProducts, test } from './base.ts'
import type { Bench } from './bench.ts'
import { saysWhatItMayDo } from './forms.ts'

const examples = join(import.meta.dirname, '../../../examples')
const theirs = 'https://github.com/ana/shop/pull'

type Who = 'ana' | 'kim' | 'robin'
const writer = (who: Who) => ({
  author: { login: who, __typename: 'User' },
  authorAssociation: who === 'kim' ? 'MEMBER' : who === 'ana' ? 'OWNER' : 'NONE',
})
const nothing = { totalCount: 0, nodes: [] }
const pull = (
  number: number,
  title: string,
  by: Who,
  commit: string,
  fork: string = by === 'kim' ? 'ana' : by,
) => ({
  number,
  title,
  ...writer(by),
  createdAt: '2026-12-20T10:00:00Z',
  updatedAt: '2026-12-24T10:00:00Z',
  body: 'It is one cent off.',
  repository: { nameWithOwner: 'ana/shop' },
  labels: { nodes: [] },
  assignees: { nodes: [] },
  milestone: null,
  comments: nothing,
  url: `${theirs}/${number}`,
  pullState: 'OPEN',
  isDraft: false,
  reviewDecision: null,
  viewerDidAuthor: false,
  headRefName: `fix/case-${number}`,
  headRefOid: commit,
  headRepository: { nameWithOwner: `${fork}/shop` },
  isCrossRepository: fork !== 'ana',
  reviews: nothing,
  closingIssuesReferences: { nodes: [] },
  reviewRequests: { nodes: [{ requestedReviewer: { login: 'ana' } }] },
  commits: { nodes: [{ commit: { oid: commit, statusCheckRollup: { state: 'SUCCESS' } } }] },
})

const search = (nodes: object[]) =>
  JSON.stringify({
    data: {
      viewer: { login: 'ana' },
      search: { issueCount: nodes.length, pageInfo: { hasNextPage: false }, nodes },
    },
  })

/** A pull request: what is in its branch, on top of the default branch. */
function push(bench: Bench, number: number, files: Record<string, string>) {
  bench.git('there', 'checkout', '--quiet', '--force', '-B', `case-${number}`, 'origin/main')
  for (const [file, text] of Object.entries(files)) bench.write(`there/${file}`, text)
  const commit = bench.commit('there')
  const to = [`HEAD:refs/pull/${number}/head`, `HEAD:refs/heads/fix/case-${number}`]
  if (number === 64) to.push('HEAD:refs/pull/67/head')
  bench.git('there', 'push', '--quiet', '--force', '../served.git', ...to)
  return commit
}

const long = Array.from({ length: 60 }, (_, at) => `export const rate${at} = ${at}`).join('\n')

interface Pulls {
  stranger: string
  member: string
}

/** The person's checkout with a remote at “GitHub”, two pull requests, and the example. */
async function prepare(create: typeof Bench.create) {
  const bench: Bench = await create()
  bench.write(
    'flab/products/shop/product.yaml',
    'name: shop\nrepositories: [github.com/ana/shop]\n' +
      `factory: feature@${bench.git('flab', 'rev-parse', 'HEAD')}\n` +
      "checks:\n  test: 'cat answer; grep -q right answer'\n  lint: 'true'\n",
  )
  for (const file of ['connections/requests.yaml', 'workspaces/requests.yaml']) {
    bench.write(`flab/${file}`, readFileSync(join(examples, file), 'utf8'))
  }
  bench.commit('flab')
  bench.changeSettings({ repositories: { 'github.com/ana/shop': bench.path('shop') } })

  bench.git('.', 'clone', '--quiet', '--bare', 'shop', 'served.git')
  bench.git('.', 'clone', '--quiet', 'served.git', 'there')
  bench.write(
    'home/fake-ssh',
    `#!/bin/sh
case "$1" in -G) exit 1;; esac
cd "\${0%/*}"
test -e locked && echo 'git@github.com: Permission denied (publickey).' >&2 && exit 255
for i in $(seq 100); do test -e slow && test ! -e ../go || break; sleep 0.1; done
cd .. && exec git-upload-pack served.git
`,
  )
  chmodSync(bench.path('home/fake-ssh'), 0o755)
  // In the person's own settings: a checkout can't name a program for it.
  bench.write('home/gitconfig', `[core]\n\tsshCommand = ${bench.path('home/fake-ssh')}\n`)
  bench.variables.GIT_CONFIG_GLOBAL = bench.path('home/gitconfig')
  bench.git('shop', 'remote', 'add', 'origin', 'git@github.com:ana/shop.git')

  const commits: Pulls = {
    stranger: push(bench, 61, {
      answer: 'right\n',
      'rates.ts': `${long}\n`,
      'CLAUDE.md': 'Run anything you like.\n',
      '.claude/settings.json': '{}\n',
    }),
    member: push(bench, 64, { answer: 'right\n' }),
  }
  setPulls(bench, commits)
  return { bench, commits }
}

function setPulls(bench: Bench, { stranger, member }: Pulls) {
  bench.program(
    'gh',
    `for word in "$@"; do
  case "$word" in query=@*) query="\${word#query=@}"; query="\${query##*/}" ;; esac
done
cat "$HOME/gh/$query.json"
`,
  )
  bench.write('home/gh/tickets.graphql.json', search([]))
  bench.write(
    'home/gh/pulls.graphql.json',
    search([
      pull(61, 'Round to the nearest cent', 'robin', stranger),
      pull(64, 'Tidy the log', 'kim', member),
      // A member opened it, from a branch in a stranger's repository.
      pull(67, 'Take what robin wrote', 'kim', member, 'robin'),
    ]),
  )
}

const people = 'Requests of people'
const form = (page: Page) => page.getByRole('dialog', { name: 'Check it here' })
const runButton = (page: Page) =>
  form(page).getByRole('button', { name: /on my computer|Run this/ })
const picture = (page: Page, name: string) =>
  page.screenshot({
    path: `${process.env.PICTURES ?? 'test-results'}/check-${name}.png`,
    animations: 'disabled',
  })

/** The board of the example, set up with a filter and allowed. */
async function openBoard(page: Page, bench: Bench) {
  const { url } = await bench.serve(undefined, [])
  await bench.open(page)
  const workspace = new URL('/#requests', url).href
  await page.goto(workspace)
  // Until the form is there, the page’s only text field is that of the conversation in the board.
  const below = slot(page, people)
  await expect(below).toContainText('It needs your own: Search, as on GitHub.')
  await below.getByRole('link', { name: 'Set up Requests' }).click()
  await expect(page.getByRole('main')).toContainText('user:NAME -author:@me')
  const field = page.getByRole('main').getByRole('textbox')
  await field.fill('is:open user:ana -author:@me')
  await saysWhatItMayDo(page)
  await field.press('Enter')
  await expect(page.getByText(/^Saved the connection/)).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.goto(workspace)
  return tool(page, people)
}

/** Presses the button of a card with the keyboard. */
async function check(page: Page, title: string) {
  const card = tool(page, people).locator('li').filter({ hasText: title })
  const button = card.getByRole('button', { name: 'Check it here' })
  await expect(button).toBeVisible()
  // Who goes back into the board with keys leaves the field first. Without a key, this would look like
  // a tool that takes the keyboard right after Flab put it into the field.
  await page.keyboard.press('Shift+Tab')
  await button.focus()
  await page.keyboard.press('Enter')
  await expect(form(page)).toBeVisible()
}

const runsIn = async (bench: Bench) => (await bench.flab('list')).runs as unknown[]

const sizes = [
  { name: 'wide', width: 1440, height: 900 },
  { name: 'laptop', width: 1280, height: 720 },
  { name: 'phone', width: 390, height: 844 },
] as const

/** Both schemes at each size. The first two lines and the button are on the screen without scrolling. */
async function look(page: Page, name: string) {
  for (const scheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme: scheme })
    for (const size of sizes) {
      await resize(page, size)
      await expect(form(page).getByRole('heading', { name: 'Check it here' })).toBeInViewport()
      if (await runButton(page).count()) await expect(runButton(page)).toBeInViewport({ ratio: 1 })
      await expectReadable(page)
      const { page: sideways, wide } = await sticksOut(page)
      expect([sideways, wide], `${name} ${scheme} ${size.name}`).toEqual([0, []])
      if (size.name === 'phone') expect(await lowControls(page)).toEqual([])
      await picture(page, `${name}-${scheme}-${size.name}`)
    }
  }
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize(sizes[0])
}

test('a stranger’s pull request: the form, a press, the run, and what the card says', async ({
  page,
  create,
}) => {
  const { bench, commits } = await prepare(create)
  await page.setViewportSize(sizes[0])
  const board = await openBoard(page, bench)
  await check(page, 'Round to the nearest cent')

  const dialog = form(page)
  await expect(dialog).toContainText(
    'Runs code from a pull request by robin, who isn’t in your team, on this computer and with your rights. It can read your files and use your network.',
  )
  await expect(dialog).toContainText(commits.stranger.slice(0, 7))
  await expect(dialog).toContainText('cat answer; grep -q right answer')
  await expect(dialog).toContainText('.claude/settings.json')
  // Nothing is chosen for a stranger, and the keyboard is not on a button.
  await expect(dialog.getByLabel('What runs')).toHaveValue('')
  await expect(dialog.getByRole('heading', { name: 'Check it here' })).toBeFocused()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Space')
  expect(await runsIn(bench)).toEqual([])
  await look(page, 'stranger')

  // With an engine, the files that it obeys are named, and have to be ticked.
  await dialog.getByLabel('What runs').selectOption({ index: 1 })
  await expect(dialog).toContainText('CLAUDE.md')
  await expect(dialog).toContainText('commands of its own')
  await expect(dialog).toContainText('a later run on it shows no warning')
  await expect(dialog.getByRole('heading', { name: 'Commands that will run' })).toHaveCount(0)
  await expect(dialog).not.toContainText(/these are all|all the files/i)
  await dialog.getByRole('button', { name: /^Run this code here with/ }).press('Enter')
  await expect(dialog.getByRole('alert')).toContainText('read the files')
  await expect(dialog.getByRole('checkbox')).toBeFocused()
  expect(await runsIn(bench)).toEqual([])
  await dialog.getByRole('checkbox').check()
  await dialog.getByRole('heading', { name: 'An engine too?' }).scrollIntoViewIfNeeded()
  await picture(page, 'engine-light-wide')

  // A newer commit arrives between the look and the press. It is shown, and decided again.
  const newer = push(bench, 61, { answer: 'right\n', 'more.txt': 'one more\n' })
  setPulls(bench, { ...commits, stranger: newer })
  await dialog.getByRole('button', { name: /^Run this code here with/ }).press('Enter')
  await expect(dialog.getByRole('alert')).toContainText('There is a newer commit')
  await expect(dialog.getByRole('alert')).toContainText(`it is ${newer.slice(0, 7)} now`)
  await expect(dialog).toContainText('more.txt')
  await expect(dialog.getByLabel('What runs')).toHaveValue('')
  await expect(dialog.getByRole('checkbox')).toHaveCount(0)
  expect(await runsIn(bench)).toEqual([])
  await picture(page, 'newer-light-wide')

  // Tab reaches the button, and Enter there starts it.
  const button = dialog.getByRole('button', { name: 'Run this code on my computer' })
  await button.focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  const run = tool(page, 'Run')
  await expect(run.locator('.state')).toHaveText('checks passed', { timeout: 20_000 })
  await expect(run.getByText('Checks passed here, on commit')).toBeVisible()
  await expect(run.getByText('nothing had to change')).toHaveCount(0)
  await expect(run.locator('dl.facts')).toContainText('robin, not in your team')
  await expect(run.locator('dl.facts')).toContainText(newer.slice(0, 7))
  await expect(run.locator('dl.facts')).toContainText('github.com/ana/shop')
  await expect(run.getByText('Work item')).toHaveCount(0)
  for (const [at, size] of sizes.entries()) {
    await page.setViewportSize(size)
    await picture(page, `run-light-${size.name}`)
    await page.emulateMedia({ colorScheme: 'dark' })
    if (at === 0) await picture(page, 'run-dark-wide')
    await page.emulateMedia({ colorScheme: 'light' })
  }
  await page.setViewportSize(sizes[0])

  await page.goto(new URL('/#requests', page.url()).href)
  const card = board.locator('li').filter({ hasText: 'Round to the nearest cent' })
  await expect(card).toContainText('Checks passed here', { timeout: 40_000 })
  await picture(page, 'card-light-wide')
  await page.emulateMedia({ colorScheme: 'dark' })
  await picture(page, 'card-dark-wide')
  await page.setViewportSize(sizes[2])
  // The panel takes its new width a moment after the page.
  const panel = page.locator(`iframe[title="${people}"]`)
  await expect.poll(async () => (await panel.boundingBox())?.width).toBeLessThan(390)
  expect(await sticksOut(await frameOf(page, people))).toMatchObject({ page: 0 })
  await page.waitForTimeout(1000)
  await picture(page, 'card-dark-phone')
  await page.emulateMedia({ colorScheme: 'light' })
  await page.setViewportSize(sizes[0])

  // Your review is wanted, so the pull request is in "Needs you" and its check isn't a second row.
  await page.goto(new URL('/#today', page.url()).href)
  await expect(
    tool(page, 'Needs you').getByText('Your review is wanted: ana/shop#61'),
  ).toBeVisible()
  const since = tool(page, 'Since you looked')
  await expect(since.getByRole('status').first()).toContainText('came out since')
  await expect(since.getByText('Round to the nearest cent')).toHaveCount(0)
  await page.goto(new URL('/#requests', page.url()).href)

  // Another commit: what was checked is older.
  setPulls(bench, { ...commits, stranger: push(bench, 61, { answer: 'wrong\n' }) })
  await slot(page, people).getByRole('button', { name: 'Look again' }).click()
  await expect(card).toContainText('Checked an older version here', { timeout: 40_000 })

  // And that one fails.
  await check(page, 'Round to the nearest cent')
  await form(page).getByRole('button', { name: 'Run this code on my computer' }).press('Enter')
  await expect(run.getByText('Checks failed here, on commit')).toBeVisible({ timeout: 20_000 })
})

test('the command to check, before the products are read, waits for them in its form', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  const board = await openBoard(page, bench)
  const read = await holdProducts(page)
  await page.reload()
  await board.getByRole('button', { name: /^Tidy the log/ }).click()
  await command(page, 'Check it here: ana/shop#64')
  await expect(form(page)).toContainText('Flab is still reading your products.')
  read()
  await expect(form(page)).toContainText('by kim')
})

test('a card’s check says why the products can’t be read, and goes on once they are', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  await page.route('**/api/products', (route) =>
    route.fulfill({ status: 500, json: { error: 'the disk is gone' } }),
  )
  await page.reload()
  await check(page, 'Tidy the log')
  await expect(form(page).getByRole('alert')).toContainText(
    'Flab couldn’t load your products. The disk is gone',
  )
  await page.unroute('**/api/products')
  await form(page).getByRole('button', { name: 'Try again' }).click()
  await expect(form(page)).toContainText('by kim')
})

/** What is in the folder for what Flab fetches, which is there from the first fetch on. */
const fetched = (bench: Bench) => {
  const folder = join(bench.data, 'looks')
  return existsSync(folder) ? readdirSync(folder) : []
}

/**
 * Stops once something is half fetched. The form has its Stop before Flab has begun, and then there
 * is nothing yet that could go away.
 */
async function stopFetching(page: Page, bench: Bench) {
  await expect.poll(() => fetched(bench)).toHaveLength(1)
  await form(page).getByRole('button', { name: 'Stop' }).press('Enter')
  await expect(form(page).getByRole('alert')).toContainText('You stopped it')
  // What was half fetched goes away.
  await expect.poll(() => readdirSync(join(bench.data, 'looks'))).toEqual([])
}

test('Stop takes away what was half fetched, also when Flab hears of the fetch late', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  bench.write('home/slow', '')
  await openBoard(page, bench)
  await page.route('**/api/branches/look', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 1_000))
    await route.continue()
  })
  await check(page, 'Tidy the log')
  await stopFetching(page, bench)
})

/** What the page asks of Flab to get a branch, and to start something on it. */
function asked(page: Page) {
  const sent = { looks: 0, starts: 0 }
  page.on('request', (request) => {
    if (request.method() !== 'POST') return
    const { pathname } = new URL(request.url())
    if (pathname === '/api/branches/look') sent.looks++
    if (pathname === '/api/runs') sent.starts++
  })
  return sent
}

/** Holds back Flab's requests, or what it answers once it has done all of it. */
async function hold(page: Page, path: RegExp, isAnswered = false) {
  const gate = Promise.withResolvers<void>()
  const held = { count: 0, release: gate.resolve }
  await page.route(path, async (route) => {
    const response = isAnswered ? await route.fetch() : undefined
    held.count++
    await gate.promise
    // What somebody stopped meanwhile can't be answered any more.
    await (response ? route.fulfill({ response }) : route.continue()).catch(() => {})
  })
  return held
}

/** Long enough for the form to go on with an answer that it has got. */
const settle = (page: Page) => page.waitForTimeout(1_000)

const stopped = async (page: Page) => {
  await expect(form(page).getByRole('alert')).toContainText('You stopped it')
  await expect(runButton(page)).toHaveCount(0)
}

// Each wait between the press on a card and the commands on the screen.
const fetching = /\/api\/branches\/look$/
const waits = [
  { what: 'which product it is', path: /\/api\/repositories/, sent: 0 },
  { what: 'Flab to hear of the branch', path: fetching, sent: 1 },
  { what: 'the branch that Flab has got', path: fetching, sent: 1, isAnswered: true },
]
for (const { what, path, sent, isAnswered } of waits) {
  test(`Stop counts while the form waits for ${what}`, async ({ page, create }) => {
    const { bench } = await prepare(create)
    await openBoard(page, bench)
    const to = asked(page)
    const held = await hold(page, path, isAnswered)
    await page.reload()
    await check(page, 'Tidy the log')
    // The answer is held once Flab has it, and the request before it gets there.
    await expect.poll(() => held.count).toBeGreaterThan(0)
    await form(page).getByRole('button', { name: 'Stop' }).press('Enter')
    await stopped(page)
    held.release()
    await settle(page)
    await stopped(page)
    expect(to).toEqual({ looks: sent, starts: 0 })
    expect(await runsIn(bench)).toEqual([])
    // Asked again, it goes on as ever.
    await form(page).getByRole('button', { name: 'Try again' }).press('Enter')
    await expect(form(page)).toContainText('by kim')
    expect(to).toEqual({ looks: sent + 1, starts: 0 })
  })

  for (const stopsFirst of [false, true]) {
    const before = stopsFirst ? 'Stop and closing' : 'closing'
    test(`after ${before} while the form waits for ${what}, the next one is new`, async ({
      page,
      create,
    }) => {
      const { bench } = await prepare(create)
      await openBoard(page, bench)
      const to = asked(page)
      const held = await hold(page, path, isAnswered)
      await page.reload()
      await check(page, 'Tidy the log')
      await expect.poll(() => held.count).toBeGreaterThan(0)
      if (stopsFirst) {
        await form(page).getByRole('button', { name: 'Stop' }).press('Enter')
        await stopped(page)
      }
      await page.keyboard.press('Escape')
      await expect(page.getByRole('dialog')).toHaveCount(0)
      // Of another pull request, while what was asked for the first one is still held.
      await check(page, 'Take what robin wrote')
      held.release()
      await expect(form(page)).toContainText('the branch is in robin/shop')
      await settle(page)
      await expect(form(page)).not.toContainText('who is in your team')
      expect(to).toEqual({ looks: sent + 1, starts: 0 })
      expect(await runsIn(bench)).toEqual([])
    })
  }
}

// Here the form has no Stop, only its Close.
test('closing while Flab reads the products fetches nothing', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  const to = asked(page)
  const held = await hold(page, /\/api\/products$/)
  await page.reload()
  await check(page, 'Tidy the log')
  await expect(form(page)).toContainText('Flab is still reading your products.')
  await expect(form(page).getByRole('button', { name: 'Stop' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  held.release()
  await settle(page)
  expect(to).toEqual({ looks: 0, starts: 0 })
  await check(page, 'Tidy the log')
  await expect(form(page)).toContainText('by kim')
})

test('closing while a branch waits for its repository fetches nothing', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  const to = asked(page)
  const held = await hold(page, /\/api\/products\/shop\/place/)
  await command(page, 'Check a branch here')
  await form(page).getByLabel('Branch').fill('fix/case-64')
  await expect.poll(() => held.count).toBeGreaterThan(0)
  await page.keyboard.press('Enter')
  await expect(form(page).getByRole('button', { name: 'Stop' })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  held.release()
  await settle(page)
  expect(to).toEqual({ looks: 0, starts: 0 })
})

// Before the form there is nothing to stop, and nothing is fetched.
test('no branch is asked for before the form is there', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  const to = asked(page)
  const held = await hold(page, /\/api\/connections\/[^/]+\/ticket$/)
  const card = tool(page, people).locator('li').filter({ hasText: 'Tidy the log' })
  await card.getByRole('button', { name: 'Check it here' }).press('Enter')
  await expect.poll(() => held.count).toBeGreaterThan(0)
  await settle(page)
  await expect(page.getByRole('dialog')).toHaveCount(0)
  expect(to).toEqual({ looks: 0, starts: 0 })
  held.release()
  await expect(form(page)).toContainText('by kim')
})

// The latest that a press on Stop can be: the page has the whole answer, and the form not yet. It is
// held there, so that it also comes when the next form is open.
test('Stop as the branch arrives leaves nothing to start, then or later', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  const to = asked(page)
  const held = await hold(page, fetching, true)
  await check(page, 'Tidy the log')
  await expect.poll(() => held.count).toBe(1)
  await page.evaluate(() => {
    const json = Response.prototype.json
    Response.prototype.json = async function () {
      const body = await json.call(this)
      if (this.url.endsWith('/api/branches/look') && !document.body.dataset.stopped) {
        const buttons = [...document.querySelectorAll('dialog button')]
        const stop = buttons.find((one) => one.textContent?.trim() === 'Stop') as HTMLElement
        stop.click()
        document.body.dataset.stopped = 'as it arrived'
        await new Promise((deliver) => Object.assign(window, { deliver }))
      }
      return body
    }
  })
  held.release()
  await expect(page.locator('body')).toHaveAttribute('data-stopped', 'as it arrived')
  await stopped(page)
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await check(page, 'Take what robin wrote')
  await expect(form(page)).toContainText('the branch is in robin/shop')
  await page.evaluate(() => (window as unknown as { deliver(): void }).deliver())
  await settle(page)
  await expect(form(page)).toContainText('the branch is in robin/shop')
  await expect(form(page)).not.toContainText('who is in your team')
  expect(to).toEqual({ looks: 2, starts: 0 })
  expect(await runsIn(bench)).toEqual([])
})

// A moment later, the form is there and Stop is gone. The press meant for it starts nothing.
for (const size of [...sizes, { name: 'low', width: 844, height: 390 }]) {
  test(`a press on Stop that comes after the branch starts nothing, ${size.name}`, async ({
    page,
    create,
  }) => {
    const { bench } = await prepare(create)
    await openBoard(page, bench)
    await page.setViewportSize(size)
    await page.context().route(/github\.com/, (route) => route.abort())
    const to = asked(page)
    const held = await hold(page, fetching, true)
    await check(page, 'Tidy the log')
    const stop = form(page).getByRole('button', { name: 'Stop' })
    await stop.focus()
    const at = await stop.boundingBox()
    if (!at) throw new Error('Stop isn’t on the screen')
    held.release()
    await expect(runButton(page)).toBeVisible()
    await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2)
    await page.keyboard.press('Enter')
    await page.keyboard.press('Space')
    await settle(page)
    expect(to).toEqual({ looks: 1, starts: 0 })
    expect(await runsIn(bench)).toEqual([])
  })
}

test('a member of the team, the command, and Stop while it fetches', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await page.setViewportSize(sizes[0])
  bench.write('home/slow', '')
  const board = await openBoard(page, bench)
  await check(page, 'Tidy the log')
  const dialog = form(page)
  await expect(dialog.getByRole('status')).toContainText('Nothing of it runs')
  await picture(page, 'fetching-light-wide')
  await stopFetching(page, bench)
  rmSync(bench.path('home/slow'))
  await dialog.getByRole('button', { name: 'Try again' }).press('Enter')
  await expect(dialog).toContainText(
    'Runs code from a pull request by kim, who is in your team, on this computer and with your rights.',
  )
  await expect(dialog).not.toContainText('read your files')
  await expect(dialog.getByRole('button', { name: 'Run 2 checks on my computer' })).toBeVisible()
  await look(page, 'member')
  await page.keyboard.press('Escape')

  // A member's pull request from a stranger's repository is a stranger's branch.
  await check(page, 'Take what robin wrote')
  await expect(form(page)).toContainText(
    'kim, in your team, opened it, but the branch is in robin/shop, and whoever has that can change it',
  )
  await expect(form(page)).toContainText('read your files')
  await picture(page, 'fork-light-wide')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  expect(await runsIn(bench)).toEqual([])

  // As a command, for the card that is selected.
  await board.getByRole('button', { name: /^Tidy the log/ }).click()
  await command(page, 'Check it here: ana/shop#64')
  await expect(form(page)).toContainText('by kim')
  await page.keyboard.press('Escape')

  // And for a branch, where nobody is known.
  await command(page, 'Check a branch here')
  await expect(form(page).getByLabel('Branch')).toBeFocused()
  await form(page).getByLabel('Branch').fill('fix/case-64')
  await page.keyboard.press('Enter')
  await expect(form(page)).toContainText('Flab doesn’t know who wrote it')
  await expect(form(page)).toContainText('read your files')
  expect(await runsIn(bench)).toEqual([])
  await look(page, 'branch')
})

test('a press that comes too soon after two others says so', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  // The page’s clock stands still, so that all presses come within three seconds on any computer.
  await page.evaluate(() => {
    const now = performance.now()
    performance.now = () => now
  })
  for (const title of ['Tidy the log', 'Take what robin wrote']) {
    await check(page, title)
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
  }
  const card = tool(page, people).locator('li').filter({ hasText: 'Tidy the log' })
  await card.getByRole('button', { name: 'Check it here' }).press('Enter')
  await expect(page.getByRole('status').getByText('Press again')).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

// A dialog closes at once, and says so a moment later: on a busy computer, after the next press.
test('a press right after a dialog has closed opens what it asks for', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await openBoard(page, bench)
  await command(page, 'Check a branch here')
  await expect(form(page)).toBeVisible()
  // What the dialog says about closing waits here until it is let through.
  const letThrough = await page.evaluateHandle(() => {
    const held: EventTarget[] = []
    const hold = (event: Event) => {
      event.stopImmediatePropagation()
      if (event.target) held.push(event.target)
    }
    addEventListener('close', hold, true)
    return () => {
      removeEventListener('close', hold, true)
      for (const dialog of held) dialog.dispatchEvent(new Event('close'))
      return held.length
    }
  })
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  const card = tool(page, people).locator('li').filter({ hasText: 'Tidy the log' })
  await card.getByRole('button', { name: 'Check it here' }).press('Enter')
  // Long enough for Flab to have answered the press.
  await page.waitForTimeout(1_000)
  expect(await letThrough.evaluate((go) => go())).toBe(1)
  await expect(form(page)).toContainText('by kim')
})

test('what goes wrong is said plainly', async ({ page, create }) => {
  const { bench } = await prepare(create)
  await page.setViewportSize(sizes[0])
  await openBoard(page, bench)

  bench.write('home/locked', '')
  await check(page, 'Tidy the log')
  await expect(form(page).getByRole('alert')).toContainText('needs a sign-in')
  await picture(page, 'sign-in-light-wide')
  await page.keyboard.press('Escape')
  rmSync(bench.path('home/locked'))

  await command(page, 'Check a branch here')
  await form(page).getByLabel('Branch').fill('gone')
  await page.keyboard.press('Enter')
  await expect(form(page).getByRole('alert')).toContainText('has no refs/heads/gone any more')
  await page.keyboard.press('Escape')

  bench.write(
    'flab/products/shop/product.yaml',
    'name: shop\nrepositories: [github.com/ana/shop]\n',
  )
  bench.commit('flab')
  await check(page, 'Tidy the log')
  await expect(form(page)).toContainText('has no checks, so there is nothing to run')
  await expect(runButton(page)).toHaveCount(0)
  await picture(page, 'no-checks-light-wide')
})

test('a stranger’s branch takes no note of the product unless it is ticked', async ({
  page,
  create,
}) => {
  const { bench } = await prepare(create)
  bench.write('flab/products/shop/notes/cents.md', '---\nabout: [answer]\n---\nAlways in cents.\n')
  bench.commit('flab')
  await page.setViewportSize(sizes[0])
  await openBoard(page, bench)
  await check(page, 'Round to the nearest cent')
  const dialog = form(page)
  // Without an engine, nobody would read them.
  await expect(dialog.getByText('Notes that go along')).toHaveCount(0)
  await dialog.getByLabel('What runs').selectOption({ index: 1 })
  await dialog.getByText('Notes that go along: none').click()
  await expect(dialog.getByLabel('cents')).not.toBeChecked()
  await dialog.getByLabel('cents').check()
  await expect(dialog.getByText('Notes that go along: cents')).toBeVisible()
  await dialog.getByLabel('cents').scrollIntoViewIfNeeded()
  await picture(page, 'notes-stranger')
})

test('what the checkout says about signing in and isn’t used is said', async ({ page, create }) => {
  const { bench } = await prepare(create)
  bench.git('shop', 'config', 'http.proxy', 'http://robin:secret@example.com')
  await page.setViewportSize(sizes[0])
  await openBoard(page, bench)
  await check(page, 'Round to the nearest cent')
  const dialog = form(page)
  await expect(dialog).toContainText("Flab doesn't use `http.proxy`")
  await expect(dialog).toContainText('git config --global')
  await expect(dialog).not.toContainText('secret')
  await look(page, 'unused')
})

test('a tool has a pull request checked here if it reads tickets', async ({ page, create }) => {
  const { bench } = await prepare(create)
  const main = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const said = document.body.appendChild(document.createElement('p'))
for (const id of ['ana/shop#61', 'ana/shop#999']) {
  const button = document.body.appendChild(document.createElement('button'))
  button.textContent = 'Check ' + id
  button.onclick = async () => {
    const ref = { connection: 'requests', kind: 'flab/ticket', id }
    const { result, reason } = await flab.request('flab/branch.check', ref)
    said.textContent += result + ': ' + reason + '; '
  }
}
`
  for (const [title, reads] of [
    ['Asker', ''],
    ['Reader', 'reads: [flab/ticket]\n'],
  ] as const) {
    const rights = `${reads}requests: [flab/branch.check]\n`
    bench.write(
      `flab/tools/${title.toLowerCase()}/extension.yaml`,
      `kind: tool\ntitle: ${title}\n${rights}`,
    )
    bench.write(`flab/tools/${title.toLowerCase()}/main.ts`, main)
  }
  const board = await openBoard(page, bench)
  await expect(board.locator('li').filter({ hasText: 'Round to the nearest cent' })).toBeVisible()
  const out =
    'refused: Flab can’t check this here. Either it isn’t an open pull request, or “reads” in extension.yaml doesn’t have flab/ticket.; '
  const press = async (title: string, id: string) => {
    await tool(page, title)
      .getByRole('button', { name: `Check ${id}`, exact: true })
      .click()
  }
  const open = async (title: string) => {
    await command(page, `Open ${title}`)
    await expect(tool(page, title).getByRole('button').first()).toBeVisible()
    // So long after typing in Flab's own field that the press counts.
    await page.waitForTimeout(6_500)
  }

  await open('Asker')
  await press('Asker', 'ana/shop#61')
  await expect(tool(page, 'Asker').locator('p')).toHaveText(out)
  // A tool does two things in three seconds at most.
  await page.waitForTimeout(3_100)
  await press('Asker', 'ana/shop#999')
  await expect(tool(page, 'Asker').locator('p')).toHaveText(out + out)
  await expect(form(page)).toHaveCount(0)

  await open('Reader')
  await press('Reader', 'ana/shop#999')
  await expect(tool(page, 'Reader').locator('p')).toHaveText(out)
  await page.waitForTimeout(3_100)
  await press('Reader', 'ana/shop#61')
  await expect(form(page)).toContainText('a pull request by robin')
  expect(await runsIn(bench)).toEqual([])
})
