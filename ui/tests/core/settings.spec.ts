/** "Settings": one part at a time, and each value is saved at once and can be taken back. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { expectReadable, fits, forMouse, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  click,
  field,
  menu,
  modeButton,
  openChoice,
  openTalk,
  openWhere,
  silent,
} from './talking.ts'

const file = (bench: Bench) => JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))

/** One setting, by its name. */
const setting = (page: Page, name: string) =>
  page.locator('.setting').filter({ has: page.getByText(name, { exact: true }) })
const part = (page: Page) => page.getByRole('heading', { level: 2 }).first()
const line = (page: Page, name: string) => page.getByRole('listitem', { name, exact: true })

async function open(page: Page, bench: Bench, name = '') {
  await bench.serve()
  await bench.openToday(page)
  if (name) return goTo(page, `settings/${name}`)
  await command(page, 'Settings')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Settings')
}

test('the engines are saved, taken back and made usual', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench, 'engines')
  const engine = setting(page, 'New conversations use')
  await engine.getByRole('combobox').selectOption('builder')
  await expect(engine.getByRole('status')).toContainText('Saved')
  expect(file(bench).conversation).toEqual({ engine: 'builder' })
  await engine.getByRole('button', { name: /^Undo/ }).click()
  await expect(engine.getByRole('combobox')).toHaveValue('opencode')
  await expect.poll(() => file(bench).conversation?.engine).toBeUndefined()

  // Choosing the usual one takes the value out of the file.
  const maker = setting(page, 'Tools are made with')
  await expect(maker.getByRole('combobox')).toHaveValue('maker')
  await maker.getByRole('combobox').selectOption('opencode')
  await expect(maker.getByRole('status')).toContainText('Saved')
  expect(file(bench).tool_maker?.engine).toBeUndefined()
  await maker.getByRole('button', { name: /^Undo/ }).click()
  await expect(maker.getByRole('combobox')).toHaveValue('maker')
})

test('each engine has its usual model, from its list or of one’s own', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode'), builder: bench.engine('builder', []) },
    tool_maker: undefined,
  })
  await open(page, bench, 'engines/engine-opencode')
  const row = line(page, 'OpenCode')
  const model = row.getByRole('combobox', { name: 'Usual model' })
  await expect(model).toHaveValue('OpenCode’s own')
  await row.getByRole('button', { name: 'Ask OpenCode for its models' }).click()
  await expect(row).toContainText('12 models')
  await expect(model).toHaveValue('OpenCode’s own (OpenAI Middle)')

  // Found by typing, and chosen with the keyboard.
  await model.click()
  const list = page.getByRole('listbox', { name: 'Usual model' })
  await expect(list.getByRole('option')).toHaveCount(13)
  await expect(list.getByRole('group', { name: 'Anthropic' }).getByRole('option')).toHaveCount(4)
  await model.fill('large anth')
  await expect(list.getByRole('option').first()).toHaveText(/^Anthropic Large/)
  await model.press('Enter')
  await expect(list).toHaveCount(0)
  await expect(model).toHaveValue('Anthropic Large')
  await expect(row.getByRole('status').filter({ hasText: 'Saved' })).toBeVisible()
  expect(file(bench).models).toEqual({ opencode: 'anthropic/large' })
  await expect(row.locator('.line')).toContainText('Anthropic Large')

  // One that isn't in the list, and Escape changes nothing.
  await model.fill('my/own')
  await list.getByRole('option', { name: 'Use “my/own”' }).click()
  await expect.poll(() => file(bench).models).toEqual({ opencode: 'my/own' })
  await model.fill('something')
  await model.press('Escape')
  await expect(model).toHaveValue('my/own')
  await row.getByRole('button', { name: /^Undo/ }).click()
  await expect(model).toHaveValue('Anthropic Large')

  // The engine's own again.
  await model.click()
  await list.getByRole('option', { name: /^OpenCode’s own/ }).click()
  await expect.poll(() => file(bench).models?.opencode).toBeUndefined()

  // Each engine has a list of its own.
  const builder = line(page, 'builder')
  await builder.locator('.line').click()
  await builder.getByRole('button', { name: 'Ask builder for its models' }).click()
  await builder.getByRole('combobox', { name: 'Usual model' }).click()
  await expect(list.getByRole('option')).toHaveText([/^builder’s own/, 'default'])
})

