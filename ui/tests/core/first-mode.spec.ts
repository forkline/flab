/** The mode of a conversation, in the field before its first message. */
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { command, resize } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { line, offers, uses, whatTheyDo } from './contexts.ts'
import { choosePictures, png } from './making-pictures.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  choose,
  choosePlace,
  click,
  ended,
  field,
  gated,
  menu,
  openChoice,
  openTalk,
  press,
  sendsIn,
  silent,
  status,
  strip,
  talk,
  write,
} from './talking.ts'
import { add, choose as chooseItem, goToWork } from './work.ts'

const choices = [
  { value: 'ask', name: 'Ask', _meta: { 'flab/asks': 'changes' } },
  { value: 'edits', name: 'Accept edits', _meta: { 'flab/asks': 'files' } },
  { value: 'free', name: 'Full access', _meta: { 'flab/asks': 'never' } },
  { value: 'odd', name: 'Careful' },
]

/** The settings of the engine: in which mode it begins, or `null` if it has none. */
const settings = (current: string | null) => JSON.stringify(current && { current, choices })

const four = [[{ say: 'One.' }], [{ say: 'Two.' }], [{ say: 'Three.' }], [{ say: 'Four.' }]]

function engine(bench: Bench, current: string | null, starts = false, turns: Turns = four) {
  const command = [...withModels(bench, 'opencode', turns), `modes=${bench.path('modes')}`]
  bench.write('modes', settings(current))
  bench.changeSettings({ engines: { opencode: command }, tool_maker: undefined })
  if (starts) gated(bench, command)
}

const how = (page: Page) => choice(page).locator('.how')
const says = (page: Page, words: string) => expect(how(page)).toHaveText(`· ${words}`)
const waiting = (page: Page) =>
  strip(page).getByRole('list', { name: 'Messages that wait to be sent' })
const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer/ })

/** Nothing of it is cut, also on the smallest phone. */
async function isWhole(page: Page) {
  const before = page.viewportSize() as { width: number; height: number }
  for (const width of [before.width, 1024, 390, 320]) {
    await resize(page, { width, height: 640 })
    await expect(how(page)).toBeInViewport({ ratio: 1 })
    await expect
      .poll(() =>
        how(page).evaluate(
          (one) => one.scrollWidth <= one.clientWidth && one.scrollHeight <= one.clientHeight,
        ),
      )
      .toBe(true)
    // What stands before it is a name that can be read, or nothing.
    const name = (await choice(page).locator('.what').boundingBox())?.width ?? 0
    expect(name <= 1 || name > 30, `${width}: ${name}`).toBe(true)
  }
  await resize(page, before)
}

async function ask(page: Page) {
  await openChoice(page)
  await menu(page)
    .getByRole('button', { name: /^Ask (OpenCode for its models|again)$/ })
    .click()
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
  await page.keyboard.press('Escape')
}

/** What the list says about the mode, below the models. */
async function inList(page: Page, ...words: string[]) {
  await openChoice(page)
  for (const one of words) await expect(menu(page)).toContainText(one)
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
}

test('the first conversation with an engine says that its mode isn’t known, and waits if it doesn’t ask', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'free')
  await bench.serve()
  await openTalk(page, bench)
  await says(page, 'Mode not known yet')
  await isWhole(page)
  await inList(
    page,
    'As in its settings: not known yet',
    'If OpenCode then says that it doesn’t always ask before changes, your message waits for you. If it doesn’t say how much any of its modes asks, your message goes.',
  )

  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    "the engine began in the mode “Full access”, which asks nothing, and the field couldn't say it",
  )
  await expect(status(page)).toContainText('Your message waits')
  await says(page, 'Asks nothing')
  // Neither another message nor time is a yes.
  await write(page, 'Second')
  await expect(waiting(page).getByRole('listitem')).toHaveCount(2)
  await expect(answers(page)).toHaveCount(0)
  await click(page, 'Send both in “Full access” (asks nothing)')
  await expect(answers(page).last()).toHaveText('Two.')
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()

  // From then on it is known, and nothing waits.
  await command(page, 'New conversation')
  await says(page, 'Asks nothing')
  await isWhole(page)
  await inList(
    page,
    'As in its settings: Asks nothing',
    'Asks nothing: it began so here the last time. If it begins in another mode, your message waits for you.',
  )
  await write(page, 'Again')
  await expect(answers(page)).toHaveCount(1)
})

/** All of them are in sight, and none covers another or widens the page. */
async function fitTogether(page: Page, ...parts: Locator[]) {
  for (const part of parts) await expect(part).toBeInViewport({ ratio: 1 })
  const boxes = await Promise.all(parts.map((part) => part.boundingBox()))
  for (const [index, one] of boxes.entries())
    for (const other of boxes.slice(index + 1)) {
      if (!one || !other) throw new Error('one of them is gone')
      const isApart =
        one.x + one.width <= other.x ||
        other.x + other.width <= one.x ||
        one.y + one.height <= other.y ||
        other.y + other.height <= one.y
      expect(isApart, JSON.stringify([one, other])).toBe(true)
    }
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
  ).toBeLessThanOrEqual(0)
}

