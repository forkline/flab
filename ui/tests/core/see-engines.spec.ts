/** What a person sees of each engine: its version and sign-in, and a try of all of them at once. */
import { readFileSync, rmSync } from 'node:fs'
import type { Page, Route } from '@playwright/test'
import { resize } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { broken, saying, waiting, withClaude, withEngines } from './engines-said.ts'
import { ended, menu, openChoice, openTalk, talk, write } from './talking.ts'

const WIDTHS = [320, 390, 1280]
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const line = (page: Page, name: string) => page.getByRole('listitem', { name, exact: true })
const results = (page: Page) => page.getByRole('list', { name: 'Engines on this computer' })
const result = (page: Page, name: string) => results(page).locator('li').filter({ hasText: name })
const linesOf = (bench: Bench, name: string) =>
  bench.exists(bench.path(name)) ? readFileSync(bench.path(name), 'utf8').trim().split('\n') : []
const starts = (bench: Bench) => linesOf(bench, 'broken.log').length
const pressAll = (page: Page) => page.getByRole('button', { name: 'Check your engines' }).click()

const goTo = (page: Page, address: string) =>
  page.evaluate((address) => {
    location.hash = address
  }, address)

async function go(page: Page, bench: Bench, address: string) {
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, address)
}

/** Nothing is cut off or too small to press, however wide the window is. */
async function hasRoom(page: Page) {
  for (const width of WIDTHS) {
    await resize(page, { width, height: 844 })
    await expect.poll(() => sticksOut(page), String(width)).toEqual(fits)
    if (width < 500) expect(await lowControls(page), String(width)).toEqual([])
    await expectReadable(page)
  }
}

test('one press tries every engine, and one that works is enough to go on', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, {
    opencode: waiting(bench, 'first'),
    slow: waiting(bench, 'second'),
    broken: broken(bench),
  })
  await go(page, bench, 'setup')
  const check = page.getByRole('button', { name: 'Check your engines' })
  await expect(result(page, 'broken')).toContainText('Not checked yet')
  // To look starts nothing.
  expect(starts(bench)).toBe(0)
  await check.focus()
  await page.keyboard.press('Enter')

  // The one that fails says why while the others are still being tried.
  await expect(result(page, 'broken')).toContainText('Didn’t answer')
  await expect(result(page, 'broken').locator('.note p')).not.toBeEmpty()
  await expect(result(page, 'OpenCode')).toContainText('Starting it…')
  await expect(result(page, 'slow')).toContainText('Starting it…')
  await hasRoom(page)
  // Another press is only for the one that failed.
  await expect(check).toBeFocused()
  await page.keyboard.press('Enter')
  await expect.poll(() => starts(bench)).toBe(2)
  await expect(result(page, 'broken')).toContainText('Didn’t answer')

  bench.let('first')
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(page.locator('#first-run')).toBeFocused()
  const step = line(page, 'An engine')
  await expect(step).toContainText('slow is still being checked · broken didn’t answer')
  // What comes in later moves nothing.
  const next = page.getByRole('link', { name: 'Open Settings' })
  await next.focus()
  bench.let('second')
  await expect(step).toContainText('broken didn’t answer · slow answered too')
  await expect(next).toBeFocused()

  // Their reasons are still there.
  await step.getByRole('button').first().press('Enter')
  await result(page, 'broken').getByText('What it said').click()
  await expect(result(page, 'broken').locator('pre')).toContainText('this one is broken')
  await hasRoom(page)
  await step.locator('.line').first().click()
  await expect(results(page)).toHaveCount(0)
})

test('if the engine of the settings fails and another works, Setup offers that one', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: bench.engine('talk', []), broken: broken(bench) }, 'broken')
  await go(page, bench, 'setup')
  await page.getByRole('button', { name: 'Check your engines' }).click()
  const step = line(page, 'An engine')
  await expect(step).toContainText('OpenCode answered, but new conversations use broken.')
  await expect(heading(page)).toHaveText('Setup')
  await step.getByRole('button', { name: 'Use OpenCode for new conversations' }).click()
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(page.getByText('New conversations now use OpenCode.')).toBeVisible()
})