test('the highlighted model of a long list is always in view', async ({ page, create }) => {
  const bench = await create()
  // More than anybody scrolls through, with the chosen one far down.
  const choices = Array.from({ length: 150 }, (_, at) => ({
    value: `m/${at}`,
    name: `Model ${at} ${at % 3 ? 'Sonnet' : 'Opus'}`,
  }))
  bench.write('long.models', JSON.stringify({ current: 'm/0', choices }))
  const engine = [...bench.engine('opencode', []), `models=${bench.path('long.models')}`]
  bench.changeSettings({
    engines: { opencode: engine },
    models: { opencode: 'm/130' },
    tool_maker: undefined,
  })
  await open(page, bench, 'engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await row.getByRole('button', { name: 'Ask OpenCode for its models' }).click()
  await expect(row).toContainText('150 models')
  const model = row.getByRole('combobox', { name: 'Usual model' })
  // The one that Enter chooses, which has to be seen as a whole.
  const highlighted = page.getByRole('listbox', { name: 'Usual model' }).locator('.option.at')
  const isSeen = async (name: string) => {
    await expect(highlighted).toContainText(name)
    await expect(highlighted).toBeInViewport({ ratio: 1 })
  }
  await model.click()
  await isSeen('Model 130 Sonnet')
  await model.fill('opus')
  await isSeen('Model 0 Opus')
  // Round the end: the name as it was typed, and above it the last match.
  await model.press('ArrowUp')
  await isSeen('Use “opus”')
  await model.press('ArrowUp')
  await isSeen('Model 147 Opus')
  await model.press('ArrowDown')
  await model.press('ArrowDown')
  await isSeen('Model 0 Opus')

  // Typing opens a closed list too.
  await model.press('Escape')
  await model.fill('opus')
  await isSeen('Model 0 Opus')
  await model.press('Enter')
  await expect(model).toHaveValue('Model 0 Opus')
  await expect.poll(() => file(bench).models).toEqual({ opencode: 'm/0' })
})

test('a model list asked from its field tells the line of the engine', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode') },
    tool_maker: undefined,
  })
  await open(page, bench, 'engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await expect(row.locator('.line')).toContainText('Not checked yet')
  await row.getByRole('button', { name: 'Ask OpenCode for its models' }).click()
  await expect(row).toContainText('12 models')
  await expect(row).toContainText('It answered on')
  await expect(row.locator('.line')).not.toContainText('Not checked yet')
})

test('the check of an engine gives its field the models', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode') },
    tool_maker: undefined,
  })
  await open(page, bench, 'engines/engine-opencode')
  const row = line(page, 'OpenCode')
  await expect(row.getByRole('button', { name: 'Ask OpenCode for its models' })).toBeVisible()
  const check = row.getByRole('button', { name: 'Check that OpenCode answers' })
  await check.click()
  await expect(row).toContainText('12 models')
  await expect(row.getByRole('combobox', { name: 'Usual model' })).toHaveValue(
    'OpenCode’s own (OpenAI Middle)',
  )

  // What went wrong before isn't said once there is a newer list.
  const from = row.locator('.from p')
  bench.write('opencode.models', 'not a list')
  await row.getByRole('button', { name: 'Ask again' }).click()
  await expect(from).not.toContainText('12 models')
  withModels(bench, 'opencode')
  await check.click()
  await expect(from).toContainText('12 models')
})

const LONG = 'a-shop-with-a-rather-long-name-for-receipts-and-returns'

