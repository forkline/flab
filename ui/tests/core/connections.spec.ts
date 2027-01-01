/** Setting up a connection in the form, and allowing it. */
import { chmodSync, existsSync, readFileSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Page } from '@playwright/test'
import { allowIt, command, resize, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { connectorInTheGuide } from './docs.ts'
import { saysWhatItMayDo } from './forms.ts'
import { addTickets, asked, connect, filters, setTickets, sources, ticket } from './tickets.ts'

const main = (page: Page) => page.getByRole('main')
const dialog = (page: Page) => page.getByRole('dialog')
const file = (bench: Bench, name: string) => bench.path(`flab/connections/${name}.yaml`)

/** Leads from the list to the form of a new one. */
const add = (page: Page, connector: string) =>
  main(page).locator('.tiles').getByRole('link', { name: connector }).click()
const line = (page: Page, name: string) => main(page).getByRole('listitem', { name, exact: true })
/** Opens a line, unless it is open. */
async function openLine(page: Page, name: string) {
  const button = line(page, name).locator('.line')
  if ((await button.getAttribute('aria-expanded')) === 'false') await button.click()
  await expect(button).toHaveAttribute('aria-expanded', 'true')
}
const FILTER = 'Search, as on GitHub'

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
  await add(page, 'GitHub')
  await main(page).getByLabel('Something else…').check()
  await main(page).getByText('More options').click()
  await main(page).getByLabel('Name', { exact: true }).fill('Öffene Bugs: shop!')
  const name = main(page).getByLabel('File name')
  await expect(name).toHaveValue('offene-bugs-shop')
  await name.fill('Shop Bugs')
  await main(page).getByLabel(FILTER).fill('is:open label:"bug" #1')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  // What is wrong is said at its field, which has the keyboard.
  await expect(name).toBeFocused()
  await expect(name).toHaveAccessibleDescription(/Use small letters/)
  await name.fill('shop-bugs')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()

  // It is the person's own at first, so there is no file to plan. Setting it up was the yes.
  await expect(page.getByText('Saved the connection “Öffene Bugs: shop!”.')).toBeVisible()
  expect(existsSync(file(bench, 'shop-bugs'))).toBe(false)
  const mine = bench.path('home/data/flab/connections/shop-bugs.yaml')
  expect(readFileSync(mine, 'utf8')).toContain('uses: github')
  await expect(line(page, 'Öffene Bugs: shop!')).toContainText('1 found')
  await expect(dialog(page)).toHaveCount(0)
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
  // The only one that waits for the person is open.
  await main(page).getByRole('button', { name: 'Allow My work…' }).click()
  await allowIt(page)
  await expect(line(page, 'My work')).toContainText('GitHub · Shared')
  await line(page, 'My work').getByText('More', { exact: true }).click()
  await expect(
    main(page).getByRole('button', { name: 'Don’t allow My work any more' }),
  ).toBeVisible()

  // Who changes it here isn't asked again.
  await main(page).getByRole('link', { name: 'Change My work' }).click()
  const filter = main(page).getByRole('textbox', { name: FILTER })
  await expect(filter).toHaveValue('is:open')
  await filter.fill('is:closed')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Saved the connection “My work”.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
  await expect(main(page).getByRole('button', { name: 'Allow My work…' })).toHaveCount(0)
  // The file for everybody is as it was, and the new filter is only here.
  const text = readFileSync(file(bench, 'work'), 'utf8')
  expect(text).toContain('filter: is:open # for now')
  const mine = bench.path('home/data/flab/connections/work.yaml')
  expect(readFileSync(mine, 'utf8')).toContain('is:closed')
  await line(page, 'My work').getByText('More', { exact: true }).click()
  await expect(line(page, 'My work').locator('dl')).toContainText(
    /Only here.*Search, as on GitHub/s,
  )

  // Changed by hand while the form was open.
  await main(page).getByRole('link', { name: 'Change My work' }).click()
  await filter.fill('is:open label:x')
  bench.write('flab/connections/work.yaml', text.replace('My work', 'By hand'))
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(main(page).getByRole('alert')).toContainText('has changed since you saw it')
  // What was typed is still there after a look at the list.
  await main(page).getByRole('link', { name: 'Connections', exact: true }).first().click()
  await openLine(page, 'By hand')
  await line(page, 'By hand').getByText('More', { exact: true }).click()
  await main(page).getByRole('button', { name: 'Remove By hand' }).click()
  await dialog(page).getByRole('button', { name: 'Remove it' }).click()
  await expect(main(page).getByRole('button', { name: 'Remove By hand' })).toHaveCount(0)
  expect(existsSync(file(bench, 'work'))).toBe(false)
  expect(bench.git('flab', 'log', '-2', '--format=%s').split('\n')).toEqual([
    'Remove the connection work',
    'Keep what was changed by hand in the connection work',
  ])
  // Only what was allowed was asked, for the number in the list.
  expect(asked(bench).filter((one) => !/is:issue is:(open|closed)/.test(one))).toEqual([])
  expect(asked(bench).join()).not.toMatch(/label:x/)
})

