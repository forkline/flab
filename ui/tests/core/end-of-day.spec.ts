/** Your own end of the day, with a real core. See `docs/decisions/0021-triggers-in-products.md`. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { resize, slot, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench } from './bench.ts'
import { asksFirst, part, parts, setClock } from './today.ts'

/** Where pictures go, to look at them. Without it, none are taken. */
const shots = process.env.SHOTS

const commands = (names: string[]) => ({
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: {
        sessionUpdate: 'available_commands_update',
        availableCommands: names.map((name) => ({ name })),
      },
    },
  ] as [string, object],
})

const scripted = (name: string) =>
  join(process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'), 'debug', name)

const answer = (page: Page, text: string) => tool(page, 'Conversation').getByText(text)

/** Set up long ago, with an engine that the settings don't have. */
const gone = {
  message: '/eod',
  engine: 'reviewer-gone',
  place: 'empty',
  set_by: { who: 'person', through: 'page' },
  set_at: '2026-01-01T00:00:00Z',
}
const DONE = 'Done. You can close your laptop.'
const WORKING = 'Working. Don’t close your laptop yet.'

async function commandsFind(page: Page, words: string) {
  await page.keyboard.press('Control+k')
  const find = page.getByRole('combobox', { name: 'Find a command' })
  await find.fill(words)
  const first = page.getByRole('listbox', { name: 'Commands' }).getByRole('option').first()
  await expect(first).toContainText('eod')
  await find.press('Enter')
}
const run = (page: Page) => page.getByRole('dialog', { name: 'End of the day' })
const picture = async (page: Page, name: string) => {
  if (shots) await page.screenshot({ path: `${shots}/${name}.png` })
}

async function serve(bench: Bench, page: Page) {
  await bench.serve(undefined, [])
  await bench.openToday(page)
}

const panel = (page: Page) => slot(page, parts.end)
const button = (page: Page, name: string) => panel(page).getByRole('button', { name, exact: true })
const form = (page: Page) => page.getByRole('dialog', { name: 'Your end of the day' })
const field = (page: Page) => form(page).getByRole('textbox', { name: 'Message' })

/**
 * Waits until a person sees the panel. A click waits for that, and `press` doesn't: until then the
 * panel is inert, and a key goes nowhere.
 */
const seen = (page: Page) =>
  expect
    .poll(() => panel(page).evaluate((element) => element.closest('[inert]') === null))
    .toBe(true)

/** Sets it with the keyboard alone. */
async function setOwn(page: Page, message: string) {
  await seen(page)
  await button(page, 'Use my own').press('Enter')
  await expect(field(page)).toBeFocused()
  await page.keyboard.type(message)
  await form(page).getByRole('button', { name: 'Save' }).press('Enter')
  await expect(form(page)).toBeHidden()
}

test('without setting it, the draft stays, and with it one press starts exactly the message', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[commands(['eod']), { say: 'Done.' }], [{ say: 'Again.' }]],
  })
  // What the draft says depends on the hour, so the clock is the test's. It stays on this day,
  // which is the day on which Flab starts what is pressed below.
  const at = (hours: number, minutes: number) => new Date().setHours(hours, minutes, 0, 0)
  await page.clock.setFixedTime(at(15, 59))
  await serve(bench, page)
  const draft = part(page, 'end').locator('body')
  await expect(draft).toContainText('In the evening, a draft of what happened today is here.')
  await setClock(page, at(16, 0))
  await expect(draft).toContainText('Flab knows of nothing that happened today.')
  await setOwn(page, '/eod')
  await expect(panel(page)).toContainText('/eod')
  await expect(panel(page)).toContainText('To opencode, about shop, in a private copy.')
  await expect(page.locator(`iframe[title="${parts.end}"]`)).toHaveCount(0)
  await expect(button(page, 'End of the day')).toBeVisible()

  // A double press.
  await button(page, 'End of the day').dblclick()
  await expect(panel(page)).toContainText(DONE)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  await expect(panel(page)).toContainText(/Started today at \d\d:\d\d\./)
  expect((await bench.flab('conversations')).conversations).toHaveLength(1)
  await button(page, 'Open it').click()
  await expect(answer(page, 'Done.').first()).toBeVisible()
  await page.goto(new URL('/#today', page.url()).href)
  await expect(button(page, 'Start another')).toBeVisible()
  await button(page, 'Change').click()
  await expect(field(page)).toHaveValue('/eod')
  await form(page).getByRole('button', { name: 'Remove' }).click()
  await expect(page.locator(`iframe[title="${parts.end}"]`)).toHaveCount(1)
  await expect(button(page, 'Use my own')).toBeVisible()
})

