/** The first screen of the day, with a real core. */
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, pressToOpen, pressUntil, slot, title } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { approve, write } from './bench.ts'
import { strip, talk } from './talking.ts'
import { addTickets, addTracker, breakGh, printing, setTickets, ticket } from './tickets.ts'
import {
  allLoaded,
  asksFirst,
  fileOf,
  openDraft,
  part,
  parts,
  rows,
  setClock,
  setting,
  writeDay,
  writeItem,
} from './today.ts'
import { add, dayIn, itemTitle } from './work.ts'

const day = 86_400_000
const count = (page: Page) => part(page, 'needs').getByRole('status').first()
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const goToToday = (page: Page) => page.goto(new URL('/#today', page.url()).href)

/** Clicks a row until Flab went where it leads. A frame that has just appeared can miss a click. */
async function follow(page: Page, row: ReturnType<typeof rows>, to: string) {
  await expect(async () => {
    if ((await heading(page).textContent()) === 'Today') await row.click({ timeout: 1_000 })
    await expect(heading(page)).toHaveText(to, { timeout: 1_000 })
  }).toPass()
}

/** The person says that Flab may ask for the tickets of a connection. */
async function allowTickets(page: Page, title = 'My work') {
  await slot(page, parts.needs)
    .getByRole('button', { name: `Look at the command of ${title}` })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
}

test('a day with nothing to do says so, and Flab opens on it', async ({ page, create }) => {
  const bench = await create()
  await bench.serve(undefined, [])
  // Before the evening, so there is a button to press, whenever the test runs.
  await page.clock.setFixedTime(new Date().setHours(10, 0, 0, 0))
  await bench.openToday(page)
  await allLoaded(page)
  await expect(count(page)).toHaveText('Nothing needs you.')
  await expect(part(page, 'agenda').locator('body')).toHaveText(
    /Flab can show the agenda and the tasks from your own daily file\./,
  )
  await expect(fileOf(page)).toContainText('daily_file')
  await expect(fileOf(page)).toContainText('settings.json')
  await expect(part(page, 'now').locator('body')).toContainText('Nothing to go on with.')
  await expect(part(page, 'again').locator('body')).toHaveText(
    'Nothing else to look at again today.',
    { useInnerText: true },
  )
  await expect(part(page, 'waiting').locator('body')).toHaveText(
    'Nothing waits for somebody else.',
    { useInnerText: true },
  )
  const end = part(page, 'end')
  await pressUntil(end.getByRole('button', { name: 'Write it now' }), () =>
    expect(end.locator('body')).toContainText('nothing that happened today', { timeout: 500 }),
  )
  const words = new Intl.DateTimeFormat('en-GB', {
    weekday: 'long',
    day: 'numeric',
    month: 'long',
  }).format(Date.now())
  await expect(page.getByText(words, { exact: true })).toBeVisible()
})

