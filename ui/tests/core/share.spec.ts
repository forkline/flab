/**
 * "Share" on Flab's page: what a person chooses, sees and gets. What goes into the folder and what
 * never does is in `crates/flab/tests/runs/share.rs`. All values are made up.
 */
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { resize, slot } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'

/** In the form of a token, and put together here, so that no search takes this file for a leak. */
const token = ['gh', 'p_', 'a1B2c3D4e5'.repeat(4)].join('')

const panel = (title: string, from = 'flab/work') =>
  `kind: tool\ntitle: ${title}\nquery: { from: ${from} }\nshow: { list: { title: title } }\n`

function mine(bench: Bench, notes = 'About the board.\n') {
  bench.write('flab/tools/board/extension.yaml', panel('Board'))
  bench.write('flab/tools/board/notes.md', notes)
  bench.write('flab/tools/tickets/extension.yaml', panel('Tickets', 'flab/ticket'))
  bench.write(
    'flab/connectors/forge/extension.yaml',
    'kind: connector\ntitle: Forge\nprovides: { flab/ticket: main.ts }\n' +
      'talks-to: [https://api.forge.example]\n',
  )
  bench.write(
    'flab/connectors/forge/main.ts',
    "import type { Connector } from '@forkline/flab-connector'\n" +
      "export default {\n  async *'flab/ticket'() {},\n} satisfies Connector\n",
  )
  bench.write(
    'flab/workspaces/mine.yaml',
    'title: Mine\nlayout:\n  columns:\n    - panels:\n        - { id: board, tool: local/board }\n',
  )
  bench.commit('flab')
}

const private_ = `The board.\nAsk someone@example.com about it.\nIt was in /home/ada/work/ once.\nIt used ${token} then.\n`

async function open(page: Page, bench: Bench, where = 'tools') {
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await page.goto(new URL(`/#${where}`, page.url()).href)
}

const show = (page: Page) => page.getByRole('button', { name: 'Show what would be public' }).click()
const make = (page: Page) => page.getByRole('button', { name: 'Make the folder' })
const result = (page: Page) => page.getByRole('region', { name: 'What would be public' })
const place = (page: Page, name: string) => page.getByRole('listitem', { name })
const tickAll = async (page: Page) => {
  await expect(result(page)).toBeVisible()
  for (const box of await page.getByRole('checkbox', { name: /^I looked at it/ }).all())
    await box.check()
}