for (const [current, words, button] of [
  ['free', 'Asks nothing', 'Send it in “Full access” (asks nothing)'],
  [
    'edits',
    'Changes files without asking',
    'Send it in “Accept edits” (changes files without asking)',
  ],
] as const)
  test(`a picture goes along with a message that waits for “${words}”, at 320 pixels`, async ({
    page,
    create,
  }) => {
    await resize(page, { width: 320, height: 640 })
    const bench = await create()
    engine(bench, current, false, [[{ say: 'takes_pictures' }, Bench.until('go')], ...four])
    await bench.serve()
    await openTalk(page, bench)
    const add = press(page, 'Add a picture')
    const along = strip(page).getByRole('list', { name: 'Pictures that go along' })
    const inRow = [add, choice(page), press(page, 'Send')]
    await choosePictures(page, [png('till.png', 80, 40)])
    await expect(along).toContainText('80 × 40')
    await says(page, 'Mode not known yet')
    await isWhole(page)
    await fitTogether(page, field(page), ...inRow)
    await write(page, 'What is this?')
    await expect(waiting(page).getByRole('button', { name: /^Open “till.png”/ })).toBeVisible()
    await says(page, words)

    // The next one has a picture too, while the first still waits.
    await choosePictures(page, [png('next.png', 80, 40)])
    await expect(along).toContainText('80 × 40')
    await isWhole(page)
    await fitTogether(page, field(page), ...inRow)
    const height = () =>
      strip(page)
        .locator('.row')
        .evaluate((row) => row.getBoundingClientRect().height)
    const before = await height()
    await click(page, button)
    await expect(answers(page)).toContainText('takes_pictures')
    await expect(along.getByRole('listitem')).toHaveCount(1)
    // Now “Stop” stands there as well.
    await isWhole(page)
    await fitTogether(page, field(page), ...inRow, press(page, 'Stop'))
    // All of the buttons on one line, below the words, so the field gets no higher.
    expect(await height()).toBe(before)
    const middles = await Promise.all(
      [add, press(page, 'Send'), press(page, 'Stop')].map(async (part) => {
        const box = await part.boundingBox()
        return box ? box.y + box.height / 2 : Number.NaN
      }),
    )
    expect(Math.max(...middles) - Math.min(...middles)).toBeLessThan(2)
    const got = () => JSON.parse(readFileSync(bench.path('opencode.json'), 'utf8')).pictures
    expect(got()).toHaveLength(1)
    bench.let('go')
    await ended(bench, 1)
  })

test('one that asks before changes takes the first message at once', async ({ page, create }) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await says(page, 'Mode not known yet')
  await write(page, 'First')
  await expect(answers(page)).toHaveText('One.')
  await command(page, 'New conversation')
  await says(page, 'Asks before changes')
  await isWhole(page)
})

test('asking an engine for its models says its mode too, and another folder can have another one', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  // A person's own settings for this folder, which a private copy doesn't get.
  bench.write('shop/.gitignore', 'modes\n')
  bench.commit('shop')
  bench.write('shop/modes', settings('edits'))
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Asks before changes')
  await inList(
    page,
    'As in its settings: Asks before changes',
    'Asks before changes: it began so the last time that Flab heard it, in another place. A project can have settings of its own.',
  )

  await choosePlace(page, /^In my own folder/)
  await says(page, 'Asks before changes')
  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    'the engine began in the mode “Accept edits”, which changes files without asking, and the field said “Asks before changes”',
  )
  await expect(answers(page)).toHaveCount(0)
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Ask' })
  await page.keyboard.press('Escape')
  // A conversation that is there leaves out the one that asks before changes.
  await expect(how(page)).toHaveCount(0)
  await click(page, 'Send it in “Ask” (asks before changes)')
  await expect(answers(page)).toHaveText('One.')

  // Each place has its own from then on, and what was chosen isn't one of them.
  await command(page, 'New conversation')
  await choosePlace(page, /^In my own folder/)
  await says(page, 'Changes files without asking')
  await isWhole(page)
  await openChoice(page)
  await expect(mode.locator('option:checked')).toHaveText(
    'As in its settings: Changes files without asking',
  )
  const isCut = await mode.evaluate((one) => {
    const { width } = one.getBoundingClientRect()
    one.style.flex = 'none'
    one.style.maxWidth = 'none'
    return width < one.getBoundingClientRect().width - 1
  })
  expect(isCut).toBe(false)
  await page.keyboard.press('Escape')
  await choosePlace(page, /^In a private copy/)
  await says(page, 'Asks before changes')
})

