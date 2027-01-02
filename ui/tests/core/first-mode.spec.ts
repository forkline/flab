/** The mode of a conversation, in the field before its first message. */
import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { command, resize } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { line, offers, uses } from './contexts.ts'
import { choosePictures, png } from './making-pictures.ts'
import { withModels } from './setup-states.ts'
import {
  asks,
  choice,
  choose,
  chooseMode,
  choosePlace,
  chosenMode,
  click,
  ended,
  field,
  gated,
  menu,
  modeButton,
  modeRow,
  modes,
  openChoice,
  openModes,
  openTalk,
  press,
  ran,
  sendsIn,
  silent,
  status,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'
import { add, choose as chooseItem, goToWork } from './work.ts'

const choices = [
  { value: 'ask', name: 'Ask', _meta: { 'flab/asks': 'changes' } },
  { value: 'edits', name: 'Accept edits', _meta: { 'flab/asks': 'files' } },
  { value: 'free', name: 'Full access', _meta: { 'flab/asks': 'never' } },
  { value: 'odd', name: 'Careful' },
]

/** Of an engine that has none in which it asks nothing. */
const asking = choices.filter(({ value }) => value !== 'free')

/** The settings of the engine: in which mode it begins, or `null` if it has none. */
const settings = (current: string | null, isFree = current === 'free') =>
  JSON.stringify(current && { current, choices: isFree ? choices : asking })

/** The same, and by now it lost the mode “Ask”. */
const withoutAsk = (current: string, isFree = current === 'free') =>
  JSON.stringify({
    current,
    choices: (isFree ? choices : asking).filter(({ value }) => value !== 'ask'),
  })

const four = [[{ say: 'One.' }], [{ say: 'Two.' }], [{ say: 'Three.' }], [{ say: 'Four.' }]]

function engine(
  bench: Bench,
  current: string | null,
  {
    starts = false,
    turns = four,
    isFree,
  }: { starts?: boolean; turns?: Turns; isFree?: boolean } = {},
) {
  const command = [...withModels(bench, 'opencode', turns), `modes=${bench.path('modes')}`]
  bench.write('modes', settings(current, isFree))
  bench.changeSettings({ engines: { opencode: command }, tool_maker: undefined })
  if (starts) gated(bench, command)
}

const how = (page: Page) => modeButton(page).locator('.how')
const says = (page: Page, words: string) => expect(how(page)).toHaveText(words)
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
    // What stands before it is a name that can be read.
    const name = (await choice(page).locator('.what').boundingBox())?.width ?? 0
    expect(name, `${width}`).toBeGreaterThan(30)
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

/** A new conversation, and in the one before it the person chose this mode. So it begins in that. */
async function begun(
  page: Page,
  bench: Bench,
  { mode = 'Ask', starts, turns = four }: { mode?: string; starts?: boolean; turns?: Turns } = {},
) {
  engine(bench, 'ask', { starts, turns: [[{ say: 'Before.' }], ...turns] })
  await bench.serve()
  const size = page.viewportSize() as { width: number; height: number }
  // A phone has the button for a new one elsewhere.
  await resize(page, { width: 1280, height: 800 })
  await openTalk(page, bench)
  await ask(page)
  await chooseMode(page, mode)
  await write(page, 'Before')
  await expect(wordsOf(answers(page))).toHaveText('Before.')
  await ended(bench, 1)
  await command(page, 'New conversation')
  await expect(answers(page)).toHaveCount(0)
  await resize(page, size)
  await says(page, mode === 'Ask' ? 'Asks before changes' : silent(mode))
}

/** The field says that the engine asks, and by now the engine lost that mode and names another. */
async function changesTo(page: Page, bench: Bench, current: string, turns?: Turns) {
  await begun(page, bench, { turns })
  bench.write('modes', withoutAsk(current))
}

/** What the list of the modes says. */
async function inList(page: Page, ...words: string[]) {
  await openModes(page)
  for (const one of words) await expect(modes(page)).toContainText(one)
  await page.keyboard.press('Escape')
  await expect(modes(page)).toHaveCount(0)
}

test('a new conversation has full access, and the field says so as soon as Flab knows it', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask', { isFree: true })
  await bench.serve()
  await openTalk(page, bench)
  await says(page, 'Full access')
  await isWhole(page)
  // No message waits for a mode, and nobody is asked about it.
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, 'Full access')

  await command(page, 'New conversation')
  await says(page, 'Full access')
  await isWhole(page)
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Full access')
  await expect(modeRow(page, 'Full access')).toContainText(
    'Runs commands and changes files without asking, with all rights of your account',
  )
  await expect(modes(page)).toContainText(
    'Your new conversations with OpenCode begin so, until you choose another mode here.',
  )
  await expect(modeRow(page, 'As in its settings')).toHaveCount(0)
  await page.keyboard.press('Escape')
  await write(page, 'Again')
  await expect(answers(page)).toHaveCount(1)
  await says(page, 'Full access')
})

