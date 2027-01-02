/** Signing in, losing Flab, several tabs and lost answers. */
import type { Page } from '@playwright/test'
import { goToRuns, selectRun, title } from '../flab.ts'
import { expect, list, press, question, runsOf, start, state, test, viewer } from './base.ts'
import { approve, Bench, write } from './bench.ts'

const signInTitle = (page: Page) => page.getByRole('heading', { name: 'Sign in to Flab' })
/** The address after a link to `settings/day`. */
const onlyItsPlace = /^http:\/\/localhost:\d+\/#settings\/day$/
const gone = (page: Page) => page.getByText('Flab isn’t answering.')

test('the page says how to sign in, and goes on once somebody did', async ({
  create,
  page,
  context,
}) => {
  const bench = await create()
  const server = await bench.serve()
  await page.goto(server.url)
  await expect(signInTitle(page)).toBeVisible()
  await expect(page.getByText('Run flab in a terminal')).toBeVisible()

  const second = await context.newPage()
  const link = await bench.link()
  await second.goto(link)
  await expect(second.getByRole('heading', { level: 1 })).toHaveText('Today')
  // The code doesn't stay in the address or in the history.
  expect(second.url()).not.toContain('sign-in')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
})

test('a link can lead to a place, and only the place stays in the address', async ({
  create,
  page,
}) => {
  const bench = await create()
  await bench.serve()
  await page.goto(`${await bench.link()}/settings/day`)
  await expect(page.getByRole('heading', { name: 'Your day' })).toBeVisible()
  await expect(page).toHaveURL(onlyItsPlace)
})

test('a place that signs in itself is dropped, so that no code stays in the address', async ({
  create,
  page,
}) => {
  const bench = await create()
  await bench.serve()
  const another = (await bench.link()).split('#')[1]
  for (const place of [another, `settings/${another}`]) {
    // Without what the time before left in the address.
    await page.goto('about:blank')
    await page.goto(`${await bench.link()}/${place}`)
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
    await expect(page).toHaveURL(/^http:\/\/localhost:\d+\/$/)
  }
})

test('an expired link to a place says so, and the page goes there once somebody signed in', async ({
  create,
  page,
  context,
}) => {
  const bench = await create()
  await bench.serve()
  const link = await bench.link()
  bench.database('UPDATE sign_in_link SET expires = 0')
  await page.goto(`${link}/settings/day`)
  await expect(signInTitle(page)).toBeVisible()
  await expect(page.getByRole('alert')).toContainText('This link has expired')
  await expect(page).toHaveURL(onlyItsPlace)

  // As `flab` does it, in a tab of its own.
  await bench.open(await context.newPage())
  await expect(page.getByRole('heading', { name: 'Your day' })).toBeVisible()
  await expect(page).toHaveURL(onlyItsPlace)
})