test('a new conversation can take another model of its engine', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode', [[{ say: 'Hello.' }]]) },
    models: { opencode: 'openai/small' },
    tool_maker: undefined,
  })
  bench.write(`flab/products/${LONG}/product.yaml`, `repository: ../${LONG}\nchecks: []\n`)
  bench.commit('flab')
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 844 })
  await openTalk(page, bench)
  // A product with a long name makes nothing wider: not the list, which lies over the page, and not
  // the page. The list is whole in the window.
  const about = await openWhere(page, 'About')
  await expect(about.getByRole('radio', { name: LONG })).toBeVisible()
  expect(await about.evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
  const box = await about.boundingBox()
  expect(box?.x).toBeGreaterThanOrEqual(0)
  expect((box?.x ?? 0) + (box?.width ?? 0)).toBeLessThanOrEqual(390)
  const wider = () => document.documentElement.scrollWidth - innerWidth
  expect(await page.evaluate(wider)).toBeLessThanOrEqual(0)
  await page.keyboard.press('Escape')
  await expect(about).toHaveCount(0)
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · openai/small')
  await expect(modeButton(page)).toHaveText('Mode: Mode not known yet')
  await openChoice(page)
  await menu(page).getByRole('button', { name: 'Ask OpenCode for its models' }).click()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  const model = menu(page).getByRole('combobox', { name: 'Model' })
  await model.fill('anthropic large')
  await model.press('Enter')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Anthropic Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await field(page).fill('Good morning')
  await click(page, 'Send')
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0]?.model)
    .toBe('anthropic/large')
})

test('a model that an older version wrote is shown, and can be left to the engine', async ({
  page,
  create,
}) => {
  const bench = await create()
  const before = { engine: 'opencode', model: 'some/old' }
  bench.changeSettings({ conversation: before, tool_maker: { ...before, model: 'some/maker' } })
  await open(page, bench, 'engines/engine-opencode')
  const row = line(page, 'OpenCode')
  const model = row.getByRole('combobox', { name: 'Usual model' })
  await expect(model).toHaveValue('some/old')
  await expect(model).toHaveAccessibleDescription(/older setting/)
  await model.click()
  await page.getByRole('option', { name: 'OpenCode’s own' }).click()
  await expect(model).toHaveValue('OpenCode’s own')
  expect(file(bench).conversation).toEqual({ engine: 'opencode' })
  await row.getByRole('button', { name: /^Undo/ }).click()
  await expect(model).toHaveValue('some/old')
  expect(file(bench).conversation).toEqual(before)

  await expect(page.getByText('With the model “some/maker”')).toBeVisible()
  await page.getByRole('button', { name: 'Use its usual model' }).click()
  await expect(page.getByText('With the model “some/maker”')).toHaveCount(0)
  expect(file(bench).tool_maker).toEqual({ engine: 'opencode' })
})

test('when an engine ends, and the daily file', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench, 'engines')
  const idle = setting(page, 'Stop an unused engine after')
  const minutes = idle.getByRole('combobox')
  // A number that somebody wrote into the file is one of the choices.
  await expect(minutes).toHaveValue('0.005')
  await minutes.selectOption('Never')
  await expect(idle.getByRole('status')).toContainText('Saved')
  expect(file(bench).idle_minutes).toBeNull()
  await idle.getByRole('button', { name: /^Undo/ }).click()
  await expect(minutes).toHaveValue('0.005')
  await minutes.selectOption('10 minutes')
  await expect.poll(() => file(bench).idle_minutes).toBeUndefined()

  // On unless somebody takes the tick out, and then the file says so.
  const lists = page.getByRole('checkbox', { name: 'Agents keep a list of tasks' })
  await expect(lists).toBeChecked()
  await lists.uncheck()
  await expect.poll(() => file(bench).task_lists).toBe(false)
  await expect(lists).not.toBeChecked()
  await setting(page, 'Agents keep a list of tasks').getByRole('button', { name: /^Undo/ }).click()
  await expect(lists).toBeChecked()
  expect(file(bench).task_lists).toBeUndefined()

  await goTo(page, 'settings/day')
  const daily = setting(page, 'Daily file')
  const path = daily.getByRole('textbox')
  await expect(daily).toContainText('~/notes/{year}/{month}/{day}.md')
  // Never letter by letter, and why it can't be saved stays beside the field.
  await path.pressSequentially('notes/{week}.md')
  expect(file(bench).daily_file).toBeUndefined()
  await path.press('Enter')
  await expect(path).toHaveAccessibleDescription(/nothing else in braces/)
  expect(file(bench).daily_file).toBeUndefined()
  await path.fill(bench.path('home/{year}-{month}-{day}.md'))
  await path.press('Enter')
  await expect(daily.getByRole('status')).toContainText('Saved')
  expect(file(bench).daily_file).toBe(bench.path('home/{year}-{month}-{day}.md'))
  await daily.getByRole('button', { name: /^Undo/ }).click()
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
  await theme.getByRole('button', { name: /^Undo/ }).click()
  await expect(theme.getByRole('radio', { name: 'Follow the system' })).toBeChecked()

  const navigation = setting(page, 'Navigation')
  await navigation.getByRole('radio', { name: 'Top' }).check()
  await expect(page.locator('.flab')).toHaveClass(/top/)
  await navigation.getByRole('button', { name: /^Undo/ }).click()
  await expect(navigation.getByRole('radio', { name: 'Narrow bar' })).toBeChecked()
})