test('what needs you is one list, and each row leads to where you act', async ({
  page,
  create,
}) => {
  test.slow()
  const bench = await create({
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
    talk: [[...asksFirst('make release'), { say: 'Done.' }]],
  })
  addTickets(bench)
  const reviewed = { number: 294, asked: ['ana'] }
  setTickets(bench, [
    ticket(292, { title: 'Refunds need a reason', pulls: [reviewed] }),
    ticket(7, { title: 'Receipts are off', pulls: [{ number: 8, mine: true, checks: 'FAILURE' }] }),
    ticket(5, { title: 'Nothing to do here' }),
  ])
  writeItem(bench, 'refunds', 'Answer right: refunds', Date.now() - day, {
    product: 'shop',
    source: {
      kind: 'flab/ticket',
      id: 'acme/shop#292',
      url: 'https://github.com/acme/shop/issues/292',
    },
  })
  writeItem(bench, 'renew', 'Renew the certificate', Date.now() - 9 * day, {
    look_again: dayIn(-1),
  })
  const { ref } = await bench.flab('run', '--work', 'refunds')
  await bench.waitFor(ref.id, 'waiting')
  await bench.talk('Release it')
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0].state)
    .toBe('asking')
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await allowTickets(page)

  const all = rows(page, 'needs')
  await expect(all).toHaveCount(4)
  await expect(count(page)).toHaveText('Four things need you.')
  // The ticket, its work item and its run are one row.
  await expect(all.nth(0)).toContainText('Answer right: refunds')
  await expect(all.nth(0)).toContainText('A run asks: Accept this change?')
  await expect(all.nth(0)).toContainText('Also: Your review is wanted: acme/shop#294')
  await expect(all.nth(1)).toContainText('Release it')
  await expect(all.nth(1)).toContainText('make release')
  await expect(all.nth(2)).toContainText('Renew the certificate')
  await expect(all.nth(3)).toContainText('Your checks failed: acme/shop#8')

  // A pull request is on the web, so Flab asks before it goes there.
  await all.nth(3).click()
  await expect(page.getByRole('dialog')).toContainText('https://github.com/acme/shop/pull/8')
  await page.getByRole('dialog').getByRole('button', { name: 'Don’t open it' }).click()

  await follow(page, all.nth(2), 'Work')
  await expect(itemTitle(page)).toHaveText('Renew the certificate')
  await goToToday(page)
  await follow(page, all.nth(0), 'Runs')
  await expect(title(page)).toHaveText('Answer right: refunds')

  // Somebody answers it elsewhere. Then the review is the next reason of the same row.
  await bench.flab('answer', ref.id, 'accept')
  await goToToday(page)
  await expect(all.nth(0)).toContainText('Release it')
  await expect(all.nth(1)).toContainText('Your review is wanted: acme/shop#294')
  await expect(all).toHaveCount(4)
})

test('a conversation that asks is a row, and the row opens it in Work', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[...asksFirst('make release'), { say: 'Done.' }]] })
  await bench.talk('Release it')
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0].state)
    .toBe('asking')
  await bench.serve(undefined, [])
  await bench.openToday(page)

  const row = rows(page, 'needs').filter({ hasText: 'Release it' })
  await follow(page, row, 'Work')
  await expect(talk(page).getByRole('main')).toContainText('Release it')
  await expect(strip(page)).toContainText('make release')
})

test('it never says that all is well if a source couldn’t be asked', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  breakGh(bench, 'error connecting to api.github.com')
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const body = part(page, 'needs').locator('body')
  await expect(body).toContainText('Flab knows of nothing that needs you.')
  await expect(body).toContainText('Flab couldn’t ask for the tickets of “My work”')
  await allowTickets(page)
  await expect(slot(page, parts.needs)).toContainText('error connecting to api.github.com')
  await expect(body).toContainText('Flab couldn’t ask for the tickets of “My work”')
  await expect(body).not.toContainText('Nothing needs you.')

  // The runs can't be read either. The rest is still there.
  await add(bench, 'Renew the certificate', '--look-again', dayIn(-1)).catch(async () => {
    const id = await add(bench, 'Renew the certificate')
    await bench.flab('change', id, '--look-again', dayIn(-1))
  })
  await page.route('**/api/runs**', (route) => route.fulfill({ status: 500, json: {} }))
  await page.reload()
  await expect(body).toContainText('the runs')
  await expect(rows(page, 'needs')).toHaveCount(1)
})

test('a slow tracker keeps nobody waiting', async ({ page, create }) => {
  const bench = await create()
  // It ends by itself, also if this test fails.
  const slow = `for i in $(seq 1500); do test -e "$HOME/go" && break; sleep 0.02; done\n`
  const url = 'https://git.example/7'
  const change = { id: 'acme/shop!8', url: `${url}/8`, state: 'open', asks_me: true }
  const mine = { id: 'acme/shop#7', title: 'Receipts are off', url, state: 'open' }
  addTracker(bench, 'forge', 'Our forge', slow + printing([{ ...mine, changes: [change] }]))
  writeItem(bench, 'w', 'Renew the certificate', Date.now() - 9 * day, { look_again: dayIn(-1) })
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await allowTickets(page, 'Our forge')
  const body = part(page, 'needs').locator('body')
  await expect(body).toContainText('Flab is still asking for the tickets of “Our forge”.')
  await expect(rows(page, 'needs')).toHaveText([/Renew the certificate/])
  await page.reload()
  await expect(rows(page, 'needs')).toHaveText([/Renew the certificate/])
  await expect(body).toContainText('Flab is still asking for the tickets of “Our forge”.')
  bench.write('home/go', '')
  await expect(rows(page, 'needs')).toHaveText([/Receipts are off/, /Renew the certificate/], {
    timeout: 20_000,
  })
  await expect(body).not.toContainText('still asking')
})

