/**
 * A connection with a shared file and the person's own side: setting it up, seeing where a value
 * comes from, and saving to the file. By keyboard and at the width of a phone, with a fake `gh`.
 */
import { existsSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, resize, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench } from './bench.ts'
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
  await byKeyboard(page, role, name)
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
  await expect(sources(page)).toContainText('It needs your own: Filter, in the words of GitHub.')
  await sources(page).getByRole('link', { name: 'Set up Work' }).scrollIntoViewIfNeeded()
  await picture(page, 'set-it-up-panel')
  await sources(page).getByRole('link', { name: 'Set up Work' }).click()

  // Only what is missing.
  await expect(main(page).getByText('needs this from you')).toBeVisible()
  await expect(main(page).getByRole('textbox')).toHaveCount(1)
  await picture(page, 'set-it-up')
  await fitsAPhone(page)
  await byKeyboard(page, 'textbox', 'Filter, in the words of GitHub')
  await page.keyboard.type('is:open assignee:@me')
  await page.keyboard.press('Enter')

  await expect(dialog(page)).toContainText('Allow “Work”?')
  await press(page, 'button', 'Allow')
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
  // With only the file there is one side, and nothing to say about it.
  await expect(main(page)).not.toContainText('Only here')
  await expect(main(page).getByRole('link', { name: 'Save Work to the file' })).toHaveCount(0)
  await press(page, 'link', 'Change Work')
  await expect(main(page).getByLabel('Title')).toHaveCount(0)
  await main(page)
    .getByRole('textbox', { name: 'Filter, in the words of GitHub' })
    .fill('is:open repo:acme/shop')
  await main(page).getByRole('textbox', { name: 'Others of your team (can be empty)' }).fill('noor')
  await press(page, 'button', 'Save')
  await expect(dialog(page)).toContainText('Only here, from your own file')
  await press(page, 'button', 'Allow')

  await expect(main(page)).toContainText(
    'Only here: Filter, in the words of GitHub, Others of your team. The rest is from the file.',
  )
  await picture(page, 'two-sides-list')
  await fitsAPhone(page)
  await press(page, 'link', 'Change Work')
  await expect(main(page)).toContainText('Only here. In the file it’s “is:open”.')
  await picture(page, 'two-sides')
  await fitsAPhone(page)

  // The team goes back to the file's, and the filter stays theirs.
  const team = main(page).getByRole('textbox', { name: 'Others of your team (can be empty)' })
  await main(page).getByRole('button', { name: 'Back to the file' }).last().focus()
  await page.keyboard.press('Enter')
  await expect(team).toHaveValue('kim')
  await expect(team).toBeFocused()
  await press(page, 'button', 'Save')
  await press(page, 'button', 'Allow')
  await expect(main(page)).toContainText('Only here: Filter, in the words of GitHub. The rest')

  await press(page, 'link', 'Save Work to the file')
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
  await press(page, 'button', 'Show what goes into the file')
  await expect(dialog(page)).toContainText('connections/work.yaml')
  await expect(dialog(page)).toContainText('Change the connection work')
  await expect(dialog(page)).toContainText('is:open repo:acme/shop')
  await picture(page, 'share-it')
  await press(page, 'button', 'Save it')
  await expect(main(page).getByRole('link', { name: 'Change Work' })).toBeVisible()
  await expect(main(page)).not.toContainText('Only here')
  const file = readFileSync(bench.path('flab/connections/work.yaml'), 'utf8')
  expect(file).toContain('repo:acme/shop')
  expect(existsSync(bench.path('home/data/flab/connections/work.yaml'))).toBe(false)

  // Turned off and on again, by keyboard.
  await press(page, 'button', 'Not here: Work')
  await expect(main(page)).toContainText('You don’t use it on this computer.')
  await expect(main(page).getByRole('button', { name: 'Use Work here' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(main(page).getByRole('button', { name: 'Not here: Work' })).toBeFocused()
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
  await main(page).getByRole('link', { name: 'GitHub', exact: true }).click()
  await expect(main(page).getByLabel('Name of its file')).toHaveValue('requests')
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
  await expect(main(page).getByRole('link', { name: 'Change Work' })).toBeVisible()
  await expect(main(page).getByRole('link', { name: 'Set up Work' })).toHaveCount(0)
  await expect(main(page).getByRole('link', { name: 'Save Work to the file' })).toHaveCount(0)

  await main(page).getByRole('link', { name: 'Change Work' }).click()
  await page.route('**/api/connections/work/save', async (route) => {
    await route.fetch()
    await route.abort()
  })
  await main(page).getByRole('textbox', { name: 'With one of these labels' }).fill('bug')
  await main(page).getByRole('button', { name: 'Save' }).click()
  await expect(page.getByText('Flab doesn’t answer').first()).toBeVisible()
  await expect(page.getByText(/\bSaved\b/)).toHaveCount(0)
})
