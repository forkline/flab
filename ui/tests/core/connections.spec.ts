/** Setting up a connection in the form, and allowing it. */
import { chmodSync, existsSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { connectorInTheGuide } from './docs.ts'
import { addTickets, asked, connect, filters, setTickets, sources, ticket } from './tickets.ts'

const main = (page: Page) => page.getByRole('main')
const dialog = (page: Page) => page.getByRole('dialog')
const file = (bench: Bench, name: string) => bench.path(`flab/connections/${name}.yaml`)

/** With the tool and a `gh`, and without a connection. */
async function openWithout(page: Page, bench: Bench) {
  addTickets(bench)
  rmSync(bench.path('flab/connections'), { recursive: true })
  bench.commit('flab')
  setTickets(bench, [ticket(1)])
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
}

test('a tool without a connection says so, and Flab sets one up in a form', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  await expect(tool(page, 'Tickets').getByText('needs a connection to your tracker')).toBeVisible()
  await expect(sources(page)).toContainText('Flab isn’t connected to a tracker yet')
  await sources(page).getByRole('link', { name: 'Set up a connection' }).click()
  await main(page).getByRole('link', { name: 'GitHub', exact: true }).click()
  await main(page).getByLabel('Title').fill('Öffene Bugs: shop!')
  await expect(main(page).getByLabel('Name of its file')).toHaveValue('offene-bugs-shop')
  await main(page).getByLabel('Name of its file').fill('Shop Bugs')
  await main(page).getByLabel('Filter, in the words of GitHub').fill('is:open label:"bug" #1')
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(main(page).getByRole('alert')).toContainText('Shop Bugs')
  await main(page).getByLabel('Name of its file').fill('shop-bugs')
  await main(page).getByRole('button', { name: 'Save' }).click()

  // It is the person's own at first, so there is no file to plan. Flab asks what it may run.
  await expect(dialog(page)).toContainText('Allow “Öffene Bugs: shop!”?')
  await expect(dialog(page)).toContainText('It starts these programs on your computer: gh.')
  expect(existsSync(file(bench, 'shop-bugs'))).toBe(false)
  const mine = bench.path('home/data/flab/connections/shop-bugs.yaml')
  expect(readFileSync(mine, 'utf8')).toContain('uses: github')
  expect(asked(bench)).toEqual([])
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(main(page).getByRole('button', { name: /^Don’t allow Öffene Bugs/ })).toBeVisible()
  await command(page, 'Go to Runs')
  await expect(tool(page, 'Tickets').getByText('#1 Ticket 1')).toBeVisible()
  expect(filters(bench)).toEqual(['is:issue is:open label:"bug" #1'])
})