test('forty things are a few rows and a button', async ({ page, create }) => {
  const bench = await create()
  for (let n = 0; n < 40; n++) {
    writeItem(bench, `due-${n}`, `Due ${n}`, Date.now() - 9 * day, { look_again: dayIn(-1) })
  }
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await expect(count(page)).toHaveText('40 things need you.')
  await expect(rows(page, 'needs')).toHaveCount(5)
  const more = part(page, 'needs').getByRole('button', { name: 'Show 35 more' })
  await more.focus()
  await page.keyboard.press('Enter')
  await expect(rows(page, 'needs')).toHaveCount(40)
  // Whoever uses the keyboard goes on where the button was.
  await expect(rows(page, 'needs').nth(5)).toBeFocused()
})

test('the daily file is read as it is, whatever happens to it', async ({ page, create }) => {
  test.slow()
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const body = part(page, 'agenda').locator('body')
  await expect(fileOf(page).getByRole('link', { name: 'Choose your file' })).toBeVisible()
  // All of it is seen, without scrolling inside the panel.
  const hidden = () => fileOf(page).evaluate((one) => one.scrollHeight - one.clientHeight)
  await expect.poll(hidden).toBeLessThanOrEqual(0)

  // Somebody writes the setting while the page is open.
  bench.changeSettings({ daily_file: setting })
  await expect(body).toContainText('Nothing is written down for today.', { timeout: 30_000 })
  // The line below asks for itself. It can have asked just before the setting was written.
  await expect(fileOf(page)).toContainText(`${dayIn(0)}.md`, { timeout: 30_000 })

  const bad = '<img src=x onerror="document.title=1"> & <b>bold</b>'
  writeDay(bench, `very-private\n# Agenda\n00:00-23:59 ${bad}\n# Tasks\n- [ ] ${bad}\n- [x] Old\n`)
  await expect(body.locator('#day')).toContainText(bad, { timeout: 30_000 })
  await expect(body.locator('#day')).toContainText('(now)')
  await expect(rows(page, 'agenda', 'Tasks')).toHaveText([bad])
  await expect(body.locator('img, b')).toHaveCount(0)
  await expect(body).toContainText('1 task is done.')
  await expect(body).not.toContainText('very-private')
  // The path is for the person, and the tool never has it.
  await expect(fileOf(page)).toContainText(`${dayIn(0)}.md`)
  await expect(body).not.toContainText('.md')

  const file = bench.path(`home/notes/${dayIn(0)}.md`)
  writeFileSync(file, Buffer.from([0x23, 0x20, 0xff, 0xfe, 0x0a]))
  await expect(body).toContainText('Flab can’t use your daily file', { timeout: 30_000 })
  await expect(rows(page, 'agenda', 'Tasks')).toHaveCount(0)
  // Everything else goes on.
  await expect(count(page)).toHaveText('Nothing needs you.')
  rmSync(file)
  await expect(body).toContainText('Nothing is written down for today.', { timeout: 30_000 })
})

test('a task becomes a work item once, with the link kept in Flab', async ({ page, create }) => {
  const bench = await create()
  writeDay(bench, '# Tasks\n- [ ] Ask Kim about the invoice\n- [ ] Order paper\n')
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const task = rows(page, 'agenda', 'Tasks').first()
  const make = part(page, 'agenda').getByRole('button', { name: 'Make it a work item' })
  await expect(async () => {
    await task.click()
    await expect(make).toBeVisible({ timeout: 500 })
  }).toPass()
  const dialog = page.getByRole('dialog')
  await make.click()
  await expect(dialog).toBeVisible()
  await expect(dialog).toContainText('Ask Kim about the invoice')
  await expect(dialog).toContainText('Daily file')
  await dialog.getByRole('button', { name: 'Make the work item' }).click()
  await expect(task).toContainText('In your work')
  await expect(make).toHaveCount(0)
  const { work } = await bench.flab('work')
  expect(work).toHaveLength(1)
  expect(work[0]).toMatchObject({
    title: 'Ask Kim about the invoice',
    source: { kind: 'flab/day', id: `${dayIn(0)}/Ask Kim about the invoice` },
  })
  await follow(page, task, 'Work')
  await expect(itemTitle(page)).toHaveText('Ask Kim about the invoice')
})