test('an engine of the settings that is still being tried is waited for', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: bench.engine('talk', []), slow: waiting(bench, 'slow') }, 'slow')
  await go(page, bench, 'setup')
  const step = line(page, 'An engine')
  await expect(step).toContainText('You can go on as soon as slow answers.')
  await pressAll(page)
  await expect(result(page, 'OpenCode')).toContainText('Answered')
  await expect(result(page, 'slow')).toContainText('Starting it…')
  await expect(step.getByRole('button', { name: /^Use / })).toHaveCount(0)
  bench.let('slow')
  await expect(heading(page)).toHaveText('Flab is ready')
})

/** Flab finds both by itself, and the first in rank answers last. */
async function firstIsLast(page: Page, create: () => Promise<Bench>) {
  const bench = await create()
  withEngines(bench, { opencode: waiting(bench, 'first') })
  withClaude(bench)
  await go(page, bench, 'setup')
  await pressAll(page)
  await expect(result(page, 'Claude Code')).toContainText('Answered')
  await expect(line(page, 'An engine')).toContainText(
    'Claude Code answered. If OpenCode answers too, new conversations use that one.',
  )
  await expect(heading(page)).toHaveText('Setup')
  return bench
}

test('while no engine is named, Setup waits for one that would still be taken', async ({
  page,
  create,
}) => {
  const bench = await firstIsLast(page, create)
  await hasRoom(page)
  bench.let('first')
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(line(page, 'An engine')).toContainText('Claude Code answered too')
})

test('nobody has to wait: the one that answered can be named', async ({ page, create }) => {
  const bench = await firstIsLast(page, create)
  await page.getByRole('button', { name: 'Use Claude Code for new conversations' }).press('Enter')
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(page.getByText('New conversations now use Claude Code.')).toBeVisible()
  const step = line(page, 'An engine')
  await expect(step).toContainText('OpenCode is still being checked')
  // It stays with that one.
  bench.let('first')
  await expect(step).toContainText('OpenCode answered too')
  await expect(heading(page)).toHaveText('Flab is ready')
})

test('of many engines four are tried at once, and the next as soon as one is done', async ({
  page,
  create,
}) => {
  const bench = await create()
  const names = ['one-a', 'one-b', 'one-c', 'one-d', 'one-e', 'opencode']
  withEngines(bench, Object.fromEntries(names.map((name) => [name, waiting(bench, name)])), 'one-a')
  await go(page, bench, 'setup')
  await pressAll(page)
  for (const name of names) await expect(result(page, name)).toContainText('Starting it…')
  const started = () => linesOf(bench, 'waiting.log').length
  await expect.poll(started).toBe(4)
  const [first = ''] = linesOf(bench, 'waiting.log')
  bench.let(first)
  await expect.poll(started).toBe(5)
  for (const name of names) bench.let(name)
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect.poll(started).toBe(6)
  await expect(line(page, 'An engine')).toContainText('5 others answered too')
})

test('a try goes on when somebody leaves Setup, and is there when they come back', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: waiting(bench, 'first') })
  await go(page, bench, 'setup')
  await page.getByRole('button', { name: 'Check OpenCode' }).click()
  await expect(result(page, 'OpenCode')).toContainText('Starting it…')
  await goTo(page, 'settings')
  await expect(heading(page)).toHaveText('Settings')
  await goTo(page, 'setup')
  await expect(result(page, 'OpenCode')).toContainText('Starting it…')
  await expect(page.getByRole('button', { name: 'Checking…' })).toBeVisible()
  bench.let('first')
  await expect(heading(page)).toHaveText('Flab is ready')
  expect(linesOf(bench, 'waiting.log')).toHaveLength(1)
})

test('while the engine that works is checked again, Setup says so, and is then ready by itself', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: waiting(bench, 'first') })
  bench.let('first')
  await go(page, bench, 'setup')
  await page.getByRole('button', { name: 'Check OpenCode' }).click()
  await expect(heading(page)).toHaveText('Flab is ready')

  rmSync(bench.path('first'))
  await goTo(page, 'settings/engines/engine-opencode')
  await page.getByRole('button', { name: 'Check that OpenCode answers' }).click()
  await expect.poll(() => linesOf(bench, 'waiting.log').length).toBe(2)
  await goTo(page, 'setup')
  await expect(result(page, 'OpenCode')).toContainText('Starting it…')
  await expect(page.getByRole('button', { name: 'Checking…' })).toBeVisible()
  bench.let('first')
  await expect(heading(page)).toHaveText('Flab is ready')
})