const PARTS = [
  'Appearance',
  'Products',
  'Engines',
  'Connections',
  'Your day',
  'Flab repository',
  'Keys',
] as const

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
      const parts = page.getByRole('navigation', { name: 'Parts of Settings' })
      for (const name of PARTS) {
        await parts.getByRole('link', { name }).click()
        await expect(part(page)).toHaveText(name)
        await expectReadable(page)
        expect(await lowControls(page, width < 760 ? undefined : forMouse)).toEqual([])
        expect(await sticksOut(page)).toEqual(fits)
        // On a phone, the way back leads to the list.
        if (width < 760) await page.getByRole('link', { name: 'Settings', exact: true }).click()
      }
      await goTo(page, 'today')
      await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
    })
  }
}

test('Undo leaves alone what somebody changed meanwhile', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench, 'engines')
  const idle = setting(page, 'Stop an unused engine after')
  const minutes = idle.getByRole('combobox')
  await minutes.selectOption('1 hour')
  await expect(idle.getByRole('status')).toContainText('Saved')
  bench.changeSettings({ idle_minutes: 30 })
  await idle.getByRole('button', { name: /^Undo/ }).click()
  await expect(idle).toContainText('was changed meanwhile')
  await expect(minutes).toHaveValue('30')
  await expect(idle.getByRole('button', { name: /^Undo/ })).toHaveCount(0)
  expect(file(bench).idle_minutes).toBe(30)
})

test('another engine clears a model that was written for the one before, and Undo brings both back', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench, 'engines')
  for (const [group, name] of [
    ['conversation', 'New conversations use'],
    ['tool_maker', 'Tools are made with'],
  ] as const) {
    const before = { engine: 'opencode', model: 'some/model' }
    bench.changeSettings({ [group]: before })
    await page.reload()
    const engine = setting(page, name)
    await engine.getByRole('combobox').selectOption('builder')
    await expect(engine).toContainText('The model “some/model” is cleared')
    expect(file(bench)[group]).toEqual({ engine: 'builder' })
    await engine.getByRole('button', { name: /^Undo/ }).click()
    await expect.poll(() => file(bench)[group]).toEqual(before)
  }
})

test('a choice made while the one before is still being written isn’t dropped', async ({
  page,
  create,
}) => {
  const bench = await create()
  await open(page, bench, 'engines')
  let release = () => {}
  const held = new Promise<void>((resolve) => {
    release = resolve
  })
  let writes = 0
  await page.route('**/api/ready/setting', async (route) => {
    if (writes++ === 0) await held
    await route.continue()
  })
  const engine = setting(page, 'New conversations use').getByRole('combobox')
  await engine.selectOption('builder')
  await expect.poll(() => writes).toBe(1)
  await engine.selectOption('reviewer')
  release()
  await expect.poll(() => file(bench).conversation?.engine).toBe('reviewer')
})