test('the day ends at midnight where the person is, also in an open page', async ({
  page,
  create,
}) => {
  const bench = await create()
  writeItem(bench, 'w', 'Call the printer', Date.now() - day, { look_again: dayIn(0) })
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await expect(rows(page, 'again')).toHaveText([/Call the printer/])
  await expect(count(page)).toHaveText('Nothing needs you.')
  const note = page.locator('main').getByText(/^\w+day \d+ \w+$/)
  const before = await note.textContent()

  const midnight = new Date()
  midnight.setHours(24, 0, 0, 0)
  await setClock(page, midnight.getTime() + 1_000)
  await expect(rows(page, 'needs')).toHaveText([/Call the printer/])
  await expect(rows(page, 'again')).toHaveCount(0)
  await expect(note).not.toHaveText(before ?? '')

  // The clock was wrong, and somebody corrects it.
  await setClock(page, midnight.getTime() - 2 * day)
  await expect(count(page)).toHaveText('Nothing needs you.')
  await expect(rows(page, 'again')).toHaveCount(0)
  await setClock(page, midnight.getTime() - 1_000)
  await expect(rows(page, 'again')).toHaveText([/Call the printer/])
  await expect(note).toHaveText(before ?? '')
})

test('two people in other time zones have other days', async ({ create, browser }) => {
  const bench = await create()
  // There are 25 hours between them, so it's never the same day.
  const zones = ['Pacific/Kiritimati', 'Pacific/Pago_Pago']
  for (const zone of zones) writeDay(bench, `# Agenda\n09:00 In ${zone}\n`, 0, zone)
  await bench.serve(undefined, [])
  for (const timezoneId of zones) {
    const context = await browser.newContext({ timezoneId })
    const page = await context.newPage()
    await bench.openToday(page)
    await expect(part(page, 'agenda').locator('#day')).toContainText(`In ${timezoneId}`)
    await expect(part(page, 'agenda').locator('#day time')).toHaveText('09:00')
    const words = { weekday: 'long', day: 'numeric', month: 'long', timeZone: timezoneId } as const
    const today = new Intl.DateTimeFormat('en-GB', words).format(Date.now())
    await expect(page.getByText(today, { exact: true })).toBeVisible()
    await context.close()
  }
})

test('old items are one count, on one day a week', async ({ page, create }) => {
  const bench = await create()
  for (const n of [1, 2]) writeItem(bench, `old-${n}`, `Old ${n}`, Date.now() - 60 * day)
  writeItem(bench, 'new', 'New', Date.now() - day)
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const old = part(page, 'again').getByRole('region', { name: 'Old work' })
  await expect(old).toContainText('Nothing happened to 2 work items for four weeks.')
  // It's there all day.
  await page.reload()
  await expect(old).toBeVisible()
  await old.getByRole('button', { name: 'Look at them' }).click()
  await expect(rows(page, 'again', 'Old work')).toHaveCount(2)

  const now = Date.now()
  await setClock(page, now + 6 * day)
  await expect(old).toBeHidden()
  await setClock(page, now + 7 * day)
  await expect(old).toBeVisible()
  await old.getByRole('button', { name: 'Not this week' }).click()
  await expect(old).toBeHidden()
  await setClock(page, now + 8 * day)
  await expect(old).toBeHidden()
  await setClock(page, now + 14 * day)
  await expect(old).toBeVisible()
})