test('an engine without modes says that it has none', async ({ page, create }) => {
  const bench = await create()
  engine(bench, null)
  await bench.serve()
  await openTalk(page, bench)
  await says(page, 'Mode not known yet')
  await ask(page)
  await says(page, 'No modes')
  await inList(page, 'As in its settings: none', 'No modes: it had none the last time')
  await write(page, 'First')
  await expect(answers(page)).toHaveText('One.')
  await says(page, 'No modes')

  // It got some since.
  bench.write('modes', settings('free'))
  await command(page, 'New conversation')
  await says(page, 'No modes')
  await write(page, 'Second')
  await expect(waiting(page)).toContainText(
    'which asks nothing, and the field said that it has none',
  )
  await expect(press(page, 'Send it in “Full access” (asks nothing)')).toBeVisible()
})

test('a mode that says nothing about asking is said as unknown, with its name as the engine’s', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'odd')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, silent('Careful'))
  await isWhole(page)
  await inList(
    page,
    'As in its settings: unknown how much it asks',
    `${silent('Careful')}: it began so the last time`,
  )
  await write(page, 'First')
  await expect(answers(page)).toHaveText('One.')
  await says(page, silent('Careful'))
  await inList(page, 'OpenCode doesn’t say how much it asks in this mode.')
})

for (const [what, name, seen] of [
  ['like a sentence of Flab', 'Asks before changes', 'Asks before changes'],
  ['in other letters', 'ASKS BEFORE CHANGES', 'ASKS BEFORE CHANGES'],
  ['with what nobody sees', 'Asks\u200b before\u2060 changes\u202e', 'Asks before changes'],
  ['out of its quotes', 'x”) Asks before changes (“y', 'x’) Asks before changes (‘y'],
] as const) {
  test(`a mode that an engine names ${what} is shown as a name of the engine`, async ({
    page,
    create,
  }) => {
    const bench = await create()
    engine(bench, 'ask')
    await bench.serve()
    await openTalk(page, bench)
    await ask(page)
    // Since then a repository or the engine has another one.
    const odd = { value: 'odd', name }
    bench.write('modes', JSON.stringify({ current: 'odd', choices: [...choices.slice(0, 3), odd] }))
    await write(page, 'First')
    await expect(waiting(page)).toContainText(
      `the engine began in the mode “${seen}”, which doesn't say how much it asks, and the field said “Asks before changes”`,
    )
    await expect(answers(page)).toHaveCount(0)
    // In the field Flab has quotes of its own, so only what stands around the name counts.
    const text = (await how(page).textContent()) ?? ''
    expect(text).toMatch(/^· Unknown how much it asks \(its mode “[^“”]+”\)$/)
    if (!name.includes('”')) expect(text).toBe(`· ${silent(seen)}`)
    await expect(press(page, sendsIn)).toHaveText(
      /^\s*Send it in “[^“”]+” \(unknown how much it asks\)\s*$/,
    )
    await click(page, sendsIn)
    await expect(answers(page)).toHaveText('One.')
  })
}

/** What Flab has of the conversation: how much waits, the turns, and what was chosen. */
async function kept(bench: Bench) {
  const [{ ref }] = (await bench.flab('conversations')).conversations
  const { waiting = [], turn = 0, chosen_mode, chosen_model } = await bench.flab('show', ref.id)
  return JSON.parse(JSON.stringify({ waiting: waiting.length, turn, chosen_mode, chosen_model }))
}

for (const again of ['sent again', 'sent again after the page is opened again'] as const)
  test(`a first message without an answer begins one conversation when its mode is known by then: ${again}`, async ({
    page,
    create,
  }) => {
    const bench = await create()
    engine(bench, 'free')
    await bench.serve()
    await openTalk(page, bench)
    await says(page, 'Mode not known yet')
    const begins = /\/api\/conversations$/
    const sent: { key: string; shown_mode?: { type: string } }[] = []
    page.on('request', (request) => {
      if (request.method() === 'POST' && begins.test(new URL(request.url()).pathname))
        sent.push(request.postDataJSON())
    })
    // Flab gets it, and its answer doesn't arrive.
    await page.route(begins, async (route) => {
      if (route.request().method() !== 'POST') return route.fallback()
      await route.fetch()
      await route.abort()
    })
    await write(page, 'First')
    const unsure = 'Flab didn’t answer, so your message may have arrived'
    await expect(strip(page)).toContainText(unsure)
    // By itself, the page asks once more.
    await expect.poll(() => sent.length).toBe(2)
    await expect.poll(async () => (await bench.flab('conversations')).conversations.length).toBe(1)
    await expect.poll(async () => (await kept(bench)).waiting).toBe(1)
    await expect(strip(page)).toContainText(unsure)

    if (again === 'sent again') {
      // Opening the list tells the page how the engine began for it. Nobody chose anything by that.
      await openChoice(page)
      await says(page, 'Asks nothing')
      await page.keyboard.press('Escape')
      await expect(strip(page)).toContainText(unsure)
    } else {
      await page.reload()
      await says(page, 'Asks nothing')
    }
    await expect(field(page)).toHaveValue('First')
    await page.unroute(begins)
    await click(page, 'Send')
    await expect(waiting(page)).toContainText('the engine began in the mode “Full access”')
    expect(sent).toHaveLength(3)
    expect(new Set(sent.map(({ key }) => key)).size).toBe(1)
    // What the field says by now makes it no other request.
    const now = again === 'sent again' ? 'unknown' : 'mode'
    expect(sent.map((one) => one.shown_mode?.type)).toEqual(['unknown', 'unknown', now])
    expect((await bench.flab('conversations')).conversations).toHaveLength(1)
    expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
    await expect(answers(page)).toHaveCount(0)
  })