test('one that another window is trying is being tried, and its result comes in here too', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: waiting(bench, 'first') })
  await go(page, bench, 'setup')
  const other = await page.context().newPage()
  await bench.openToday(other)
  await goTo(other, 'setup')
  await expect(result(other, 'OpenCode')).toContainText('Not checked yet')
  await page.getByRole('button', { name: 'Check OpenCode' }).click()
  await expect.poll(() => linesOf(bench, 'waiting.log').length).toBe(1)

  const refused = other.waitForResponse((response) => response.url().endsWith('/ready/engine'))
  await other.getByRole('button', { name: 'Check OpenCode' }).click()
  expect((await refused).status()).toBe(409)
  await expect(result(other, 'OpenCode')).toContainText('Being tried…')
  await expect(result(other, 'OpenCode')).not.toContainText('That didn’t work')
  bench.let('first')
  await expect(heading(other)).toHaveText('Flab is ready')
  expect(linesOf(bench, 'waiting.log')).toHaveLength(1)
  await other.close()
})

test('a newer result takes the place of a refusal, and closing its line clears it', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: bench.engine('talk', []), broken: broken(bench) }, 'broken')
  await page.route(/\/api\/ready\/engine$/, (route) =>
    route.fulfill({ status: 500, json: { error: 'Flab has no room for that' } }),
  )
  await go(page, bench, 'settings/engines/engine-broken')
  const row = line(page, 'broken')
  await row.getByRole('button', { name: 'Check that broken answers' }).click()
  await expect(row.getByRole('alert')).toContainText('Flab has no room for that')
  await row.locator('.line').first().click()
  await row.locator('.line').first().click()
  await expect(row.getByRole('button', { name: 'Check that broken answers' })).toBeVisible()
  await expect(row.getByRole('alert')).toHaveCount(0)

  await goTo(page, 'setup')
  await pressAll(page)
  await expect(result(page, 'broken')).toContainText('That didn’t work')
  // Another window tries it, and this one hears of it when somebody comes back to it.
  await page.unroute(/\/api\/ready\/engine$/)
  const other = await page.context().newPage()
  await bench.openToday(other)
  await goTo(other, 'settings/engines/engine-broken')
  await line(other, 'broken').getByRole('button', { name: 'Check that broken answers' }).click()
  await expect(line(other, 'broken')).toContainText('Didn’t answer')
  await other.close()
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(result(page, 'broken')).toContainText('Didn’t answer')
  await expect(result(page, 'broken')).not.toContainText('Flab has no room for that')
})

test('a model that somebody typed for the first task stays when a late result comes in', async ({
  page,
  create,
}) => {
  const bench = await create()
  withEngines(bench, { opencode: bench.engine('talk', []), slow: waiting(bench, 'slow') })
  // Without the list of an engine, the model is the one of its try, which every result brings anew.
  await page.route(/\/api\/engine-models$/, (route) => route.abort())
  await go(page, bench, 'setup')
  await pressAll(page)
  await expect(heading(page)).toHaveText('Flab is ready')
  const model = page
    .getByRole('region', { name: 'Try it with a small task' })
    .getByRole('combobox', { name: 'Model' })
  await expect(model).toHaveValue('default')
  await model.fill('mine/large')
  await model.press('Enter')
  await expect(model).toHaveValue('mine/large')
  bench.let('slow')
  await expect(line(page, 'An engine')).toContainText('slow answered too')
  await expect(model).toHaveValue('mine/large')
})

/** What is said of each of them, in Settings and in the popup alike. */
const said = {
  tried: ['Version 1.2.0, which Flab was tried with.', 'Somebody is signed in.'],
  other: [
    'Version 2.0.0-nightly.20261231. Flab was tried with 1.8.0 and 1.9.4, and not with this one.',
    'Nobody is signed in. Run other login in a terminal, and sign in there.',
  ],
  unsure: [
    'Version 3.1.4. Whether Flab was tried with it isn’t known.',
    'Whether somebody is signed in isn’t known.',
  ],
  kept: [
    'Its version isn’t known, and so neither is whether Flab was tried with it.',
    /When Flab checked on .*31 Dec 2026, \d\d:\d\d, somebody was signed in\./,
  ],
}