test('the week of the old work counts days from midnight, at any time of day', async ({
  create,
  browser,
}) => {
  const bench = await create()
  writeItem(bench, 'old', 'Old', Date.parse('2027-01-04T12:00:00Z'))
  await bench.serve(undefined, [])
  // The clocks go forward on 28 March, between the first two Thursdays.
  const context = await browser.newContext({ timezoneId: 'Europe/Madrid' })
  const page = await context.newPage()
  await page.clock.setFixedTime('2027-03-25T10:00:00+01:00')
  await bench.openToday(page)
  const old = part(page, 'again').getByRole('region', { name: 'Old work' })
  await expect(old).toBeVisible()
  const at = async (time: string, shows: boolean) => {
    await setClock(page, Date.parse(time))
    await (shows ? expect(old).toBeVisible() : expect(old).toBeHidden())
  }
  await at('2027-03-31T23:30:00+02:00', false)
  // A week of calendar days, and an hour less than seven times 24.
  await at('2027-04-01T00:05:00+02:00', true)
  // Late on the sixth day is not the seventh.
  await at('2027-04-07T23:30:00+02:00', false)
  await at('2027-04-08T00:05:00+02:00', true)
  await context.close()
})

test('what came out stays for the day, and the next day begins at the last look', async ({
  page,
  create,
}) => {
  const bench = await create({ builder: [[write('right')]] })
  const run = await bench.start()
  await bench.waitFor(run, 'waiting')
  await bench.flab('answer', run, 'accept')
  await bench.waitFor(run, 'succeeded')
  await bench.serve(undefined, [])
  // The clock is the test's before the page is there. Set later, it says 1970 for a moment, and a
  // panel that draws then keeps that as the last look.
  const now = Date.now()
  await page.clock.setFixedTime(now)
  await bench.openToday(page)
  await expect(rows(page, 'finished')).toHaveText([/Answer right/])
  await page.reload()
  await expect(rows(page, 'finished')).toHaveText([/Answer right/])
  await setClock(page, now + day)
  await expect(part(page, 'finished').locator('body')).toContainText('Nothing came out since')
  await expect(rows(page, 'finished')).toHaveCount(0)
})

test('you say what you are on, and it stays until you say so', async ({ page, create }) => {
  const bench = await create()
  const first = await add(bench, 'Measure the list of orders')
  await add(bench, 'Read the notes')
  await bench.flab('change', first, '--next', 'Copy the real orders')
  await bench.serve(undefined, [])
  await bench.openToday(page)
  const now = part(page, 'now')
  const could = rows(page, 'now', 'What you could go on with')
  await expect(could).toHaveCount(2)
  // The row goes away with the press that counts.
  await pressToOpen(
    could.filter({ hasText: 'Measure' }),
    now.getByRole('heading', { name: 'Measure the list of orders' }),
  )
  await expect(now.getByRole('heading')).toHaveText('Measure the list of orders')
  await expect(now.locator('body')).toContainText('Next step: Copy the real orders')
  await expect(now.getByRole('button', { name: 'Open it' })).toBeFocused()
  await page.reload()
  await expect(now.getByRole('heading')).toHaveText('Measure the list of orders')
  await now.getByRole('button', { name: 'Not today' }).click()
  await expect(could).toHaveText([/Read the notes/])
  await setClock(page, Date.now() + day)
  await expect(could).toHaveCount(2)
})

test('the draft of the day is yours once you change it', async ({ page, create, context }) => {
  const bench = await create()
  await bench.serve(undefined, [])
  // Only for looking at it below. The tool needs none.
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  const id = await add(bench, 'Round to the nearest cent')
  await bench.flab('close', id)
  await bench.openToday(page)
  const draft = await openDraft(page)
  await expect(draft).toHaveValue(/\*\*Done\*\*\n- Round to the nearest cent$/)
  // As long as nobody wrote in it, it goes on with the day.
  await add(bench, 'Say which address')
  await expect(draft).toHaveValue(/\*\*New\*\*\n- Say which address$/)
  await draft.fill('My own words')
  await add(bench, 'Another one')
  await expect(rows(page, 'now', 'What you could go on with')).toHaveCount(2)
  await expect(draft).toHaveValue('My own words')
  const end = part(page, 'end')
  await end.getByRole('button', { name: 'Copy' }).click()
  await expect(end.getByText('Copied.')).toBeVisible()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe('My own words')
  // It's kept in Flab a moment later.
  await expect
    .poll(async () => {
      await page.reload()
      await expect(draft).toBeVisible()
      return draft.inputValue()
    })
    .toBe('My own words')
  await end.getByRole('button', { name: 'Write it again' }).click()
  await expect(draft).toHaveValue(/- Another one/)
  await end.getByRole('button', { name: 'Bring back what you wrote' }).click()
  await expect(draft).toHaveValue('My own words')
})