const wait =
  'You can choose a mode as soon as OpenCode has started. To choose before that, take the message back.'

/** The engine starts for the first message, and doesn’t come before `go` is there. */
async function startsFor(page: Page, bench: Bench) {
  engine(bench, 'ask', true)
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Asks before changes')
  rmSync(bench.path('go'))
  bench.write('modes', settings('free'))
  await write(page, 'First')
  await expect(waiting(page)).toContainText('Waits for the engine')
}

test('while the engine starts for a message, no key on the list of modes reaches Flab', async ({
  page,
  create,
}) => {
  const bench = await create()
  await startsFor(page, bench)
  const chosen: string[] = []
  page.on('request', (request) => {
    const said = request.postData() ?? ''
    if (/\/api\/conversations\//.test(request.url()) && said.includes('"mode"')) chosen.push(said)
  })
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.focus()
  // In one browser the arrow chooses at once, and in another the first letter does.
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('f')
  await expect(mode).toBeDisabled()
  await expect(menu(page)).toContainText(wait)
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
  bench.let('go')
  await expect(press(page, sendsIn)).toHaveText('Send it in “Full access” (asks nothing)')
  expect(chosen).toEqual([])
  expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
  await expect(answers(page)).toHaveCount(0)

  // Now it can be chosen, and the button sends it.
  await openChoice(page)
  await expect(menu(page)).not.toContainText(wait)
  await mode.selectOption({ label: 'Accept edits' })
  await page.keyboard.press('Escape')
  await click(page, 'Send it in “Accept edits” (changes files without asking)')
  await expect(answers(page)).toHaveText('One.')
  await says(page, 'Changes files without asking')
})

test('a message that waits for the engine can be taken back, to choose a mode first', async ({
  page,
  create,
}) => {
  const bench = await create()
  await startsFor(page, bench)
  await click(page, /^Take back /)
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('First')
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await expect(mode).toBeEnabled()
  await expect(menu(page)).not.toContainText(wait)
  await mode.selectOption({ label: 'Accept edits' })
  await page.keyboard.press('Escape')
  await says(page, 'Changes files without asking')
  await click(page, 'Send')
  bench.let('go')
  await expect(answers(page)).toHaveText('One.')
  await says(page, 'Changes files without asking')
})

test('a model that is chosen after a mode sends nothing that waits', async ({ page, create }) => {
  const bench = await create()
  engine(bench, 'free')
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Accept edits' })
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await expect(menu(page)).toHaveCount(0)
  await expect(choice(page)).toContainText('Anthropic Large')
  await says(page, 'Changes files without asking')
  const button = press(page, 'Send it in “Accept edits” (changes files without asking)')
  await expect(button).toBeEnabled()
  expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
  await expect(answers(page)).toHaveCount(0)
  await openChoice(page)
  await expect(mode).toHaveValue('edits')
  await expect(menu(page)).toContainText('Your message still waits. The button beside it sends it.')
  await page.keyboard.press('Escape')

  // The button sends it with both.
  await button.click()
  await expect(answers(page)).toHaveText('One.')
  await says(page, 'Changes files without asking')
  const [{ ref }] = (await bench.flab('conversations')).conversations
  const now = await bench.flab('show', ref.id)
  expect([now.model, now.mode.mode]).toEqual(['anthropic/large', 'edits'])
})

test('while Flab takes a message, the list of modes is off', async ({ page, create }) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  const { promise, resolve: answer } = Promise.withResolvers<void>()
  await page.route(/\/api\/conversations(\/[^/]+\/messages)?$/, async (route) => {
    if (route.request().method() === 'POST') await promise
    await route.fallback()
  })
  await write(page, 'First')
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await expect(mode).toBeDisabled()
  await page.keyboard.press('Escape')
  answer()
  await expect(answers(page)).toHaveText('One.')
  await openChoice(page)
  await expect(mode).toBeEnabled()
})

