/** The engine and the model of a conversation, chosen in the field on Flab's page. */
import type { Locator, Page } from '@playwright/test'
import { command, resize, slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  chooseEngine,
  click,
  field,
  letItAsk,
  menu,
  modeButton,
  openChoice,
  openList,
  openTalk,
  press,
  rowOf,
  silent,
  status,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'

/** Two engines that say their models: OpenCode, which is the usual one, and another. */
function engines(bench: Bench, turns: Turns, models?: Record<string, string>) {
  bench.changeSettings({
    engines: {
      opencode: withModels(bench, 'opencode', turns),
      other: withModels(bench, 'other', turns),
    },
    tool_maker: undefined,
    ...(models && { models }),
  })
}

/** Has Flab hear the models of the chosen engine, from the list in the field. */
async function ask(page: Page) {
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /^Ask .* for its models$/ })
    .click()
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
  await page.keyboard.press('Escape')
}

async function take(page: Page, model: string | RegExp) {
  await openChoice(page)
  await menu(page).getByRole('option', { name: model }).click()
  await expect(menu(page)).toHaveCount(0)
}

const only = async (bench: Bench) => {
  const [first] = (await bench.flab('conversations')).conversations
  return bench.flab('show', first.ref.id)
}

const fromNext = (page: Page) =>
  strip(page)
    .getByRole('status')
    .filter({ hasText: /^From / })

test('a new conversation takes its engine and its model in the field', async ({ page, create }) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }]])
  await bench.serve()
  await openTalk(page, bench)
  const form = strip(page)
  await expect(press(page, /^About: /)).toBeVisible()
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  // Nothing of them is in the form any more.
  await expect(form.getByLabel('Engine', { exact: true })).toHaveCount(0)
  await expect(form.getByRole('combobox', { name: 'Model' })).toHaveCount(0)

  await expect(choice(page)).toHaveText('Engine and model: OpenCode')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await chooseEngine(page, 'other')
  await ask(page)
  await expect(choice(page)).toHaveText('Engine and model: other · OpenAI Middle')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await letItAsk(page)
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await take(page, /^Local Large/)
  await expect(choice(page)).toHaveText('Engine and model: other · Local Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  // A model of one engine is never another's.
  await chooseEngine(page, 'OpenCode')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await chooseEngine(page, 'other')
  await expect(choice(page)).toHaveText('Engine and model: other · Local Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)

  await write(page, 'Good morning')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('Hello.')
  const now = await only(bench)
  expect([now.engine, now.model]).toEqual(['other', 'local/large'])
  // A conversation that is there keeps its engine.
  await openChoice(page)
  await expect(menu(page).getByRole('radio')).toHaveCount(0)
  await expect(menu(page)).toContainText('other')
})

