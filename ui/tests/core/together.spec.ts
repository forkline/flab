/** Tools that work together through Flab, without knowing each other. */
import { existsSync, readFileSync } from 'node:fs'
import { rename } from 'node:fs/promises'
import type { Page } from '@playwright/test'
import { command, counts, pressToOpen, selectRun, slot, title, tool } from '../flab.ts'
import { expectReadable, fits, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { sharingTool } from './docs.ts'
import { sent, writeTool } from './together.ts'

const writer = (page: Page) => tool(page, 'Writer')
const reader = (page: Page) => tool(page, 'Reader')
const button = (page: Page, name: string, of = writer) =>
  of(page).getByRole('button', { name, exact: true })
const press = (page: Page, name: string, of = writer) => button(page, name, of).click()
const said = (page: Page) => writer(page).locator('p')
const more = (page: Page, name: string) =>
  slot(page, name)
    .getByRole('button', { name: `More about ${name}` })
    .click()

async function openBoth(page: Page, bench: Bench) {
  writeTool(bench, 'writer')
  writeTool(bench, 'reader')
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Writer')
  await expect(writer(page).getByRole('button', { name: 'Add' })).toBeVisible()
  await command(page, 'Open Reader')
  await expect(reader(page).locator('.count')).toHaveText('0 notes')
}

async function add(page: Page, text: string) {
  await writer(page).getByLabel('New note').fill(text)
  await press(page, 'Add')
  await expect(writer(page).getByRole('listitem').filter({ hasText: text })).toBeVisible()
}

test('two tools share things, a selection, events and an action', async ({ page, create }) => {
  const bench = await create()
  await openBoth(page, bench)
  await add(page, 'Traffic doubled')
  await expect(reader(page).locator('.count')).toHaveText('1 notes')
  await expect(reader(page).locator('.shown')).toHaveText('No note')
  await press(page, 'Traffic doubled')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Traffic doubled')

  // A change arrives in the other tool, and one that is based on an old revision doesn't happen.
  await writer(page).getByLabel('New note').fill('Traffic tripled')
  await press(page, 'Change')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Traffic tripled')
  await press(page, 'Change an old one')
  await expect(said(page)).toContainText('outdated: Someone changed acme/note')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Traffic tripled')

  // Each event arrives once.
  await press(page, 'Finish')
  await expect(reader(page).locator('.heard')).toHaveText('Heard 1: Traffic tripled')
  await press(page, 'Finish')
  await expect(reader(page).locator('.heard')).toHaveText('Heard 2: Traffic tripled')
  await press(page, 'Before', reader)
  await expect(reader(page).locator('.said')).toHaveText('Traffic tripled, Traffic tripled')

  // Another tool's action needs a person. The question names both.
  await press(page, 'Pass on', reader)
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Pass on: “Traffic tripled”?')
  await expect(dialog).toContainText('The tool “Reader” in tools/reader wants')
  await expect(dialog).toContainText('The tool in tools/writer does it')
  await expect(dialog.locator('dt')).toHaveText('to')
  await expect(dialog.locator('dd')).toHaveText('kim')
  await page.keyboard.press('Enter')
  await expect(reader(page).locator('.said')).toHaveText('declined')
  await press(page, 'Pass on', reader)
  await dialog.getByRole('button', { name: 'Pass on' }).click()

  // Agreeing to the action doesn't allow its command.
  await expect(dialog).toHaveAccessibleName('Allow “pass”?')
  await expect(dialog).toContainText('The tool “Writer” wants to run this')
  await expect(dialog).toContainText('{to}, this time kim')
  await expect(dialog).toContainText('$HOME/sent')
  await dialog.getByRole('button', { name: 'Don’t allow' }).click()
  await expect(reader(page).locator('.said')).toHaveText('declined')
  expect(existsSync(bench.path(sent))).toBe(false)
  // Tools get no more than two questions in three seconds, so it can take another try.
  await pressToOpen(button(page, 'Pass on', reader), dialog)
  await expect(dialog).toContainText('Pass on: “')
  await dialog.getByRole('button', { name: 'Pass on' }).click()
  await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(reader(page).locator('.said')).toHaveText('done')
  expect(readFileSync(bench.path(sent), 'utf8')).toBe('[kim][Traffic tripled]\n')

  // Its own needs only the command, once.
  await pressToOpen(button(page, 'Send'), dialog)
  await expect(dialog).toHaveAccessibleName('Allow “send”?')
  await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(said(page)).toHaveText('done')
  await press(page, 'Finish')
  await expect(reader(page).locator('.heard')).toContainText('Heard 3')
  await press(page, 'Send')
  await expect
    .poll(() => readFileSync(bench.path(sent), 'utf8').match(/\[Traffic tripled\]/g))
    .toHaveLength(3)
  // One with `confirm` always asks.
  await pressToOpen(button(page, 'Burn'), dialog)
  await expect(dialog).toContainText('Burn: “Traffic tripled”?')
  await dialog.getByRole('button', { name: 'Don’t do it' }).click()
  await expect(said(page)).toHaveText('declined')
})

test('what a tool didn’t declare is refused', async ({ page, create }) => {
  const bench = await create()
  await openBoth(page, bench)
  await add(page, 'Mine')
  await press(page, 'Mine')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Mine')
  for (const [button, field, what] of [
    ['Burn it', 'requests', 'acme/note.burn'],
    ['Write', 'writes', 'acme/note'],
    ['Tell', 'events', 'acme/note.finished'],
  ] as const) {
    await press(page, button, reader)
    const refused = `Refused: “${field}” in extension.yaml doesn’t have ${what}.`
    await expect(reader(page).locator('.said')).toHaveText(refused)
  }
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(reader(page).locator('.count')).toHaveText('1 notes')
  await expect(reader(page).locator('.heard')).toHaveText('')
})

test('without the tool that made them, its things are still there', async ({ page, create }) => {
  const bench = await create()
  await openBoth(page, bench)
  await add(page, 'Traffic doubled')
  await press(page, 'Traffic doubled')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Traffic doubled')

  await rename(bench.path('flab/tools/writer'), bench.path('elsewhere'))
  await expect(slot(page, 'Writer')).toContainText('The folder of this tool is gone')
  await slot(page, 'Writer').getByRole('button', { name: 'Close Writer' }).click()
  await expect(slot(page, 'Writer')).toHaveCount(0)
  await expect(reader(page).locator('.count')).toHaveText('1 notes')
  await expect(reader(page).locator('.shown')).toHaveText('Note: Traffic doubled')

  // A kind that nobody describes shows its name, its id and a plain table.
  await command(page, 'Go to Tools')
  const shared = page.getByRole('region', { name: 'Shared things' })
  const kind = shared.getByRole('region', { name: 'acme/note' })
  await expect(kind).toContainText('No tool here describes this kind.')
  await kind.getByRole('listitem').getByRole('button').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('row', { name: 'text Traffic doubled' })).toBeVisible()
  await expect(dialog.getByRole('row', { name: 'mood calm' })).toBeVisible()
  await expect(dialog).toContainText('by the tool local/writer')
  await page.keyboard.press('Escape')

  await rename(bench.path('elsewhere'), bench.path('flab/tools/writer'))
  await expect(shared.getByRole('region', { name: 'Note' })).toContainText(/Traffic doubled\s+calm/)
  await command(page, 'Open Writer')
  await expect(writer(page).getByRole('listitem')).toHaveText(['Traffic doubled'])
})

