/**
 * A connection with a shared file and the person's own side: setting it up, seeing where a value
 * comes from, and saving to the file. By keyboard and at the width of a phone, with a fake `gh`.
 */
import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, counts, resize, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
import { saysWhatItMayDo } from './forms.ts'
import { addTickets, filters, setTickets, sources, ticket } from './tickets.ts'

const main = (page: Page) => page.getByRole('main')
const dialog = (page: Page) => page.getByRole('dialog')
const phone = { width: 390, height: 844 }
const desk = { width: 1360, height: 820 }

/** Pictures are only taken when somebody asks for them, into this folder. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const [size, viewport] of [
    ['desktop', desk],
    ['phone', phone],
  ] as const) {
    await page.setViewportSize(viewport)
    await page.screenshot({ path: join(folder, `${name}-${size}.png`), fullPage: true })
  }
  await page.setViewportSize(desk)
}

async function fitsAPhone(page: Page) {
  await resize(page, phone)
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page.mainFrame())).toEqual([])
  await page.setViewportSize(desk)
}

/** Presses Tab until this has the keyboard, and then the key. */
async function byKeyboard(
  page: Page,
  role: 'button' | 'link' | 'textbox' | 'checkbox',
  name: string,
) {
  const wanted = page.getByRole(role, { name, exact: true }).filter({ visible: true })
  await expect(wanted).toBeVisible()
  for (let at = 0; at < 60; at++) {
    if (await wanted.evaluate((element) => element === document.activeElement)) return wanted
    await page.keyboard.press('Tab')
  }
  throw new Error(`Tab doesn't reach ${name}`)
}

const press = async (page: Page, role: 'button' | 'link' | 'checkbox', name: string) => {
  await counts(await byKeyboard(page, role, name))
  await page.keyboard.press(role === 'checkbox' ? 'Space' : 'Enter')
}

async function shared(bench: Bench, settings: string) {
  addTickets(bench)
  bench.write('flab/connections/work.yaml', `uses: github\ntitle: Work\nsettings: ${settings}\n`)
  bench.commit('flab')
  setTickets(bench, [ticket(1)])
}