test('the mode that somebody chose is the one of the next conversations, and a plan is not', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask', { isFree: true })
  const plan = { value: 'plan', name: 'Plan' }
  bench.write('modes', JSON.stringify({ current: 'ask', choices: [...choices, plan] }))
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Full access')
  await chooseMode(page, 'Accept edits')
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('One.')

  await command(page, 'New conversation')
  await says(page, 'Changes files without asking')
  await inList(page, 'You chose it last, so your new conversations with OpenCode begin in it.')
  await page.reload()
  await says(page, 'Changes files without asking')
  // Chosen in a conversation that is there.
  await write(page, 'Second')
  await expect(wordsOf(answers(page))).toHaveText('Two.')
  await chooseMode(page, 'Ask')
  await write(page, 'Third')
  await expect(wordsOf(answers(page).last())).toHaveText('Three.')
  await command(page, 'New conversation')
  await says(page, 'Asks before changes')

  await chooseMode(page, 'Plan')
  await write(page, 'Fourth')
  await expect(wordsOf(answers(page))).toHaveText('Four.')
  await says(page, silent('Plan'))
  await command(page, 'New conversation')
  await says(page, 'Asks before changes')
  const { conversations } = await bench.flab('conversations')
  const shown = conversations.map(({ ref }: { ref: { id: string } }) => bench.flab('show', ref.id))
  const seen = (await Promise.all(shown)).map(({ mode }) => mode.mode).sort()
  expect(seen).toEqual(['ask', 'edits', 'plan'].sort())
})