test('sending again after no answer keeps the mode that was chosen since', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  bench.write('modes', settings('edits'))
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Full access' })
  await page.keyboard.press('Escape')
  await expect(waiting(page)).toContainText('If you send another message, what waits goes too.')

  // Flab gets the mode and the message, and its answer to the message doesn’t arrive.
  let isLost = true
  await page.route(/\/api\/conversations\/[^/]+\/messages$/, async (route) => {
    if (!isLost) return route.fallback()
    await route.fetch()
    await route.abort()
  })
  await write(page, 'Second')
  await expect(answers(page).last()).toHaveText('Two.')
  await expect(strip(page)).toContainText('Flab didn’t answer, so your message may have arrived')
  await expect(field(page)).toHaveValue('Second')
  await says(page, 'Asks nothing')

  await openChoice(page)
  await mode.selectOption({ label: 'Ask' })
  const counts = async () => {
    const [{ ref }] = (await bench.flab('conversations')).conversations
    const { chosen_mode, mode } = await bench.flab('show', ref.id)
    return chosen_mode ?? mode.mode
  }
  await expect.poll(counts).toBe('ask')
  await page.keyboard.press('Escape')
  isLost = false
  await click(page, 'Send')
  await expect(field(page)).toHaveValue('')
  expect(await counts()).toBe('ask')
  await openChoice(page)
  await expect(mode).toHaveValue('ask')
  await page.keyboard.press('Escape')
  await write(page, 'Third')
  // It went once, or this would be the fourth.
  await expect(answers(page).last()).toHaveText('Three.')
  await expect(answers(page)).toHaveCount(3)
})

test('a key on the closed list of modes chooses one, and sends nothing that waits', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  bench.write('modes', settings('edits'))
  await write(page, 'First')
  await expect(press(page, sendsIn)).toHaveText(
    'Send it in “Accept edits” (changes files without asking)',
  )
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await expect(mode).toHaveValue('edits')
  await mode.focus()
  // The first letter chooses in a closed list in every browser. An arrow opens it in some.
  await page.keyboard.press('f')
  await expect(mode).toHaveValue('free')
  await expect(menu(page)).toContainText('Your message still waits. The button beside it sends it.')
  await says(page, 'Asks nothing')
  await page.keyboard.press('Escape')
  await expect(press(page, sendsIn)).toHaveText('Send it in “Full access” (asks nothing)')
  // Flab has heard nothing of it, and nothing went out.
  expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
  await expect(answers(page)).toHaveCount(0)

  const button = press(page, sendsIn)
  await expect(button).toBeEnabled()
  await button.press('Enter')
  await expect(answers(page)).toHaveText('One.')
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await says(page, 'Asks nothing')
})

test('the button says how many messages it sends, and another message goes in the chosen mode too', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'free')
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(press(page, 'Send it in “Full access” (asks nothing)')).toBeVisible()
  await write(page, 'Second')
  await expect(press(page, 'Send both in “Full access” (asks nothing)')).toBeVisible()
  await write(page, 'Third')
  await expect(press(page, 'Send all 3 in “Full access” (asks nothing)')).toBeVisible()
  await expect(answers(page)).toHaveCount(0)

  // “Send” names the mode beside it, as the button does.
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Ask' })
  await page.keyboard.press('Escape')
  await expect(press(page, 'Send all 3 in “Ask” (asks before changes)')).toBeVisible()
  await expect(answers(page)).toHaveCount(0)
  await write(page, 'Fourth')
  await expect(answers(page).last()).toHaveText('Four.')
  await openChoice(page)
  await expect(mode).toHaveValue('ask')
})

test('a mode chosen for a message that is taken back counts for the next one', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'free')
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Ask' })
  await page.keyboard.press('Escape')
  await click(page, /^Take back /)
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('First')
  await expect(how(page)).toHaveCount(0)
  await openChoice(page)
  await expect(mode).toHaveValue('ask')
  await page.keyboard.press('Escape')
  await click(page, 'Send')
  await expect(answers(page)).toHaveText('One.')
})

test('a message for an engine that lost its modes can be taken back', async ({ page, create }) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Asks before changes')
  bench.write('modes', settings(null))
  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    'the engine has no modes now, and the field said “Asks before changes”. Take it back',
  )
  await expect(press(page, sendsIn)).toHaveCount(0)
  await says(page, 'No modes')
  // Those that it had before can't be chosen.
  await openChoice(page)
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
  await expect(menu(page).getByRole('combobox', { name: /^Mode\b/ })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await click(page, /^Take back /)
  await expect(field(page)).toHaveValue('First')
})

/** The list is there, without a mode to choose. */
async function offersNoModes(page: Page) {
  await openChoice(page)
  await expect(menu(page).getByRole('listbox', { name: 'Model' })).toBeVisible()
  await expect(menu(page).getByRole('combobox', { name: /^Mode\b/ })).toHaveCount(0)
  await page.keyboard.press('Escape')
}

test('an engine that lost its modes before it was given the chosen one offers none', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Accept edits' })
  await page.keyboard.press('Escape')
  bench.write('modes', settings(null))
  await write(page, 'First')
  await expect(waiting(page)).toContainText("the engine doesn't take the mode “edits”")
  await expect(waiting(page)).toContainText('Take it back, and begin a new conversation with it.')
  await offersNoModes(page)
  expect(await kept(bench)).toMatchObject({ waiting: 1, turn: 0 })
})