test('two tabs that saw the same start one', async ({ page, context, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }], [{ say: 'No.' }]] })
  await serve(bench, page)
  await setOwn(page, 'Sum up my day')
  const other = await context.newPage()
  await bench.openToday(other)
  await expect(button(other, 'End of the day')).toBeVisible()
  await button(page, 'End of the day').click()
  await button(other, 'End of the day').click()
  await expect(panel(page)).toContainText(DONE)
  await expect(panel(other)).toContainText(DONE)
  expect((await bench.flab('conversations')).conversations).toHaveLength(1)
})

test('a command that the engine didn’t list is said before it is sent', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[commands(['greet']), { say: 'Done.' }]] })
  await serve(bench, page)
  await setOwn(page, '/nothing')
  // Nothing is known yet, which doesn't say that it is missing.
  await expect(panel(page)).not.toContainText('didn’t list')
  await button(page, 'End of the day').click()
  await expect(panel(page)).toContainText(DONE)
  await expect(panel(page)).toContainText('opencode didn’t list /nothing the last time')
  await button(page, 'Change').click()
  await expect(form(page)).toContainText('didn’t list /nothing')
  await field(page).fill('/greet')
  await expect(form(page)).not.toContainText('didn’t list')
})

test('the form says how much the engine asked the last time, and what stays behind', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  const script = { mode: 'bypassPermissions', turns: [[{ say: 'Done.' }]] }
  bench.write('claude/script.json', JSON.stringify(script))
  bench.changeSettings({ conversation: { engine: 'claude' } })
  await serve(bench, page)
  await button(page, 'Use my own').click()
  await expect(form(page)).toContainText('What it asks is shown once it starts.')
  await expect(form(page)).toContainText('What isn’t committed stays in your folder.')
  await form(page).getByRole('button', { name: 'Cancel' }).click()
  const id = await bench.talk('Hello')
  await expect.poll(async () => (await bench.flab('show', id)).state).toBe('ready')
  await button(page, 'Use my own').click()
  // The mode is the person's own choice, so it is said and not warned about.
  await expect(form(page)).toContainText('Last time: Never asks.')
  await expect(form(page).locator('.attention')).toHaveCount(0)
  await field(page).fill('/eod')
  await form(page).getByRole('button', { name: 'Save' }).click()
  await expect(form(page)).toBeHidden()
  const file = readFileSync(bench.path('home/data/flab/automations/eod.json'), 'utf8')
  expect(JSON.parse(file)).toMatchObject({ engine: 'claude' })
})

test('eod in Commands works from any workspace and follows it to its end', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ busy: false }, Bench.until('go'), { say: 'Summed up.' }]],
  })
  await serve(bench, page)
  await page.goto(new URL('/#work', page.url()).href)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')
  // Nothing is set up: the form, from where you are.
  await commandsFind(page, 'eod')
  await expect(field(page)).toBeFocused()
  await page.keyboard.type('/eod')
  await form(page).getByRole('button', { name: 'Save' }).press('Enter')
  await expect(form(page)).toBeHidden()
  await commandsFind(page, 'eod')
  await expect(run(page)).toContainText(WORKING)
  await expectReadable(page)
  await picture(page, 'working-dialog')
  // Another press finds the same one.
  await run(page).getByRole('button', { name: 'Close' }).press('Enter')
  await commandsFind(page, 'eod')
  await expect(run(page)).toContainText(WORKING)
  await run(page).getByRole('button', { name: 'Close' }).press('Enter')
  await page.goto(new URL('/#today', page.url()).href)
  await expect(panel(page)).toContainText(WORKING)
  await panel(page).scrollIntoViewIfNeeded()
  await picture(page, 'working-panel')
  bench.let('go')
  await expect(panel(page)).toContainText(DONE)
  await panel(page).scrollIntoViewIfNeeded()
  await picture(page, 'done-panel')
  await commandsFind(page, 'eod')
  await expect(run(page)).toContainText(DONE)
  await picture(page, 'done-dialog')
  await run(page).getByRole('button', { name: 'Open it' }).press('Enter')
  await expect(answer(page, 'Summed up.')).toBeVisible()
  expect((await bench.flab('conversations')).conversations).toHaveLength(1)
})