test('a connection is changed and removed in the form too', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  bench.write(
    'flab/connections/work.yaml',
    '# Mine\nuses: github\ntitle: My work\nsettings:\n  filter: is:open # for now\n',
  )
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Connections')
  await main(page).getByRole('button', { name: 'Allow My work' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(
    main(page).getByRole('button', { name: 'Don’t allow My work any more' }),
  ).toBeVisible()

  // Another filter is asked for again.
  await main(page).getByRole('link', { name: 'Change My work' }).click()
  const filter = main(page).getByLabel('Filter, in the words of GitHub')
  await expect(filter).toHaveValue('is:open')
  await filter.fill('is:closed')
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(dialog(page)).toContainText('“My work” has changed. Allow it again?')
  await dialog(page).getByRole('button', { name: 'Don’t allow' }).click()
  await expect(main(page).getByRole('button', { name: 'Allow My work' })).toBeVisible()
  // The file for everybody is as it was, and the new filter is only here.
  const text = readFileSync(file(bench, 'work'), 'utf8')
  expect(text).toContain('filter: is:open # for now')
  const mine = bench.path('home/data/flab/connections/work.yaml')
  expect(readFileSync(mine, 'utf8')).toContain('is:closed')
  await expect(main(page)).toContainText('Only here: Filter')

  // Changed by hand while the form was open.
  await main(page).getByRole('link', { name: 'Change My work' }).click()
  await filter.fill('is:open label:x')
  bench.write('flab/connections/work.yaml', text.replace('My work', 'By hand'))
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(main(page).getByRole('alert')).toContainText('has changed since you saw it')
  await main(page).getByRole('link', { name: 'All tools' }).click()
  await command(page, 'Connections')
  await main(page).getByRole('button', { name: 'Remove By hand' }).click()
  await dialog(page).getByRole('button', { name: 'Remove it' }).click()
  await expect(main(page).getByRole('button', { name: 'Remove By hand' })).toHaveCount(0)
  expect(existsSync(file(bench, 'work'))).toBe(false)
  expect(bench.git('flab', 'log', '-2', '--format=%s').split('\n')).toEqual([
    'Remove the connection work',
    'Keep what was changed by hand in the connection work',
  ])
  expect(asked(bench)).toEqual([])
})

test('the connector for Forkline comes with Flab, and asks as one for agents', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  bench.write('token', 'made-up-token\n')
  chmodSync(bench.path('token'), 0o600)
  await command(page, 'Connections')
  await main(page).getByRole('link', { name: 'Forkline', exact: true }).click()
  await main(page).getByLabel('Title').fill('Forkline')
  await main(page)
    .getByLabel('Token: runners:read, routines:read, runners:write to send')
    .fill(bench.path('token'))
  await main(page).getByRole('button', { name: 'Save' }).click()

  // Nothing is asked of the real server: the person doesn't allow it.
  await expect(dialog(page)).toContainText('which agents work there')
  await expect(dialog(page)).toContainText('It talks to: https://api.forkline.dev.')
  await expect(dialog(page)).not.toContainText('tickets')
})

test('a mistake in a file is said where the person looks', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  bench.write('flab/connections/work.yaml', 'uses: githup\ntitle: My work\n')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
  await expect(sources(page)).toContainText('There is no connector `githup`.')
  await sources(page).getByRole('link', { name: 'Repair it' }).click()
  await expect(main(page)).toContainText('Did you mean `github`?')
})

test('the connector in the guide works', async ({ page, create }) => {
  const questions: (string | undefined)[] = []
  const server = createServer((request, response) => {
    questions.push(request.url)
    const cards = [
      { ref: 'shop#7', name: 'Receipts are off', done: false, owners: ['ana'] },
      { ref: 'shop#8', name: 'New icons', done: true },
    ].map((one, at) => ({ ...one, url: `https://tasks.example/${at}`, column: 'x', touched: 0 }))
    // One card a page.
    const second = request.url?.includes('cursor=') ?? false
    const next = second ? null : 'two'
    response.end(JSON.stringify({ cards: cards.slice(Number(second)).slice(0, 1), next, all: 2 }))
  })
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve))
  const { port } = server.address() as AddressInfo
  const bench = await create()
  addTickets(bench)
  // As the guide goes: make one, record, and then write the code for another server.
  await bench.flabPrints('new', 'connector', 'tasks', '--in', bench.path('flab'))
  const { code, recorded } = connectorInTheGuide()
  bench.write('flab/connectors/tasks/recorded.json', recorded)
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  bench.write('flab/connectors/tasks/main.ts', code)
  const yaml = 'flab/connectors/tasks/extension.yaml'
  const made = readFileSync(bench.path(yaml), 'utf8')
  bench.write(yaml, made.replace(/^ {2}project: .*$/m, '  board: { title: Board }'))
  // What was recorded is for the other code.
  rmSync(bench.path('flab/connectors/tasks/recorded.json'))
  // Whatever a person types stays the name of a board.
  const board = '-o /tmp/x&all=1 #"\'$(touch made)'
  connect(bench, 'work', 'My tasks', { server: `http://127.0.0.1:${port}`, board }, 'tasks')
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  await bench.serve(undefined, [])
  await bench.open(page)
  // It only reads the server that the person named, so there is nothing to allow.
  await command(page, 'Open Tickets')
  const card = tool(page, 'Tickets').getByRole('listitem')
  await expect(card).toHaveCount(2)
  await expect(card.first()).toContainText('shop#7 Receipts are off')
  await expect(card.first()).toContainText('Pull requests not known')
  const [question = ''] = questions
  expect(question).toBe(`/boards/${encodeURIComponent(board)}/cards`)
  server.close()
  server.closeAllConnections()
})