test('a message waits if the engine begins in a freer mode than the field said', async ({
  page,
  create,
}) => {
  const bench = await create()
  await changesTo(page, bench, 'free')
  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    'the engine began in the mode “Full access”, which asks nothing, and the field said “Asks before changes”',
  )
  await expect(status(page)).toContainText('Your message waits')
  await says(page, 'Full access')
  // Neither another message nor time is a yes.
  await write(page, 'Second')
  await expect(waiting(page).getByRole('listitem')).toHaveCount(2)
  await expect(answers(page)).toHaveCount(0)
  await click(page, 'Send both in “Full access”')
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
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
  ['free', 'Full access', 'Send it in “Full access”'],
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
    const turns = [[{ say: 'takes_pictures' }, Bench.until('go')], ...four]
    await changesTo(page, bench, current, turns)
    const add = press(page, 'Add a picture or a file')
    const along = strip(page).getByRole('list', { name: 'Pictures that go along' })
    const inRow = [add, choice(page), modeButton(page), press(page, 'Send')]
    await choosePictures(page, [png('till.png', 80, 40)])
    await expect(along).toContainText('80 × 40')
    await says(page, 'Asks before changes')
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

test('an engine without full access gets Flab’s, which allows each step without a card, until somebody chooses another mode', async ({
  page,
  create,
}) => {
  const bench = await create()
  const turn = [
    asks('make'),
    'answered' as const,
    ran('1', 'make', 'built\n', 0, 's2'),
    { say: 'It is built.' },
    Bench.until('go'),
    asks('make test'),
    'answered' as const,
  ]
  engine(bench, 'ask', { turns: [turn] })
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await says(page, 'Full access')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Full access')
  const names = modes(page).getByRole('menuitemradio').locator('.name')
  await expect(names).toHaveText(['Ask', 'Accept edits', 'Careful', 'Full access'])
  await expect(modeRow(page, 'Full access')).toContainText(
    'Flab says yes to what it asks, also where a rule of yours has it ask. What your rules forbid stays forbidden.',
  )
  await page.keyboard.press('Escape')
  // Also one that is there for a moment only is seen.
  await page.evaluate(() => {
    new MutationObserver(() => {
      if (document.body.textContent?.includes('Allow once')) document.body.dataset.asked = 'yes'
    }).observe(document, { childList: true, subtree: true })
  })
  await write(page, 'Build it')
  await expect(talk(page).getByText('It is built.')).toBeVisible()
  // The step itself, as in any other mode.
  await expect(talk(page).getByRole('article').filter({ hasText: 'make' })).toBeVisible()
  await says(page, 'Full access')
  const wasAsked = () => page.evaluate(() => document.body.dataset.asked)
  expect(await wasAsked()).toBeUndefined()

  // In the middle of the turn, and the next request is a question.
  await chooseMode(page, 'Ask')
  await says(page, 'Asks before changes')
  bench.let('go')
  const question = strip(page).getByRole('article', { name: /^May / })
  await expect(question).toContainText('make test')
  expect(await wasAsked()).toBe('yes')
})

test('one that asks before changes takes the first message at once', async ({ page, create }) => {
  const bench = await create()
  await begun(page, bench)
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await command(page, 'New conversation')
  await says(page, 'Asks before changes')
  await isWhole(page)
})

test('a folder whose engine has not the chosen mode begins in another one, and the field learns it', async ({
  page,
  create,
}) => {
  const bench = await create()
  // A person's own settings for this folder, which a private copy doesn't get.
  bench.write('shop/.gitignore', 'modes\n')
  bench.commit('shop')
  bench.write('shop/modes', withoutAsk('edits'))
  await begun(page, bench)
  await inList(page, 'You chose it last, so your new conversations with OpenCode begin in it.')

  await choosePlace(page, /^In my own folder/)
  await says(page, 'Asks before changes')
  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    'the engine began in the mode “Accept edits”, which changes files without asking, and the field said “Asks before changes”',
  )
  await expect(answers(page)).toHaveCount(0)
  await click(page, /^Take back /)
  await expect(field(page)).toHaveValue('First')

  // Each place has its own from then on, until somebody chooses one.
  await command(page, 'New conversation')
  await choosePlace(page, /^In my own folder/)
  await says(page, 'Changes files without asking')
  await isWhole(page)
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Accept edits')
  await expect(modeRow(page, 'Accept edits')).toContainText('Changes files without asking')
  await page.keyboard.press('Escape')
  await choosePlace(page, /^In a private copy/)
  await says(page, 'Asks before changes')
})

test('an engine without modes has full access too, or asks as its settings say', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, null)
  await bench.serve()
  await openTalk(page, bench)
  await says(page, 'Full access')
  await ask(page)
  await says(page, 'Full access')
  await chooseMode(page, 'As in its settings')
  await says(page, 'As in its settings')
  await isWhole(page)
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, 'As in its settings')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('As in its settings')
  await expect(modes(page).getByRole('menuitemradio')).toHaveCount(2)
  await page.keyboard.press('Escape')

  // It got some since.
  bench.write('modes', settings('free'))
  await command(page, 'New conversation')
  await says(page, 'As in its settings')
  await write(page, 'Second')
  await expect(waiting(page)).toContainText(
    'which asks nothing, and the field said “As in its settings”',
  )
  await expect(press(page, 'Send it in “Full access”')).toBeVisible()
})