test('the connector for Forkline comes with Flab, and asks as one for agents', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  bench.write('token', 'made-up-token\n')
  chmodSync(bench.path('token'), 0o600)
  // From a file that somebody else wrote, so it waits for a yes.
  bench.write(
    'flab/connections/forkline.yaml',
    `uses: forkline\ntitle: Forkline\nsettings: { token: ${JSON.stringify(bench.path('token'))} }\n`,
  )
  await command(page, 'Connections')
  await main(page).getByRole('button', { name: 'Allow Forkline…' }).click()

  // Nothing is asked of the real server: the person doesn't allow it.
  await expect(dialog(page)).toContainText('while you look at its agents')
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

  // The form says the same before saving it is a yes, and follows what is typed.
  await dialog(page).getByRole('button', { name: 'Don’t allow' }).click()
  await command(page, 'Connections')
  await openLine(page, 'A program')
  await main(page).getByRole('link', { name: 'Change A program' }).click()
  const allows = main(page).getByRole('region', { name: 'With “Save” you allow this' })
  await expect(allows).toContainText('it can do whatever you can')
  await expect(allows).toContainText('python3 -c pass')
  await expect(allows).toContainText('/nowhere/token')
  await expect(allows).toContainText('https://tasks.example')
  await main(page).getByLabel('Server').fill('https://other.example')
  await expect(allows).toContainText('https://other.example')
  // Looking writes nothing and allows nothing.
  const kept = bench.path('home/data/flab/connections/program.yaml')
  expect(existsSync(kept)).toBe(false)
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Saved the connection “A program”.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
  await expect(main(page).getByRole('button', { name: 'Allow A program…' })).toHaveCount(0)
  expect(readFileSync(kept, 'utf8')).toContain('https://other.example')
})

test('somebody who saves before the form says what that allows is asked after it', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  await command(page, 'Connections')
  let answer = () => {}
  const held = new Promise<void>((done) => {
    answer = done
  })
  await page.route('**/would-allow', async (route) => {
    await held
    await route.continue()
  })
  await add(page, 'GitHub')
  const allows = main(page).getByRole('region', { name: 'What it may do' })
  await expect(allows).toContainText('Flab is looking…')
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  answer()
  await expect(dialog(page)).toContainText('Allow “Issues assigned to me”?')
  await expect(page.getByText('Saved the connection “Issues assigned to me”.')).toBeAttached()
  await dialog(page).getByRole('button', { name: 'Don’t allow' }).click()
  await expect(line(page, 'Issues assigned to me')).toContainText('Waits for your yes')
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`the form can be read, and fits on a phone, in ${theme}`, async ({ page, create }) => {
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await create()
    await openWithout(page, bench)
    await expectReadable(page)
    await resize(page, { width: 390, height: 844 })
    for (const path of ['', '/new/github']) {
      await page.evaluate((path) => {
        location.hash = `settings/connections${path}`
      }, path)
      await expect(
        page.getByRole('heading', { level: 2, name: path ? 'Add GitHub' : 'Connections' }),
      ).toBeVisible()
      await expectReadable(page)
      // WebKit can lay the tiles out wider than their list for a moment after they come.
      await expect.poll(() => sticksOut(page)).toEqual(fits)
      expect(await lowControls(page.mainFrame())).toEqual([])
    }
    // One press is enough for what most people want, and the form says that it is a yes.
    await expect(
      main(page).getByRole('heading', { name: 'With “Add” you allow this' }),
    ).toBeVisible()
    await saysWhatItMayDo(page)
    await main(page).getByRole('button', { name: 'Add', exact: true }).click()
    await expect(page.getByText(/^Saved the connection/)).toBeVisible()
    await expectReadable(page)
    await expect.poll(() => sticksOut(page)).toEqual(fits)
  })
}