test('a colleague sets up what is missing, and nothing changes for the others', async ({
  page,
  create,
}) => {
  const bench = await create()
  await shared(bench, '{ team: "kim, noor" }')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Tickets')
  await expect(sources(page)).toContainText('It needs your own: Search, as on GitHub.')
  await sources(page).getByRole('link', { name: 'Set up Work' }).scrollIntoViewIfNeeded()
  await picture(page, 'set-it-up-panel')
  await sources(page).getByRole('link', { name: 'Set up Work' }).click()

  // Only what is missing.
  await expect(main(page).getByRole('heading', { name: 'Set up Work' })).toBeVisible()
  await expect(main(page).getByRole('textbox')).toHaveCount(1)
  await picture(page, 'set-it-up')
  await fitsAPhone(page)
  await byKeyboard(page, 'textbox', 'Search, as on GitHub')
  await page.keyboard.type('is:open assignee:@me')
  await saysWhatItMayDo(page)
  await page.keyboard.press('Enter')

  await expect(page.getByText('Saved the connection “Work”.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)
  await command(page, 'Go to Runs')
  await expect(tool(page, 'Tickets').getByText('#1 Ticket 1')).toBeVisible()
  expect(filters(bench)).toEqual(['is:issue is:open assignee:@me'])
  expect(bench.git('flab', 'status', '--porcelain')).toBe('')
  const mine = bench.path('home/data/flab/connections/work.yaml')
  expect(statSync(mine).mode & 0o777).toBe(0o600)
})

test('each value says where it is from, can go back, and can be saved to the file', async ({
  page,
  create,
}) => {
  const bench = await create()
  await shared(bench, '{ filter: "is:open", team: "kim" }')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Connections')
  const row = main(page).getByRole('listitem', { name: 'Work', exact: true })
  const more = async () => {
    const summary = row.getByText('More', { exact: true })
    if ((await row.locator('.line').getAttribute('aria-expanded')) === 'false')
      await row.locator('.line').click()
    await summary.click()
  }
  // With only the file there is one side, and nothing to say about it.
  await expect(row).toContainText('Shared')
  await more()
  await expect(row).not.toContainText('Only here')
  await expect(row.getByRole('link', { name: /^Share/ })).toHaveCount(0)
  await press(page, 'link', 'Change Work')
  await main(page)
    .getByRole('textbox', { name: 'Search, as on GitHub' })
    .fill('is:open repo:acme/shop')
  await main(page).getByText('More options').click()
  // Its name is the file's.
  await expect(main(page).getByRole('textbox', { name: 'Name', exact: true })).toHaveCount(0)
  await main(page).getByRole('textbox', { name: 'Others in my team' }).fill('noor')
  await saysWhatItMayDo(page)
  await press(page, 'button', 'Save')
  await expect(page.getByText('Saved the connection “Work”.')).toBeVisible()
  await expect(dialog(page)).toHaveCount(0)

  await more()
  await expect(row.locator('dl')).toContainText('Search, as on GitHub, Others in my team')
  await picture(page, 'two-sides-list')
  await fitsAPhone(page)
  await press(page, 'link', 'Change Work')
  await expect(main(page)).toContainText('Only here. Shared: “is:open”.')
  await main(page).getByText('More options').click()
  await picture(page, 'two-sides')
  await fitsAPhone(page)

  // The team goes back to the file's, and the filter stays theirs.
  const team = main(page).getByRole('textbox', { name: 'Others in my team' })
  await main(page).getByRole('button', { name: 'Use the shared one: Others in my team' }).focus()
  await page.keyboard.press('Enter')
  await expect(team).toHaveValue('kim')
  await expect(team).toBeFocused()
  await saysWhatItMayDo(page)
  await press(page, 'button', 'Save')
  await expect(row).toBeVisible()
  await more()
  await expect(row.locator('dl')).toContainText('Search, as on GitHub')
  await expect(row.locator('dl')).not.toContainText('Others in my team')

  await press(page, 'link', 'Share with your team: Work')
  const tick = main(page).getByRole('checkbox')
  // In one that the file has already, no tick is there at the beginning.
  await expect(tick).not.toBeChecked()
  await byKeyboard(
    page,
    'checkbox',
    await tick.evaluate(
      (one) =>
        (one as HTMLInputElement).labels?.[0]?.textContent?.replace(/\s+/g, ' ').trim() ?? '',
    ),
  )
  await page.keyboard.press('Space')
  await expect(tick).toBeChecked()
  await picture(page, 'share-it-ticks')
  await fitsAPhone(page)
  await press(page, 'button', 'Review')
  await expect(dialog(page)).toContainText('connections/work.yaml')
  await expect(dialog(page)).toContainText('Change the connection work')
  await expect(dialog(page)).toContainText('is:open repo:acme/shop')
  await picture(page, 'share-it')
  await press(page, 'button', 'Share it')
  await expect(row).toContainText('Shared')
  await more()
  await expect(row).not.toContainText('Only here')
  const file = readFileSync(bench.path('flab/connections/work.yaml'), 'utf8')
  expect(file).toContain('repo:acme/shop')
  expect(existsSync(bench.path('home/data/flab/connections/work.yaml'))).toBe(false)

  // Turned off and on again, by keyboard.
  await press(page, 'button', 'Not here: Work')
  await expect(main(page)).toContainText('You don’t use it on this computer.')
  await expect(row.locator('.line')).toBeFocused()
  await press(page, 'button', 'Use Work here')
  await expect(row.locator('.line')).toBeFocused()
  await expect(row).not.toContainText('You don’t use it')
})

test('a panel that asks a connection that is not there says so', async ({ page, create }) => {
  const bench = await create()
  await shared(bench, '{ filter: "is:open" }')
  bench.write(
    'flab/tools/asked/extension.yaml',
    'kind: tool\ntitle: Asked\nquery: { from: flab/ticket, where: { connection: requests } }\nshow: list\n',
  )
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Asked')
  const below = sources(page, 'Asked')
  await expect(below).toContainText('This asks the connection requests, and there is none.')
  await picture(page, 'set-it-up-missing')
  await below.getByRole('link', { name: 'Set it up' }).click()
  await expect(main(page)).toContainText('There is no connection requests yet.')
  await main(page).getByRole('link', { name: 'GitHub' }).click()
  await main(page).getByText('More options').click()
  await expect(main(page).getByLabel('File name')).toHaveValue('requests')
})

test('what can be left empty is not set up, and a lost reply is not called saved', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write(
    'flab/connections/work.yaml',
    'uses: forgejo\ntitle: Work\nsettings: { server: "http://127.0.0.1:9", from: acme/shop }\n',
  )
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Connections')
  const row = main(page).getByRole('listitem', { name: 'Work', exact: true })
  await expect(row).toBeVisible()
  // An answer that comes late says so in the line, and opens nothing by itself.
  await expect(row).toContainText('Doesn’t answer')
  await expect(row.getByRole('button', { name: /^Work/ })).toHaveAttribute('aria-expanded', 'false')
  await row.locator('.line').click()
  await expect(main(page).getByRole('link', { name: 'Change Work' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Set up Work' })).toHaveCount(0)
  await expect(main(page).getByRole('link', { name: /^Share/ })).toHaveCount(0)

  await main(page).getByRole('link', { name: 'Change Work' }).click()
  await page.route('**/api/connections/work/save', async (route) => {
    await route.fetch()
    await route.abort()
  })
  await main(page).getByText('More options').click()
  await main(page).getByRole('textbox', { name: 'With one of these labels' }).fill('bug')
  await saysWhatItMayDo(page)
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Flab doesn’t answer').first()).toBeVisible()
  await expect(page.getByText(/\bSaved\b/)).toHaveCount(0)
})