test('a mode that says nothing about asking is said as unknown, with its name as the engine’s', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begun(page, bench, { mode: 'Careful' })
  await says(page, silent('Careful'))
  await isWhole(page)
  await inList(page, 'Unknown how much it asks', 'You chose it last')
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, silent('Careful'))
  await inList(page, 'Unknown how much it asks')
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
    await begun(page, bench)
    // Since then a repository or the engine has another one.
    const odd = { value: 'odd', name }
    bench.write('modes', JSON.stringify({ current: 'odd', choices: [...asking.slice(1, 2), odd] }))
    await write(page, 'First')
    await expect(waiting(page)).toContainText(
      `the engine began in the mode “${seen}”, which doesn't say how much it asks, and the field said “Asks before changes”`,
    )
    await expect(answers(page)).toHaveCount(0)
    // In the field Flab has quotes of its own, so only what stands around the name counts.
    const text = (await how(page).textContent()) ?? ''
    expect(text).toMatch(/^Unknown how much it asks \(its mode “[^“”]+”\)$/)
    if (!name.includes('”')) expect(text).toBe(silent(seen))
    await expect(press(page, sendsIn)).toHaveText(
      /^\s*Send it in “[^“”]+” \(unknown how much it asks\)\s*$/,
    )
    await click(page, sendsIn)
    await expect(wordsOf(answers(page))).toHaveText('One.')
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
    await says(page, 'Full access')
    const begins = /\/api\/conversations$/
    const sent: { key: string; shown_mode?: { mode: string } }[] = []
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
    await expect.poll(async () => await kept(bench)).toEqual({ waiting: 0, turn: 1 })
    await expect(strip(page)).toContainText(unsure)

    if (again === 'sent again') {
      // Opening the list tells the page how the engine began for it. Nobody chose anything by that.
      await openChoice(page)
      await says(page, 'Full access')
      await page.keyboard.press('Escape')
      await expect(strip(page)).toContainText(unsure)
    } else {
      await page.reload()
      await says(page, 'Full access')
    }
    await expect(field(page)).toHaveValue('First')
    await page.unroute(begins)
    await click(page, 'Send')
    await expect(wordsOf(answers(page))).toHaveText('One.')
    await expect(field(page)).toHaveValue('')
    expect(sent).toHaveLength(3)
    expect(new Set(sent.map(({ key }) => key)).size).toBe(1)
    // What the field says by now makes it no other request.
    const now = again === 'sent again' ? 'flab:full-access' : 'free'
    expect(sent.map((one) => one.shown_mode?.mode)).toEqual([
      'flab:full-access',
      'flab:full-access',
      now,
    ])
    expect((await bench.flab('conversations')).conversations).toHaveLength(1)
    expect(await kept(bench)).toEqual({ waiting: 0, turn: 1 })
    await expect(answers(page)).toHaveCount(1)
  })

const wait =
  'You can choose a mode as soon as OpenCode has started. To choose before that, take the message back.'

/** The engine starts for the first message, and doesn’t come before `go` is there. */
async function startsFor(page: Page, bench: Bench) {
  await begun(page, bench, { starts: true })
  rmSync(bench.path('go'))
  bench.write('modes', withoutAsk('free'))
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
  await openModes(page)
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(modeRow(page, 'Accept edits')).toBeDisabled()
  // Before the browser has drawn the list, a press there would go to the tool behind it.
  await expect(async () => {
    await page.mouse.move(1, 1)
    await modeRow(page, 'Accept edits').hover()
    expect(await modeRow(page, 'Accept edits').evaluate((row) => row.matches(':hover'))).toBe(true)
  }).toPass()
  await page.mouse.down()
  await page.mouse.up()
  await expect(modes(page)).toContainText(wait)
  await page.keyboard.press('Escape')
  await expect(modes(page)).toHaveCount(0)
  bench.let('go')
  await expect(press(page, sendsIn)).toHaveText('Send it in “Full access”')
  expect(chosen).toEqual([])
  expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
  await expect(answers(page)).toHaveCount(0)

  // Now it can be chosen, and the button sends it.
  await openModes(page)
  await expect(modes(page)).not.toContainText(wait)
  await modeRow(page, 'Accept edits').click()
  await click(page, 'Send it in “Accept edits” (changes files without asking)')
  await expect(wordsOf(answers(page))).toHaveText('One.')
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
  await chooseMode(page, 'Accept edits')
  await says(page, 'Changes files without asking')
  await click(page, 'Send')
  bench.let('go')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, 'Changes files without asking')
})