test('what it asks is said where you pressed, at 390 px and with the keyboard', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [asksFirst('rm notes')] })
  await page.setViewportSize({ width: 390, height: 844 })
  await serve(bench, page)
  await setOwn(page, '/eod')
  await commandsFind(page, 'eod')
  await expect(run(page)).toContainText('It asks: rm notes')
  await expect(run(page)).toContainText('Don’t close your laptop yet.')
  await expect(run(page)).not.toContainText(DONE)
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await picture(page, 'asks-390')
  await run(page).getByRole('button', { name: 'Answer' }).press('Enter')
  // On a phone, the conversation with the question has the whole screen.
  await expect(
    slot(page, 'Conversation').getByRole('button', { name: 'All conversations' }),
  ).toBeVisible()
  await expect(run(page)).toBeHidden()
})

test('a form that has closed doesn’t keep Commands shut', async ({ page, create }) => {
  const bench = await create()
  await serve(bench, page)
  await seen(page)
  // A dialog says that it has closed a moment after it has. Here that moment doesn't end.
  await page.evaluate(() =>
    window.addEventListener('close', (event) => event.stopImmediatePropagation(), true),
  )
  const cancel = () => form(page).getByRole('button', { name: 'Cancel' }).press('Enter')
  // The panel's form, and then the one that Commands opens.
  await button(page, 'Use my own').press('Enter')
  await cancel()
  await expect(form(page)).toBeHidden()
  await commandsFind(page, 'eod')
  await cancel()
  await expect(form(page)).toBeHidden()
  await page.keyboard.press('Control+k')
  await expect(page.getByRole('combobox', { name: 'Find a command' })).toBeVisible()
})

const band = (page: Page) => page.getByRole('region', { name: 'eod', exact: true })

/** With the keyboard. Like the other buttons that come late, they count after a moment. */
async function press(page: Page, name: string) {
  const found = band(page).getByRole('button', { name, exact: true })
  await expect(found).toBeEnabled()
  await found.press('Enter')
}

/** Something was done yesterday, and eod is set. */
async function workedYesterday(bench: Bench, engine: string) {
  await bench.flab('add', 'Look at the totals')
  const yesterday = new Date(Date.now() - 24 * 3_600_000).toISOString()
  bench.database(`UPDATE change SET at = '"${yesterday}"'`)
  bench.write('home/data/flab/automations/eod.json', JSON.stringify({ ...gone, engine }))
}

test('a start that came to nothing is above the panels until it is dismissed', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await workedYesterday(bench, gone.engine)
  await serve(bench, page)
  // Never both lines at once, and the refused one wins.
  await expect(band(page)).toContainText('Yesterday ended without eod.')
  await button(page, 'End of the day').click()
  await expect(panel(page)).toContainText(/there is no engine/i)
  // It waits while a pointer rests on what it would move.
  await page.mouse.move(0, 0)
  await expect(band(page)).toContainText(/eod didn’t start: there is no engine/i)
  await expect(band(page)).not.toContainText('ended without')
  await expect(band(page)).toHaveCount(1)
  // The panel says why, and has no buttons of its own for it.
  await expect(button(page, 'Start it now')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Dismiss' })).toHaveCount(1)
  await expectReadable(page)
  await expect(band(page).getByRole('button', { name: 'Run it now' })).toBeEnabled()
  await page.getByRole('heading', { level: 1 }).scrollIntoViewIfNeeded()
  await picture(page, 'band')
  await slot(page, parts.needs)
    .getByRole('button', { name: /^Close/ })
    .click()
  await panel(page)
    .getByRole('button', { name: /^Close/ })
    .click()
  await expect(band(page)).toContainText('eod didn’t start')
  await resize(page, { width: 390, height: 844 })
  await expect(band(page)).toContainText('eod didn’t start')
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  const top = async (of: Locator) => (await of.boundingBox())?.y ?? 0
  expect(await top(band(page))).toBeGreaterThan(await top(page.getByRole('heading', { level: 1 })))
  await press(page, 'Dismiss')
  await expect(band(page)).not.toContainText('didn’t start')
})