test('the engine’s own, the usual one and a chosen one can be told apart', async ({
  page,
  create,
}) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }]], { other: 'anthropic/small' })
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await chooseEngine(page, 'other')
  await ask(page)
  await letItAsk(page)
  await expect(choice(page)).toHaveText('Engine and model: other · Anthropic Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await openChoice(page)
  await expect(menu(page).getByRole('option').first()).toHaveText('Usual: Anthropic Small✓')
  // It stands once, and not again among the others.
  await expect(
    menu(page).getByRole('option', { name: /^Anthropic Small anthropic\/small$/ }),
  ).toHaveCount(0)
  await menu(page)
    .getByRole('option', { name: /^Local Small local\/small$/ })
    .click()
  await expect(choice(page)).toHaveText('Engine and model: other · Local Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  // And back to the usual one, which only a new conversation can.
  await take(page, 'Usual: Anthropic Small')
  await expect(choice(page)).toHaveText('Engine and model: other · Anthropic Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
})

test('another model counts from the next message, also while a turn works', async ({
  page,
  create,
}) => {
  const bench = await create()
  engines(bench, [
    [{ say: 'One.' }, Bench.until('go'), { say: ' Done.' }],
    [{ say: 'Two.' }],
    [{ say: 'Three.' }],
  ])
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · OpenAI Middle')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await openChoice(page)
  await expect(menu(page).getByRole('option').first()).toHaveText(
    'OpenCode’s own (OpenAI Middle)in use',
  )
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Anthropic Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await expect(fromNext(page)).toHaveText(
    'From your next message on: Anthropic Large. This turn goes on with OpenAI Middle.',
  )
  await openChoice(page)
  await expect(menu(page).getByRole('option', { name: /^Anthropic Large/ })).toContainText(
    'from the next message',
  )
  await expect(menu(page).getByRole('option', { name: /OpenCode’s own/ })).toContainText(
    'in use now',
  )
  await page.keyboard.press('Escape')

  await write(page, 'Second')
  await expect(fromNext(page)).toHaveText(
    'From the message that waits on: Anthropic Large. This turn goes on with OpenAI Middle.',
  )
  bench.let('go')
  await expect(talk(page).getByText('Two.')).toBeVisible()
  await expect(fromNext(page)).toHaveCount(0)
  expect((await only(bench)).model).toBe('anthropic/large')

  // The engine ends, and starts again with its own model. The record names the change once.
  await expect.poll(async () => (await only(bench)).runner).toBe(false)
  await write(page, 'Third')
  await expect(talk(page).getByText('Three.')).toBeVisible()
  await expect(talk(page).getByText(/ from here on$/)).toHaveText('anthropic/large from here on')
  const said = await talk(page).getByRole('main').innerText()
  const at = ['Done.', 'anthropic/large from here on', 'Second'].map((one) => said.indexOf(one))
  expect(at).toEqual([...at].sort((a, b) => a - b))
})

test('a model that is gone holds the message, and another one takes it along', async ({
  page,
  create,
}) => {
  const bench = await create()
  engines(bench, [[{ say: 'Here it is.' }]], { opencode: 'anthropic/gone' })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is the total wrong?')
  await expect(status(page)).toHaveText(
    "Your message can’t be sent: the engine doesn't take the model “anthropic/gone” " +
      '(there is no model anthropic/gone). Choose another model in the field, and your ' +
      'message goes with that one.',
  )
  await expect(strip(page).getByRole('list', { name: /wait to be sent/ })).toContainText(
    'Why is the total wrong?',
  )
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · anthropic/gone')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await take(page, /^Anthropic Large/)
  await expect(talk(page).getByText('Here it is.')).toBeVisible()
  await expect(strip(page).getByText('Waits until it is done')).toHaveCount(0)
  const now = await only(bench)
  expect([now.model, now.held]).toEqual(['anthropic/large', undefined])
})

/** Holds what goes to an address until it is let go. */
async function hold(page: Page, address: RegExp, method: 'GET' | 'POST') {
  const { promise, resolve: release } = Promise.withResolvers<void>()
  await page.route(address, async (route) => {
    if (route.request().method() !== method) return route.fallback()
    await promise
    await route.continue()
  })
  return release
}

/** Past the moment in which every button of Flab waits. */
const settled = (page: Page) => page.waitForTimeout(1_000)

test('nothing is sent until the engine and the model are known', async ({ page, create }) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }], [{ say: 'Again.' }]], { opencode: 'anthropic/small' })
  await bench.serve()
  const models = await hold(page, /\/api\/engine-models$/, 'GET')
  await openTalk(page, bench)
  await field(page).fill('Good morning')
  await settled(page)
  await expect(choice(page)).toHaveText('Engine and model: Loading…')
  await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
  await expect(strip(page)).toContainText('Flab is loading the choices for this conversation.')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('Good morning')
  models()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · anthropic/small')
  await expect(modeButton(page)).toHaveText('Mode: Full access')
  await click(page, 'Send')
  await expect(talk(page).getByText('Hello.')).toBeVisible()

  // The same for one that is there, until Flab has said what it is.
  await expect(status(page)).toContainText('It’s your turn.')
  await command(page, 'New conversation')
  const read = await hold(page, /\/api\/conversations\/[^/?]+$/, 'GET')
  await openList(page)
  const row = rowOf(page, /Good morning/)
  await expect(row).toBeVisible()
  await page.waitForTimeout(500)
  await row.click()
  // The tool asks Flab to show it, which Flab only does while the keyboard is still in the tool. No
  // hand is in the field before that.
  await expect(choice(page)).toHaveText('Engine and model: Loading…')
  await field(page).fill('And now?')
  await settled(page)
  await expect(choice(page)).toHaveText('Engine and model: Loading…')
  await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('And now?')
  read()
  await click(page, 'Send')
  await expect(talk(page).getByText('Again.')).toBeVisible()
})