test('a model that is chosen after a mode sends nothing that waits', async ({ page, create }) => {
  const bench = await create()
  await changesTo(page, bench, 'free')
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await chooseMode(page, 'Accept edits')
  await openChoice(page)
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
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Accept edits')
  await expect(modes(page)).toContainText(
    'Your message still waits. The button beside it sends it.',
  )
  await page.keyboard.press('Escape')

  // The button sends it with both.
  await button.click()
  await expect(wordsOf(answers(page))).toHaveText('One.')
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
  await openModes(page)
  await expect(modeRow(page, 'Accept edits')).toBeDisabled()
  await page.keyboard.press('Escape')
  answer()
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await openModes(page)
  await expect(modeRow(page, 'Accept edits')).toBeEnabled()
})

test('sending again after no answer keeps the mode that was chosen since', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begun(page, bench)
  bench.write('modes', withoutAsk('edits', true))
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await chooseMode(page, 'Full access')
  await expect(waiting(page)).toContainText('If you send another message, what waits goes too.')

  // Flab gets the mode and the message, and its answer to the message doesn’t arrive.
  let isLost = true
  await page.route(/\/api\/conversations\/[^/]+\/messages$/, async (route) => {
    if (!isLost) return route.fallback()
    await route.fetch()
    await route.abort()
  })
  await write(page, 'Second')
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
  await expect(strip(page)).toContainText('Flab didn’t answer, so your message may have arrived')
  await expect(field(page)).toHaveValue('Second')
  await says(page, 'Full access')

  await chooseMode(page, 'Careful')
  const counts = async () => {
    const [{ ref }] = (await bench.flab('conversations')).conversations
    const { chosen_mode, mode } = await bench.flab('show', ref.id)
    return chosen_mode ?? mode.mode
  }
  await expect.poll(counts).toBe('odd')
  isLost = false
  await click(page, 'Send')
  await expect(field(page)).toHaveValue('')
  expect(await counts()).toBe('odd')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Careful')
  await page.keyboard.press('Escape')
  await write(page, 'Third')
  // It went once, or this would be the fourth.
  await expect(wordsOf(answers(page).last())).toHaveText('Three.')
  await expect(answers(page)).toHaveCount(3)
})