test('Settings says the version and the sign-in of each engine', async ({ page, create }) => {
  const bench = await create()
  await saying(page, bench)
  await go(page, bench, 'settings/engines')
  await expect(line(page, 'other').getByText('Not signed in')).toBeVisible()
  await expect(page.getByText('Not signed in')).toHaveCount(1)
  for (const [name, all] of Object.entries(said)) {
    await line(page, name).getByRole('button').first().press('Enter')
    for (const words of all) await expect(line(page, name)).toContainText(words)
    await hasRoom(page)
  }
  await line(page, 'silent').getByRole('button').first().press('Enter')
  await expect(line(page, 'silent')).toContainText('It isn’t known: Flab can’t ask this engine.')
  await expect(line(page, 'silent')).not.toContainText('Nobody')
})

test('the popup of the engine and the model says it too', async ({ page, create }) => {
  const bench = await create()
  await saying(page, bench)
  await bench.serve()
  await openTalk(page, bench)
  for (const width of WIDTHS) {
    await resize(page, { width, height: 844 })
    await openChoice(page)
    // One line for each engine, with the rest a press away.
    const closed = menu(page).locator('fieldset [aria-expanded="false"]')
    await expect(closed).not.toHaveCount(0)
    for (let left = await closed.count(); left > 0; left--) await closed.first().click()
    for (const words of Object.values(said).flat())
      await expect(menu(page).getByText(words).first()).toBeAttached()
    await expect(menu(page).getByText('Nobody is signed in.')).toHaveCount(1)
    await expect(menu(page)).toContainText('aren’t known: Flab can’t ask it.')
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    expect((await menu(page).boundingBox())?.height).toBeLessThanOrEqual(520)
    // It belongs to no choice, so it isn't read with the name.
    await expect(menu(page).getByRole('radio', { name: 'tried' })).toHaveAccessibleDescription('')
    await page.keyboard.press('Escape')
    await expect(menu(page)).toHaveCount(0)
  }
})

const answer = (more: object = {}) => ({
  name: 'OpenCode',
  sign_in_with: 'opencode auth login',
  version: '1.0.0',
  tried: { state: 'tried', versions: ['1.0.0'] },
  signed_in: null,
  ...more,
})

test('after a press, Settings asks until the sign-in is known, and not without an end', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  let asked = 0
  let known = Number.POSITIVE_INFINITY
  await page.route(/\/api\/engines\/opencode$/, async (route) => {
    asked += 1
    const kept = { signed_in: true, signed_in_at: '2026-12-31T12:40:00Z' }
    await route.fulfill({ json: answer(asked >= known ? kept : {}) })
  })
  await page.clock.install()
  await go(page, bench, 'settings/engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await expect(row).toContainText('Whether somebody is signed in isn’t known.')
  // Without a press it stays at that.
  const before = asked
  await page.clock.runFor(60_000)
  expect(asked).toBe(before)

  const check = row.getByRole('button', { name: 'Check that OpenCode answers' })
  await check.press('Enter')
  await expect(row).toContainText('It answered on')
  // Once after the press, and five times more.
  const later = async () => {
    await page.clock.runFor(15_000)
    return asked
  }
  await expect.poll(later).toBe(before + 6)
  for (let i = 0; i < 4; i++) expect(await later()).toBe(before + 6)
  await expect(row).toContainText('Whether somebody is signed in isn’t known.')

  known = asked + 3
  await check.press('Enter')
  await expect.poll(later).toBe(known)
  await expect(row).toContainText(/When Flab checked on .*, somebody was signed in\./)
  for (let i = 0; i < 4; i++) expect(await later()).toBe(known)
})

test('Settings asks again when somebody comes back to it, and keeps no answer that is too old', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  let says: object | undefined = { signed_in: false }
  await page.route(/\/api\/engines\/opencode$/, (route) =>
    says ? route.fulfill({ json: answer(says) }) : route.fulfill({ status: 500, json: {} }),
  )
  await go(page, bench, 'settings/engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await expect(row).toContainText('Nobody is signed in.')
  const comeBack = () => page.evaluate(() => window.dispatchEvent(new Event('focus')))
  says = { signed_in: true }
  await comeBack()
  await expect(row).toContainText('Somebody is signed in.')
  await expect(row).not.toContainText('Nobody is signed in.')

  says = undefined
  await comeBack()
  await expect(row).toContainText('It isn’t known: Flab couldn’t ask just now.')
  await expect(row).toContainText('Whether somebody is signed in isn’t known.')
  await expect(row).not.toContainText('Somebody is signed in.')
})

/** Opens the popup, and all that is known of OpenCode in it. */
async function openSays(page: Page) {
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /More about OpenCode$/ })
    .click()
}

