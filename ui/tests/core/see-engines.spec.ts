/** What a person sees of each engine: its version and sign-in, and a try of all of them at once. */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { resize } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { broken, saying, waiting } from './engines-said.ts'
import { ended, menu, openChoice, openTalk, talk, write } from './talking.ts'

const WIDTHS = [320, 390, 1280]
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const line = (page: Page, name: string) => page.getByRole('listitem', { name, exact: true })
const results = (page: Page) => page.getByRole('list', { name: 'Engines on this computer' })
const result = (page: Page, name: string) => results(page).locator('li').filter({ hasText: name })
const starts = (bench: Bench) =>
  bench.exists(bench.path('broken.log'))
    ? readFileSync(bench.path('broken.log'), 'utf8').trim().split('\n').length
    : 0

async function go(page: Page, bench: Bench, address: string) {
  await bench.serve()
  await bench.openToday(page)
  await page.evaluate((address) => {
    location.hash = address
  }, address)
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
  bench.changeSettings({
    engines: {
      opencode: waiting(bench, 'first'),
      slow: waiting(bench, 'second'),
      broken: broken(bench),
    },
    tool_maker: undefined,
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
  bench.changeSettings({
    engines: { opencode: bench.engine('talk', []), broken: broken(bench) },
    conversation: { engine: 'broken' },
    tool_maker: undefined,
  })
  await go(page, bench, 'setup')
  await page.getByRole('button', { name: 'Check your engines' }).click()
  const step = line(page, 'An engine')
  await expect(step).toContainText('OpenCode answered, but new conversations use broken.')
  await expect(heading(page)).toHaveText('Setup')
  await step.getByRole('button', { name: 'Use OpenCode for new conversations' }).click()
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(page.getByText('New conversations now use OpenCode.')).toBeVisible()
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
    for (const words of Object.values(said).flat())
      await expect(menu(page).getByText(words).first()).toBeAttached()
    await expect(menu(page).getByText('Nobody is signed in.')).toHaveCount(1)
    await expect(menu(page)).toContainText('aren’t known: Flab can’t ask it.')
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    expect((await menu(page).boundingBox())?.height).toBeLessThanOrEqual(480)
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
  await openChoice(page)
  await expect(menu(page)).toContainText('Flab asks for its version…')
  await page.keyboard.press('Escape')
  const before = lists
  await openChoice(page)
  await expect.poll(() => lists).toBeGreaterThan(before)
  expect(asked).toBe(1)
  release()
  await expect(menu(page)).toContainText('Version 1.0.0')
  await page.keyboard.press('Escape')

  // The latest answer counts, also if it is that there is nothing to ask any more.
  next = null
  await openChoice(page)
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