test('a page that is signed in goes to the place of a link that has expired', async ({
  create,
  page,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  const link = await bench.link()
  bench.database('UPDATE sign_in_link SET expires = 0')
  await page.goto(`${link}/settings/day`)
  await expect(page.getByRole('heading', { name: 'Your day' })).toBeVisible()
  await expect(page).toHaveURL(onlyItsPlace)
  await expect(signInTitle(page)).toHaveCount(0)
})

test('an expired link says what to do', async ({ create, page }) => {
  const bench = await create()
  await bench.serve()
  const link = await bench.link()
  bench.database('UPDATE sign_in_link SET expires = 0')
  await page.goto(link)
  await expect(page.getByRole('alert')).toContainText('This link has expired')
  await expect(page.getByRole('alert')).toContainText('Get a new one with `flab`')
  // A new one, opened in the same tab.
  await bench.open(page)
})

test('a key that stopped working asks again, and keeps what you wrote', async ({
  create,
  page,
  browser,
}) => {
  const bench = await create()
  await bench.serve()
  const link = await bench.link()
  await page.goto(link)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await goToRuns(page)
  const run = await bench.start()
  await selectRun(page, /Answer right/)
  await expect(question(page)).toBeVisible()
  await viewer(page).getByLabel('Message for the next worker').fill('Not lost')
  const key = await page.evaluate(() => localStorage.getItem('key'))

  // Somebody else has the link too, so nobody knows who was first.
  const other = await browser.newPage()
  await other.goto(link)
  await expect(other.getByRole('alert')).toContainText('This link was used before')
  await other.close()
  // The page may notice by itself that its key has ended, and then it's covered before anybody
  // presses. So the press goes to the button itself, which is right in either order.
  await viewer(page).getByRole('button', { name: 'Accept', exact: true }).dispatchEvent('click')
  await expect(signInTitle(page)).toBeVisible()
  await expect(page.getByRole('alert')).toContainText('isn’t signed in any more')
  // And Flab takes no answer with that key, also not one that left before the page noticed.
  const late = await page.request.post(new URL(`/api/runs/${run}/answer`, page.url()).href, {
    headers: { Authorization: `Bearer ${key}` },
    data: { question: 1, answer: 'accept' },
  })
  expect(late.status()).toBe(401)
  expect((await bench.flab('show', run)).state).toBe('waiting')

  await page.goto(await bench.link())
  await expect(signInTitle(page)).toHaveCount(0)
  await goToRuns(page)
  await expect(viewer(page).getByLabel('Message for the next worker')).toHaveValue('Not lost')
  expect((await bench.flab('show', run)).state).toBe('waiting')
  await viewer(page).getByRole('button', { name: 'Accept', exact: true }).click()
  await expect(state(page)).not.toHaveText('waiting')
  await expect(state(page)).toHaveText('succeeded')
})

test('Flab goes away and comes back, and the page goes on by itself', async ({ create, page }) => {
  const bench = await create({ builder: [[Bench.until('go'), write('right')]] })
  const server = await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  await expect(state(page)).toHaveText('running')
  await page.evaluate(() => Object.assign(window, { same: true }))

  await server.stop()
  await expect(gone(page)).toBeVisible()
  await expect(title(page)).toHaveText('Answer right')
  // The run goes on without the core.
  bench.let('go')
  const [{ ref }] = await runsOf(bench)
  await bench.waitFor(ref.id, 'waiting')
  await expect(state(page)).toHaveText('running')

  await bench.serve(server.port)
  await expect(gone(page)).toHaveCount(0)
  await expect(question(page)).toBeVisible()
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
  expect(await page.evaluate(() => 'same' in window)).toBe(true)
})

test('two tabs share one stream, and the other one goes on when a tab closes', async ({
  create,
  context,
}) => {
  const bench = await create({
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
  })
  await bench.serve()
  const streams: Page[] = []
  const pages = [await context.newPage(), await context.newPage()] as [Page, Page]
  for (const page of pages) {
    page.on('request', (request) => {
      if (request.url().includes('/api/events')) streams.push(page)
    })
  }
  const [first, second] = pages
  await bench.openToday(first)
  await goToRuns(first)
  await second.goto(first.url())
  const run = await bench.start('Seen twice')
  for (const page of pages)
    await expect(list(page).getByRole('button', { name: /Seen twice/ })).toBeVisible()
  await bench.waitFor(run, 'waiting')
  for (const page of pages) await expect(page).toHaveTitle('(1) Runs · Flab')
  expect(streams).toEqual([first])

  await first.close()
  await bench.flab('answer', run, 'accept')
  await expect(second).toHaveTitle('Runs · Flab')
  await bench.start('Only here')
  await expect(list(second).getByRole('button', { name: /Only here/ })).toBeVisible()
  expect(streams).toEqual([first, second])
})

test('of two answers at the same time, one counts and the other one hears why', async ({
  create,
  context,
}) => {
  const bench = await create({
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
  })
  await bench.serve()
  const pages = [await context.newPage(), await context.newPage()] as [Page, Page]
  await bench.open(pages[0])
  await pages[1].goto(pages[0].url())
  await bench.start()
  const answers: Promise<number>[] = []
  for (const page of pages) {
    // Under load, a tab behind another one doesn't always draw its frames, and then nothing in
    // them can be clicked.
    await page.bringToFront()
    await selectRun(page, /Answer right/)
    await expect(question(page)).toBeVisible()
    // Hold both until each of them was pressed.
    await page.route('**/answer', async (route) => {
      await expect.poll(() => answers.length).toBe(2)
      await route.continue()
    })
    page.on('request', (request) => {
      if (!request.url().endsWith('/answer')) return
      answers.push(request.response().then((response) => response?.status() ?? 0))
    })
  }
  // One after the other, in front. Both are still on their way at once, as they are held.
  for (const [page, name] of [
    [pages[0], 'Accept'],
    [pages[1], 'Reject'],
  ] as const) {
    await page.bringToFront()
    await press(page, name)
  }
  await expect.poll(() => answers.length).toBe(2)
  expect((await Promise.all(answers)).filter((status) => status === 200)).toHaveLength(1)
  const [{ ref }] = await runsOf(bench)
  await expect.poll(async () => (await bench.flab('show', ref.id)).answers.length).toBe(1)
  // Both show the same in the end, whoever was first.
  const { answers: given } = await bench.flab('show', ref.id)
  const loser = pages[given[0].answer === 'accept' ? 1 : 0]
  await expect(
    viewer(loser).getByText(/Your answer “(Accept|Reject)” didn’t count\./),
  ).toBeVisible()
  for (const page of pages) {
    await page.bringToFront()
    await viewer(page).getByText('Who decided what').click()
    await expect(viewer(page).locator('.history')).toContainText(`ship: ${given[0].answer}`)
  }
})

test('losing the reply or pressing twice starts one run', async ({ create, page }) => {
  const bench = await create({
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
  })
  await bench.serve()
  await bench.open(page)
  let lost = 0
  await page.route('**/api/runs', async (route) => {
    if (route.request().method() !== 'POST' || lost++ > 0) return route.continue()
    // Flab gets it, and its answer doesn't arrive.
    await route.fetch()
    await route.abort()
  })
  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill('Only once')
  await page.getByRole('button', { name: 'Start the run' }).dblclick()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(title(page)).toHaveText('Only once')
  expect(lost).toBe(2)
  expect(await runsOf(bench)).toHaveLength(1)
})

test('starting while Flab is away says so, and works once it is back', async ({ create, page }) => {
  const bench = await create()
  const server = await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill('Later')
  // The form has what it needs from Flab, so that it can start a run.
  await expect(page.getByRole('button', { name: 'Start the run' })).toBeEnabled()
  await server.stop()
  await expect(gone(page)).toBeVisible()
  await page.getByRole('button', { name: 'Start the run' }).click()
  await expect(page.getByRole('dialog')).toContainText('the run may have started or not')
  await expect(page.getByRole('dialog')).toContainText('asks again when Flab is back')
  await bench.serve(server.port)
  await expect(title(page)).toHaveText('Later')
  expect(await runsOf(bench)).toHaveLength(1)
})

test('when the answer of Flab is lost, the page says that nobody knows', async ({
  create,
  page,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  await expect(question(page)).toBeVisible()
  await page.route('**/answer', (route) => route.abort())
  await press(page, 'Accept')
  await expect(viewer(page).getByText('nobody knows whether this arrived')).toBeVisible()
  await page.unroute('**/answer')
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
})