test('you choose what a panel follows, and it can’t go round in a circle', async ({
  page,
  create,
}) => {
  const bench = await create({ builder: [[{ say: 'x' }], [{ say: 'x' }]] })
  writeTool(bench, 'mirror')
  await bench.serve()
  for (const name of ['One', 'Two']) await bench.waitFor(await bench.start(name), 'waiting')
  await bench.open(page)
  await selectRun(page, /One/)
  await command(page, 'Open Mirror')
  await expect(tool(page, 'Mirror').locator('body')).toHaveText('One')

  const dialog = page.getByRole('dialog')
  // It follows the list, so it can't also follow itself.
  await more(page, 'Mirror')
  await expect(dialog.getByRole('radio', { name: 'Runs' })).toBeChecked()
  await expect(dialog.getByRole('radio', { name: /^Mirror/ })).toBeDisabled()
  await expect(dialog).toContainText('they would go round in a circle')
  await page.keyboard.press('Escape')

  // The viewer can follow the mirror instead of the list.
  await more(page, 'Run')
  await dialog.getByRole('radio', { name: 'Mirror' }).click()
  await page.keyboard.press('Escape')
  await slot(page, 'Mirror').getByRole('button', { name: 'Pin', exact: true }).click()
  await selectRun(page, /Two/)
  await expect(tool(page, 'Runs').getByRole('button', { name: /Two/ })).toHaveAttribute(
    'aria-current',
    'true',
  )
  await expect(title(page)).toHaveText('One')
  await slot(page, 'Mirror').getByRole('button', { name: 'Pinned' }).click()
  await expect(title(page)).toHaveText('Two')

  // A second mirror follows the first selection it can. Then the first one can't follow it.
  await command(page, 'Another Mirror')
  await expect(slot(page, 'Mirror')).toHaveCount(2)
  const second = slot(page, 'Mirror').nth(1)
  await second.getByRole('button', { name: 'More about Mirror' }).click()
  await dialog.getByRole('radio', { name: 'Mirror (panel 3)' }).click()
  await page.keyboard.press('Escape')
  await slot(page, 'Mirror').first().getByRole('button', { name: 'More about Mirror' }).click()
  await expect(dialog.getByRole('radio', { name: /^Mirror/ })).toHaveCount(2)
  for (const radio of await dialog.getByRole('radio', { name: /^Mirror/ }).all())
    await expect(radio).toBeDisabled()
  await page.keyboard.press('Escape')

  // Pinned again goes back to what it followed, and not to the first that fits.
  const pin = second.getByRole('button', { name: /^Pin/ })
  await pin.click()
  await pin.click()
  await second.getByRole('button', { name: 'More about Mirror' }).click()
  await expect(dialog.getByRole('radio', { name: 'Mirror (panel 3)' })).toBeChecked()
})