test('without a mouse, from the first row to the place where it leads', async ({
  page,
  create,
}) => {
  const bench = await create()
  writeItem(bench, 'w', 'Renew the certificate', Date.now() - 9 * day, { look_again: dayIn(-1) })
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await allLoaded(page)
  // Each part has a name, and so has the frame in it.
  for (const name of Object.values(parts)) {
    await expect(slot(page, name)).toHaveCount(1)
    await expect(page.locator(`iframe[title="${name}"]`)).toHaveCount(1)
  }
  const row = rows(page, 'needs').first()
  for (let n = 0; n < 40; n++) {
    await page.keyboard.press('Tab')
    if (await row.evaluate((button) => button === document.activeElement)) break
  }
  await expect(row).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(heading(page)).toHaveText('Work')
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`${theme}: Today can be read, also on a phone`, async ({ create, browser }) => {
    test.slow()
    const bench = await create({ builder: [[write('right')]] })
    const run = await bench.start()
    await bench.waitFor(run, 'waiting')
    writeDay(
      bench,
      `# Agenda\n09:00-09:15 Standup\n# Tasks\n- [ ] ${'Ask Kim about it '.repeat(9)}\n`,
    )
    writeItem(bench, 'long', 'x'.repeat(200), Date.now() - 9 * day, { look_again: dayIn(-1) })
    writeItem(bench, 'today', 'Call the printer', Date.now() - day, { look_again: dayIn(0) })
    writeItem(bench, 'old', 'Old', Date.now() - 60 * day)
    writeItem(bench, 'kim', 'New icons', Date.now() - day, {
      waiting_for: { type: 'person', name: 'Kim' },
    })
    await bench.serve(undefined, [])
    const phone = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }
    for (const options of [{}, phone]) {
      const page = await browser.newPage(options)
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await bench.openToday(page)
      await allLoaded(page)
      await openDraft(page)
      await expect(rows(page, 'needs')).toHaveCount(2)
      if (options !== phone) await expectReadable(page)
      for (const name of Object.values(parts)) {
        const frame = await frameOf(page, name)
        if (options !== phone) await expectReadable(frame, 1)
        expect(await sticksOut(frame)).toEqual(fits)
        if (options === phone) expect(await lowControls(frame)).toEqual([])
      }
      if (options === phone) {
        expect(await sticksOut(page)).toEqual(fits)
        expect(await lowControls(page)).toEqual([])
        // One below the other, and no part has to scroll inside.
        await expect(page.getByRole('group', { name: 'Panels' })).toHaveCount(0)
        const left = await page
          .locator('iframe')
          .evaluateAll((frames) => frames.map((frame) => frame.getBoundingClientRect().left))
        expect(new Set(left).size).toBe(1)
        const frame = await frameOf(page, parts.needs)
        const hidden = () =>
          frame.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)
        await expect.poll(hidden).toBeLessThanOrEqual(0)
      }
      await page.close()
    }
  })
}

test('your own copy of a part takes its place, and a part can be closed', async ({
  page,
  create,
}) => {
  test.slow()
  const bench = await create()
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await command(page, 'Go to Tools')
  const flab = page.getByRole('region', { name: 'From Flab' })
  await flab.getByRole('button', { name: 'Make your own copy of Waiting', exact: true }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Make the copy' }).click()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await command(page, 'Go to Today')
  await expect(part(page, 'waiting').locator('body')).toContainText('Nothing waits', {
    timeout: 20_000,
  })
  const main = bench.path('flab/tools/waiting/main.ts')
  writeFileSync(main, readFileSync(main, 'utf8').replace('Nothing waits for', 'Nobody waits for'))
  await expect(part(page, 'waiting').locator('body')).toContainText('Nobody waits', {
    timeout: 20_000,
  })
  await page.getByRole('button', { name: 'Close Waiting' }).click()
  await expect(slot(page, parts.waiting)).toHaveCount(0)
  await expect(count(page)).toHaveText('Nothing needs you.')
})