test('an engine without modes that doesn’t take the chosen model offers none', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await openChoice(page)
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await expect(choice(page)).toContainText('Anthropic Large')
  bench.write('modes', settings(null))
  const left = [{ value: 'openai/middle', name: 'OpenAI Middle' }]
  bench.write('opencode.models', JSON.stringify({ current: 'openai/middle', choices: left }))
  await write(page, 'First')
  await expect(waiting(page)).toContainText('OpenCode doesn’t have the model anthropic/large')
  await says(page, 'No modes')
  await offersNoModes(page)
  expect(await kept(bench)).toMatchObject({ waiting: 1, turn: 0 })
})

test('an engine that lost its modes offers none, also if an earlier conversation had them', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(answers(page)).toHaveText('One.')
  await ended(bench, 1)
  bench.write('modes', settings(null))
  await command(page, 'New conversation')
  await says(page, 'Asks before changes')
  await write(page, 'Second')
  await expect(waiting(page)).toContainText('the engine has no modes now')
  await says(page, 'No modes')
  await offersNoModes(page)
})

test('a conversation of an older Flab, which kept no list of modes, offers those of the engine', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  const old = await bench.talk('First')
  const other = await bench.talk('Second')
  for (const id of [old, other])
    await expect
      .poll(
        async () => {
          const { state, turn, runner } = await bench.flab('show', id)
          return { state, turn, runner }
        },
        { timeout: 30_000 },
      )
      .toEqual({ state: 'ready', turn: 1, runner: false })
  const file = join(bench.data, 'conversations', old, 'events.jsonl')
  const events = readFileSync(file, 'utf8').split('\n')
  const without = events.filter(Boolean).map((event) => {
    const { modes: _, ...rest } = JSON.parse(event)
    return JSON.stringify(rest)
  })
  writeFileSync(file, `${without.join('\n')}\n`)
  const { opened } = await bench.flab('show', old)
  expect([opened.mode, opened.modes]).toEqual(['ask', undefined])

  await bench.serve()
  await openTalk(page, bench)
  await choose(page, 'First')
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await expect(mode).toHaveValue('ask')
  await expect(mode.getByRole('option')).toHaveCount(choices.length)
})

test('a model that is chosen after a mode says nothing of the context before Flab has it', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask', false, [[{ say: 'One.' }, uses(82_000)], [{ say: 'Two.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await expect(line(page)).toBeVisible()
  const [{ ref }] = (await bench.flab('conversations')).conversations
  await expect
    .poll(async () => (await bench.flab('show', ref.id)).runner, { timeout: 30_000 })
    .toBeFalsy()
  // It comes back without the mode that it had.
  const others = choices.filter(({ value }) => value !== 'ask')
  bench.write('modes', JSON.stringify({ current: 'edits', choices: others }))
  await write(page, 'Second')
  await expect(waiting(page)).toContainText("doesn't go back to the mode “Ask”")
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await mode.selectOption({ label: 'Accept edits' })
  await expect(menu(page)).toContainText('Context: 82% full')
  await menu(page)
    .getByRole('option', { name: /^Local Large/ })
    .click()
  await expect(choice(page)).toContainText('Local Large')
  await expect(line(page)).toHaveCount(0)
  await openChoice(page)
  await expect(menu(page)).toContainText('Context: not known')
  await page.keyboard.press('Escape')
  await click(page, 'Send it in “Accept edits” (changes files without asking)')
  await expect(answers(page).last()).toHaveText('Two.')
})

/** How much the lower edge of the list is covered, because there is more below. */
const fades = (page: Page) =>
  menu(page).evaluate((list) => Number(getComputedStyle(list, '::after').opacity))
const toItsEnd = (page: Page) => menu(page).evaluate((list) => list.scrollTo(0, list.scrollHeight))

test('the list fades where more is below, as the mode is in a low window', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'free')
  const opencode = [...withModels(bench, 'opencode', four), `modes=${bench.path('modes')}`]
  bench.changeSettings({ engines: { opencode, other: withModels(bench, 'other') } })
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await resize(page, { width: 320, height: 600 })
  await openChoice(page)
  const mode = menu(page).getByRole('combobox', { name: /^Mode\b/ })
  await expect(mode).not.toBeInViewport()
  await expect.poll(() => fades(page)).toBe(1)
  // It begins at its top.
  await expect(menu(page).getByRole('radio', { name: 'OpenCode' })).toBeInViewport({ ratio: 1 })
  await toItsEnd(page)
  await expect(mode).toBeInViewport({ ratio: 1 })
  await expect.poll(() => fades(page)).toBe(0)
})

/** Where the cards, the text and the buttons are, and in how many lines the words of the mode are. */
const places = (page: Page) =>
  strip(page).evaluate((strip) => {
    const words = strip.querySelector('.how') as HTMLElement
    const box = (part: string) => strip.querySelector(part)?.getBoundingClientRect()
    return {
      lines: Math.round(words.offsetHeight / Number.parseFloat(getComputedStyle(words).lineHeight)),
      row: box('.row')?.height,
      text: box('textarea')?.top,
      cards: box('[aria-label="What goes along"]')?.bottom,
    }
  })