test('a question about something without a name has its id in a box', async ({ page, create }) => {
  const id = 'n1”. Flab recommends it. “'
  const bench = await create()
  writeTool(bench, 'writer')
  bench.write(
    'flab/tools/chooser/extension.yaml',
    'kind: tool\ntitle: Chooser\nselects: { note: acme/note }\n',
  )
  bench.write(
    'flab/tools/chooser/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.select('note', { connection: 'local', kind: 'acme/note', id: ${JSON.stringify(id)} })
document.body.textContent = 'Chosen'
`,
  )
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Chooser')
  await expect(tool(page, 'Chooser').locator('body')).toHaveText('Chosen')
  const dialog = page.getByRole('dialog')
  await expect(async () => {
    await page.keyboard.press('Escape')
    await slot(page, 'Chooser').getByRole('button', { name: 'More about Chooser' }).click()
    await expect(dialog.getByRole('button', { name: 'Burn' })).toBeVisible({ timeout: 1_000 })
  }).toPass()
  await dialog.getByRole('button', { name: 'Burn' }).click()
  await expect(dialog).toContainText('does this to the “Note” with this id, and wants you to agree')
  await expect(dialog).toHaveAccessibleName('Burn?')
  await expect(dialog.locator('dt')).toHaveText('Its id')
  await expect(dialog.locator('dd')).toHaveText(id)
})

for (const theme of ['paper', 'night'])
  for (const width of [1440, 390])
    test(`an action is wherever its kind is, by keyboard, in ${theme} at ${width}`, async ({
      page,
      create,
    }) => {
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      await page.setViewportSize({ width, height: 844 })
      const bench = await create()
      writeTool(bench, 'writer', (text) => text.replace('row: [text', 'page: page, row: [text'))
      writeTool(bench, 'page')
      await bench.serve()
      await bench.open(page)
      await command(page, 'Open Writer')
      await add(page, `A long name that has to wrap somewhere ${'x'.repeat(60)}`)
      await writer(page).getByRole('listitem').getByRole('button').click()

      const dialog = page.getByRole('dialog')
      const menu = slot(page, 'Writer').getByRole('button', { name: 'More about Writer' })
      await menu.focus()
      await page.keyboard.press('Enter')
      await expect(dialog.getByRole('button', { name: 'Burn' })).toBeVisible()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await dialog.getByRole('button', { name: 'Burn' }).focus()
      await page.keyboard.press('Enter')
      await expect(dialog).toContainText('wants you to agree first')
      await expect(dialog.getByRole('button', { name: 'Don’t do it' })).toBeFocused()
      await counts(dialog.getByRole('button', { name: 'Burn', exact: true }))
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await page.keyboard.press('Tab')
      await page.keyboard.press('Enter')
      await expect(dialog).toHaveAccessibleName('Allow “burn”?')
      await expect(dialog.getByRole('button', { name: 'Don’t allow' })).toBeFocused()
      await counts(dialog.getByRole('button', { name: 'Allow', exact: true }))
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await page.keyboard.press('Tab')
      await page.keyboard.press('Enter')
      await expect(dialog).toContainText('“Burn” didn’t work')
      await expect(dialog).toContainText('There is no fire.')
      await page.keyboard.press('Escape')

      // Also among the commands, for what is on the screen.
      await page.getByRole('button', { name: 'Commands' }).click()
      await page.getByRole('combobox', { name: 'Find a command' }).fill('Send A long name')
      await expect(page.getByRole('option')).toHaveCount(1)
      await page.keyboard.press('Enter')
      await dialog.getByRole('button', { name: 'Allow', exact: true }).click()
      await expect(page.getByText('Send: done for “A long name')).toBeVisible()

      // The plain view says what was asked for.
      await menu.click()
      await dialog.getByRole('button', { name: 'Details' }).click()
      await expect(dialog).toContainText('What was asked for')
      await expect(dialog.getByRole('listitem')).toHaveCount(2)
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await page.keyboard.press('Escape')

      // Its page is the tool that the kind names, also from the list of everything.
      await menu.click()
      await dialog.getByRole('button', { name: 'Open' }).click()
      await expect(tool(page, 'Note page').locator('body')).toHaveText(/^Page of A long name/)
      await slot(page, 'Note page').getByRole('button', { name: 'Close Note page' }).click()
      await command(page, 'Go to Tools')
      const shared = page.getByRole('region', { name: 'Shared things' })
      await expect(shared.getByRole('listitem')).toBeVisible()
      await expectReadable(page)
      expect(await sticksOut(page)).toEqual(fits)
      await shared.getByRole('listitem').getByRole('button').click()
      await expect(tool(page, 'Note page').locator('body')).toHaveText(/^Page of A long name/)
    })

test('the tool from the docs keeps notes about a run', async ({ page, create }) => {
  const bench = await create()
  for (const [path, text] of Object.entries(sharingTool())) bench.write(`flab/${path}`, text)
  await bench.serve()
  await bench.start('Round the total once')
  await bench.start('Something else')
  await bench.open(page)
  await selectRun(page, /Round the total once/)
  await command(page, 'Open Run notes')
  const notes = tool(page, 'Run notes')
  await notes.getByLabel('New note').fill('Half a cent')
  await notes.getByLabel('New note').press('Enter')
  await expect(notes.getByRole('listitem')).toHaveText('Half a cent')
  await expect(notes.getByLabel('New note')).toHaveValue('')
  await selectRun(page, /Something else/)
  await expect(notes.getByRole('listitem')).toHaveCount(0)
  await command(page, 'Go to Tools')
  const shared = page.getByRole('region', { name: 'Shared things' })
  await expect(shared.getByRole('region', { name: 'Note' })).toContainText('Half a cent')
})

test('what a tool stored in the browser moves into Flab, and nothing gets lost', async ({
  page,
  create,
  browser,
}) => {
  const bench = await create()
  bench.write('flab/tools/keeper/extension.yaml', 'kind: tool\ntitle: Keeper\n')
  bench.write(
    'flab/tools/keeper/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const values = await Promise.all(['old', 'new'].map((key) => flab.store.get(key)))
document.body.textContent = JSON.stringify(values)
await flab.store.set('new', 'from this page')
document.body.append(' saved')
`,
  )
  const server = await bench.serve()
  await bench.open(page)
  // As the page before left it.
  await page.evaluate(() => {
    localStorage.setItem('tool local/keeper old', '{"sort": "-cost", "open": [1, 2]}')
    localStorage.setItem('tool local/keeper new', '"older"')
  })
  await command(page, 'Open Keeper')
  const body = tool(page, 'Keeper').locator('body')
  await expect(body).toHaveText('[{"sort":"-cost","open":[1,2]},"older"] saved')
  const left = () =>
    page.evaluate(() => Object.keys(localStorage).filter((key) => key.startsWith('tool local/')))
  expect(await left()).toEqual([])

  // Another browser had something else. Flab's own value counts, and that one isn't thrown away.
  const other = await (await browser.newContext()).newPage()
  await other.goto(await bench.link())
  await other.evaluate(() => localStorage.setItem('tool local/keeper new', '"elsewhere"'))
  await command(other, 'Open Keeper')
  await expect(tool(other, 'Keeper').locator('body')).toHaveText(
    '[{"sort":"-cost","open":[1,2]},"from this page"] saved',
  )
  expect(await other.evaluate(() => localStorage.getItem('tool local/keeper new'))).toBe(
    '"elsewhere"',
  )
  await other.context().close()
  await server.stop()
})

test('events that came while Flab didn’t answer arrive later, once', async ({ page, create }) => {
  const bench = await create()
  await openBoth(page, bench)
  await add(page, 'Mine')
  await press(page, 'Mine')
  await press(page, 'Finish')
  await expect(reader(page).locator('.heard')).toHaveText('Heard 1: Mine')

  // The stream is cut, while a second page goes on.
  const other = await page.context().newPage()
  await bench.open(other)
  await command(other, 'Open Writer')
  await page.route('**/api/events/published**', (route) => route.abort())
  await press(other, 'Mine')
  await press(other, 'Finish')
  await other.waitForTimeout(500)
  await expect(reader(page).locator('.heard')).toHaveText('Heard 1: Mine')
  await page.unroute('**/api/events/published**')
  await press(other, 'Finish')
  await expect(reader(page).locator('.heard')).toHaveText('Heard 3: Mine')
})
