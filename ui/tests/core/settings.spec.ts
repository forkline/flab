/** "Settings": each value says what it does, is saved at once, and can be taken back. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'

const file = (bench: Bench) => JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))

/** One setting, by its name. */
const setting = (page: Page, name: string) =>
  page.locator('.setting').filter({ has: page.getByRole('heading', { name, exact: true }) })

async function open(page: Page, bench: Bench) {
  await bench.serve()
  await bench.openToday(page)
  await command(page, 'Settings')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Settings')
}

test('engines and models are saved, taken back and made usual', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  const engine = setting(page, 'Engine for new conversations')
  await engine.getByRole('combobox').selectOption('builder')
  await expect(engine.getByRole('status')).toContainText('Saved')
  expect(file(bench).conversation).toEqual({ engine: 'builder' })
  await expect(engine).toContainText('Usual: OpenCode.')
  await engine.getByRole('button', { name: 'Undo' }).click()
  await expect(engine.getByRole('combobox')).toHaveValue('opencode')
  await expect.poll(() => file(bench).conversation?.engine).toBeUndefined()

  const model = setting(page, 'Model for new conversations')
  const name = model.getByRole('textbox')
  await name.pressSequentially('some/model')
  // Never letter by letter.
  expect(file(bench).conversation?.model).toBeUndefined()
  await name.press('Tab')
  await expect(model.getByRole('status')).toContainText('Saved')
  expect(file(bench).conversation).toEqual({ engine: 'opencode', model: 'some/model' })
  await model.getByRole('button', { name: /^Use the usual one/ }).click()
  await expect(name).toHaveValue('')
  await expect.poll(() => file(bench).conversation?.model).toBeUndefined()
  await model.getByRole('button', { name: 'Undo' }).click()
  await expect(name).toHaveValue('some/model')

  const maker = setting(page, 'Engine that makes tools')
  await maker.getByRole('button', { name: /^Use the usual one/ }).click()
  await expect(maker.getByRole('combobox')).toHaveValue('opencode')
  await maker.getByRole('button', { name: 'Undo' }).click()
  await expect(maker.getByRole('combobox')).toHaveValue('maker')

  const made = setting(page, 'Model that makes tools')
  await made.getByRole('textbox').fill('small/model')
  await made.getByRole('button', { name: 'Save' }).click()
  await expect(made.getByRole('status')).toContainText('Saved')
  expect(file(bench).tool_maker).toEqual({ engine: 'maker', model: 'small/model' })
})

test('the minutes of an idle engine and the daily file', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  const idle = setting(page, 'Minutes until an idle engine ends')
  const minutes = idle.getByRole('spinbutton')
  await expect(minutes).toHaveValue('0.005')
  await expect(idle).toContainText('Recommended: Keep 10')
  await idle.getByRole('checkbox', { name: 'Never end an idle engine' }).check()
  await expect(idle.getByRole('status')).toContainText('Saved')
  expect(file(bench).idle_minutes).toBeNull()
  await idle.getByRole('button', { name: 'Undo' }).click()
  await expect(minutes).toHaveValue('0.005')
  await idle.getByRole('button', { name: /^Use the usual one/ }).click()
  await expect(minutes).toHaveValue('10')
  expect(file(bench).idle_minutes).toBeUndefined()

  // Why it can't be saved stays beside the field.
  await minutes.fill('99999999')
  await minutes.press('Enter')
  await expect(idle.getByRole('alert')).toBeVisible()
  expect(file(bench).idle_minutes).toBeUndefined()

  const daily = setting(page, 'Daily file')
  const path = daily.getByRole('textbox')
  await expect(daily).toContainText('~/notes/{year}/{month}/{day}.md')
  await path.fill(bench.path('home/{year}-{month}-{day}.md'))
  await path.press('Enter')
  await expect(daily.getByRole('status')).toContainText('Saved')
  expect(file(bench).daily_file).toBe(bench.path('home/{year}-{month}-{day}.md'))
  await daily.getByRole('button', { name: 'Undo' }).click()
  await expect(path).toHaveValue('')
  expect(file(bench).daily_file).toBeUndefined()
})