test('the day that ended without it is one quiet line, once', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await workedYesterday(bench, 'opencode')
  await serve(bench, page)
  await expect(band(page)).toContainText('Yesterday ended without eod.')
  await expect(panel(page)).not.toContainText('ended without eod')
  await expectReadable(page)
  await picture(page, 'missed-day')
  await press(page, 'Dismiss')
  await expect(band(page)).toBeHidden()
  await page.reload()
  await expect(button(page, 'End of the day')).toBeVisible()
  await expect(band(page)).toBeHidden()
})

test('a line that was moved shows that its button waits, and one press then does it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await workedYesterday(bench, 'opencode')
  await serve(bench, page)
  const dismiss = band(page).getByRole('button', { name: 'Dismiss' })
  await expect(dismiss).toBeEnabled()
  // What stands above the line gets higher, as with a sentence that comes there.
  const before = await dismiss.boundingBox()
  await page.getByRole('heading', { level: 1 }).evaluate(async (heading) => {
    Object.assign(heading.style, { paddingBottom: '60px' })
    // The page hears of it when it is drawn.
    for (let frame = 0; frame < 2; frame++) await new Promise(requestAnimationFrame)
  })
  expect((await dismiss.boundingBox())?.y).toBeGreaterThan((before?.y ?? 0) + 40)
  // As often as the button says that it counts, it does.
  await press(page, 'Dismiss')
  await expect(band(page)).toBeHidden()
})

test('scrolling to the line leaves its button counting', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await workedYesterday(bench, 'opencode')
  await page.setViewportSize({ width: 390, height: 500 })
  await serve(bench, page)
  await expect(page.getByRole('heading', { name: 'First steps' })).toBeVisible()
  const dismiss = band(page).getByRole('button', { name: 'Dismiss' })
  await expect(dismiss).toBeEnabled()
  const before = await dismiss.boundingBox()
  // As a wheel or a finger does, away from where the line was.
  await band(page).evaluate((line) => {
    const from = line.getBoundingClientRect().top
    for (let at = line.parentElement; at; at = at.parentElement) {
      at.scrollTop += 60
      if (line.getBoundingClientRect().top !== from) return
    }
  })
  expect((await dismiss.boundingBox())?.y).not.toBe(before?.y)
  await dismiss.press('Enter')
  await expect(band(page)).toBeHidden()
})

/** A file as if it was set long ago, for a time so many minutes ago. Nothing waits for a clock. */
function timed(bench: Bench, minutesAgo: number) {
  const due = new Date(Date.now() - minutesAgo * 60_000).toISOString().slice(11, 16)
  const own = {
    message: '/eod',
    engine: 'opencode',
    place: 'empty',
    set_by: { who: 'person', through: 'page' },
    set_at: '2026-01-01T00:00:00Z',
    time: { at: due, timezone: 'UTC', days: ['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun'] },
  }
  bench.write('home/data/flab/automations/eod.json', JSON.stringify(own))
}

/**
 * A time zone in which it is about midday now. Given to Flab, what was due a while ago is of its
 * day, at any hour here: after midnight, only the panel would still say that it didn't start.
 */
function midday() {
  const ahead = 12 - new Date().getUTCHours()
  return `Etc/GMT${ahead > 0 ? '-' : '+'}${Math.abs(ahead)}`
}

test('a time is one line to set, with the keyboard, and one to read', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await serve(bench, page)
  await button(page, 'Use my own').click()
  await field(page).fill('/eod')
  const extra = form(page).getByText('Also start it by itself at a time')
  await expect(form(page).getByLabel('At', { exact: true })).toBeHidden()
  await extra.press('Enter')
  await expect(form(page)).toContainText('only works while the computer is awake and Flab runs')
  const time = form(page).getByLabel('At', { exact: true })
  await time.focus()
  await page.keyboard.type('2359')
  if ((await time.inputValue()) === '') await time.fill('23:59')
  await form(page).getByRole('button', { name: 'Save' }).press('Enter')
  await expect(form(page)).toBeHidden()
  await expect(panel(page)).toContainText(
    /Also by itself Monday to Friday at 23:59 \(.+\)\. Next: /,
  )
  await button(page, 'Change').click()
  await expect(time).toHaveValue('23:59')
  await form(page).getByRole('button', { name: 'No time' }).click()
  await form(page).getByRole('button', { name: 'Save' }).click()
  await expect(panel(page)).not.toContainText('by itself Monday')
})

