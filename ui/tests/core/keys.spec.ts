/**
 * The keys of Flab's actions, which a person changes in "Settings". Which keys can be read and which
 * are refused is in `../keys-unit.spec.ts`.
 */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'
import { ended, field, openTalk, talk, write } from './talking.ts'

declare global {
  interface Window {
    heard: string[]
  }
}

const keys = (bench: Bench) =>
  JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8')).keys
const row = (page: Page, name: string) =>
  page.locator('.setting').filter({ has: page.getByText(name, { exact: true }) })
const change = (page: Page, name: string) =>
  page.getByRole('button', { name: `Change the keys of ${name}` })
const palette = (page: Page) => page.getByRole('dialog', { name: 'Commands' })
const commands = (page: Page) => page.getByRole('button', { name: 'Commands', exact: true })

/** Records these keys for an action, and waits until they are in the file. */
async function record(page: Page, name: string, pressed: string) {
  await change(page, name).click()
  await page.keyboard.press(pressed)
  await expect(row(page, name).getByRole('status').filter({ hasText: 'Saved' })).toBeVisible()
}

async function openKeys(page: Page, bench: Bench) {
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/keys')
  await expect(change(page, 'Commands')).toBeVisible()
}

test('new keys are recorded, count and are shown, and can be taken back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openKeys(page, bench)
  await record(page, 'Commands', 'Control+Shift+P')
  expect(keys(bench)).toEqual({ commands: 'Ctrl+Shift+P' })
  await expect(row(page, 'Commands').locator('kbd')).toHaveText('Ctrl+Shift+P')
  // Recording them didn't open what they open.
  await expect(palette(page)).toHaveCount(0)
  await expect(commands(page)).toHaveAttribute('title', 'Ctrl+Shift+P')
  await expect(commands(page)).toHaveAttribute('aria-keyshortcuts', 'Control+Shift+P')

  await page.keyboard.press('Control+k')
  await record(page, 'New work item', 'Alt+n')
  await expect(palette(page)).toHaveCount(0)
  await page.keyboard.press('Control+Shift+P')
  const item = palette(page).getByRole('option', { name: 'New work item' }).first()
  await expect(item.locator('kbd')).toHaveText('Alt+N')
  await page.keyboard.press('Escape')
  await page.keyboard.press('Alt+n')
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')

  // Also in a page that was just loaded.
  await page.reload()
  await expect(commands(page)).toHaveAttribute('title', 'Ctrl+Shift+P')
  await page.keyboard.press('Control+Shift+P')
  await expect(palette(page)).toBeVisible()
  await page.keyboard.press('Escape')

  await page.getByRole('button', { name: 'Usual keys for Commands' }).click()
  await expect.poll(() => keys(bench)).toEqual({ new_work: 'Alt+N' })
  await expect(commands(page)).toHaveAttribute('title', 'Ctrl+K')
  await page.keyboard.press('Control+k')
  await expect(palette(page)).toBeVisible()
  await page.keyboard.press('Escape')

  await record(page, 'Undo while arranging', 'Control+Shift+U')
  await page.getByRole('button', { name: 'Usual keys for all' }).click()
  await expect.poll(() => keys(bench)).toBeUndefined()
  await page.getByRole('button', { name: 'Undo the change of all keys' }).click()
  await expect.poll(() => keys(bench)).toEqual({ new_work: 'Alt+N', arrange_undo: 'Ctrl+Shift+U' })
})

test('what typing or the browser needs, and another action’s keys, are refused in plain words', async ({
  page,
  create,
}) => {
  const bench = await create()
  await openKeys(page, bench)
  await change(page, 'Commands').click()
  const why = row(page, 'Commands').getByRole('alert')
  for (const [pressed, words] of [
    ['k', 'K is what you type. Hold Ctrl or Alt with it.'],
    ['Shift+K', 'Shift+K is what you type. Hold Ctrl or Alt with it.'],
    ['Enter', 'Enter is needed to type and to move around.'],
    ['Control+w', 'The browser needs Ctrl+W.'],
    ['Control+l', 'The browser needs Ctrl+L.'],
    ['Control+c', 'Typing needs Ctrl+C.'],
    ['Control+i', 'Ctrl+I is taken by “New work item”.'],
  ] as const) {
    await page.keyboard.press(pressed)
    await expect(why).toHaveText(words)
  }
  // It still records, and what was refused opened nothing.
  await expect(page.getByRole('button', { name: 'Press the new keys of Commands' })).toBeFocused()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await expect(change(page, 'Commands')).toBeVisible()
  await expect(why).toHaveCount(0)

  await change(page, 'Commands').click()
  await page.keyboard.press('Tab')
  await expect(change(page, 'Commands')).toBeVisible()
  await expect(change(page, 'Commands')).not.toBeFocused()
  expect(keys(bench)).toBeUndefined()

  // The usual keys of one can be another's by now.
  await record(page, 'Commands', 'Control+Shift+P')
  await record(page, 'New work item', 'Control+k')
  await page.getByRole('button', { name: 'Usual keys for Commands' }).click()
  await expect(why).toHaveText('Ctrl+K is taken by “New work item”.')
  expect(keys(bench)).toEqual({ commands: 'Ctrl+Shift+P', new_work: 'Ctrl+K' })
})