test('the popup doesn’t show an earlier answer when Flab can’t ask', async ({ page, create }) => {
  const bench = await create({ talk: [] })
  let fails = false
  await page.route(/\/api\/engines\/opencode$/, (route) =>
    fails
      ? route.fulfill({ status: 500, json: {} })
      : route.fulfill({ json: answer({ signed_in: false }) }),
  )
  await bench.serve()
  await openTalk(page, bench)
  await openSays(page)
  await expect(menu(page)).toContainText('Nobody is signed in.')
  await page.keyboard.press('Escape')
  fails = true
  await openSays(page)
  await expect(menu(page)).toContainText('aren’t known: Flab couldn’t ask just now.')
  await expect(menu(page)).not.toContainText('Nobody is signed in.')
})

test('nothing is asked any more once Settings is left', async ({ page, create }) => {
  const bench = await create()
  withEngines(bench, { opencode: waiting(bench, 'first') })
  let asked = 0
  await page.route(/\/api\/engines\/opencode$/, async (route) => {
    asked += 1
    await route.fulfill({ json: answer() })
  })
  await go(page, bench, 'settings/engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await expect(row).toContainText('Version 1.0.0')
  await row.getByRole('button', { name: 'Check that OpenCode answers' }).click()
  await expect.poll(() => linesOf(bench, 'waiting.log').length).toBe(1)
  await goTo(page, 'setup')
  await expect(result(page, 'OpenCode')).toContainText('Starting it…')
  const before = asked
  bench.let('first')
  await expect(heading(page)).toHaveText('Flab is ready')
  // The first question after a press came at once, and the next one after a second.
  await page.waitForTimeout(1_500)
  expect(asked).toBe(before)
})

test('a press doesn’t fail with a question that was on its way before it and got lost', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  const server = await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/engines/engine-opencode')
  const row = line(page, 'OpenCode')
  const check = row.getByRole('button', { name: 'Check that OpenCode answers' })
  await expect(check).toBeVisible()

  // The stream breaks, and the page asks whether Flab is there.
  let lost: Route | undefined
  await page.route('**/api/here', async (route) => {
    if (lost) return route.continue()
    lost = route
  })
  await server.stop()
  await expect.poll(() => lost !== undefined).toBe(true)
  await bench.serve(server.port)

  await check.press('Enter')
  await expect(row).toContainText('Starting it…')
  await lost?.abort('timedout')
  await expect(row).toContainText('It answered on')
  await expect(row).not.toContainText('Flab doesn’t answer')
})

test('the popup asks what is known anew, and one that is being asked not twice', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  let asked = 0
  let lists = 0
  let release = () => {}
  let next: object | null = answer({ signed_in: true })
  await page.route(/\/api\/engines\/opencode$/, async (route) => {
    asked += 1
    await new Promise<void>((resolve) => {
      release = resolve
    })
    await route.fulfill({ json: next })
  })
  page.on('request', (request) => {
    if (new URL(request.url()).pathname === '/api/engines') lists += 1
  })
  await bench.serve()
  await openTalk(page, bench)
  await expect.poll(() => asked).toBe(1)
  await openSays(page)
  await expect(menu(page)).toContainText('Flab asks for its version…')
  await page.keyboard.press('Escape')
  const before = lists
  await openSays(page)
  await expect.poll(() => lists).toBeGreaterThan(before)
  expect(asked).toBe(1)
  release()
  await expect(menu(page)).toContainText('Version 1.0.0')
  await page.keyboard.press('Escape')

  // The latest answer counts, also if it is that there is nothing to ask any more.
  next = null
  await openSays(page)
  await expect.poll(() => asked).toBeGreaterThan(1)
  release()
  await expect(menu(page)).toContainText('aren’t known: Flab can’t ask it.')
  await expect(menu(page)).not.toContainText('Version 1.0.0')
})

test('a conversation learns of the engines once Flab is back', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  await ended(bench, 1)
  let isRefused = true
  await page.route(/\/api\/engines$/, (route) => (isRefused ? route.abort() : route.fallback()))
  await page.reload()
  await expect(talk(page).getByText('Done.')).toBeVisible()
  await server.stop()
  isRefused = false
  const learned = page.waitForResponse((response) => /\/api\/engines$/.test(response.url()))
  await bench.serve(server.port)
  expect((await learned).ok()).toBe(true)
})