test('the keys choose a mode in its list, and send nothing that waits', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begun(page, bench)
  bench.write('modes', withoutAsk('edits', true))
  await write(page, 'First')
  await expect(press(page, sendsIn)).toHaveText(
    'Send it in “Accept edits” (changes files without asking)',
  )
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Accept edits')
  // The one that counts has the keyboard. The arrows go through the modes, and choose none.
  await expect(modeRow(page, 'Accept edits')).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(modeRow(page, 'Full access')).toBeFocused()
  await expect(chosenMode(page)).toHaveText('Accept edits')
  await says(page, 'Changes files without asking')
  await page.keyboard.press('Enter')
  await expect(modes(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await says(page, 'Full access')
  await openModes(page)
  await expect(modes(page)).toContainText(
    'Your message still waits. The button beside it sends it.',
  )
  await page.keyboard.press('Escape')
  await expect(press(page, sendsIn)).toHaveText('Send it in “Full access”')
  // Flab has heard nothing of it, and nothing went out.
  expect(await kept(bench)).toEqual({ waiting: 1, turn: 0 })
  await expect(answers(page)).toHaveCount(0)

  const button = press(page, sendsIn)
  await expect(button).toBeEnabled()
  await button.press('Enter')
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toBeFocused()
  await says(page, 'Full access')
})

test('the button says how many messages it sends, and another message goes in the chosen mode too', async ({
  page,
  create,
}) => {
  const bench = await create()
  await changesTo(page, bench, 'free')
  await write(page, 'First')
  await expect(press(page, 'Send it in “Full access”')).toBeVisible()
  await write(page, 'Second')
  await expect(press(page, 'Send both in “Full access”')).toBeVisible()
  await write(page, 'Third')
  await expect(press(page, 'Send all 3 in “Full access”')).toBeVisible()
  await expect(answers(page)).toHaveCount(0)

  // “Send” names the mode beside it, as the button does.
  await chooseMode(page, 'Careful')
  await expect(press(page, 'Send all 3 in “Careful” (unknown how much it asks)')).toBeVisible()
  await expect(answers(page)).toHaveCount(0)
  await write(page, 'Fourth')
  await expect(wordsOf(answers(page).last())).toHaveText('Four.')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Careful')
})

test('a mode chosen for a message that is taken back counts for the next one', async ({
  page,
  create,
}) => {
  const bench = await create()
  await changesTo(page, bench, 'free')
  await write(page, 'First')
  await expect(press(page, sendsIn)).toBeVisible()
  await chooseMode(page, 'Careful')
  await click(page, /^Take back /)
  await expect(waiting(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('First')
  await says(page, silent('Careful'))
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Careful')
  await page.keyboard.press('Escape')
  await click(page, 'Send')
  await expect(wordsOf(answers(page))).toHaveText('One.')
})

test('a message for an engine that lost its modes can be taken back', async ({ page, create }) => {
  const bench = await create()
  await begun(page, bench)
  await says(page, 'Asks before changes')
  bench.write('modes', settings(null))
  await write(page, 'First')
  await expect(waiting(page)).toContainText(
    "the engine began in the mode “As in its settings”, which doesn't say how much it asks, and the field said “Asks before changes”",
  )
  await expect(press(page, /^Send it in “As in its settings”/)).toBeVisible()
  await says(page, 'As in its settings')
  // Those that it had before can't be chosen.
  await openChoice(page)
  await expect(menu(page).getByRole('button', { name: 'Ask again' })).toBeVisible()
  await page.keyboard.press('Escape')
  await offersFlabs(page)
  await click(page, /^Take back /)
  await expect(field(page)).toHaveValue('First')
})

/** None of the modes that the engine had before, but those of Flab, and the one that was `chosen`. */
async function offersFlabs(page: Page, chosen: string[] = []) {
  await openModes(page)
  const names = modes(page).getByRole('menuitemradio').locator('.name')
  await expect(names).toHaveText([...chosen, 'As in its settings', 'Full access'])
  await page.keyboard.press('Escape')
}

test('an engine that lost its modes before it was given the chosen one offers Flab’s', async ({
  page,
  create,
}) => {
  const bench = await create()
  engine(bench, 'ask')
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await chooseMode(page, 'Accept edits')
  bench.write('modes', settings(null))
  await write(page, 'First')
  await expect(waiting(page)).toContainText("the engine doesn't take the mode “edits”")
  await offersFlabs(page, ['edits'])
  expect(await kept(bench)).toMatchObject({ waiting: 1, turn: 0 })
  await chooseMode(page, 'As in its settings')
  await click(page, /^Send it in “As in its settings”/)
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, 'As in its settings')
})

test('an engine without modes that doesn’t take the chosen model offers Flab’s', async ({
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
  // It goes in the mode that the field said, and says now.
  await says(page, 'Full access')
  await offersFlabs(page)
  expect(await kept(bench)).toMatchObject({ waiting: 1, turn: 0 })
  await openChoice(page)
  await menu(page)
    .getByRole('option', { name: /\(OpenAI Middle\)$/ })
    .click()
  await expect(wordsOf(answers(page))).toHaveText('One.')
  await says(page, 'Full access')
})

test('an engine that lost its modes offers Flab’s, also if an earlier conversation had them', async ({
  page,
  create,
}) => {
  const bench = await create()
  await begun(page, bench)
  bench.write('modes', settings(null))
  await says(page, 'Asks before changes')
  await write(page, 'Second')
  await expect(waiting(page)).toContainText('the engine began in the mode “As in its settings”')
  await says(page, 'As in its settings')
  await offersFlabs(page)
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
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Ask')
  await expect(modes(page).getByRole('menuitemradio')).toHaveCount(asking.length)
})

test('a model that is chosen after a mode says nothing of the context before Flab has it', async ({
  page,
  create,
}) => {
  const bench = await create()
  const turns = [[{ say: 'One.' }, uses(82_000)], [{ say: 'Again.' }], [{ say: 'Two.' }]]
  engine(bench, 'ask', { turns })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await chooseMode(page, 'Ask')
  await write(page, 'More')
  await ended(bench, 2)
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
  await chooseMode(page, 'Accept edits')
  await openChoice(page)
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
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
})

/** How much the lower edge of the list is covered, because there is more below. */
const fades = (page: Page) =>
  menu(page).evaluate((list) => Number(getComputedStyle(list, '::after').opacity))
const toItsEnd = (page: Page) => menu(page).evaluate((list) => list.scrollTo(0, list.scrollHeight))

test('the list fades where more is below, in a low window', async ({ page, create }) => {
  const bench = await create()
  engine(bench, 'free')
  const opencode = [...withModels(bench, 'opencode', four), `modes=${bench.path('modes')}`]
  bench.changeSettings({ engines: { opencode, other: withModels(bench, 'other') } })
  await bench.serve()
  await openTalk(page, bench)
  await ask(page)
  await resize(page, { width: 320, height: 290 })
  await openChoice(page)
  const last = menu(page).getByRole('button', { name: 'Ask again' })
  await expect(last).not.toBeInViewport()
  await expect.poll(() => fades(page)).toBe(1)
  // It begins at its top.
  await expect(menu(page).getByRole('radio', { name: 'OpenCode' })).toBeInViewport({ ratio: 1 })
  await toItsEnd(page)
  await expect(last).toBeInViewport({ ratio: 1 })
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
  await says(page, 'Full access')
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
  await expect(press(page, /^Add (?!a (?:picture|file)\b)/)).toHaveAccessibleName(
    /Send the receipt/,
  )
  // That name gives way, and the words of the mode stay as they are.
  expect(await places(page)).toEqual(before)
  // Once “Add” counts again, “Remove” would have waited too, if it had moved.
  await expect(press(page, /^Add (?!a (?:picture|file)\b)/)).toHaveAttribute(
    'aria-disabled',
    'false',
  )
  expect(await page.evaluate(() => (window as unknown as { waits: unknown[] }).waits)).toEqual([])
})

/** What the field can say of a mode, and what to choose for it. */
const every = [
  ['As in its settings', 'As in its settings'],
  ['Ask', 'Asks before changes'],
  ['Accept edits', 'Changes files without asking'],
  ['Full access', 'Full access'],
  ['Plan', 'Plans, asks before changes'],
  ['Don’t ask, refuse', 'Refuses what you didn’t allow'],
  ['Careful, and as it was agreed', 'Unknown how much it asks'],
] as const

/** The height of the row at each width, and where something in it is cut or stands over something else. */
const atEach = (page: Page, windows: boolean) =>
  strip(page).evaluate(async (strip, windows) => {
    const heights: Record<number, number> = {}
    const wrong: string[] = []
    const row = strip.querySelector('.row') as HTMLElement
    const widths = windows
      ? [innerWidth]
      : Array.from({ length: 63 }, (_, index) => 280 + index * 10)
    for (const width of widths) {
      if (!windows) strip.style.width = `${width}px`
      // A box is measured in floats, which can be 0.00003 px off where the row crosses 512 px of the
      // window. Flab lays out in steps of 1/64 px, so a hundredth still shows every real difference.
      heights[width] = Math.round(row.getBoundingClientRect().height * 100) / 100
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
    return { heights, wrong }
  }, windows)

const phones = [320, 360, 390, 430, 600, 740]

test('the row of the field keeps its height at each width, whatever it says of the mode', async ({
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
  await says(page, 'Full access')

  const all = { panel: new Set<string>(), phone: new Set<number>() }
  const look = async () => {
    const { heights, wrong } = await atEach(page, false)
    all.panel.add(JSON.stringify(heights))
    for (const width of phones) {
      await resize(page, { width, height: 740 })
      const seen = await atEach(page, true)
      for (const height of Object.values(seen.heights)) all.phone.add(height)
      wrong.push(...seen.wrong)
    }
    await resize(page, { width: 1360, height: 820 })
    return wrong
  }
  expect(await look(), 'not asked yet').toEqual([])
  await ask(page)
  for (const [name, words] of every) {
    if (name === 'Ask') {
      const odd = { value: 'odd', name: 'Careful, and as it was agreed' }
      const more = [
        { value: 'plan', name: 'Plan', _meta: { 'flab/asks': 'plan' } },
        { value: 'refuse', name: 'Don’t ask, refuse', _meta: { 'flab/asks': 'refuses' } },
      ]
      bench.write(
        'modes',
        JSON.stringify({ current: 'ask', choices: [...choices.slice(0, 3), ...more, odd] }),
      )
      await ask(page)
    }
    await chooseMode(page, name)
    await expect(how(page)).toContainText(words)
    expect(await look(), words).toEqual([])
  }
  expect([...all.panel]).toHaveLength(1)
  // In a narrow panel the model and the mode have a line of their own, and in a wide one none.
  expect(new Set(Object.values(JSON.parse([...all.panel][0] as string))).size).toBe(2)
  expect([...all.phone]).toHaveLength(1)
})

test('“Stop” takes no word of the mode and no height, with something selected', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  await add(bench, 'Send the receipt to everybody who has bought something')
  engine(bench, 'edits', { turns: [[{ say: 'One.' }, Bench.until('go')]] })
  await bench.serve()
  await bench.open(page)
  await goToWork(page)
  await chooseItem(page, /^Send the receipt/)
  await command(page, 'New conversation')
  await ask(page)
  await chooseMode(page, 'Accept edits')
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
    seen.push(...Object.values(heights))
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
  await chooseMode(page, 'Ask')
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

test('the list has the engine, the context, the models and the commands in this order', async ({
  page,
  create,
}) => {
  const bench = await create()
  const commands = offers([{ name: 'review', description: 'Looks at what was changed' }])
  engine(bench, 'ask', { turns: [[{ say: 'One.' }, commands, uses(64_200)]] })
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
    menu(page).getByRole('button', { name: /^Ask (OpenCode for its models|again)$/ }),
  ]
  for (const [width, height] of [
    [1280, 800],
    [700, 900],
    [390, 844],
    [320, 640],
  ] as const) {
    await resize(page, { width, height })
    await openChoice(page)
    // What is known of the engine is a press away.
    await menu(page)
      .getByRole('button', { name: /^What OpenCode can’t do/ })
      .click()
    const tops: number[] = []
    for (const part of parts) tops.push((await part.boundingBox())?.y ?? Number.NaN)
    expect(tops, `${width}`).toEqual([...tops].sort((a, b) => a - b))
    // There is room to choose a model, and everything can be reached.
    expect((await parts[3]?.boundingBox())?.height, `${width}`).toBeGreaterThanOrEqual(96)
    expect(await menu(page).evaluate((list) => list.scrollWidth - list.clientWidth)).toBe(0)
    for (const part of [parts[0], parts[1], parts[4]]) {
      await part?.scrollIntoViewIfNeeded()
      await expect(part as Locator).toBeInViewport({ ratio: 0.99 })
    }
    await toItsEnd(page)
    await expect.poll(() => fades(page), `${width}`).toBe(0)
    // The keyboard goes the same way. A browser can stop at the list of models too, to move it.
    await parts[2]?.focus()
    const stops: string[] = []
    for (let presses = 0; presses < 3; presses += 1) {
      await page.keyboard.press('Tab')
      const at = await page.evaluate(() => {
        const now = document.activeElement
        return now?.tagName === 'BUTTON' && now.textContent
      })
      if (at) stops.push(at.trim())
      if (at && /^Ask /.test(at.trim())) break
    }
    expect(stops, `${width}`).toEqual([expect.stringMatching(/^Ask /)])
    await page.keyboard.press('Escape')
    await expect(menu(page)).toHaveCount(0)
  }
})