test('in a tool’s frame the changed keys count, and the tool doesn’t get to hear them', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('flab/tools/listen/extension.yaml', 'kind: tool\ntitle: Listen\n')
  bench.write(
    'flab/tools/listen/main.ts',
    `import { connect } from '@forkline/flab-tool'
window.heard = []
addEventListener('keydown', ({ key }) => window.heard.push(key), true)
await connect()
document.body.append(Object.assign(document.createElement('input'), { ariaLabel: 'Words' }))
`,
  )
  await openKeys(page, bench)
  await record(page, 'Commands', 'Control+Shift+P')
  await goTo(page, 'today')
  await command(page, 'Open Listen')
  const field = tool(page, 'Listen').getByRole('textbox', { name: 'Words' })
  const heard = () => field.evaluate(() => window.heard.filter((key) => key.length === 1))

  await field.click()
  // A script of the tool can make such a press up, which counts for nothing.
  await field.evaluate((element) => {
    const press = { key: 'P', code: 'KeyP', ctrlKey: true, shiftKey: true, bubbles: true }
    element.dispatchEvent(new KeyboardEvent('keydown', press))
    window.heard.length = 0
  })
  await expect(palette(page)).toHaveCount(0)

  await page.keyboard.press('Control+Shift+P')
  await expect(palette(page)).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(field).toBeFocused()
  // The old keys are the tool's now, and Flab's never were.
  await page.keyboard.press('Control+k')
  await expect.poll(heard).toEqual(['k'])
  await expect(palette(page)).toHaveCount(0)
  // One that is usual still, for another action.
  await page.keyboard.press('Control+i')
  await expect(page.getByRole('dialog')).toBeVisible()
  expect(await heard()).toEqual(['k'])
})

test('the keys for finding are the chosen ones, from the field and in the conversation', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'A needle.' }]] })
  bench.changeSettings({ keys: { find: 'Ctrl+Shift+F' } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Look for it')
  await ended(bench, 1)
  // Until the tool has drawn the turn, as the tests of finding wait for it.
  await expect(talk(page).getByText('A needle.')).toBeVisible()
  const words = talk(page).getByRole('textbox', { name: 'Find in this conversation' })

  await field(page).click()
  await page.keyboard.press('Control+Shift+F')
  await expect(words).toBeFocused()
  await words.press('Escape')
  await expect(words).toBeHidden()

  await talk(page).getByRole('main').click()
  await page.keyboard.press('Control+Shift+F')
  await expect(words).toBeFocused()
  await words.press('Escape')
  await expect(words).toBeHidden()

  // The usual ones are the browser's again, which has its own search for them.
  const main = talk(page).getByRole('main')
  await main.evaluate(() => {
    window.heard = []
    addEventListener('keydown', (event) => {
      if (event.key === 'f') window.heard.push(String(event.defaultPrevented))
    })
  })
  await main.press('Control+f')
  await expect.poll(() => main.evaluate(() => window.heard)).toEqual(['false'])
  await expect(words).toBeHidden()
})

test('keys in settings.json that Flab can’t use are named, and the usual ones count', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.changeSettings({
    keys: { commands: 'Ctrl+W', new_work: 'alt+n', fly: 'Ctrl+J', arrange_undo: 5 },
  })
  await openKeys(page, bench)
  const named = page.getByRole('region', { name: 'Keys in settings.json that don’t count' })
  await expect(named.getByRole('listitem')).toHaveText([
    '“Commands” has "Ctrl+W". The browser needs Ctrl+W. Ctrl+K counts.',
    'Flab has no action “fly”, so its keys are ignored.',
    '“Undo while arranging” has 5. That isn’t keys that Flab can read. Ctrl+Z counts.',
  ])
  await expect(row(page, 'Commands').locator('kbd')).toHaveText('Ctrl+K')
  await expect(row(page, 'New work item').locator('kbd')).toHaveText('Alt+N')
  await page.keyboard.press('Alt+n')
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')

  // A file that is changed meanwhile is read again with the window.
  bench.changeSettings({ keys: 'none' })
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(named.getByRole('listitem')).toHaveText([
    '`keys` has to be an object of actions and their keys. The usual keys count.',
  ])
})