// How a connection answers comes by itself, after the line with its buttons is there. With a long
// title, what comes beside it needs room that the title had.
for (const title of [
  'Issues assigned to me',
  'Pull requests that wait for my review',
  'Pull requests that I opened',
]) {
  test(`the buttons of “${title}” stay where they are once Flab has asked`, async ({
    page,
    create,
  }) => {
    const bench = await create()
    await openWithout(page, bench)
    await command(page, 'Connections')
    await add(page, 'GitHub')
    await main(page).getByLabel(title).check()
    await saysWhatItMayDo(page)
    await main(page).getByRole('button', { name: 'Add', exact: true }).click()
    const added = line(page, title)
    await expect(added).toBeVisible()

    let gate = Promise.withResolvers<number>()
    await page.route('**/api/connections/look', async (route) => {
      const count = await gate.promise
      const response = await route.fetch()
      const look = await response.json()
      const answered = { state: 'ready', asking: false, at: '2026-09-30T12:00:00Z', more: 0 }
      // The program that stands for GitHub here knows no pull requests.
      const fine = { problem: undefined, todo: undefined, notes: undefined }
      for (const one of look.connections) Object.assign(one, answered, fine, { count })
      await route.fulfill({ response, json: look })
    })
    const places = async () => ({
      line: await added.locator('.line').boundingBox(),
      share: await added
        .getByRole('link', { name: `Share with your team: ${title}` })
        .boundingBox(),
    })
    for (const width of [320, 360, 390, 1360]) {
      await resize(page, { width, height: 844 })
      for (const count of [0, 3, 1234]) {
        gate = Promise.withResolvers<number>()
        await page.reload()
        await openLine(page, title)
        await added.getByText('More', { exact: true }).click()
        await expect(added.getByRole('link', { name: /^Share with your team/ })).toBeVisible()
        const before = await places()
        gate.resolve(count)
        await expect(added).toContainText(`${count} found 30`)
        expect(await places(), `${count} found at ${width}`).toEqual(before)
      }
    }
    // The page asks again by itself, and the core stops after the test.
    await page.unrouteAll({ behavior: 'wait' })
  })
}

// While the look fails, nothing says how many there are, and the page asks again and again.
test('a line says that Flab can’t ask, and its buttons stay', async ({ page, create }) => {
  const bench = await create()
  await openWithout(page, bench)
  await command(page, 'Connections')
  await add(page, 'GitHub')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  const added = line(page, 'Issues assigned to me')
  await expect(added).toContainText('1 found')
  await resize(page, { width: 320, height: 844 })
  const gate = Promise.withResolvers<void>()
  await page.route('**/api/connections/look', async (route) => {
    await gate.promise
    await route.fulfill({ status: 500, json: { error: 'the disk is gone' } })
  })
  await page.reload()
  await openLine(page, 'Issues assigned to me')
  await added.getByText('More', { exact: true }).click()
  const share = added.getByRole('link', { name: /^Share with your team/ })
  await expect(share).toBeVisible()
  const before = await share.boundingBox()
  gate.resolve()
  await expect(added).toContainText('Flab can’t ask it right now.')
  await expect(added.locator('.line')).toContainText('Not known')
  await expect(added).not.toContainText('Asking…')
  expect(await share.boundingBox()).toEqual(before)
})