test('it is found begun, and the message never looks typed just now', async ({ page, create }) => {
  const bench = await create({ talk: [[commands(['eod']), { say: 'Done.' }]] })
  timed(bench, 1)
  await serve(bench, page)
  await expect(panel(page)).toContainText(/Started by itself today at \d\d:\d\d\./)
  await button(page, 'Open it').click()
  await expect(answer(page, 'Done.')).toBeVisible()
  await expect(answer(page, 'Flab sent this at the time that you set.')).toBeVisible()
  await expect(answer(page, 'wrote this.')).toHaveCount(0)
})

test('the conversation is there, also if Flab didn’t answer the first time it was read', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[commands(['eod']), { say: 'Done.' }]] })
  timed(bench, 1)
  await serve(bench, page)
  await expect(panel(page)).toContainText(/Started by itself today at \d\d:\d\d\./)
  // What the tool asks first, once each: its messages, and how you like them.
  let lost = 0
  for (const address of [
    /\/api\/conversations\/[^/]+\/entries\?limit=/,
    /\/stored\/flab\/conversation\?key=keep-text/,
  ]) {
    await page.route(
      address,
      (route) => {
        lost++
        return route.abort()
      },
      { times: 1 },
    )
  }
  await button(page, 'Open it').click()
  await expect(answer(page, 'Done.')).toBeVisible()
  expect(lost).toBe(2)
  await expect(page.getByRole('alert')).toHaveCount(0)
})

test('what didn’t start is said on Today, with a button', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  bench.variables.TZ = midday()
  timed(bench, 45)
  await serve(bench, page)
  await expect(panel(page)).toContainText(/Didn’t start, .+: Flab wasn’t running at \d\d:\d\d\./)
  await expect(band(page)).toContainText('eod didn’t start: Flab wasn’t running')
  await press(page, 'Run it now')
  await expect(panel(page)).toContainText(DONE)
})

for (const [width, height] of [
  [1440, 900],
  [1280, 720],
  [390, 844],
] as const) {
  for (const scheme of ['light', 'dark'] as const) {
    test(`it looks right at ${width}x${height} in ${scheme}`, async ({ page, create }) => {
      const bench = await create({ talk: [[commands(['greet']), { say: 'Done.' }]] })
      await page.setViewportSize({ width, height })
      await page.emulateMedia({ colorScheme: scheme })
      bench.variables.TZ = midday()
      await serve(bench, page)
      const picture = async (name: string) => {
        if (shots) await page.screenshot({ path: `${shots}/${name}-${width}-${scheme}.png` })
      }
      await button(page, 'Use my own').click()
      await field(page).fill('/eod and say what is left for tomorrow')
      await expectReadable(page)
      await picture('form')
      await form(page).getByRole('button', { name: 'Save' }).click()
      await expect(button(page, 'End of the day')).toBeVisible()
      await panel(page).scrollIntoViewIfNeeded()
      await picture('set')
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      if (width < 500) expect(await lowControls(page)).toEqual([])
      // With a time, and one that was missed.
      await button(page, 'Change').click()
      await form(page).getByText('Also start it by itself at a time').click()
      await form(page).getByLabel('At', { exact: true }).fill('17:30')
      await form(page).getByLabel('At', { exact: true }).scrollIntoViewIfNeeded()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      if (width < 500) expect(await lowControls(page)).toEqual([])
      await picture('time-form')
      await form(page).getByRole('button', { name: 'Cancel' }).click()
      timed(bench, 45)
      await page.reload()
      await expect(band(page)).toContainText('eod didn’t start')
      await panel(page).scrollIntoViewIfNeeded()
      await picture('missed')
      await expectReadable(page)
    })
  }
}