test('nothing is sent while another model is on its way to Flab', async ({ page, create }) => {
  const bench = await create()
  engines(bench, [[{ say: 'One.' }], [{ say: 'Two.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('It’s your turn.')
  const change = await hold(page, /\/api\/conversations\/[^/]+\/change$/, 'POST')
  await field(page).fill('Second')
  await take(page, /^Anthropic Large/)
  await settled(page)
  await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('Second')
  change()
  await click(page, 'Send')
  await expect(talk(page).getByText('Two.')).toBeVisible()
  expect((await only(bench)).model).toBe('anthropic/large')
})

test('the choice works with the keyboard, and says what it is', async ({ page, create }) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await letItAsk(page)
  await field(page).focus()
  await page.keyboard.press('Tab')
  await expect(press(page, 'Add a picture or a file')).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(choice(page)).toBeFocused()
  await expect(choice(page)).toHaveAccessibleName(`Engine and model: OpenCode · OpenAI Middle`)
  await expect(choice(page)).toHaveAttribute('aria-expanded', 'false')
  await page.keyboard.press('Enter')
  await expect(choice(page)).toHaveAttribute('aria-expanded', 'true')
  const search = menu(page).getByRole('combobox', { name: 'Model' })
  await expect(search).toBeFocused()

  // The engines are before the search, with their own arrows.
  const radios = menu(page).getByRole('group', { name: 'Engine' }).getByRole('radio')
  await page.keyboard.press('Shift+Tab')
  // What there is to know about each has a button, and this is the one of the last.
  await expect(menu(page).getByRole('button', { name: 'More about other' })).toBeFocused()
  await radios.first().focus()
  await expect(radios.first()).toBeFocused()
  await page.keyboard.press('ArrowRight')
  await expect(menu(page).getByRole('radio', { name: 'other' })).toBeChecked()
  await page.keyboard.press('ArrowLeft')
  await expect(menu(page).getByRole('radio', { name: 'OpenCode' })).toBeChecked()
  await search.focus()

  const list = menu(page).getByRole('listbox', { name: 'Model' })
  const active = () =>
    search.evaluate((input) => {
      const id = input.getAttribute('aria-activedescendant') as string
      return document.getElementById(id)?.textContent
    })
  await expect.poll(active).toContain('OpenCode')
  await page.keyboard.press('ArrowDown')
  await expect.poll(active).toContain('Anthropic Large')
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('ArrowUp')
  await expect.poll(active).toContain('Local Small, with a longer name')
  await expect(list.getByRole('option').last()).toBeInViewport()
  await search.fill('small local')
  await expect(list.getByRole('option').first()).toContainText('Local Small')
  await page.keyboard.press('Enter')
  await expect(menu(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Local Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await choice(page).focus()

  // A model that the list doesn't have can be written.
  await page.keyboard.press('Enter')
  await search.fill('mine/own')
  await expect(list.getByRole('option')).toHaveText('Use “mine/own”')
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Local Small')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await choice(page).focus()

  // Going on with Tab leaves it, and closes it.
  await page.keyboard.press('Enter')
  await expect(menu(page)).toBeVisible()
  await field(page).focus()
  await expect(menu(page)).toHaveCount(0)
  // Nothing was sent by all of this.
  expect((await bench.flab('conversations')).conversations).toEqual([])
})

test('a key that was meant for a tool doesn’t open the choice', async ({ page, create }) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Good morning')
  await expect(talk(page).getByText('Hello.')).toBeVisible()
  await expect(status(page)).toContainText('It’s your turn.')
  await command(page, 'New conversation')
  await expect(choice(page)).not.toHaveAttribute('aria-disabled', 'true')
  await page.waitForTimeout(500)
  await command(page, 'Open Runs')
  // A workspace out of sight can have one too.
  await slot(page, 'Runs')
    .frameLocator('iframe')
    .locator('body')
    .click({ position: { x: 5, y: 5 } })
  await expect(strip(page)).toContainText('Press Enter to use the keys here')
  await choice(page).press('Enter')
  await expect(
    strip(page)
      .getByRole('status')
      .filter({ hasText: /^Press Enter/ }),
  ).toBeVisible()
  await expect(menu(page)).toHaveCount(0)
  // A press with a mouse can't be meant for something else.
  await choice(page).click()
  await expect(menu(page)).toBeVisible()
})

type Box = { x: number; y: number; width: number; height: number }

/** The list is all in the window, and not over the field that it belongs to, unless a phone has no room. */
async function isClear(page: Page, what: string) {
  await expect(menu(page)).toBeVisible()
  await expect(async () => {
    const list = (await menu(page).boundingBox()) as Box
    const around = (await strip(page).locator('[data-field]').boundingBox()) as Box
    const { width, height } = page.viewportSize() as { width: number; height: number }
    const note = `${what}: list ${JSON.stringify(list)}, field ${JSON.stringify(around)}`
    expect(list.x, note).toBeGreaterThanOrEqual(0)
    expect(list.y, note).toBeGreaterThanOrEqual(0)
    expect(list.x + list.width, note).toBeLessThanOrEqual(width)
    expect(list.y + list.height, note).toBeLessThanOrEqual(height)
    const isAbove = list.y + list.height <= around.y
    const isLow = width < 760 && around.y < 532
    expect(isLow || isAbove || list.y >= around.y + around.height, note).toBe(true)
  }).toPass()
}

const inside = async (part: Locator, all: Locator) => {
  const inner = (await part.boundingBox()) as Box
  const outer = (await all.boundingBox()) as Box
  expect(inner.x).toBeGreaterThanOrEqual(outer.x)
  expect(inner.x + inner.width).toBeLessThanOrEqual(outer.x + outer.width)
}

const long = `maker/${'a-model-with-a-very-long-name-'.repeat(5)}`

test('on a phone a long name is cut, and the list is in the window with four models at once', async ({
  page,
  create,
}) => {
  const bench = await create()
  engines(bench, [[{ say: 'Hello.' }]], { opencode: long })
  await bench.serve()
  await openTalk(page, bench)
  await resize(page, { width: 390, height: 844 })
  await expect(choice(page)).toContainText(long)
  await ask(page)
  await inside(choice(page), strip(page))
  await inside(press(page, 'Send'), strip(page))
  const isCut = () =>
    choice(page)
      .locator('.what')
      .evaluate((words) => words.scrollWidth > words.clientWidth)
  expect(await isCut()).toBe(true)
  await expect(choice(page)).toHaveAttribute('title', `OpenCode · ${long}`)
  // One that fits on a line is never cut to make room for the buttons.
  await take(page, /^Anthropic Large/)
  expect(await isCut()).toBe(false)
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
  ).toBeLessThanOrEqual(0)

  await openChoice(page)
  await isClear(page, 'phone')
  // One chooses from what one sees, so some of them are in sight at once.
  const seen = menu(page).getByRole('listbox', { name: 'Model' }).getByRole('option')
  for (const nth of [0, 1, 2, 3]) await expect(seen.nth(nth)).toBeInViewport({ ratio: 1 })
  for (const [width, height] of [
    [390, 560],
    [390, 420],
    [1360, 500],
    [320, 640],
  ] as const) {
    await page.keyboard.press('Escape')
    await resize(page, { width, height })
    await openChoice(page)
    await isClear(page, `${width} by ${height}`)
    // All of it can be got to.
    const models = menu(page).getByRole('listbox', { name: 'Model' }).getByRole('option')
    const last = menu(page).getByRole('button', { name: 'Ask again' })
    for (const part of [models.last(), last]) {
      await part.scrollIntoViewIfNeeded()
      await expect(part).toBeInViewport()
    }
  }
})

test('the list stays in place while it is empty, being asked for, or failed', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.changeSettings({
    engines: {
      opencode: ['sh', '-c', 'echo this one is broken >&2; exit 1'],
    },
    tool_maker: undefined,
  })
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 700 })
  await openTalk(page, bench)
  await openChoice(page)
  await expect(menu(page)).toContainText(
    'OpenCode hasn’t said its models yet. Type the name of one.',
  )
  await isClear(page, 'empty')

  const answer = await hold(page, /\/api\/engine-models$/, 'POST')
  await menu(page).getByRole('button', { name: 'Ask OpenCode for its models' }).click()
  await expect(menu(page)).toContainText('Asking OpenCode…')
  await expect(menu(page).getByRole('button', { name: 'Asking…' })).toBeVisible()
  await isClear(page, 'asked')
  answer()
  const failed = menu(page).getByRole('status').locator('p')
  await expect(failed).not.toBeEmpty()
  await expect(failed).toHaveClass(/problem/)
  await isClear(page, 'failed')
  await expect(
    menu(page).getByRole('button', { name: 'Ask OpenCode for its models' }),
  ).toBeVisible()
})