test('a program that asks through Flab is shown with its command and as one that can do anything', async ({
  page,
  create,
}) => {
  const bench = await create()
  addTickets(bench)
  bench.write(
    'flab/connectors/program/extension.yaml',
    `kind: connector
title: Program
contract: 1
provides: { flab/ticket: { run: [python3, -c, pass] } }
talks-to: ["{server}"]
settings:
  server: { title: Server }
  token: { title: Token, secret: { server: "{server}", header: Authorization, form: "token {}" } }
`,
  )
  const settings = { server: 'https://tasks.example', token: '/nowhere/token' }
  connect(bench, 'program', 'A program', settings, 'program')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
  await sources(page).getByRole('button', { name: 'Look at the command of A program' }).click()
  await expect(dialog(page)).toContainText('python3 -c pass')
  await expect(dialog(page)).toContainText('it can do whatever you can')
  await expect(dialog(page)).toContainText('/nowhere/token')
  await expect(dialog(page)).not.toContainText('see the token')
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`the form can be read, and fits on a phone, in ${theme}`, async ({ page, create }) => {
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await create()
    await openWithout(page, bench)
    await expectReadable(page)
    await page.setViewportSize({ width: 390, height: 844 })
    for (const path of ['connect', 'connect/new/github']) {
      await page.evaluate((path) => {
        location.hash = `tools/${path}`
      }, path)
      await expect(page.getByRole('heading', { level: 2 }).first()).toBeVisible()
      // A panel of a workspace that was left stays in the page, hidden, and may name it too.
      await expect(main(page).getByText('GitHub').filter({ visible: true }).first()).toBeVisible()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      expect(await lowControls(page.mainFrame())).toEqual([])
    }
    await main(page).getByLabel('Filter, in the words of GitHub').fill('is:open')
    await main(page).getByRole('button', { name: 'Save' }).click()
    await expect(dialog(page)).toContainText('It starts these programs on your computer: gh.')
    await expectReadable(page)
    expect(await sticksOut(page)).toEqual(fits)
  })
}

/** Flab does what it is asked, and the answer to the yes never arrives. */
async function loseTheReply(page: Page) {
  await page.route('**/api/**', async (route) => {
    if (!route.request().postData()?.includes('"agree"')) return route.fallback()
    await route.fetch()
    await route.abort()
  })
}

test('a connection whose reply is lost is never called declined', async ({ page, create }) => {
  const bench = await create()
  await openWithout(page, bench)
  await sources(page).getByRole('link', { name: 'Set up a connection' }).click()
  await main(page).getByRole('link', { name: 'GitHub', exact: true }).click()
  await main(page).getByLabel('Name of its file').fill('lost')
  await main(page).getByLabel('Filter, in the words of GitHub').fill('is:open')
  await main(page).getByRole('button', { name: 'Save' }).click()
  await dialog(page).getByRole('button', { name: 'Don’t allow' }).click()
  await main(page).getByRole('link', { name: 'Save GitHub to the file' }).click()
  await main(page).getByRole('button', { name: 'Show what goes into the file' }).click()
  await loseTheReply(page)
  await dialog(page).getByRole('button', { name: 'Save it' }).click()
  await expect(dialog(page).getByRole('alert')).toContainText('Flab doesn’t answer')
  expect(existsSync(file(bench, 'lost'))).toBe(true)
  await page.keyboard.press('Escape')
  await expect(page.getByText('nobody knows whether it happened')).toBeVisible()
})