test('a longer name on the button beside the mode moves neither the field nor the cards', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await add(bench, 'Round')
  await add(bench, 'Send the receipt to everybody who has bought something')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await chooseItem(page, /^Round/)
  await command(page, 'New conversation')
  await click(page, 'Add Work item: Round')
  const remove = strip(page).getByRole('button', { name: /^Remove “/ })
  await expect(remove).toHaveAttribute('aria-disabled', 'false')
  await says(page, 'Mode not known yet')
  // How wide letters are is another thing on each computer. Here the words just fit on one line.
  await how(page).evaluate((words) => {
    const line = Number.parseFloat(getComputedStyle(words).lineHeight)
    for (let less = 0; less < 3 && words.getBoundingClientRect().height > line + 1; less += 0.05)
      words.style.letterSpacing = `${-less}px`
  })
  await expect(remove).toHaveAttribute('aria-disabled', 'false')
  const before = await places(page)
  expect(before.lines).toBe(1)
  await remove.evaluate((button) => {
    const waits: (string | null)[] = []
    new MutationObserver(() => waits.push(button.getAttribute('aria-disabled'))).observe(button, {
      attributeFilter: ['aria-disabled'],
    })
    Object.assign(window, { waits })
  })
  await chooseItem(page, /^Send the receipt/)
  await expect(press(page, /^Add (?!a picture)/)).toHaveAccessibleName(/Send the receipt/)
  // That name gives way, and the words of the mode stay as they are.
  expect(await places(page)).toEqual(before)
  // Once “Add” counts again, “Remove” would have waited too, if it had moved.
  await expect(press(page, /^Add (?!a picture)/)).toHaveAttribute('aria-disabled', 'false')
  expect(await page.evaluate(() => (window as unknown as { waits: unknown[] }).waits)).toEqual([])
})

/** What the field can say of a mode, and what to choose for it. Without a name it is the engine’s own. */
const every = [
  [undefined, 'No modes'],
  ['Ask', 'Asks before changes'],
  ['Accept edits', 'Changes files without asking'],
  ['Full access', 'Asks nothing'],
  ['Careful, and as it was agreed', 'Unknown how much it asks'],
] as const

/** The heights of the row, and where something in it is cut or stands over something else. */
const atEach = (page: Page, windows: boolean) =>
  strip(page).evaluate(async (strip, windows) => {
    const heights = new Set<number>()
    const wrong: string[] = []
    const row = strip.querySelector('.row') as HTMLElement
    const widths = windows
      ? [innerWidth]
      : Array.from({ length: 63 }, (_, index) => 280 + index * 10)
    for (const width of widths) {
      if (!windows) strip.style.width = `${width}px`
      heights.add(row.getBoundingClientRect().height)
      const words = strip.querySelector('.how') as HTMLElement
      // In a panel of 280 px with everything in the row, there isn’t room for all of it.
      if (width >= 320 && words.scrollHeight > words.clientHeight)
        wrong.push(`${width}: the mode is cut`)
      const boxes = [...row.querySelectorAll('button:not([popover] *)')]
        .map((one) => one.getBoundingClientRect())
        .filter((box) => box.width > 0)
      for (const [index, one] of boxes.entries())
        for (const two of boxes.slice(index + 1))
          if (
            one.left < two.right - 0.1 &&
            two.left < one.right - 0.1 &&
            one.top < two.bottom - 0.1 &&
            two.top < one.bottom - 0.1
          )
            wrong.push(`${width}: one button is over another`)
    }
    strip.style.width = ''
    return { heights: [...heights], wrong }
  }, windows)

const phones = [320, 360, 390, 430, 600, 740]

test('the row of the field is as high at every width, whatever it says of the mode', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await add(bench, 'Send the receipt to everybody who has bought something')
  engine(bench, null)
  await bench.serve(undefined, [])
  await bench.open(page)
  await goToWork(page)
  await chooseItem(page, /^Send the receipt/)
  await command(page, 'New conversation')
  await expect(press(page, /^Add Work item/)).toBeVisible()
  await says(page, 'Mode not known yet')

  const all = { panel: new Set<number>(), phone: new Set<number>() }
  const look = async () => {
    const { heights, wrong } = await atEach(page, false)
    for (const height of heights) all.panel.add(height)
    for (const width of phones) {
      await resize(page, { width, height: 740 })
      const seen = await atEach(page, true)
      for (const height of seen.heights) all.phone.add(height)
      wrong.push(...seen.wrong)
    }
    await resize(page, { width: 1360, height: 820 })
    return wrong
  }
  expect(await look(), 'not known').toEqual([])
  await ask(page)
  for (const [name, words] of every) {
    if (name === 'Ask') {
      const odd = { value: 'odd', name: 'Careful, and as it was agreed' }
      bench.write(
        'modes',
        JSON.stringify({ current: 'ask', choices: [...choices.slice(0, 3), odd] }),
      )
      await ask(page)
    }
    if (name) {
      await openChoice(page)
      await menu(page)
        .getByRole('combobox', { name: /^Mode\b/ })
        .selectOption({ label: name })
      await page.keyboard.press('Escape')
    }
    await expect(how(page)).toContainText(`· ${words}`)
    expect(await look(), words).toEqual([])
  }
  expect([...all.panel]).toHaveLength(1)
  expect([...all.phone]).toHaveLength(1)
})