/** Pictures are only taken when somebody asks for them, into this folder. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const width of [1440, 390]) {
    // Tall, because the page scrolls inside itself.
    await resize(page, { width, height: width > 1000 ? 2200 : 3000 })
    await page.screenshot({ path: join(folder, `${name}-${width}.png`), fullPage: true })
  }
  await resize(page, { width: 1360, height: 820 })
}

test('every place is looked at before the folder is made, and nothing is sent', async ({
  page,
  create,
  context,
}) => {
  const bench = await create()
  mine(bench, private_)
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await open(page, bench)
  await page.getByRole('link', { name: 'Share Board' }).click()
  await expect(page.getByRole('checkbox', { name: /Board/ })).toBeChecked()

  // Who it is by is said, with the fields to change it, and no licence is chosen.
  await expect(page.getByText('become public')).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'E-mail' })).toHaveValue('someone@example.com')
  for (const radio of await page.getByRole('radio').all()) await expect(radio).not.toBeChecked()
  await expect(page.getByText('Without a licence, others may look')).toBeVisible()
  await page.getByRole('textbox', { name: 'E-mail' }).fill('public@example.com')
  await show(page)

  const asked = result(page)
  await expect(asked).toContainText("Flab's search can't find everything")
  await expect(asked.getByRole('heading', { level: 3 })).toBeFocused()
  const text = await asked.innerText()
  expect(text.indexOf('Places to look at')).toBeLessThan(
    text.indexOf('Every file that will be public'),
  )
  // A line with several private things is one place, which names them all.
  const two = place(page, 'tools/board/notes.md, line 2')
  await expect(two).toHaveCount(1)
  await expect(two).toContainText('your e-mail address in Git')
  await expect(two).toContainText('your name in Git')
  await expect(two.getByRole('checkbox')).toHaveCount(1)
  await expect(asked.getByRole('checkbox')).toHaveCount(3)
  await expect(asked).toContainText('3 places are still to look at.')
  const home = place(page, 'tools/board/notes.md, line 3')
  await expect(home).toContainText('home folder')
  // The line with what is around it, and the value only after a press.
  await expect(home).toContainText('once.')
  await expect(home).toContainText('The board.')
  await expect(home).not.toContainText('ada')
  const secret = place(page, 'tools/board/notes.md, line 4')
  await expect(secret).toContainText('GitHub token')
  await expect(page.locator('.places')).not.toContainText(token.slice(4))
  await secret.getByRole('button', { name: 'Show what is hidden' }).click()
  await expect(secret.locator('mark')).toContainText([token])
  await secret.getByRole('button', { name: 'Hide it again' }).click()

  for (const box of await asked.getByRole('checkbox').all()) await expect(box).not.toBeChecked()
  await expect(make(page)).toHaveAttribute('aria-disabled', 'true')
  await make(page).click({ force: true })
  expect(bench.exists(bench.path('board-shared'))).toBe(false)
  await picture(page, 'places')

  await asked.getByText('tools/board/extension.yaml').click()
  await expect(asked.locator('pre').filter({ hasText: 'title: Board' })).toBeVisible()

  await tickAll(page)
  await expect(make(page)).toHaveAttribute('aria-disabled', 'false')
  await make(page).click()
  const done = page.getByRole('region', { name: /Nothing was sent/ })
  await expect(done).toBeVisible()
  await expect(done.getByRole('heading', { level: 3 })).toBeFocused()
  await expect(done).toContainText('git push -u origin main')
  await expect(done).toContainText('flab add <address of your repository>')
  await done.getByRole('button', { name: 'Copy the folder' }).click()
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(bench.path('board-shared'))
  expect(bench.git('board-shared', 'log', '--format=%ae')).toBe('public@example.com')
  expect(bench.git('board-shared', 'remote')).toBe('')
  await picture(page, 'end')
  await resize(page, { width: 320, height: 640 })
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
})

test('what belongs together is suggested, and leaving it out says what is missing', async ({
  page,
  create,
}) => {
  const bench = await create()
  mine(bench)
  await open(page, bench)

  // Only next to what is yours: not next to Flab's.
  await expect(slot(page, 'From Flab').getByRole('link', { name: /^Share/ })).toHaveCount(0)
  await page.getByRole('link', { name: 'Share Forge' }).click()
  await expect(page.getByRole('checkbox', { name: /Forge/ })).toBeChecked()
  await expect(page.getByRole('checkbox', { name: /Tickets/ })).not.toBeVisible()

  await page.goto(new URL('/#mine', page.url()).href)
  await page.getByRole('link', { name: 'Share Mine' }).click()
  const board = page.getByRole('checkbox', { name: /Board/ })
  await expect(page.getByRole('checkbox', { name: /Mine/ })).toBeChecked()
  await expect(board).toBeChecked()
  await board.uncheck()
  await expect(page.getByText('its panel in this workspace stays empty')).toBeVisible()
  await board.check()

  await page.goto(new URL('/#tools/share/tools/tickets', page.url()).href)
  await expect(page.getByRole('checkbox', { name: /Forge/ })).toBeChecked()
  await page.getByRole('checkbox', { name: /Forge/ }).uncheck()
  await expect(page.getByText('sees no flab/ticket from it')).toBeVisible()
  // Without a place that looks private, nothing is in the way.
  await show(page)
  await expect(result(page)).toContainText('Flab found no place that looks private.')
  await expect(result(page)).toContainText('No licence is chosen.')
  await page.getByRole('radio', { name: 'MIT' }).check()
  await expect(result(page)).not.toContainText('No licence is chosen.')
  await expect(make(page)).toHaveAttribute('aria-disabled', 'false')
})

test('a file that changes while the page is open is asked about again', async ({
  page,
  create,
}) => {
  const bench = await create()
  mine(bench, private_)
  await open(page, bench, 'tools/share/tools/board')
  await show(page)
  await tickAll(page)
  bench.write('flab/tools/board/notes.md', `${private_}And one line more.\n`)
  await make(page).click()
  await expect(result(page).getByRole('alert')).toContainText('tools/board/notes.md changed.')
  expect(bench.exists(bench.path('board-shared'))).toBe(false)
  for (const box of await page.getByRole('checkbox', { name: /^I looked at it/ }).all())
    await expect(box).not.toBeChecked()
  await expect(make(page)).toHaveAttribute('aria-disabled', 'true')
  await tickAll(page)
  await make(page).click()
  await expect(page.getByRole('region', { name: /Nothing was sent/ })).toBeVisible()
})

test('by keyboard alone, on a narrow screen and in both themes', async ({ page, create }) => {
  const bench = await create()
  mine(bench, private_)
  await open(page, bench, 'tools/share/tools/board')
  const reach = async (name: string | RegExp, role: 'button' | 'checkbox' = 'button') => {
    const target = page.getByRole(role, { name }).first()
    for (let at = 0; at < 60; at++) {
      if (await target.evaluate((element) => element === document.activeElement)) return
      await page.keyboard.press('Tab')
    }
    await expect(target).toBeFocused()
  }
  await expect(page.getByRole('checkbox', { name: /Board/ })).toBeChecked()
  await reach('Show what would be public')
  await page.keyboard.press('Enter')
  await expect(result(page).getByRole('heading', { level: 3 })).toBeFocused()
  const boxes = await page.getByRole('checkbox', { name: /^I looked at it/ }).count()
  for (let at = 0; at < boxes; at++) {
    const box = page.getByRole('checkbox', { name: /^I looked at it/ }).nth(at)
    for (let tab = 0; tab < 10; tab++) {
      if (await box.evaluate((element) => element === document.activeElement)) break
      await page.keyboard.press('Tab')
    }
    await page.keyboard.press('Space')
    await expect(box).toBeChecked()
  }
  for (const theme of ['paper', 'night']) {
    await page.evaluate((theme) => localStorage.setItem('theme', theme), theme)
    await page.reload()
    await page.getByRole('radio', { name: 'Another one' }).check()
    await show(page)
    await expect(result(page)).toBeVisible()
    // The text fields look like those of Flab's other forms, not like the browser's.
    for (const field of await page.getByRole('textbox').all()) {
      await expect(field).toHaveCSS('padding', '9px 12px')
      await expect(field).toHaveCSS('border-top-width', '1px')
      await expect(field).not.toHaveCSS('border-top-left-radius', '0px')
      await expect(field).toHaveCSS('font-weight', '400')
    }
    await expect(page.getByRole('textbox')).toHaveCount(5)
    const folder = page.getByRole('textbox', { name: /The folder to make/ })
    await expect(folder).toHaveCSS('font-family', /mono|code/i)
    await expectReadable(page)
    await picture(page, `fields-${theme}`)
    await resize(page, { width: 390, height: 844 })
    expect(await sticksOut(page)).toEqual(fits)
    await resize(page, { width: 1360, height: 820 })
  }
  await resize(page, { width: 320, height: 640 })
  expect(await sticksOut(page)).toEqual(fits)
  expect(await lowControls(page)).toEqual([])
  await tickAll(page)
  await reach('Make the folder')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('region', { name: /Nothing was sent/ })).toBeVisible()
})