test('an address with a name before its host is no link in what a connector says', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  await command(page, 'Connections')
  await add(page, 'GitHub')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  const added = line(page, 'Issues assigned to me')
  await expect(added).toContainText('1 found')
  // It says its note twice, with one address twice and one that reads like another place.
  const note =
    'See https://a.example/help or https://a.example/help, not https://a.example@evil.example/x.'
  await page.route('**/api/connections/look', async (route) => {
    const response = await route.fetch()
    const look = await response.json()
    for (const one of look.connections) Object.assign(one, { notes: [note, note] })
    await route.fulfill({ response, json: look })
  })
  await page.reload()
  await openLine(page, 'Issues assigned to me')
  await expect(added.getByRole('link', { name: 'a.example/help' })).toHaveCount(4)
  await expect(added.getByRole('link', { name: /evil\.example/ })).toHaveCount(0)
  await expect(added.getByText('https://a.example@evil.example/x')).toHaveCount(2)
})

test('the keyboard stays on its “Copy” when a note before it goes away', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  await command(page, 'Connections')
  await add(page, 'GitHub')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  const added = line(page, 'Issues assigned to me')
  await expect(added).toContainText('1 found')
  let notes = ['Run `first-one`', 'Run `second-one`', 'Run `third-one`']
  await page.route('**/api/connections/look', async (route) => {
    const response = await route.fetch()
    const look = await response.json()
    for (const one of look.connections) Object.assign(one, { notes })
    await route.fulfill({ response, json: look })
  })
  await page.clock.install()
  await page.reload()
  await openLine(page, 'Issues assigned to me')
  const copy = added.getByRole('button', { name: 'Copy second-one' })
  await copy.focus()
  await expect(copy).toBeFocused()
  notes = notes.slice(1)
  // Flab looks again after a while.
  await page.clock.fastForward(30_000)
  await expect(added.getByRole('button', { name: 'Copy first-one' })).toHaveCount(0)
  await expect(copy).toBeFocused()
})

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
  await add(page, 'GitHub')
  await main(page).getByText('More options').click()
  await main(page).getByLabel('File name').fill('lost')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  await openLine(page, 'Issues assigned to me')
  await line(page, 'Issues assigned to me').getByText('More', { exact: true }).click()
  await main(page)
    .getByRole('link', { name: 'Share with your team: Issues assigned to me' })
    .click()
  await main(page).getByRole('button', { name: 'Review' }).click()
  await loseTheReply(page)
  await dialog(page).getByRole('button', { name: 'Share it' }).click()
  await expect(dialog(page).getByRole('alert')).toContainText('Flab doesn’t answer')
  expect(existsSync(file(bench, 'lost'))).toBe(true)
  await page.keyboard.press('Escape')
  await expect(page.getByText('nobody knows whether it happened')).toBeVisible()
})

test('one press adds what most people want, and the draft of one’s own stays', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openWithout(page, bench)
  await command(page, 'Connections')
  await add(page, 'GitHub')
  // Written, and left for something else.
  await main(page).getByLabel('Something else…').check()
  await page.setViewportSize({ width: 760, height: 560 })
  await main(page).getByLabel(FILTER).fill('')
  await main(page).getByLabel(FILTER).press('Enter')
  await expect(main(page).getByLabel(FILTER)).toBeFocused()
  await expect(main(page).getByLabel(FILTER)).toHaveAccessibleDescription(/Fill this in/)
  // In a low window too, all that belongs to the field is there to be read.
  await expect(main(page).getByText('Fill this in, as in the example.')).toBeInViewport({
    ratio: 1,
  })
  await expect(main(page).getByText(/^Such as is:open/)).toBeInViewport({ ratio: 1 })
  await main(page).getByLabel(FILTER).fill('is:open label:mine')
  await command(page, 'Go to Today')
  await command(page, 'Connections')
  await add(page, 'GitHub')
  await expect(main(page).getByLabel(FILTER)).toHaveValue('is:open label:mine')

  await main(page).getByLabel('Issues assigned to me').check()
  await expect(main(page).getByLabel(FILTER)).toHaveCount(0)
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Add', exact: true }).click()
  await expect(line(page, 'Issues assigned to me')).toContainText('Only here')
  await expect(line(page, 'Issues assigned to me')).toContainText('1 found')
  const mine = 'home/data/flab/connections/issues-assigned-to-me.yaml'
  expect(readFileSync(bench.path(mine), 'utf8')).toContain('is:open assignee:@me')
})