test('the look is this browser’s, and can be taken back', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  const theme = setting(page, 'Theme')
  await theme.getByRole('radio', { name: 'Ink' }).check()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'ink')
  await expect(theme.getByRole('status')).toContainText('Saved')
  await theme.getByRole('button', { name: 'Undo' }).click()
  await expect(theme.getByRole('radio', { name: 'Follow the system' })).toBeChecked()

  const navigation = setting(page, 'Navigation')
  await navigation.getByRole('radio', { name: 'Top' }).check()
  await expect(page.locator('.flab')).toHaveClass(/top/)
  await navigation.getByRole('button', { name: /^Use the usual one/ }).click()
  await expect(navigation.getByRole('radio', { name: 'Side' })).toBeChecked()

  await expect(page.getByRole('link', { name: 'Open Setup' })).toBeVisible()
  await expect(page.getByRole('link', { name: 'Open Connections' })).toBeVisible()
  await expect(page.locator('main')).toContainText(join(bench.data, 'settings.json'))
})

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [1440, 390]) {
    test(`“Settings” can be read and pressed, ${colorScheme} at ${width}`, async ({
      page,
      create,
    }) => {
      const bench = await create()
      await page.emulateMedia({ colorScheme })
      await page.setViewportSize({ width, height: 900 })
      await open(page, bench)
      await expect(setting(page, 'Daily file')).toBeVisible()
      await expectReadable(page)
      expect(await lowControls(page)).toEqual([])
      expect(await sticksOut(page)).toEqual(fits)
      await goTo(page, 'today')
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
    })
  }
}

test('Undo leaves alone what somebody changed meanwhile', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  const minutes = setting(page, 'Minutes until an idle engine ends')
  const field = minutes.getByRole('spinbutton')
  await field.fill('20')
  await field.press('Tab')
  await expect(minutes.getByRole('status')).toContainText('Saved')
  bench.changeSettings({ idle_minutes: 30 })
  await minutes.getByRole('button', { name: 'Undo' }).click()
  await expect(minutes).toContainText('was changed meanwhile')
  await expect(field).toHaveValue('30')
  await expect(minutes.getByRole('button', { name: 'Undo' })).toHaveCount(0)
  expect(file(bench).idle_minutes).toBe(30)

  await goTo(page, 'setup')
  const builder = page.getByRole('listitem', { name: 'builder', exact: true })
  await builder.getByRole('button', { name: 'Use builder for new conversations' }).click()
  await expect(builder).toContainText('Used for new conversations')
  bench.changeSettings({ conversation: { engine: 'reviewer' } })
  await builder.getByRole('button', { name: 'Undo' }).click()
  await expect(builder).toContainText('was changed meanwhile')
  await expect(builder.getByRole('button', { name: 'Undo' })).toHaveCount(0)
  expect(file(bench).conversation.engine).toBe('reviewer')
})

test('a model and its engine are written, cleared and taken back together', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  for (const [group, engineName, modelName] of [
    ['conversation', 'Engine for new conversations', 'Model for new conversations'],
    ['tool_maker', 'Engine that makes tools', 'Model that makes tools'],
  ] as const) {
    bench.changeSettings({ [group]: undefined })
    await page.reload()
    const engine = setting(page, engineName)
    const model = setting(page, modelName)
    const name = model.getByRole('textbox')
    const save = async (typed: string) => {
      await name.fill(typed)
      await name.press('Tab')
      await expect(model.getByRole('status')).toContainText('Saved')
    }
    // The model is written for the engine in effect, which is written with it.
    await save('some/model')
    await expect(model).toContainText('OpenCode is written as its engine')
    expect(file(bench)[group]).toEqual({ engine: 'opencode', model: 'some/model' })
    await model.getByRole('button', { name: 'Undo' }).click()
    await expect.poll(() => file(bench)[group] ?? {}).toEqual({})
    await expect(name).toHaveValue('')

    await save('some/model')
    await engine.getByRole('combobox').selectOption('builder')
    await expect(engine).toContainText('The model “some/model” is cleared')
    await expect(name).toHaveValue('')
    expect(file(bench)[group]).toEqual({ engine: 'builder' })
    await engine.getByRole('button', { name: 'Undo' }).click()
    await expect(name).toHaveValue('some/model')
    expect(file(bench)[group]).toEqual({ engine: 'opencode', model: 'some/model' })
  }
})

test('a choice made while the one before is still being written isn’t dropped', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench)
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  let writes = 0
  await page.route('**/api/ready/setting', async (route) => {
    if (writes++ === 0) await held
    await route.continue()
  })
  const engine = setting(page, 'Engine for new conversations').getByRole('combobox')
  await engine.selectOption('builder')
  await expect.poll(() => writes).toBe(1)
  await engine.selectOption('reviewer')
  release()
  await expect.poll(() => file(bench).conversation?.engine).toBe('reviewer')
})