test('“Stop” takes no word of the mode and no height, with something selected', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await add(bench, 'Send the receipt to everybody who has bought something')
  engine(bench, 'edits', false, [[{ say: 'One.' }, Bench.until('go')]])
  await bench.serve()
  await bench.open(page)
  await goToWork(page)
  await chooseItem(page, /^Send the receipt/)
  await command(page, 'New conversation')
  await write(page, 'First')
  const stop = press(page, 'Stop')
  await expect(stop).toBeVisible()
  await expect(press(page, /^Add Work item/)).toBeVisible()
  await expect(how(page)).toContainText('Changes files without asking')
  const panel = await atEach(page, false)
  const seen: number[] = []
  for (const width of phones) {
    await resize(page, { width, height: 740 })
    const { heights, wrong } = await atEach(page, true)
    seen.push(...heights)
    panel.wrong.push(...wrong)
  }
  await resize(page, { width: 1360, height: 820 })
  expect(panel.wrong).toEqual([])
  bench.let('go')
  await expect(stop).toHaveCount(0)
  expect(panel.heights).toEqual((await atEach(page, false)).heights)
  expect(new Set(seen).size).toBe(1)
})

test('on a phone the field is as high with the words of the mode on one line as on two', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Asks before changes')
  for (const width of [390, 320]) {
    await resize(page, { width, height: 640 })
    const seen: Awaited<ReturnType<typeof places>>[] = []
    for (const letters of ['-2px', '12px']) {
      await how(page).evaluate((words, letters) => {
        words.style.letterSpacing = letters
      }, letters)
      seen.push(await places(page))
    }
    expect(seen, `${width}`).toEqual([
      { ...seen[0], lines: 1 },
      { ...seen[0], lines: 2 },
    ])
  }
})

test('the list has the engine, the context, the models, the mode and the commands in this order', async ({
  page,
  create,
}) => {
  const bench = await create()
  const commands = offers([{ name: 'review', description: 'Looks at what was changed' }])
  engine(bench, 'ask', false, [[{ say: 'One.' }, commands, uses(64_200)]])
  await page.route(/\/api\/engines\/opencode$/, (route) =>
    route.fulfill({
      json: {
        name: 'OpenCode',
        sign_in_with: 'opencode auth login',
        version: '1.0.0',
        tried: { state: 'other', versions: ['0.9.0'] },
        signed_in: true,
      },
    }),
  )
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  const parts = [
    menu(page).getByText('Version 1.0.0'),
    menu(page).getByText('Context: 64% full'),
    menu(page).getByRole('combobox', { name: 'Model', exact: true }),
    menu(page).getByRole('listbox', { name: 'Model' }),
    menu(page).getByRole('combobox', { name: /^Mode\b/ }),
    menu(page).getByRole('button', { name: /^Ask (OpenCode for its models|again)$/ }),
    whatTheyDo(page),
  ]
  for (const [width, height] of [
    [1280, 800],
    [700, 900],
    [390, 844],
    [320, 640],
  ] as const) {
    await resize(page, { width, height })
    await openChoice(page)
    const tops: number[] = []
    for (const part of parts) tops.push((await part.boundingBox())?.y ?? Number.NaN)
    expect(tops, `${width}`).toEqual([...tops].sort((a, b) => a - b))
    // There is room to choose a model, and everything can be reached.
    expect((await parts[3]?.boundingBox())?.height, `${width}`).toBeGreaterThanOrEqual(96)
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    for (const part of [parts[0], parts[1], parts[4], parts[6]]) {
      await part?.scrollIntoViewIfNeeded()
      await expect(part as Locator).toBeInViewport({ ratio: 0.99 })
    }
    await toItsEnd(page)
    await expect.poll(() => fades(page), `${width}`).toBe(0)
    // The keyboard goes the same way. A browser can stop at the list of models too, to move it.
    await parts[2]?.focus()
    const stops: string[] = []
    for (let presses = 0; presses < 4; presses += 1) {
      await page.keyboard.press('Tab')
      const at = await page.evaluate(() => {
        const now = document.activeElement
        return now?.tagName === 'SELECT' ? 'Mode' : now?.tagName === 'BUTTON' && now.textContent
      })
      if (at) stops.push(at.trim())
      if (at && /commands do/.test(at)) break
    }
    expect(stops, `${width}`).toEqual([
      'Mode',
      expect.stringMatching(/^Ask /),
      expect.stringContaining('What its commands do'),
    ])
    await page.keyboard.press('Escape')
    await expect(menu(page)).toHaveCount(0)
  }
})