test('a product’s checks and default factory are changed where it is', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench, 'products/shop')
  const shop = line(page, 'shop')
  const form = shop.getByRole('form', { name: 'Change shop' })
  await form.getByRole('button', { name: 'Review' }).click()
  await expect(form).toContainText('Nothing is different.')

  // The keyboard stays near what was just done.
  await form.getByRole('button', { name: 'Add a check' }).click()
  await expect(form.getByRole('textbox', { name: 'Name of check 2' })).toBeFocused()
  await form.getByRole('textbox', { name: 'Name of check 2' }).fill('lint')
  await form.getByRole('button', { name: 'Remove test' }).click()
  await expect(form.getByRole('textbox', { name: 'Name of check 1' })).toBeFocused()
  await form.getByRole('button', { name: 'Remove lint' }).click()
  await expect(form.getByRole('button', { name: 'Add a check' })).toBeFocused()
  await form.getByRole('button', { name: 'Add a check' }).click()
  await form.getByRole('textbox', { name: 'Name of check 1' }).fill('test')
  await form.getByRole('textbox', { name: 'Command of test' }).fill('grep -q right answer')

  const plan = page.getByRole('region', { name: 'What Flab will do' })
  await form.getByRole('button', { name: 'Review' }).click()
  await expect(plan).toContainText('grep -q right answer')
  await plan.getByRole('button', { name: 'Leave it as it is' }).click()
  await expect(form.getByRole('button', { name: 'Review' })).toBeFocused()

  // What was written stays while the line is closed.
  await shop.locator('.line').click()
  await expect(form).toBeHidden()
  await shop.locator('.line').click()
  await expect(form.getByRole('textbox', { name: 'Command of test' })).toHaveValue(
    'grep -q right answer',
  )
  await form.getByRole('button', { name: 'Review' }).click()
  await plan.getByRole('button', { name: 'Save the changes' }).click()
  await expect(form).toHaveCount(0)
  await expect(shop.locator('.line')).toBeFocused()
  await shop.locator('.line').click()
  await expect(form.getByRole('textbox', { name: 'Command of test' })).toHaveValue(
    'grep -q right answer',
  )
})

test('an engine that didn’t answer stays visible beside one that did', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: {
      opencode: bench.engine('talk', []),
      broken: ['sh', '-c', 'echo this one is broken >&2; exit 1'],
    },
  })
  await open(page, bench, 'engines')
  const broken = line(page, 'broken')
  await broken.locator('.line').click()
  await broken.getByRole('button', { name: 'Check that broken answers' }).click()
  await expect(broken).toContainText('Didn’t answer')
  const opencode = line(page, 'OpenCode')
  await opencode.locator('.line').click()
  await opencode.getByRole('button', { name: 'Check that OpenCode answers' }).click()
  await expect(opencode).toContainText('It answered on')
  await expect(broken).toContainText('Didn’t answer')
  await broken.locator('.line').click()
  await expect(broken.locator('pre')).toBeHidden()
  await broken.getByText('What it said').click()
  await expect(broken.locator('pre')).toContainText('this one is broken')
})

test('the old addresses lead to where each thing is now', async ({ page, create }) => {
  const bench = await create()
  await open(page, bench)
  for (const [address, name, focused] of [
    ['connections', 'Connections'],
    ['tools/connect', 'Connections'],
    ['tools/connect/new/github', 'Add GitHub'],
    ['settings/conversations', 'Engines', 'New conversations use'],
    ['settings/tool-maker', 'Engines', 'Tools are made with'],
    ['settings/agents', 'Engines'],
    ['settings/daily-file', 'Your day', 'Daily file'],
    ['setup/daily-file', 'Your day', 'Daily file'],
    ['setup/connection', 'Connections'],
    ['setup/add-product', 'Products', 'Folder of the product'],
    ['setup/git', 'Flab repository', 'Name'],
  ] as const) {
    await goTo(page, 'today')
    await goTo(page, address)
    await expect(part(page), address).toHaveText(name)
    if (focused) await expect(page.getByLabel(focused, { exact: true }), address).toBeFocused()
  }
})
