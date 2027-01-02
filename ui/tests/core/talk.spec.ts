/** A person talks to an engine on Flab's page. The engine follows a script. */
import { readdirSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { command, resize, slot, untilItCounts } from '../flab.ts'
import { fits, sticksOut } from '../look.ts'
import { expect, runsOf, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import {
  asked,
  asks,
  choice,
  choose,
  chooseAbout,
  chooseEngine,
  chooseMode,
  choosePlace,
  chosenMode,
  click,
  ended,
  field,
  gated,
  letItAsk,
  menu,
  modeButton,
  modeRow,
  more,
  openChoice,
  openModes,
  openTalk,
  openWhere,
  press,
  ran,
  readAll,
  rowOf,
  sendsIn,
  silent,
  status,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'

test('a first message begins a conversation, and the answer appears as it is written', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[{ say: 'It rounds **each line**' }, Bench.until('go'), { say: ' and not the total.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  await write(page, 'Why is the total wrong?')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^You, / }))).toHaveText(
    'Why is the total wrong?',
  )
  const answer = talk(page).getByRole('article', { name: /^Answer/ })
  await expect(wordsOf(answer)).toHaveText('It rounds each line')
  await expect(status(page)).toHaveText('It works.')
  await expect(field(page)).toBeFocused()
  await expect(field(page)).toHaveValue('')
  bench.let('go')
  await expect(wordsOf(answer.last())).toHaveText('and not the total.')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('a question for permission says exactly what is asked, and is answered once', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[asks('cargo test\u202e --all'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Run them')
  const card = strip(page).getByRole('article', { name: /^May / })
  await expect(card.locator('pre').first()).toHaveText('cargo test⟨202E⟩ --all')
  await expect(card).toContainText('/copy')
  await click(page, 'Allow once')
  await expect(talk(page).getByRole('article', { name: /^Answer/ })).toContainText('allow_once')
  await expect(card).toHaveCount(0)
})

test('Stop takes a waiting message back, and Stop and send lets it go', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [['until_cancelled'], [{ say: 'Second.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  await write(page, 'Second')
  await expect(strip(page).getByText('Waits until it is done')).toBeVisible()
  await click(page, 'Stop and send')
  await expect(
    wordsOf(
      talk(page)
        .getByRole('article', { name: /^Answer/ })
        .last(),
    ),
  ).toHaveText('Second.')
})

test('before the engine has started there is no turn that “Stop and send” could end', async ({
  page,
  create,
}) => {
  const bench = await create()
  // It starts when the test says so, and ends by itself if the test fails before that.
  const gate = bench.path('go')
  const wait = `for i in $(seq 3000); do test -e '${gate}' && break; sleep 0.02; done; exec "$0" "$@"`
  const fake = bench.engine('talk', [['until_cancelled']])
  bench.changeSettings({ engines: { opencode: ['sh', '-c', wait, ...fake] } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('starts the engine.')
  await expect(strip(page).getByText('Waits for the engine')).toBeVisible()
  await expect(press(page, 'Stop')).toBeVisible()
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  bench.let('go')
  await expect(status(page)).toHaveText('It works.')
})

test('while the engine of an older conversation starts, “Stop” works and there is no turn to end', async ({
  page,
  create,
}) => {
  const bench = await create()
  gated(bench, bench.engine('talk', [[{ say: 'One.' }]]))
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('No engine is running')
  rmSync(bench.path('go'))
  await write(page, 'Second')
  await expect(strip(page).getByText('Waits for the engine')).toBeVisible()
  await expect(press(page, 'Stop')).toBeVisible()
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  await click(page, 'Stop')
  await expect(field(page)).toHaveValue('Second')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('“Stop and send” leaves “Stop” usable while the engine that sends it starts', async ({
  page,
  create,
}) => {
  const bench = await create()
  // It doesn't end the turn, so Flab ends it, and needs another one for what waits.
  gated(bench, bench.engine('talk', [['hang']]))
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  rmSync(bench.path('go'))
  await write(page, 'Second')
  await click(page, 'Stop and send')
  await expect(status(page)).toContainText('It’s stopping.')
  // The turn is over, and the next engine never comes.
  await expect(status(page)).not.toContainText('It’s stopping.')
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  await click(page, 'Stop')
  await expect(field(page)).toHaveValue('Second')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('the time that the agent works is on one line, also on a small phone', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }, 'hang']] })
  await bench.serve()
  await page.setViewportSize({ width: 320, height: 568 })
  await openTalk(page, bench)
  await write(page, 'Go')
  const time = strip(page).locator('.now time')
  await expect(time).toHaveText(/^0:\d\d$/)
  // Whatever the agent does, and however long it is.
  await strip(page)
    .locator('.now span')
    .evaluate((name) => {
      name.textContent = `OpenCode · ${'just test and what comes after it '.repeat(5)}`
    })
  const lines = () =>
    time.evaluate((one) => {
      const range = document.createRange()
      range.selectNodeContents(one)
      return new Set([...range.getClientRects()].map(({ top }) => top)).size
    })
  await expect.poll(lines).toBe(1)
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

const messages = /\/api\/conversations\/[^/]+\/messages$/
const sending = (page: Page) => status(page).getByText('Sending…', { exact: true })

test('the line says that a message is being sent, until what comes of it is known', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [Bench.until('go'), { say: 'Two.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('It’s your turn.')

  // What is read about it stays as it was before the message.
  const read = await hold(page, /\/api\/conversations\/[^/?]+$/, 'GET')
  const arrive = await hold(page, messages, 'POST')
  await write(page, 'Second')
  await expect(sending(page)).toBeVisible()
  await expect(status(page)).toHaveText('Sending…')
  // A screen reader hears only what comes of it.
  await expect(sending(page)).toHaveAttribute('aria-hidden', 'true')
  await expect(strip(page).getByText('Sending…')).toHaveCount(1)
  arrive()
  // Flab’s answer to the message says enough.
  await expect(status(page)).toHaveText('It works.')
  read()
  bench.let('go')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('the line doesn’t go on saying it if sending fails, or if Flab is gone', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'One.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('It’s your turn.')

  await page.route(messages, (route) =>
    route.fulfill({ status: 409, json: { error: { code: 'conflict', message: 'not now' } } }),
  )
  await write(page, 'Refused')
  await expect(strip(page).getByRole('alert')).toBeVisible()
  await expect(status(page)).toContainText('It’s your turn.')

  await page.unroute(messages)
  const arrive = await hold(page, messages, 'POST')
  await click(page, 'Send')
  await expect(sending(page)).toBeVisible()
  await server.stop()
  await expect(sending(page)).toHaveCount(0)
  await expect(status(page)).toContainText('It’s your turn.')
  arrive()
  await expect(strip(page).getByRole('alert')).toContainText('may have arrived or not')
  await expect(sending(page)).toHaveCount(0)
})

const conversationsOf = async (bench: Bench) => (await bench.flab('conversations')).conversations

for (const [what, address] of [
  ['the products', /\/api\/products$/],
  ['the engines', /\/api\/engines$/],
] as const) {
  test(`nothing is sent before ${what} are there`, async ({ page, create }) => {
    const bench = await create({ talk: [[{ say: 'One.' }]] })
    await bench.serve()
    const arrive = await hold(page, address, 'GET')
    await openTalk(page, bench)
    await field(page).fill('Too early')
    const send = press(page, 'Send')
    await expect(strip(page)).toContainText('Flab is loading the choices for this conversation.')
    // Longer than a button waits after it appeared.
    await page.waitForTimeout(1_000)
    await expect(send).toHaveAttribute('aria-disabled', 'true')
    await send.click({ force: true })
    await field(page).press('Enter')
    arrive()
    await expect(strip(page).getByText('Flab is loading')).toHaveCount(0)
    await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
    // Neither press was kept.
    await expect(send).not.toHaveAttribute('aria-disabled', 'true')
    await expect(field(page)).toHaveValue('Too early')
    expect(await conversationsOf(bench)).toEqual([])
    await send.click()
    await expect(status(page)).toContainText('It’s your turn.')
    await expect(strip(page)).toContainText('In a private copy of shop')
  })

  test(`if ${what} can’t be loaded, it says so and keeps the text`, async ({ page, create }) => {
    const bench = await create({ talk: [] })
    await bench.serve()
    await page.route(address, (route) => route.fulfill({ status: 500, json: { error: 'broken' } }))
    await openTalk(page, bench)
    await field(page).fill('Keep me')
    await expect(strip(page).getByRole('alert')).toContainText('so it sends nothing.')
    await expect(strip(page).getByRole('alert')).toContainText('Broken')
    await page.waitForTimeout(1_000)
    await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
    await field(page).press('Enter')
    await expect(field(page)).toHaveValue('Keep me')
    expect(await conversationsOf(bench)).toEqual([])
  })
}

test('it is found again after a reload', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  await bench.serve()
  await bench.talk('First')
  await openTalk(page, bench)
  await choose(page, 'First')
  await field(page).fill('Half a sen')
  await page.reload()
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('One.')
  await expect(field(page)).toHaveValue('Half a sen')
})

const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer, / })

test('the title, the answer and a form of an engine are never HTML', async ({ page, create }) => {
  const bad = '<img src=x onerror="document.title=\'bad\'"><b>bold</b>'
  const bench = await create({
    talk: [
      [
        { say: bad },
        ran('1', bad, bad),
        { form: { [bad]: { type: 'string', title: bad, description: bad, enum: [bad, 'Two'] } } },
        'answered',
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, bad)
  await expect(strip(page).getByRole('group', { name: bad })).toBeVisible()
  await expect(strip(page).getByLabel(bad)).not.toHaveCount(0)
  await expect(answers(page).first()).toContainText('<b>bold</b>')
  for (const frame of page.frames()) {
    expect(await frame.locator('img').count()).toBe(0)
    // Flab's own words have bold ones too.
    expect(
      await frame
        .locator('b')
        .filter({ hasText: /^bold$/ })
        .count(),
    ).toBe(0)
  }
  await click(page, 'Skip')
  await expect(answers(page).last()).toContainText('decline')
})

test('a form keeps what is written, and says what is missing', async ({ page, create }) => {
  const bench = await create({
    talk: [
      [
        {
          form: {
            where: { type: 'string', enum: ['Here', 'There'] },
            digits: { type: 'integer', default: 2 },
          },
        },
        'answered',
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Ask me')
  await strip(page).getByLabel('There').check()
  await strip(page).getByLabel('digits').fill('two')
  await click(page, 'Send the answers')
  await expect(strip(page).getByRole('alert')).toContainText('“digits” needs a whole number')
  await page.reload()
  await expect(strip(page).getByLabel('There')).toBeChecked()
  await expect(strip(page).getByLabel('digits')).toHaveValue('two')
  await strip(page).getByLabel('digits').fill('3')
  await click(page, 'Send the answers')
  await expect(answers(page)).toContainText('"digits":3')
  await expect(answers(page)).toContainText('"where":"There"')
})

test('a form shows what a choice sends, if its name says something else', async ({
  page,
  create,
}) => {
  const oneOf = [
    { const: 'delete', title: 'Cancel' },
    { const: 'Keep', title: 'Keep' },
  ]
  const bench = await create({
    talk: [[{ form: { what: { type: 'string', oneOf } } }, 'answered']],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Ask me')
  await expect(strip(page).getByRole('radio', { name: 'Cancel sends “delete”' })).toBeVisible()
  await expect(strip(page).getByRole('radio', { name: 'Keep', exact: true })).toBeVisible()
})

test('a question has its choices with what they mean, and the field takes other words', async ({
  page,
  create,
}) => {
  const what = 'How should half a cent be rounded?'
  const oneOf = [
    { const: 'Up', title: 'Up: 0.005 becomes 0.01' },
    { const: 'Even', title: 'Even: 0.005 becomes 0.00' },
  ]
  const fields = {
    q0: { type: 'string', title: 'Rounding', description: what, oneOf },
    q0_own: {
      type: 'string',
      title: 'Rounding, in your own words',
      _meta: { 'flab/own_words': 'q0' },
    },
  }
  const ask = { question: [what, fields] } satisfies Step
  const bench = await create({ talk: [[ask, 'answered', ask, 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Ask me')
  const asks = strip(page).getByRole('region', { name: 'Flab asks you' })
  // The question is there once, and nothing explains the form.
  await expect(asks.getByText(what)).toHaveCount(1)
  await expect(asks.getByRole('textbox')).toHaveCount(0)
  await asks.getByRole('radio', { name: 'Up 0.005 becomes 0.01' }).check()
  await press(page, 'Answer').click()
  await expect(talk(page).getByText('"q0":"Up"')).toBeVisible()

  await expect(field(page)).toHaveAttribute('placeholder', 'Or say something else')
  await field(page).fill('Ask the bank')
  await press(page, 'Answer with this').click()
  await expect(talk(page).getByText('"q0_own":"Ask the bank"')).toBeVisible()
  await expect(field(page)).toHaveValue('')
})

test('own words go together with what is ticked, where several can be chosen', async ({
  page,
  create,
}) => {
  const what = 'Which checks?'
  const anyOf = [
    { const: 'Lint', title: 'Lint' },
    { const: 'Test', title: 'Test' },
  ]
  const fields = {
    q0: { type: 'array', title: 'Checks', description: what, items: { anyOf } },
    q0_own: { type: 'string', title: 'In your own words', _meta: { 'flab/own_words': 'q0' } },
  }
  const bench = await create({ talk: [[{ question: [what, fields] } satisfies Step, 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Ask me')
  await strip(page).getByRole('checkbox', { name: 'Lint' }).check()
  await field(page).fill('and the docs')
  await click(page, 'Answer with this')
  const answer = talk(page).getByText('"q0_own":"and the docs"')
  await expect(answer).toContainText('"q0":["Lint"]')
})

/** Holds what the page answers until `go`, and counts how often it does. */
async function holdAnswers(page: Page, then: 'arrives' | 'is lost') {
  let go = () => {}
  const waits = new Promise<void>((done) => {
    go = done
  })
  const held = { count: 0, go: () => go() }
  await page.route(/\/answer$/, async (route) => {
    held.count += 1
    await waits
    await (then === 'arrives' ? route.continue() : route.abort())
  })
  return held
}

test('words that are on their way with a “No” are not sent as a message too', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [asks('cargo test'), 'answered', { say: 'Done.' }],
      [{ say: 'I use nextest.' }],
      [{ say: 'Again.' }],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Go')
  await expect(press(page, 'Allow once')).toBeVisible()
  const held = await holdAnswers(page, 'arrives')
  await field(page).fill('Use nextest instead')
  await expect(press(page, 'No, and send this')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect.poll(() => held.count).toBe(1)
  await expect(strip(page).getByText('Sending…')).toBeVisible()
  // Longer than any button waits.
  await page.waitForTimeout(700)
  await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await page.waitForTimeout(300)
  held.go()
  await expect(field(page)).toHaveValue('')
  // The engine gets them once, after the “No”.
  await ended(bench, 2)
  // After that, the field sends again.
  await write(page, 'And now?')
  await ended(bench, 3)
  const said = talk(page).getByRole('article', { name: /^You, / })
  await expect(wordsOf(said)).toHaveText(['Go', 'Use nextest instead', 'And now?'])
})

test('words for a question stay its “No” after a visit to another conversation', async ({
  page,
  create,
}) => {
  const turns: Step[][] = [
    [{ say: 'Hi.' }],
    [asks('cargo test'), 'answered', { say: 'Done.' }],
    [{ say: 'Yes.' }],
  ]
  const bench = await create({ talk: turns })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Other')
  await ended(bench, 1)
  await command(page, 'New conversation')
  await write(page, 'Go')
  await expect(press(page, 'Allow once')).toBeVisible()
  const no = press(page, 'No, and send this')
  await field(page).fill('Use nextest')
  await expect(no).not.toHaveAttribute('aria-disabled', 'true')
  await choose(page, 'Other')
  await expect(field(page)).toHaveValue('')
  await choose(page, 'Go')
  await expect(field(page)).toHaveValue('Use nextest')
  await expect(no).toBeVisible()

  // Also if the answer gets lost meanwhile.
  const held = await holdAnswers(page, 'is lost')
  await click(page, 'No, and send this')
  await expect.poll(() => held.count).toBe(1)
  await choose(page, 'Other')
  await expect(field(page)).toHaveValue('')
  const lost = page.waitForEvent('requestfailed', (request) => /\/answer$/.test(request.url()))
  held.go()
  await lost
  await choose(page, 'Go')
  await expect(strip(page).getByRole('alert')).toContainText('Flab didn’t answer')
  await expect(field(page)).toHaveValue('Use nextest')
  await expect(press(page, 'Send')).toHaveCount(0)

  // And after a reload. The engine gets the words once, after the “No”.
  await page.unroute(/\/answer$/)
  await page.reload()
  await expect(field(page)).toHaveValue('Use nextest')
  await click(page, 'No, and send this')
  await expect(field(page)).toHaveValue('')
  await ended(bench, 2)
  const said = talk(page).getByRole('article', { name: /^You, / })
  await expect(wordsOf(said)).toHaveText(['Go', 'Use nextest'])
})

/** Two that wait at the same time. */
const two = (): Step[] => {
  const second = asks('cargo clippy') as { request: object }
  return [asks('cargo test'), { request: { ...second.request, toolCallId: '2' } }]
}

test('an answer that did not arrive brings its question back, and the words stay its “No”', async ({
  page,
  create,
}) => {
  const turns: Step[][] = [[...two(), 'answered', 'answered', { say: 'Done.' }], [{ say: 'Yes.' }]]
  const bench = await create({ talk: turns })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Go')
  await expect(strip(page).getByText('1 of 2')).toBeVisible()
  const held = await holdAnswers(page, 'is lost')
  await field(page).fill('Not this one')
  await expect(press(page, 'No, and send this')).not.toHaveAttribute('aria-disabled', 'true')
  await field(page).press('Enter')
  await expect.poll(() => held.count).toBe(1)
  const command = strip(page).getByRole('article').locator('pre').first()
  await expect(command).toHaveText('cargo clippy')
  held.go()
  await expect(command).toHaveText('cargo test')
  await expect(strip(page).getByRole('alert')).toContainText('Flab didn’t answer')
  await expect(field(page)).toHaveValue('Not this one')
  // The same words answer the same question, and the engine gets them once.
  await page.unroute(/\/answer$/)
  await click(page, 'No, and send this')
  await expect(command).toHaveText('cargo clippy')
  await expect(field(page)).toHaveValue('')
  await click(page, 'Allow once')
  await ended(bench, 2)
  const said = talk(page).getByRole('article', { name: /^You, / })
  await expect(wordsOf(said)).toHaveText(['Go', 'Not this one'])
})

test('a lost answer does not take the question away for which somebody writes', async ({
  page,
  create,
}) => {
  const turns: Step[][] = [[...two(), 'answered', 'answered', { say: 'Done.' }], [{ say: 'Yes.' }]]
  const bench = await create({ talk: turns })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Go')
  await expect(strip(page).getByText('1 of 2')).toBeVisible()
  const held = await holdAnswers(page, 'is lost')
  await click(page, 'Allow once')
  const command = strip(page).getByRole('article').locator('pre').first()
  await expect(command).toHaveText('cargo clippy')
  await field(page).fill('Not that one')
  held.go()
  const back = strip(page).getByText('That question comes back after this one.')
  await expect(back).toBeVisible()
  await expect(command).toHaveText('cargo clippy')
  await page.unroute(/\/answer$/)
  await click(page, 'No, and send this')
  await expect(command).toHaveText('cargo test')
  await expect(back).toHaveCount(0)
  await expect(strip(page).getByRole('alert')).toContainText('Flab didn’t answer')
})

test('the list of conversations comes with the first one, and is there from then on', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const list = slot(page, 'Conversations')
  await expect(list).toHaveCount(0)
  const title = 'Tell me which checks of this product take the longest'
  await write(page, title)
  const row = rowOf(page, new RegExp(`^${title}`))
  await expect(row).toBeVisible()
  // The narrow list cuts it, and says all of it to who points at it.
  await expect(row).toHaveAttribute('title', new RegExp(`^${title}\\n`))
  // After a reload it doesn't wait until the conversations are read, so nothing beside it moves.
  let read = () => {}
  const waits = new Promise<void>((done) => {
    read = done
  })
  await page.route(/\/api\/conversations(\?|$)/, async (route) => {
    await waits
    await route.fallback()
  })
  await page.reload()
  await expect(list).toBeVisible()
  read()
  await expect(row).toBeVisible()
})

test('who sends something sees it and the answer, also from further up', async ({
  page,
  create,
}) => {
  const long = Array.from({ length: 60 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  const turns: Step[][] = [
    [{ say: long }],
    [{ say: `${long}\n\nThe second.` }, 'until_cancelled'],
    [{ say: 'The third.' }],
  ]
  const bench = await create({ talk: turns })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Go')
  await expect(talk(page).getByText('Paragraph 59.')).toBeInViewport()
  await expect(status(page)).toContainText('It’s your turn.')
  const main = talk(page).getByRole('main')
  const toEnd = talk(page).getByRole('button', { name: 'To the end' })
  const goUp = async () => {
    await main.hover()
    await page.mouse.wheel(0, -600)
    await expect(toEnd).toBeVisible()
  }
  await goUp()
  await write(page, 'And the second?')
  await expect(talk(page).getByText('The second.')).toBeInViewport()
  await expect(toEnd).toBeHidden()

  // One that has to wait brings the end when it is sent.
  await goUp()
  await write(page, 'And the third?')
  await expect(strip(page).getByText('Waits until it is done')).toBeVisible()
  await expect(toEnd).toBeHidden()
  // Who goes up after that reads on, also when it is its turn.
  await goUp()
  await click(page, 'Stop and send')
  await ended(bench, 3)
  await expect(talk(page).getByText('The third.')).toHaveCount(1)
  await expect(toEnd).toBeVisible()
})

test('a message that waits for the engine is only shown as that after a moment', async ({
  page,
  create,
}) => {
  const bench = await create()
  gated(bench, bench.engine('talk', [[{ say: 'Done.' }], [{ say: 'Again.' }]]))
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Go')
  await expect(talk(page).getByText('Done.')).toBeVisible()
  await expect(status(page)).toContainText('No engine is running')
  // From here on, the next one starts when the test says so.
  rmSync(bench.path('go'))
  await field(page).fill('And again')
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  const seen = strip(page).evaluate(
    (strip) =>
      new Promise<number>((done) => {
        let since = Number.POSITIVE_INFINITY
        strip.addEventListener('click', () => (since = performance.now()), { capture: true })
        new MutationObserver(() => {
          if (strip.querySelector('.waiting')) done(performance.now() - since)
        }).observe(strip, { childList: true, subtree: true })
        setTimeout(() => done(Number.POSITIVE_INFINITY), 5_000)
      }),
  )
  await click(page, 'Send')
  await expect(strip(page).getByText('Waits for the engine')).toBeVisible()
  expect(await seen).toBeGreaterThan(900)
  bench.let('go')
  await expect(talk(page).getByText('Again.')).toBeVisible()
})

const change = (before: string, after: string) => ({
  toolCallId: '1',
  kind: 'edit',
  title: 'Edit',
  content: [{ type: 'diff', path: '/copy/a.txt', oldText: before, newText: after }],
})

test('a card shows all of a long change, and nothing of it scrolls sideways', async ({
  page,
  create,
}) => {
  const lines = Array.from({ length: 300 }, (_, at) => `line ${at}`).join('\n')
  const long = `${'word '.repeat(1_000)}the very end`
  const bench = await create({
    talk: [[{ request: change('', `${lines}\n${long}\n`) }, 'answered']],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Change it')
  const card = strip(page).getByRole('article')
  await expect(card).toContainText('line 299')
  await expect(card).toContainText('line 0')
  await expect(card).toContainText('the very end')
  const wider = await card.evaluate((article) =>
    [article, ...article.querySelectorAll('*')]
      // What only a screen reader gets is one pixel wide.
      .filter((e) => e.clientWidth > 1 && e.scrollWidth > e.clientWidth + 1)
      .map((e) => e.outerHTML.slice(0, 200)),
  )
  expect(wider).toEqual([])
})

test('what can’t be shown can’t be allowed', async ({ page, create }) => {
  const picture = { type: 'image', mimeType: 'image/png', data: 'AAAA' }
  const call = { toolCallId: '1', kind: 'edit', title: 'Edit' }
  const bench = await create({
    talk: [
      [{ request: { ...call, content: [{ type: 'content', content: picture }] } }, 'answered'],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Change it')
  const card = strip(page).getByRole('article')
  await expect(card).toContainText('Flab can’t show all of it')
  await expect(card.getByRole('button', { name: 'No', exact: true })).toBeVisible()
  await expect(card.getByRole('button', { name: /^Allow/ })).toHaveCount(0)
})

/** Whether a finger at its middle would get it. */
const isThere = (button: Locator) =>
  button.evaluate((element) => {
    const { x, y, width, height } = element.getBoundingClientRect()
    const hit = document.elementFromPoint(x + width / 2, y + height / 2)
    return hit !== null && element.contains(hit)
  })

for (const [where, width, height] of [
  ['on a phone', 390, 844],
  ['on a laptop', 1360, 820],
] as const) {
  test(`the answers stay in sight, and “Allow” waits for the end of the text, ${where}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const command = Array.from({ length: 80 }, (_, at) => `echo ${at}`).join('\n')
    const bench = await create({ talk: [[asks(command), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run it')
    await asked(bench)
    const card = strip(page).getByRole('article')
    const no = card.getByRole('button', { name: 'No', exact: true })
    const once = card.getByRole('button', { name: 'Allow once' })
    const always = card.getByRole('button', { name: 'Allow this command here' })
    await expect(no).not.toHaveAttribute('aria-disabled', 'true')
    for (const button of [no, once, always]) expect(await isThere(button)).toBe(true)
    await expect(card.getByRole('button').first()).toHaveText('No')
    await expect(card).toContainText('Scroll to its end to allow it')
    await expect(once).toHaveAttribute('aria-disabled', 'true')
    await expect(always).toHaveAttribute('aria-disabled', 'true')
    await once.click({ force: true })
    await page.waitForTimeout(1_000)
    await expect(once).toBeVisible()

    // To where the answers belong, which is the end of the text.
    await readAll(page)
    await expect(card).not.toContainText('Scroll to its end')
    for (const button of [no, once, always]) expect(await isThere(button)).toBe(true)
    await once.click()
    await expect(card).toHaveCount(0)
  })
}

/** How much of an element is in sight, between the top of what scrolls and the answers. */
const inSight = (card: Locator, selector: string) =>
  card.evaluate((article, selector) => {
    const element = article.querySelector(selector) as HTMLElement
    const at = element.getBoundingClientRect()
    const above = (article.closest('.above') as HTMLElement).getBoundingClientRect()
    const answers = (article.querySelector('.answers') as HTMLElement).getBoundingClientRect()
    const from = Math.max(at.top, above.top)
    const to = Math.min(at.bottom, above.bottom, answers.top, innerHeight)
    return {
      seen: Math.max(0, to - from),
      all: at.height,
      line: Number.parseFloat(getComputedStyle(element).lineHeight),
    }
  }, selector)

test('a button that was scrolled to counts at the next press', async ({ page, create }) => {
  // With the notice about a browser above everything, a small phone has to scroll to “Send”.
  await page.addInitScript(() => {
    const agent = navigator.userAgent.replace(/ FlabApp\/\S+$/, '')
    Object.defineProperty(Navigator.prototype, 'userAgent', { get: () => agent })
    delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
  })
  await page.setViewportSize({ width: 360, height: 640 })
  const bench = await create({ talk: [['answered']] })
  await bench.serve()
  await openTalk(page, bench)
  // Its keyboard is open.
  await resize(page, { width: 360, height: 300 })
  await field(page).fill('Run it')
  const send = strip(page).getByRole('button', { name: 'Send', exact: true })
  await expect(send).not.toHaveAttribute('aria-disabled', 'true')
  // A low page goes to the field by itself. Back up to the notice, which leaves little room.
  await page.mouse.move(180, 20)
  await page.mouse.wheel(0, -1_000)
  await expect(send).not.toBeInViewport({ ratio: 1 })
  await send.scrollIntoViewIfNeeded()
  // Longer than any button waits.
  await page.waitForTimeout(1_000)
  await send.click()
  await expect(field(page)).toHaveValue('')
})

for (const [width, height] of [
  [390, 844],
  [360, 640],
  // Such as with the keyboard of a phone open.
  [390, 420],
] as const) {
  test(`a short command can be read and allowed without scrolling, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    // A keyboard opens after somebody has gone to the field.
    await page.setViewportSize({ width, height: Math.max(height, 640) })
    const command = 'pnpm test receipts --reporter=dot && git diff --stat'
    const bench = await create({ talk: [[asks(command, 'packages/shop'), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run it')
    await asked(bench)
    await resize(page, { width, height })
    const card = strip(page).getByRole('article')
    const once = card.getByRole('button', { name: 'Allow once' })
    const answers = [
      card.getByRole('button', { name: 'No', exact: true }),
      once,
      card.getByRole('button', { name: 'Allow this command here' }),
    ]
    await expect(once).not.toHaveAttribute('aria-disabled', 'true')
    for (const button of answers) expect(await isThere(button)).toBe(true)
    // The first two in one row, and the one that lasts below them.
    const tops = await Promise.all(answers.map(async (one) => (await one.boundingBox())?.y ?? 0))
    expect(tops[0]).toBe(tops[1])
    expect(tops[2]).toBeGreaterThan(tops[1] ?? 0)
    await expect(card.locator('pre')).toHaveText([command, 'packages/shop'])
    await expect(press(page, 'Stop')).toBeInViewport({ ratio: 1 })
    for (const part of ['h3', '.part:nth-of-type(1) pre', '.part:nth-of-type(2) pre']) {
      const { seen, all } = await inSight(card, part)
      expect(seen, part).toBeGreaterThanOrEqual(all - 1)
    }

    // The field is one line. With nothing written, what stops the engine stands where “Send” would.
    await expect(press(page, 'Stop')).toBeVisible()
    await expect(press(page, 'Send')).toBeHidden()
    await field(page).click()
    // “Stop” is alone in the place of “Send” while nothing is typed.
    await expect(press(page, 'Send')).toHaveCount(0)
    await field(page).fill('Kept')
    await expect(press(page, 'No, and send this')).toBeVisible()

    // What was written stays, and so does the button that sends it with the “No”.
    await page.reload()
    await expect(once).toBeVisible()
    await expect(field(page)).toHaveValue('Kept')
    await expect(field(page)).not.toBeFocused()
    await expect(press(page, 'Send')).toHaveCount(0)
    await expect(press(page, 'No, and send this')).toBeInViewport({ ratio: 1 })
    expect(await sticksOut(page)).toEqual(fits)
    await click(page, 'No, and send this')
    await expect(once).toHaveCount(0)
    await expect(field(page)).toHaveValue('')
  })

  test(`a key on the one line sends none of what was written before, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height: Math.max(height, 640) })
    const bench = await create({ talk: [[Bench.until('go'), asks('pnpm test'), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run it')
    await field(page).fill('Kept')
    // Whoever is in the field before the question comes keeps all of it.
    await field(page).blur()
    bench.let('go')
    await asked(bench)
    await resize(page, { width, height })
    await expect(press(page, 'Allow once')).toBeVisible()
    await expect(press(page, 'Send')).toBeHidden()
    await field(page).focus()
    await page.waitForTimeout(1_000)
    await field(page).press('Enter')
    await expect(press(page, 'Send')).toBeVisible()
    await page.waitForTimeout(1_000)
    await expect(field(page)).toHaveValue('Kept')
    await expect(strip(page).getByRole('list', { name: /wait to be sent/ })).toHaveCount(0)
  })

  test(`of a long command, five lines are above the answers, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height: Math.max(height, 640) })
    const command = Array.from({ length: 80 }, (_, at) => `echo ${at}`).join('\n')
    const bench = await create({ talk: [[asks(command), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run it')
    await asked(bench)
    await resize(page, { width, height })
    const card = strip(page).getByRole('article')
    await expect(card).toContainText('Scroll to its end to allow it')
    const { seen, line } = await inSight(card, 'pre')
    expect(seen / line).toBeGreaterThanOrEqual(5)
  })
}

test('a command that fits keeps no place for a line about scrolling', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const command = 'pnpm test receipts --reporter=dot && git diff --stat\ngit status\ngit log'
  const bench = await create({ talk: [[asks(command, 'packages/shop'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  // Too little room while the question comes, as for a moment on a phone, before the conversation
  // has the whole screen.
  await resize(page, { width: 390, height: 360 })
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  await expect(card).toContainText('Scroll to its end to allow it')
  // All of it comes into sight by itself, and nobody scrolled to it.
  await resize(page, { width: 390, height: 640 })
  const once = card.getByRole('button', { name: 'Allow once' })
  await expect(once).not.toHaveAttribute('aria-disabled', 'true')
  // Then the keyboard opens.
  await resize(page, { width: 390, height: 380 })
  for (const part of ['h3', '.part:nth-of-type(1) pre', '.part:nth-of-type(2) pre']) {
    const { seen, all } = await inSight(card, part)
    expect(seen, part).toBeGreaterThanOrEqual(all - 1)
  }
  await expect(card).not.toContainText('That is all of it')
})

/** Of every frame from now on: where “Allow once” is, whether it waits, and what the line says. */
const watchAllow = (card: Locator) =>
  card.evaluate((article) => {
    const frames: { at: number; top: number; waits: boolean; line: string }[] = []
    Object.assign(window, { frames })
    const once = [...article.querySelectorAll('button')].find(
      ({ textContent }) => textContent?.trim() === 'Allow once',
    )
    function note(at: number) {
      if (!once?.isConnected) return
      frames.push({
        at,
        top: Math.round(once.getBoundingClientRect().top),
        waits: once.ariaDisabled === 'true',
        line: article.querySelector('.answers > [role=status]')?.textContent?.trim() ?? '',
      })
      requestAnimationFrame(note)
    }
    requestAnimationFrame(note)
  })
const framesOf = (page: Page) =>
  page.evaluate(
    () =>
      (
        window as unknown as {
          frames: { at: number; top: number; waits: boolean; line: string }[]
        }
      ).frames,
  )

test('the line about scrolling doesn’t keep the end of a command that fits out of sight', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const command = 'pnpm test receipts --reporter=dot && git diff --stat\ngit status\ngit log'
  const bench = await create({ talk: [[asks(command, 'packages/shop'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await resize(page, { width: 390, height: 360 })
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  const once = card.getByRole('button', { name: 'Allow once' })
  await expect(card).toContainText('Scroll to its end to allow it')
  await expect(once).toHaveAttribute('aria-disabled', 'true')
  await watchAllow(card)
  // So that the window changes only once there is something to compare it with.
  await page.waitForTimeout(100)
  // Room for all of the command, and not for the line too.
  await resize(page, { width: 390, height: 380 })
  await expect(once).not.toHaveAttribute('aria-disabled', 'true')
  await expect(card).not.toContainText('Scroll to its end')
  for (const part of ['h3', '.part:nth-of-type(1) pre', '.part:nth-of-type(2) pre']) {
    const { seen, all } = await inSight(card, part)
    expect(seen, part).toBeGreaterThanOrEqual(all - 1)
  }
  // The answers moved with the window, so they waited as after every move.
  const frames = await framesOf(page)
  const moved = frames.findLastIndex(({ top }, at) => at > 0 && top !== frames[at - 1]?.top)
  const counts = frames.findIndex(({ waits }) => !waits)
  expect(moved).toBeGreaterThan(0)
  expect(counts).toBeGreaterThan(moved)
  expect((frames[counts]?.at ?? 0) - (frames[moved]?.at ?? 0)).toBeGreaterThanOrEqual(450)
  await once.click()
  await expect(card).toHaveCount(0)
})

test('a command that is a little too long still has to be scrolled to its end', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  // One line more than there is room for, also without the line about scrolling.
  const command =
    'pnpm test receipts --reporter=dot && git diff --stat\ngit status\ngit log\ngit branch'
  const bench = await create({ talk: [[asks(command, 'packages/shop'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await resize(page, { width: 390, height: 360 })
  await write(page, 'Run it')
  await asked(bench)
  const card = strip(page).getByRole('article')
  const once = card.getByRole('button', { name: 'Allow once' })
  await expect(card).toContainText('Scroll to its end to allow it')
  await resize(page, { width: 390, height: 380 })
  await watchAllow(card)
  await page.waitForTimeout(1_000)
  await once.click({ force: true })
  await page.waitForTimeout(1_000)
  const frames = await framesOf(page)
  expect(frames.length).toBeGreaterThan(1)
  // The line stays, and doesn't come and go.
  expect([...new Set(frames.map(({ line }) => line))]).toEqual(['Scroll to its end to allow it'])
  expect(frames.every(({ waits }) => waits)).toBe(true)
  await readAll(page)
  await expect(once).not.toHaveAttribute('aria-disabled', 'true')
  // Somebody scrolled, so it keeps its place, and no answer moves.
  await expect(card).toContainText('That is all of it')
  await once.click()
  await expect(card).toHaveCount(0)
})

test('the first key of a message doesn’t make “Enter” wait', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await page.waitForTimeout(1_500)
  // Right after it, faster than any wait of a button.
  await field(page).evaluate((field: HTMLTextAreaElement) => {
    field.value = 'Hello'
    field.dispatchEvent(new Event('input', { bubbles: true }))
    setTimeout(() => {
      field.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))
    }, 100)
  })
  await expect(field(page)).toHaveValue('')
})

test('after a tool, what Flab opens takes keys, and a mouse counts at once', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[asks('make'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await command(page, 'Open Runs')
  // A workspace out of sight can have one too.
  const tool = slot(page, 'Runs').locator('iframe')
  await expect(tool).toBeVisible()
  await page.waitForTimeout(600)
  await tool.click()
  await command(page, 'New conversation')
  await expect(field(page)).toBeFocused()
  await page.waitForTimeout(1_000)
  await field(page).fill('Hello')
  await untilItCounts(press(page, 'Send'))
  await field(page).press('Enter')
  await expect(field(page)).toHaveValue('')

  const no = press(page, 'No')
  await expect(no).not.toHaveAttribute('aria-disabled', 'true')
  await page.waitForTimeout(600)
  await tool.click()
  await expect(strip(page)).toContainText('Press Enter to use the keys here')
  await expect(no).not.toHaveAttribute('aria-disabled', 'true')
  await page.waitForTimeout(600)
  await no.click()
  await expect(strip(page).getByRole('article')).toHaveCount(0)
})

for (const [width, height] of [
  [390, 844],
  [360, 640],
  [1360, 820],
] as const) {
  test(`several questions come one after the other, each from its start, at ${width}x${height}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const second = asks('echo two') as { request: object }
    const bench = await create({
      talk: [
        [
          asks('echo one', 'packages/shop'),
          { request: { ...second.request, toolCallId: '2' } },
          'answered',
          'answered',
        ],
      ],
    })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Run them')
    const card = strip(page).getByRole('article')
    const no = card.getByRole('button', { name: 'No', exact: true })
    const heading = card.getByRole('heading')
    await expect(strip(page).getByText('1 of 2')).toBeVisible()
    await expect(card).toHaveCount(1)
    await expect(card).toContainText('echo one')

    // Looking at the next one answers nothing.
    await press(page, 'The next question').click()
    await expect(card).toContainText('echo two')
    await press(page, 'The question before').click()
    await expect(card).toContainText('echo one')

    // An answer goes on to the next, from its start, and the press before doesn't count for it.
    await untilItCounts(no)
    await no.dblclick()
    await expect(card).toContainText('echo two')
    await expect(heading).toBeFocused()
    await expect.poll(() => isThere(heading)).toBe(true)
    await expect.poll(() => isThere(no)).toBe(true)
    await expect(strip(page).getByText('of 2')).toHaveCount(0)
    await untilItCounts(no)
    await no.click()
    await expect(card).toHaveCount(0)
  })
}

test('what is allowed for the conversation is asked once, and can be taken back', async ({
  page,
  create,
}) => {
  const once = [asks('make test'), 'answered' as const]
  const bench = await create({ talk: [[...once, ...once], once] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  // The button says it already, so the rest is its hint.
  await expect(press(page, 'Allow this command here')).toHaveAccessibleDescription(
    'Exactly this command, for all agents of this conversation.',
  )
  await click(page, 'Allow this command here')
  await expect(status(page)).toContainText('It’s your turn.')
  await more(page, 'About this conversation')
  const about = page.getByRole('dialog', { name: 'About this conversation' })
  await expect(about).toContainText('make test')
  await about.getByRole('button', { name: 'Ask me again' }).click()
  await expect(about).not.toContainText('make test')
  await about.getByRole('button', { name: 'Close' }).click()
  await write(page, 'Again')
  await expect(press(page, 'Allow once')).toBeVisible()
  await click(page, 'No')
  await expect(talk(page).getByText('You didn’t allow')).toBeVisible()
})

test('what is allowed is taken back also while the agent goes on asking', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [[asks('make test'), 'answered', Bench.until('go'), asks('make lint'), 'answered']],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  await click(page, 'Allow this command here')
  await more(page, 'About this conversation')
  const back = page.getByRole('button', { name: 'Ask me again' })
  await expect(back).toBeVisible()
  const allowed = async () => {
    const [{ ref }] = (await bench.flab('conversations')).conversations
    return (await bench.flab('show', ref.id)).allowed ?? []
  }
  expect(await allowed()).toHaveLength(1)
  // Pressed in the moment in which the next question appears, which moves what is here.
  await back.evaluate((button: HTMLButtonElement) => {
    const pressed = new Promise<void>((resolve) => {
      new MutationObserver((_, observer) => {
        if (!document.body.textContent?.includes('make lint')) return
        observer.disconnect()
        button.click()
        resolve()
      }).observe(document.body, { subtree: true, childList: true, characterData: true })
    })
    Object.assign(window, { pressed })
  })
  bench.let('go')
  await page.evaluate(() => (window as unknown as { pressed: Promise<void> }).pressed)
  await expect(back).toHaveCount(0)
  expect(await allowed()).toEqual([])
})

test('“No” can say what to do instead', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('make test'), 'answered'], [{ say: 'All right.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  await expect(press(page, 'Allow once')).toBeVisible()
  await field(page).fill('Only the receipts')
  await click(page, 'No, and send this')
  await expect(wordsOf(answers(page).last())).toHaveText('All right.')
  await expect(
    wordsOf(
      talk(page)
        .getByRole('article', { name: /^You, / })
        .last(),
    ),
  ).toHaveText('Only the receipts')
})

test('Stop puts what waited back into the field, before what is written there', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [['until_cancelled'], [{ say: 'Second.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toHaveText('It works.')
  await write(page, 'Waits')
  await expect(strip(page).getByText('Waits until it is done')).toBeVisible()
  await field(page).fill('Newer')
  await click(page, 'Stop')
  await expect(field(page)).toHaveValue('Waits\n\nNewer')
  await expect(status(page)).toContainText('It’s your turn.')
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveCount(1)
  await click(page, 'Send')
  await expect(wordsOf(answers(page).last())).toHaveText('Second.')
})

test('another page answers first, and nothing here is pressed by accident', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [[asks('make test'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  await expect(press(page, 'Allow once')).toBeVisible()
  const other = await context.newPage()
  await openTalk(other, bench)
  await choose(other, 'Test it')
  // What comes in late around the button moves it, and then a press doesn't count (0057). This is
  // about the first page, so the other one presses again, as a person does.
  await expect(async () => {
    await click(other, 'Allow once')
    await expect(press(other, 'Allow once')).toHaveCount(0, { timeout: 2_000 })
  }).toPass()
  await expect(press(page, 'Allow once')).toHaveCount(0)
  await expect(answers(page)).toContainText('allow_once')
})

test('a question that came while nobody looked is found from anywhere', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[asks('make test'), 'answered']] })
  await bench.serve()
  await bench.talk('Test it')
  await bench.open(page)
  const work = page.getByRole('navigation', { name: 'Workspaces' }).getByRole('link', {
    name: /Work/,
  })
  await expect(work).toContainText('1')
  await expect(page).toHaveTitle(/^\(1\)/)
  await command(page, 'Answer in “Test it”')
  await click(page, 'Allow once')
  await expect(answers(page)).toContainText('allow_once')
  await expect(page).not.toHaveTitle(/^\(/)
})

test('a reload in the middle of an answer loses nothing', async ({ page, create }) => {
  const words = (from: number) => ({
    say: Array.from({ length: 500 }, (_, n) => `word${from + n} `).join(''),
  })
  const bench = await create({ talk: [[words(0), Bench.until('go'), words(500)]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Write a lot')
  await expect(answers(page).first()).toContainText('word499')
  await page.reload()
  await expect(answers(page).first()).toContainText('word499')
  bench.let('go')
  await expect(answers(page).last()).toContainText('word999')
  // It stays at the end, where the new words are.
  await expect
    .poll(() =>
      talk(page)
        .getByRole('main')
        .evaluate((main) => main.scrollHeight - main.scrollTop - main.clientHeight),
    )
    .toBeLessThan(9)
})

test('a hundred tool calls are one line each, and open to what they printed', async ({
  page,
  create,
}) => {
  const calls = Array.from({ length: 100 }, (_, n) =>
    ran(`${n}`, `make part${n}`, `\u001b[31mred ${n}\u001b[0m`, n % 2),
  )
  const bench = await create({ talk: [[...calls, { say: 'Done.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Do a lot')
  await expect(wordsOf(answers(page).last())).toHaveText('Done.')
  const lines = talk(page).locator('article.tool')
  await expect(lines).toHaveCount(100)
  await expect(lines.last().locator('summary')).toContainText(/Failed.*exit 1/)
  await lines.last().locator('summary').click()
  await expect(lines.last().locator('pre:not(.exact)')).toHaveText('red 99')
  // All of them are found in the page, although they are folded.
  await expect(lines.nth(3).locator('pre:not(.exact)')).toHaveText('red 3')
})

test('an engine that doesn’t start is explained, and the message isn’t lost', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  const { engines } = JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  bench.changeSettings({ engines: { ...engines, opencode: [bench.path('no-such-engine')] } })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Are you there?')
  await expect(status(page)).toContainText('Your message can’t be sent')
  await expect(status(page)).toContainText('settings.json')
  await click(page, /^Take back/)
  await expect(field(page)).toHaveValue('Are you there?')
})

test('without a product, somebody new can begin at once', async ({ page, create }) => {
  const bench = await create({ products: [] })
  bench.settings({
    engines: { opencode: bench.engine('talk', [[{ say: 'Hello.' }]]) },
    idle_minutes: 0.005,
  })
  await bench.serve()
  await openTalk(page, bench)
  await expect(strip(page).getByRole('heading', { name: 'What should be done?' })).toBeVisible()
  await expect(press(page, 'About: No product')).toBeVisible()
  await write(page, 'Hi')
  await expect(wordsOf(answers(page))).toHaveText('Hello.')
  await expect(strip(page)).toContainText('In an empty folder')
})

test('only the files that somebody ticks go along', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ run: 'cat greeting.txt new.txt > seen' }, { say: 'Seen.' }]],
  })
  bench.write('shop/greeting.txt', 'changed\n')
  bench.write('shop/new.txt', 'new\n')
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, /without 2 uncommitted files$/)).toBeVisible()
  const where = await openWhere(page)
  const [greeting, other] = ['greeting.txt', 'new.txt'].map((name) => where.getByLabel(name))
  await expect(greeting as Locator).not.toBeChecked()
  await expect(other as Locator).not.toBeChecked()
  await other?.check()
  await write(page, 'Look')
  await expect(wordsOf(answers(page))).toHaveText('Seen.')
  const [one] = (await bench.flab('conversations')).conversations
  const copy = join(bench.data, 'conversations', one.ref.id, 'worktree')
  expect(readFileSync(join(copy, 'seen'), 'utf8')).toBe('hello\nnew\n')
  await more(page, 'About this conversation')
  await expect(page.getByRole('dialog')).toContainText('Not committed, and went along: new.txt')
})

test('in my own folder, the page says so in quiet words, and who else is there', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [['until_cancelled']] })
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await write(page, 'First one')
  // The line of the conversation, and not the choice of a place before it, which says the same.
  const line = strip(page).locator('.where')
  await expect(line).toContainText(`In your own folder, ${bench.path('shop')}`)
  await expect(line).toBeVisible()
  const quiet = await choice(page).evaluate((element) => getComputedStyle(element).color)
  await expect(line).toHaveCSS('color', quiet)
  await command(page, 'New conversation')
  // The next one begins in a copy again.
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  await expect(await openWhere(page)).toContainText('“First one” works there too')
  await page.keyboard.press('Escape')
  await choose(page, 'First one')
  await click(page, 'Stop')
  await expect(status(page)).toContainText('It’s your turn.')
})

for (const [title, chosen, works] of [
  ['In my own folder', 'In your own folder', 'In your own folder, '],
  ['In an empty folder', 'In an empty folder', 'In an empty folder'],
] as const)
  test(`a place chosen right after the page opens stays chosen: ${title}`, async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[{ run: 'ls > seen' }, { say: 'Here.' }]] })
    await bench.serve()
    await openTalk(page, bench)
    // Until its events come, the page doesn't ask what is in the folder. The choice is there already.
    const release = await hold(page, /\/api\/events(\?|$)/, 'GET')
    await page.reload()
    await choosePlace(page, new RegExp(`^${title}`))
    await expect(press(page, `Where it works: ${chosen}`)).toBeVisible()
    const looked = page.waitForResponse(/\/api\/products\/shop\/place$/)
    release()
    await (await looked).finished()
    await write(page, 'Look')
    await expect(wordsOf(answers(page))).toHaveText('Here.')
    const isMine = title === 'In my own folder'
    const shop = bench.path('shop')
    await expect(strip(page).locator('.where')).toContainText(isMine ? `${works}${shop}` : works)
    // And it did work there.
    const [one] = (await bench.flab('conversations')).conversations
    const { place } = await bench.flab('show', one.ref.id)
    expect(place.type).toBe(isMine ? 'folder' : 'empty')
    expect(readdirSync(shop).includes('seen')).toBe(isMine)
  })

test('a place chosen for one product isn’t the one for another', async ({ page, create }) => {
  const bench = await create({ products: ['shop', 'mail'] })
  await bench.serve()
  await openTalk(page, bench)
  const release = await hold(page, /\/api\/events(\?|$)/, 'GET')
  await page.reload()
  const mine = press(page, /^Where it works: In your own folder/)
  const copy = press(page, 'Where it works: In a private copy')
  await chooseAbout(page, 'shop')
  await choosePlace(page, /^In my own folder/)
  await expect(mine).toBeVisible()
  // Flab has looked at neither of them yet.
  await chooseAbout(page, 'mail')
  await expect(copy).toBeVisible()
  release()
  await choosePlace(page, /^In my own folder/)
  await expect(
    press(page, `Where it works: In your own folder, ${bench.path('mail')}`),
  ).toBeVisible()
  await chooseAbout(page, 'shop')
  await expect(copy).toBeVisible()
  // Going back is a new choice too.
  await chooseAbout(page, 'mail')
  await expect(copy).toBeVisible()
})

const second = 'example.com/second'

/** The product `shop` has another repository, with a file of the same name. */
function addRepository(bench: Bench) {
  const product = 'flab/products/shop/product.yaml'
  const before = readFileSync(bench.path(product), 'utf8')
  bench.write(product, before.replace('example.com/shop]', `example.com/shop, ${second}]`))
  bench.write('second/greeting.txt', 'hello\n')
  bench.git('second', 'init', '--quiet', '--initial-branch=main')
  bench.commit('second')
  for (const name of ['shop', 'second']) bench.write(`${name}/greeting.txt`, 'changed\n')
  bench.changeSettings({
    repositories: { 'example.com/shop': bench.path('shop'), [second]: bench.path('second') },
  })
  return { takeAway: () => bench.write(product, before) }
}

async function chooseRepository(page: Page, name: string) {
  const choices = await openWhere(page, 'About')
  await choices.getByRole('radio', { name }).check()
  await page.keyboard.press('Escape')
  await expect(choices).toHaveCount(0)
}

const inMine = (page: Page, folder: string) =>
  press(page, `Where it works: In your own folder, ${folder}`)
const greeting = (page: Page) => strip(page).getByRole('checkbox', { name: 'greeting.txt' })
const looksAt = (page: Page) => page.waitForResponse(/\/api\/products\/shop\/place(\?|$)/)

test('the chosen repository and its files stay chosen when Flab was away', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  addRepository(bench)
  const server = await bench.serve()
  await openTalk(page, bench)
  await chooseRepository(page, second)
  await openWhere(page)
  await greeting(page).check()
  await page.keyboard.press('Escape')
  const ticked = press(page, /^Where it works: In a private copy, with 1 file/)
  await expect(ticked).toBeVisible()

  await server.stop()
  let looked = looksAt(page)
  const next = await bench.serve(server.port)
  await (await looked).finished()
  await expect(ticked).toBeVisible()
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('second'))).toBeVisible()
  // What is ticked is for this repository alone.
  await chooseRepository(page, 'example.com/shop')
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  await choosePlace(page, /^In a private copy/)
  await openWhere(page)
  await expect(greeting(page)).not.toBeChecked()
  await page.keyboard.press('Escape')
  await chooseRepository(page, second)
  await choosePlace(page, /^In my own folder/)

  await next.stop()
  looked = looksAt(page)
  await bench.serve(server.port)
  await (await looked).finished()
  await write(page, 'Look')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  await expect(strip(page).locator('.where')).toContainText(bench.path('second'))
})

test('a chosen repository that the product has no more is never replaced without a word', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  const { takeAway } = addRepository(bench)
  const server = await bench.serve()
  await openTalk(page, bench)
  await chooseRepository(page, second)
  await openWhere(page)
  await greeting(page).check()
  await page.keyboard.press('Escape')

  await server.stop()
  takeAway()
  await bench.serve(server.port)
  await expect(strip(page)).toContainText(`shop has no repository ${second} any more.`)
  await expect(press(page, 'Where it works: Choose where it works')).toBeVisible()
  await write(page, 'Look')
  await expect(strip(page).getByRole('alert')).toContainText('Choose where it works first.')
  expect(await conversationsOf(bench)).toHaveLength(0)
  await choosePlace(page, /^In a private copy/)
  await openWhere(page)
  await expect(greeting(page)).not.toBeChecked()
  await page.keyboard.press('Escape')
  await click(page, 'Send')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
})

test('nothing of one product counts for another while Flab’s events are away', async ({
  page,
  create,
}) => {
  const bench = await create({ products: ['shop', 'mail'], talk: [[{ say: 'Here.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await chooseAbout(page, 'shop')
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  await server.stop()
  const release = await hold(page, /\/api\/events(\?|$)/, 'GET')
  const begun: string[] = []
  page.on('request', (request) => {
    if (request.method() === 'POST' && /\/api\/conversations$/.test(request.url()))
      begun.push(request.postData() ?? '')
  })
  await bench.serve(server.port)
  await chooseAbout(page, 'mail')
  await choosePlace(page, /^In my own folder/)
  await expect(press(page, 'Where it works: In your own folder')).toBeVisible()
  await write(page, 'Look')
  await expect(strip(page).getByRole('alert')).toContainText('Flab is still looking')
  expect(begun).toEqual([])
  release()
  await expect(inMine(page, bench.path('mail'))).toBeVisible()
  await click(page, 'Send')
  await expect(strip(page).locator('.where')).toContainText(bench.path('mail'))
})

test('a private copy that turns out not to be possible is said, also if it was chosen', async ({
  page,
  create,
}) => {
  const bench = await create()
  rmSync(bench.path('shop/.git'), { recursive: true })
  await bench.serve()
  await openTalk(page, bench)
  const release = await hold(page, /\/api\/events(\?|$)/, 'GET')
  await page.reload()
  await choosePlace(page, /^In my own folder/)
  await choosePlace(page, /^In a private copy/)
  release()
  await expect(strip(page)).toContainText('A private copy isn’t possible')
  await expect(press(page, 'Where it works: Choose where it works')).toBeVisible()
})

/**
 * The first message of a new one is on its way until `lose`. Flab has it by then, or never gets it.
 * With `fails`, Flab says that it failed after it made the conversation. The page sends it again by
 * itself once: with `losesTwo`, that one gets no answer either, and the person decides.
 */
async function onItsWay(page: Page, arrives: boolean, { fails = false, losesTwo = false } = {}) {
  const { promise, resolve: lose } = Promise.withResolvers<void>()
  const tries = { count: 0 }
  await page.route(/\/api\/conversations$/, async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    tries.count += 1
    if (tries.count === 2 && losesTwo) return route.abort()
    if (tries.count > 1) return route.continue()
    if (arrives) await route.fetch()
    await promise
    if (fails) return route.fulfill({ status: 500, json: { error: 'nobody works on it' } })
    await route.abort()
  })
  return { lose, tries }
}

const begin = async (page: Page, text: string) => {
  await write(page, text)
  await expect(strip(page).getByText('Sending…')).toBeVisible()
}

const alert = (page: Page) => strip(page).getByRole('alert')

/** For the one that arrived, and the one that begins after it. */
const twice = [[{ say: 'Here.' }], [{ say: 'Here.' }]]

/** The page says that the message had arrived, and did nothing else. */
async function saysItArrived(page: Page, bench: Bench, where: string, count = 1) {
  await expect(alert(page)).toContainText(
    `Your message had already arrived, in “Look”. That conversation works ${where}`,
  )
  await expect(alert(page)).toContainText('Nothing new began.')
  await expect(field(page)).toHaveAccessibleName('First message')
  await expect(field(page)).toHaveValue('Look')
  expect(await conversationsOf(bench)).toHaveLength(count)
}

/** The next press begins exactly one, and nothing is left to say. Gives back what Flab has of it. */
async function beginsAnother(page: Page, bench: Bench, count = 2) {
  const ids = async (): Promise<string[]> =>
    (await conversationsOf(bench)).map((one: { ref: { id: string } }) => one.ref.id)
  const before = await ids()
  await click(page, 'Send')
  await expect(field(page)).toHaveAccessibleName('Message')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  await expect(alert(page)).toHaveCount(0)
  const after = await ids()
  expect(after).toHaveLength(count)
  return bench.flab('show', after.find((id) => !before.includes(id)) ?? '')
}

test('a place that changes while the first message is on its way counts for the next press', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  const { lose, tries } = await onItsWay(page, false)
  await begin(page, 'Look')
  await choosePlace(page, /^In an empty folder/)
  lose()
  await expect(alert(page)).toContainText('What you chose below isn’t the same any more')
  await expect(field(page)).toHaveValue('Look')
  expect(tries.count).toBe(1)
  expect((await beginsAnother(page, bench, 1)).place.type).toBe('empty')
})

for (const fails of [false, true])
  test(`a first message that arrived is never begun again in another place without a word: ${
    fails ? 'Flab failed after it' : 'the answer was lost'
  }`, async ({ page, create }) => {
    const bench = await create({ talk: twice })
    await bench.serve()
    await openTalk(page, bench)
    await choosePlace(page, /^In my own folder/)
    await expect(inMine(page, bench.path('shop'))).toBeVisible()
    const { lose, tries } = await onItsWay(page, true, { fails })
    await begin(page, 'Look')
    await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
    await choosePlace(page, /^In an empty folder/)
    lose()
    await expect(alert(page)).toContainText('What you chose below isn’t the same any more')
    expect(tries.count).toBe(1)
    await click(page, 'Send')
    await saysItArrived(page, bench, `in your own folder, ${bench.path('shop')}`)
    // The one that is there is a press away, and the words stay for a new one.
    await alert(page).getByRole('button', { name: 'Open it' }).click()
    await expect(strip(page).locator('.where')).toContainText(bench.path('shop'))
    await command(page, 'New conversation')
    await expect(field(page)).toHaveValue('Look')
    await choosePlace(page, /^In an empty folder/)
    expect((await beginsAnother(page, bench)).place.type).toBe('empty')
  })

test('a first message that arrived is known again after the page is opened again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: twice })
  await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  await onItsWay(page, true)
  await begin(page, 'Look')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
  await page.reload()
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  await expect(field(page)).toHaveValue('Look')
  await click(page, 'Send')
  await saysItArrived(page, bench, `in your own folder, ${bench.path('shop')}`)
  expect((await beginsAnother(page, bench)).place.type).toBe('copy')
})

test('the same first message with the same choices begins one conversation, also after the page is opened again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  const { tries } = await onItsWay(page, true)
  await begin(page, 'Look')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
  await page.reload()
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  await expect(field(page)).toHaveValue('Look')
  await click(page, 'Send')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  await expect(alert(page)).toHaveCount(0)
  expect(tries.count).toBe(2)
  expect(await conversationsOf(bench)).toHaveLength(1)
})

test('a file that is ticked after the first message arrived makes it another one', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: twice })
  bench.write('shop/new.txt', 'new\n')
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, /without 1 uncommitted file$/)).toBeVisible()
  const { lose } = await onItsWay(page, true)
  await begin(page, 'Look')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
  await (await openWhere(page)).getByLabel('new.txt').check()
  await page.keyboard.press('Escape')
  lose()
  await expect(alert(page)).toContainText('The files that it would get have changed since')
  await click(page, 'Send')
  await saysItArrived(page, bench, 'in a private copy of shop')
  const { place } = await beginsAnother(page, bench)
  expect(place.taken).toEqual(['new.txt'])
})

test('a mode that is chosen after the first message arrived makes it another one', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  claude(bench, {
    mode: 'plan',
    own_mode: 'bypassPermissions',
    turns: [[{ say: 'Here.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  // Flab knows the modes of an engine once it has run.
  await write(page, 'First')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  await command(page, 'New conversation')
  const { lose, tries } = await onItsWay(page, true, { losesTwo: true })
  await begin(page, 'Look')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(2)
  // The list of modes is off until Flab has answered, or nobody knows whether it will.
  lose()
  await expect.poll(() => tries.count).toBe(2)
  await chooseMode(page, 'Accept edits')
  await expect(alert(page)).toContainText('What you chose below isn’t the same any more')
  await click(page, 'Send')
  await saysItArrived(page, bench, 'in a private copy of shop', 2)
  expect((await beginsAnother(page, bench, 3)).mode.mode).toBe('acceptEdits')
})

test('an engine that changes while the first message is on its way counts for the next press', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const { lose, tries } = await onItsWay(page, false)
  await begin(page, 'Look')
  await chooseEngine(page, 'maker')
  lose()
  await expect(alert(page)).toContainText('What you chose below isn’t the same any more')
  expect(tries.count).toBe(1)
  await click(page, 'Send')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
  const [one] = await conversationsOf(bench)
  expect((await bench.flab('show', one.ref.id)).engine).toBe('maker')
})

test('a commit while the first message is on its way is said, and the message stays', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  const { lose, tries } = await onItsWay(page, false)
  await begin(page, 'Look')
  bench.write('shop/more.txt', 'more\n')
  const commit = bench.commit('shop')
  const looked = looksAt(page)
  await page.evaluate(() => dispatchEvent(new Event('focus')))
  await (await looked).finished()
  lose()
  await expect(alert(page)).toContainText('The files that it would get have changed since')
  await expect(field(page)).toHaveValue('Look')
  expect(tries.count).toBe(1)
  await click(page, 'Send')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  const [one, ...others] = await conversationsOf(bench)
  expect(others).toEqual([])
  expect((await bench.flab('show', one.ref.id)).place.commit).toBe(commit)
})

for (const [title, notes] of [
  ['', false],
  [', which has notes', true],
] as const)
  test(`a first message that arrived is never begun again for another product without a word${title}`, async ({
    page,
    create,
  }) => {
    const bench = await create({ products: ['shop', 'mail'], talk: twice })
    if (notes) {
      bench.write('flab/products/mail/notes/money.md', 'In cents.\n')
      bench.commit('flab')
    }
    await bench.serve()
    await openTalk(page, bench)
    await chooseAbout(page, 'shop')
    await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
    const { lose, tries } = await onItsWay(page, true, { losesTwo: true })
    await begin(page, 'Look')
    await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
    // The product is off until Flab has answered, or nobody knows whether it will.
    lose()
    await expect.poll(() => tries.count).toBe(2)
    await expect(field(page)).toHaveValue('Look')
    await chooseAbout(page, 'mail')
    await expect(alert(page)).toContainText('What you chose below isn’t the same any more')
    if (notes) await expect(strip(page).getByText('1 card goes along.')).toBeAttached()
    await click(page, 'Send')
    await saysItArrived(page, bench, 'in a private copy of shop')
    expect((await beginsAnother(page, bench)).product).toBe('mail')
  })

test('Send waits when another ignored file would go along', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  bench.write('shop/.gitignore', '*.env\n')
  bench.write('shop/.worktreeinclude', '*.env\n')
  bench.commit('shop')
  await bench.serve()
  await openTalk(page, bench)
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  await field(page).fill('Look')
  const send = press(page, 'Send')
  const waits = () =>
    send.evaluate((button) => {
      const seen = { waited: button.getAttribute('aria-disabled') === 'true' }
      new MutationObserver(() => {
        if (button.getAttribute('aria-disabled') === 'true') seen.waited = true
      }).observe(button, { attributeFilter: ['aria-disabled'] })
      Object.assign(window, { seen })
    })
  const waited = () =>
    page.evaluate(() => (window as unknown as { seen: { waited: boolean } }).seen.waited)
  const lookAgain = async () => {
    const looked = looksAt(page)
    await page.evaluate(() => dispatchEvent(new Event('focus')))
    await (await looked).finished()
  }
  await untilItCounts(send)
  await waits()
  // With nothing new, nobody has to wait.
  await lookAgain()
  await lookAgain()
  expect(await waited()).toBe(false)
  bench.write('shop/new.env', 'a secret\n')
  await lookAgain()
  await expect.poll(waited).toBe(true)
  await expect(await openWhere(page)).toContainText('new.env')
})

test('a repository that Flab can’t look at leaves the others to choose from', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  addRepository(bench)
  bench.changeSettings({ repositories: { 'example.com/shop': bench.path('shop') } })
  await bench.serve()
  await openTalk(page, bench)
  await chooseRepository(page, second)
  await expect(strip(page)).toContainText('Flab can’t look at the folder')
  await write(page, 'Look')
  await expect(alert(page).last()).toContainText('Choose another repository, ')
  expect(await conversationsOf(bench)).toHaveLength(0)
  const choices = await openWhere(page, 'About')
  await expect(choices.getByRole('radio', { name: second })).toBeChecked()
  await page.keyboard.press('Escape')
  await expect(choices).toHaveCount(0)
  await chooseRepository(page, 'example.com/shop')
  await expect(press(page, /^Where it works: In a private copy/)).toBeVisible()
  await click(page, 'Send')
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  const [one] = await conversationsOf(bench)
  expect((await bench.flab('show', one.ref.id)).place.repository).toBe(bench.path('shop'))
})

test('a first message that nothing changed for arrives once when Flab is back', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  const arrive = await hold(page, /\/api\/conversations$/, 'POST')
  await begin(page, 'Look')
  await server.stop()
  arrive()
  await expect(alert(page)).toContainText('this page asks again when Flab is back')
  await bench.serve(server.port)
  await expect(wordsOf(answers(page))).toHaveText('Here.')
  await expect(strip(page).locator('.where')).toContainText(bench.path('shop'))
  expect(await conversationsOf(bench)).toHaveLength(1)
})

/** The settings name another folder with the same commit. The page hears of it once it is let go. */
async function moveAway(page: Page, bench: Bench, name = 'shop') {
  const moved = bench.path('moved')
  bench.git('', 'clone', '--quiet', bench.path(name), moved)
  const release = await hold(page, /\/api\/(products\/shop\/place|flab-place)(\?|$)/, 'GET')
  bench.changeSettings(
    name === 'shop' ? { repositories: { 'example.com/shop': moved } } : { flab_repository: moved },
  )
  return { moved, release }
}

for (const [title, where] of [
  ['your own folder', /^In my own folder/],
  ['a private copy', /^In a private copy/],
  ['your Flab repository', undefined],
] as const)
  test(`a first message never begins in another folder than the page shows: ${title}`, async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[{ say: 'Here.' }]] })
    await bench.serve()
    await openTalk(page, bench)
    const name = where ? 'shop' : 'flab'
    if (where) await choosePlace(page, where)
    else await chooseAbout(page, /^Your Flab repository/)
    const mine = where?.test('In a private copy')
      ? press(page, 'Where it works: In a private copy')
      : press(page, new RegExp(`^Where it works: In your own folder, ${bench.path(name)}`))
    await expect(mine).toBeVisible()
    const { moved, release } = await moveAway(page, bench, name)
    await write(page, 'Look')
    await expect(alert(page)).toContainText(
      `${bench.path(name)} any more. It is ${moved} now, so nothing began`,
    )
    await expect(field(page)).toHaveValue('Look')
    expect(await conversationsOf(bench)).toHaveLength(0)
    release()
    await expect(await openWhere(page)).toContainText(moved)
    await page.keyboard.press('Escape')
    await click(page, 'Send')
    await expect(wordsOf(answers(page))).toHaveText('Here.')
    const [one, ...others] = await conversationsOf(bench)
    expect(others).toEqual([])
    const { place } = await bench.flab('show', one.ref.id)
    expect(place.path ?? place.repository).toBe(moved)
  })

test('a first message that is sent again when Flab is back stays out of another folder', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Here.' }]] })
  const server = await bench.serve()
  await openTalk(page, bench)
  await choosePlace(page, /^In my own folder/)
  await expect(inMine(page, bench.path('shop'))).toBeVisible()
  const { lose, tries } = await onItsWay(page, false)
  await begin(page, 'Look')
  await server.stop()
  lose()
  await expect(alert(page)).toContainText('this page asks again when Flab is back')
  const { moved, release } = await moveAway(page, bench)
  await bench.serve(server.port)
  await expect(alert(page)).toContainText(`It is ${moved} now, so nothing began`)
  expect(tries.count).toBe(2)
  expect(await conversationsOf(bench)).toHaveLength(0)
  release()
  await expect(inMine(page, moved)).toBeVisible()
  await click(page, 'Send')
  await expect(strip(page).locator('.where')).toContainText(moved)
  expect(await conversationsOf(bench)).toHaveLength(1)
})

const lookAbove = 'Look above before you send this one.'

/** The first message arrived, nobody knows it, and the place is another one since. */
async function arrivedElsewhere(page: Page, bench: Bench) {
  await expect(press(page, 'Where it works: In a private copy')).toBeVisible()
  const { lose } = await onItsWay(page, true)
  await begin(page, 'Look')
  await expect.poll(() => conversationsOf(bench)).toHaveLength(1)
  await choosePlace(page, /^In an empty folder/)
  lose()
  await expect(alert(page)).toContainText('That can’t send it twice.')
}

test('words that change after a first message that may have arrived can begin a second one, and the page says so', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: twice })
  await bench.serve()
  await openTalk(page, bench)
  await arrivedElsewhere(page, bench)
  await field(page).press('End')
  // It stays there while the person goes on.
  for (const letter of ['e', 'd']) {
    await field(page).press(letter)
    await expect(alert(page)).toContainText(lookAbove)
    await expect(alert(page)).not.toContainText('twice')
  }
  expect((await beginsAnother(page, bench)).place.type).toBe('empty')
})

test('a card that is removed after a first message that may have arrived makes it another one, and the page says so', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: twice })
  bench.write('flab/products/shop/notes/money.md', 'In cents.\n')
  bench.commit('flab')
  await bench.serve()
  await openTalk(page, bench)
  await expect(strip(page).getByText('1 card goes along.')).toBeAttached()
  await arrivedElsewhere(page, bench)
  const remove = strip(page).getByRole('button', { name: /^Remove “/ })
  await untilItCounts(remove)
  await remove.click()
  await expect(remove).toHaveCount(0)
  await expect(alert(page)).toContainText(lookAbove)
  await expect(alert(page)).not.toContainText('twice')
  expect(await conversationsOf(bench)).toHaveLength(1)
})

test('words that are cut and pasted after a first message that may have arrived can begin a second one, and the page says so', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: twice })
  await bench.serve()
  await openTalk(page, bench)
  await arrivedElsewhere(page, bench)
  // Without any words, there is nothing that could be sent twice.
  await field(page).press('ControlOrMeta+a')
  await field(page).press('ControlOrMeta+x')
  await expect(field(page)).toHaveValue('')
  await expect(alert(page)).toHaveCount(0)
  await field(page).press('ControlOrMeta+v')
  await expect(field(page)).toHaveValue('Look')
  await expect(alert(page)).toContainText(lookAbove)
  expect((await beginsAnother(page, bench)).place.type).toBe('empty')
})

test('an interrupted one says why, and what happens next', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'Half' }], [{ say: 'Again.' }]] })
  const id = await bench.talk('First')
  await expect.poll(async () => (await bench.flab('show', id)).runner).toBe(false)
  bench.cutLastTurn(id)
  await bench.serve()
  await openTalk(page, bench)
  await choose(page, 'First')
  await expect(status(page)).toContainText('It was interrupted')
  await expect(status(page)).toContainText('Your next message starts the engine again.')
  await write(page, 'Go on')
  await expect(wordsOf(answers(page).last())).toHaveText('Again.')
})

test('the keyboard can do everything', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ say: 'One.' }, asks('make'), 'answered'], [{ say: 'Two.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await field(page).focus()
  const ready = (name: string) =>
    expect(press(page, name)).not.toHaveAttribute('aria-disabled', 'true')
  await page.keyboard.type('Hello')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.type('there')
  await ready('Send')
  await page.keyboard.press('Enter')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^You, / }))).toHaveText(
    /Hello\s*there/,
  )
  await expect(field(page)).toBeFocused()

  // The question is right before the field.
  await ready('Allow once')
  for (let n = 0; n < 12; n++) {
    await page.keyboard.press('Shift+Tab')
    if (await press(page, 'Allow once').evaluate((one) => one === document.activeElement)) break
  }
  await expect(press(page, 'Allow once')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(answers(page).last()).toContainText('allow_once')
  await expect(field(page)).toBeFocused()

  // In the tool: first the switch for a screen reader, then the messages. Nobody scrolled, so there
  // is no way back to the end.
  await expect(press(page, 'Allow once')).toHaveCount(0)
  await expect(talk(page).getByRole('button', { name: 'To the end' })).toHaveCount(0)
  const keep = talk(page).getByRole('button', { name: 'Keep the text of all messages' })
  for (let n = 0; n < 6; n++) {
    await page.keyboard.press('Shift+Tab')
    if (await keep.evaluate((one) => one === document.activeElement)) break
  }
  await expect(keep).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(keep).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Tab')
  await expect(talk(page).getByRole('main')).toBeFocused()
  await page.keyboard.press('n')
  const first = talk(page).locator('article:focus')
  await expect(first).toHaveCount(1)
  for (let n = 0; n < 6; n++) await page.keyboard.press('p')
  await expect(first).toHaveAttribute('aria-label', /^You/)
  await page.keyboard.press('n')
  await expect(first).toHaveAttribute('aria-label', /^Answer/)
})

test('what is typed right after “New conversation” goes into the new one', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Alpha')
  await expect(status(page)).toContainText('It’s your turn.')
  // The core answers nothing any more, so nothing of this can wait for it.
  await page.route('**/api/**', () => {})
  await command(page, 'New conversation')
  await page.keyboard.type('Beta')
  await expect(field(page)).toHaveAttribute('aria-label', 'First message')
  await expect(field(page)).toHaveValue('Beta')
  const drafts = await page.evaluate(() =>
    Object.entries(localStorage)
      .filter(([name]) => name.startsWith('draft '))
      .map(([name, value]) => [name, JSON.parse(value).text]),
  )
  expect(drafts).toEqual([['draft new', 'Beta']])
  await page.unrouteAll({ behavior: 'ignoreErrors' })
})

test('what one tab sent leaves the field of the other one', async ({ page, context, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('It’s your turn.')
  await field(page).fill('Deploy it')
  const other = await context.newPage()
  await openTalk(other, bench)
  await choose(other, 'First')
  await expect(field(other)).toHaveValue('Deploy it')
  // Only the tab in front has the keyboard in a field.
  await field(other).blur()
  await click(page, 'Send')
  await expect(field(page)).toHaveValue('')
  await expect(field(other)).toHaveValue('')
})

test('a new text that begins with the words on their way stays whole', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('It’s your turn.')
  let arrive = () => {}
  const held = new Promise<void>((resolve) => {
    arrive = resolve
  })
  await page.route('**/messages', async (route) => {
    await held
    await route.continue()
  })
  await write(page, 'Deploy')
  await field(page).fill('Deploy not before Monday')
  arrive()
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
  await expect(field(page)).toHaveValue('Deploy not before Monday')
})

test('one yes is for commands that begin alike, and the question says so', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        asks('cargo test', '.', 'workdir'),
        'answered',
        asks('cargo test --lib one', '.', 'workdir'),
        'answered',
      ],
      [asks('cargo publish', '.', 'workdir'), 'answered'],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  await expect(strip(page)).toContainText(
    '“Allow cargo test here”: Commands that begin with cargo test, for all agents of this conversation.',
  )
  await click(page, 'Allow cargo test here')
  await expect(status(page)).toContainText('It’s your turn.')
  await more(page, 'About this conversation')
  const about = page.getByRole('dialog', { name: 'About this conversation' })
  await expect(about).toContainText('Commands that begin with cargo test')
  await expect(about).toContainText('Used 2 times.')
  await about.getByRole('button', { name: 'Close' }).click()
  // Another command of the same program is another question.
  await write(page, 'Publish it')
  await expect(press(page, 'Allow once')).toBeVisible()
  await click(page, 'No')
})

test('how much an engine asks is chosen beside its model, and nothing warns of it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  // The person's own settings name another mode than full access.
  claude(bench, {
    key: 'ANTHROPIC_API_KEY',
    mode: 'plan',
    turns: [[{ say: 'One.' }], [{ say: 'Two.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  await expect(wordsOf(answers(page).last())).toHaveText('One.')
  await openChoice(page)
  await expect(menu(page)).toContainText('paid by use')
  await page.keyboard.press('Escape')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Plan')
  await expect(modeRow(page, 'Plan')).toContainText(
    'Looks around and writes a plan, and asks you before it changes something',
  )
  // Of a mode that Flab has no words for, what the engine says of it stands in quotes.
  await expect(modeRow(page, 'Auto')).toContainText(
    '“Claude Code decides by itself what it may do without you”',
  )
  await modeRow(page, 'Full access').click()
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Full access')
  await expect(modeRow(page, 'Full access')).toContainText('from the next message')
  // Who chose it knows it. The colour of a warning is for what somebody has to do something about.
  const colours = () =>
    strip(page).evaluate((element) =>
      [element, ...element.querySelectorAll('*')].map(
        (one) => getComputedStyle(one).backgroundColor,
      ),
    )
  const attention = await page.evaluate(() => {
    const probe = document.body.appendChild(document.createElement('i'))
    probe.style.backgroundColor = 'var(--flab-attention-fill)'
    const { backgroundColor } = getComputedStyle(probe)
    probe.remove()
    return backgroundColor
  })
  expect(await colours()).not.toContain(attention)
  await page.keyboard.press('Escape')
  await write(page, 'Go on')
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
  const [one] = await conversationsOf(bench)
  expect((await bench.flab('show', one.ref.id)).mode.mode).toBe('bypassPermissions')
  // The field names it, as it names the model, and says nothing more about it.
  await expect(modeButton(page)).toContainText('Full access')
  await expect(strip(page).getByText(/full access|never|nothing/i)).toHaveCount(1)
  expect(await colours()).not.toContain(attention)

  // A new one begins with it, or with another.
  await command(page, 'New conversation')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Full access')
  await modeRow(page, 'Accept edits').click()
  await write(page, 'Change it')
  const latest = async () => (await conversationsOf(bench))[0]?.mode?.mode
  await expect.poll(latest).toBe('acceptEdits')
})

test('a mode that is chosen for a new conversation is that of the next one too, and the field names it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  // The person's own settings name another mode than full access.
  claude(bench, { mode: 'plan', turns: [[{ say: 'One.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Zero')
  await ended(bench, 1)
  await expect(modeButton(page)).toContainText('Plans, asks before changes')

  await command(page, 'New conversation')
  await chooseMode(page, 'Full access')
  await expect(modeButton(page)).toContainText('Full access')
  await write(page, 'First')
  const latest = async () => {
    const [one, ...others] = await conversationsOf(bench)
    return [others.length + 1, one.mode?.mode]
  }
  await expect.poll(latest).toEqual([2, 'bypassPermissions'])
  // Also while it goes on, and whole on a small phone.
  const mode = modeButton(page).getByText('Full access')
  await expect(mode).toBeVisible()
  const { width, height } = page.viewportSize() as { width: number; height: number }
  await page.setViewportSize({ width: 320, height: 640 })
  await expect(mode).toBeVisible()
  await expect.poll(() => mode.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)
  await page.setViewportSize({ width, height })

  await command(page, 'New conversation')
  await expect(modeButton(page)).toContainText('Full access')
  await write(page, 'Second')
  await expect.poll(latest).toEqual([3, 'bypassPermissions'])
})

test('the field names the mode of a new conversation also before its engine has started', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  // The person's own settings name another mode than full access.
  const script = { mode: 'plan', turns: [[{ say: 'One.' }]] }
  gated(bench, claude(bench, script))
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await command(page, 'New conversation')
  await chooseMode(page, 'Full access')
  rmSync(bench.path('go'))
  await write(page, 'Second')
  await expect(strip(page).getByText('Waits for the engine')).toBeVisible()
  await expect(modeButton(page)).toContainText('Full access')
  // Another one can be chosen until then, once the message is taken back.
  await openModes(page)
  await expect(modeRow(page, 'Accept edits')).toBeDisabled()
  await page.keyboard.press('Escape')
  await click(page, /^Take back /)
  await chooseMode(page, 'Accept edits')
  await expect(modeButton(page)).toContainText('Changes files without asking')
  await click(page, 'Send')
  bench.let('go')
  const latest = async () => (await conversationsOf(bench))[0]?.mode?.mode
  await expect.poll(latest).toBe('acceptEdits')
  await expect(modeButton(page)).toContainText('Changes files without asking')
})

test('the field says the mode of the engine’s settings, and a message waits if they say another one by now', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  const turns = [[{ say: 'One.' }], [{ say: 'Two.' }]]
  gated(bench, claude(bench, { mode: 'default', turns }))
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  await expect(modeButton(page)).toContainText('Asks before changes')

  // The settings of the engine can say another one by now, or for another folder.
  bench.write('claude/script.json', JSON.stringify({ mode: 'bypassPermissions', turns }))
  await command(page, 'New conversation')
  await expect(modeButton(page)).toContainText('Asks before changes')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Ask')
  await expect(modeRow(page, 'Ask')).toContainText('Asks before changes')
  await page.keyboard.press('Escape')
  rmSync(bench.path('go'))
  await write(page, 'Second')
  await expect(strip(page).getByText('Waits for the engine')).toBeVisible()
  await expect(modeButton(page)).toContainText('Asks before changes')
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('Ask')
  await expect(modeRow(page, 'Ask')).toContainText('Asks before changes')
  await page.keyboard.press('Escape')
  // Then the engine says it, and does nothing until the person has.
  bench.let('go')
  const waiting = strip(page).getByRole('list', { name: 'Messages that wait to be sent' })
  await expect(waiting).toContainText(
    'the engine began in the mode “Full access”, which asks nothing, and the field said “Asks before changes”',
  )
  await expect(modeButton(page)).toContainText('Full access')
  await expect(modeButton(page)).not.toContainText('settings')
  await expect(answers(page)).toHaveCount(0)
  await click(page, sendsIn)
  await expect(wordsOf(answers(page).last())).toHaveText('One.')

  // Also where there is little room.
  await command(page, 'New conversation')
  await page.setViewportSize({ width: 320, height: 640 })
  const words = modeButton(page).getByText('Full access')
  await expect(words).toBeVisible()
  await expect.poll(() => words.evaluate((one) => one.scrollWidth <= one.clientWidth)).toBe(true)
})

test('a mode that the engine does not go back to holds the message until another is chosen', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  // One that can't be chosen, as from settings that changed since.
  const script = { mode: 'nope', turns: [[{ say: 'One.' }], [{ say: 'Two.' }]] }
  claude(bench, script)
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  const [{ ref }] = await conversationsOf(bench)
  await expect
    .poll(async () => (await bench.flab('show', ref.id)).runner, { timeout: 30_000 })
    .toBeFalsy()
  bench.write('claude/script.json', JSON.stringify({ ...script, mode: 'bypassPermissions' }))
  await write(page, 'Second')
  const waiting = strip(page).getByRole('list', { name: 'Messages that wait to be sent' })
  await expect(waiting).toContainText("doesn't go back to the mode “nope”")
  await expect(waiting).toContainText('Choose a mode beside the model')
  // What counts, and not what the engine would do.
  await expect(modeButton(page)).toContainText(silent('nope'))
  await openModes(page)
  await expect(chosenMode(page)).toHaveText('nope')
  await expect(modeRow(page, 'nope')).toContainText('doesn’t offer it now')
  await expect(modeRow(page, 'nope')).toBeDisabled()
  // The others are those of the session that didn't take it, and not of the one before.
  await expect(modeRow(page, 'Full access')).toHaveCount(1)
  await modeRow(page, 'Plan').click()
  // The message goes with the button that then names the mode.
  await expect(modeButton(page)).toContainText('Plans, asks before changes')
  await expect(waiting).toBeVisible()
  await click(page, 'Send it in “Plan” (plans, asks before changes)')
  await expect(wordsOf(answers(page).last())).toHaveText('Two.')
  await expect(modeButton(page)).toContainText('Plans, asks before changes')
})

/** A repository that starts and uses things, and an installed Claude Code to choose. */
function repositoryThatStarts(bench: Bench) {
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify({ turns: [] }))
  bench.write(
    'shop/.mcp.json',
    JSON.stringify({ mcpServers: { docs: { command: 'node', args: ['serve-docs.js'] } } }),
  )
  bench.write(
    'shop/.claude/settings.json',
    JSON.stringify({
      hooks: { SessionStart: [{ hooks: [{ type: 'command', command: './set\u202eup.sh' }] }] },
      apiKeyHelper: './key.sh',
      env: { BASE_URL: 'http://localhost:1' },
      enabledPlugins: { 'review@team': true },
    }),
  )
  bench.write('shop/.claude/settings.local.json', '{ not JSON')
  bench.commit('shop')
}

const started = [
  'MCP server docs: node serve-docs.js (.mcp.json)',
  'Hook SessionStart: ./set⟨202E⟩up.sh (.claude/settings.json)',
  'Helper apiKeyHelper: ./key.sh (.claude/settings.json)',
  'Variable BASE_URL (.claude/settings.json)',
  'Plugin review@team (.claude/settings.json)',
  '.claude/settings.local.json, and Flab can’t say all that is in it',
]

test('what a repository starts in Claude Code stands where the place is chosen', async ({
  page,
  create,
}) => {
  const bench = await create()
  repositoryThatStarts(bench)
  await bench.serve()
  await openTalk(page, bench)
  await chooseEngine(page, 'Claude Code')
  // Nothing at the field says it.
  await expect(strip(page)).not.toContainText('of the repository')
  const where = await openWhere(page)
  const said = where.getByRole('status').filter({ hasText: 'these of the repository' })
  await expect(said.getByRole('listitem')).toHaveText(started)
  await where.getByRole('radio', { name: /^In an empty folder/ }).check()
  await expect(said).toHaveCount(0)
  await where.getByRole('radio', { name: /^In my own folder/ }).check()
  await expect(said.getByRole('listitem')).toHaveText(started)
  await page.keyboard.press('Escape')
  await chooseEngine(page, 'OpenCode')
  await openWhere(page)
  await expect(said).toHaveCount(0)
})

test('the choices of a new conversation are never covered, however low the window is', async ({
  page,
  create,
}) => {
  const bench = await create()
  repositoryThatStarts(bench)
  await bench.serve()
  await openTalk(page, bench)
  await chooseEngine(page, 'Claude Code')
  for (const [width, height] of [
    [1280, 720],
    [1440, 900],
    [390, 844],
    // Such as with the keyboard of a phone open.
    [390, 420],
  ] as const) {
    await resize(page, { width, height })
    for (const name of ['About', 'Where it works'] as const) {
      const choices = await openWhere(page, name)
      for (const control of await choices.locator('input, button').all()) {
        await control.scrollIntoViewIfNeeded()
        await expect.poll(() => isThere(control)).toBe(true)
        await expect(field(page)).toBeInViewport({ ratio: 1 })
      }
      await page.keyboard.press('Escape')
    }
  }
})

test('what a repository starts in Claude Code is said where a run is started', async ({
  page,
  create,
}) => {
  const bench = await create()
  repositoryThatStarts(bench)
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Product', { exact: true }).selectOption('shop')
  const said = dialog.getByRole('status').filter({ hasText: 'without asking you' })
  await expect(said).toContainText('A worker that is Claude Code starts or uses these')
  await expect(said.getByRole('listitem')).toHaveText(started)
})

test('where a run is started, it says while Flab looks, and if it can’t tell', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  // An installed Claude Code, so a worker can be one. The repository starts nothing by itself.
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  await bench.serve()
  await bench.open(page)
  const dialog = page.getByRole('dialog')
  const said = dialog.getByRole('status').filter({ hasText: /this repository/ })
  const button = dialog.getByRole('button', { name: 'Start the run' })

  for (const viewport of [
    { width: 1360, height: 820 },
    { width: 390, height: 844 },
  ]) {
    await page.setViewportSize(viewport)
    for (const fails of [false, true]) {
      const { promise, resolve: release } = Promise.withResolvers<void>()
      await page.route(/\/place(\?|$)/, async (route) => {
        await promise
        if (fails) await route.abort()
        else await route.continue()
      })
      await page.getByRole('button', { name: 'Start a run' }).click()
      await dialog.getByLabel('Product', { exact: true }).selectOption('shop')
      await expect(said).toHaveText(
        'Flab is still looking at what this repository starts by itself.',
      )
      const before = await button.boundingBox()
      release()
      if (fails) {
        await expect(said).toHaveText('Flab can’t tell what this repository starts by itself.')
      } else await expect(said).toHaveCount(0)
      expect(await button.boundingBox()).toEqual(before)
      await dialog.getByRole('button', { name: 'Close' }).click()
      await page.unroute(/\/place(\?|$)/)
    }
  }
})

test('a run isn’t started before it is known what the repository starts', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  const arrive = await hold(page, /\/api\/engines$/, 'GET')
  // Pressed from within the page, just after Flab has what it waited for. A press that is sent from
  // here can come on a busy computer when the button counts already.
  const pressOnArrival = () =>
    page.evaluate(() => {
      const seen = window as unknown as { pressed: Promise<void> }
      seen.pressed = new Promise((done) => {
        const observer = new PerformanceObserver((list) => {
          if (!list.getEntries().some(({ name }) => name.endsWith('/api/engines'))) return
          observer.disconnect()
          // Long enough for the page to take it in, and shorter than the button’s wait.
          setTimeout(() => {
            document
              .querySelector('dialog button[type="submit"]')
              ?.dispatchEvent(
                new MouseEvent('click', { bubbles: true, cancelable: true, detail: 1 }),
              )
            done()
          }, 100)
        })
        observer.observe({ type: 'resource' })
      })
    })
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('What to do').fill('Say hello')
  const button = dialog.getByRole('button', { name: 'Start the run' })
  await expect(button).toHaveAttribute('aria-disabled', 'true')
  await button.click({ force: true })
  await dialog.getByLabel('What to do').press('Tab')
  await pressOnArrival()
  arrive()
  await page.evaluate(() => (window as unknown as { pressed: Promise<void> }).pressed)
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
  await expect(dialog).toBeVisible()
  expect(await runsOf(bench)).toEqual([])
})

test('“Next step” starts no run before what the repository starts is to be seen', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  repositoryThatStarts(bench)
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  await expect(status(page)).toContainText('It’s your turn.')
  await more(page, 'Next step…')
  const form = page.getByRole('dialog', { name: 'Next step' })
  await expect(form.getByRole('textbox', { name: 'Title' })).toBeVisible()
  const arrive = await hold(page, /\/api\/products\/shop\/place$/, 'GET')
  await form.getByRole('radio', { name: 'A run of a factory' }).check()
  const button = form.getByRole('button', { name: 'Start the run' })
  await expect(button).toHaveAttribute('aria-disabled', 'true')
  await expect(form).toContainText(/Flab is still looking at/)
  arrive()
  await expect(
    form.getByRole('status').filter({ hasText: 'without asking you' }).getByRole('listitem'),
  ).toHaveText(started)
  await expect(button).not.toHaveAttribute('aria-disabled', 'true')
})

test('without the list of engines, nothing starts a run, and it can be asked for again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'So once.' }]] })
  await bench.serve()
  const fails = /\/api\/engines$/
  const dialog = page.getByRole('dialog')
  const start = dialog.getByRole('button', { name: 'Start the run' })
  const askAgain = async () => {
    await expect(dialog).toContainText('Flab couldn’t load the list of engines.')
    await expect(start).toHaveAttribute('aria-disabled', 'true')
    await page.unroute(fails)
    await dialog.getByRole('button', { name: 'Try again' }).click()
    await expect(dialog).not.toContainText('list of engines')
    await dialog.getByRole('button', { name: 'Close' }).click()
  }

  await bench.open(page)
  await page.route(fails, (route) => route.abort())
  await page.getByRole('button', { name: 'Start a run' }).click()
  await askAgain()

  await openTalk(page, bench)
  await write(page, 'Hello')
  await expect(status(page)).toContainText('It’s your turn.')
  await page.route(fails, (route) => route.abort())
  await more(page, 'Next step…')
  await dialog.getByRole('radio', { name: 'A run of a factory' }).check()
  await dialog.getByLabel('Product', { exact: true }).selectOption('shop')
  await askAgain()
  expect(await runsOf(bench)).toEqual([])
})

test('a command that the engine didn’t list is said at the field', async ({ page, create }) => {
  const bench = await create({ talk: [] })
  claude(bench, { turns: [[{ say: 'Done.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  const said = strip(page).getByText('The engine listed no command')
  // Nothing is known of an engine before it has started once.
  await field(page).fill('/nope')
  await expect(said).toHaveCount(0)
  await write(page, 'Hello')
  await expect(wordsOf(answers(page).last())).toHaveText('Done.')
  await field(page).fill('/nope now')
  await expect(said).toHaveText('The engine listed no command /nope.')
  for (const text of ['/greet me', '/home/someone/notes', 'see /nope']) {
    await field(page).fill(text)
    await expect(said).toHaveCount(0)
  }
})

test('a message that the engine never got is said to be not sent, and nothing else', async ({
  page,
  create,
}) => {
  const keeps: Step = {
    send: [
      'session/update',
      {
        sessionId: 's1',
        update: { sessionUpdate: 'session_info_update', _meta: { 'flab/queued': true } },
      },
    ],
  }
  const bench = await create({
    talk: [[keeps, { say: 'of its own' }, { think: 300 }, { exit: 3 }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Deploy')
  await expect(
    talk(page).getByText(/^It was interrupted: Your message wasn't sent: /),
  ).toBeVisible()
  await expect(talk(page).getByText('Nobody knows whether')).toHaveCount(0)
  await expect(strip(page).getByText('may have')).toHaveCount(0)
})

/** Claude Code as the engine of conversations, with a scripted program in place of `claude`. */
function claude(bench: Bench, script: object) {
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.write('claude/script.json', JSON.stringify(script))
  const fake = scripted('examples/fake-claude')
  const command = [scripted('flab'), 'claude-acp', '--claude', fake]
  bench.changeSettings({ engines: { opencode: command } })
  return command
}

test('the page says what still runs after a turn, and when it has ended, by itself', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  const background = (...commands: string[]) => ({
    send: {
      type: 'system',
      subtype: 'background_tasks_changed',
      tasks: commands.map((what) => ({
        task_id: what,
        task_type: 'local_bash',
        description: what,
      })),
    },
  })
  claude(bench, {
    turns: [
      [
        { state: 'running' },
        background('Serve the page'),
        { say: 'Started.' },
        { result: true },
        { state: 'idle' },
        { until: bench.path('ended') },
        background(),
        { until: bench.path('woke') },
        // Claude Code begins a turn by itself, and says nothing in it.
        { state: 'running' },
        { until: bench.path('slept') },
        { state: 'idle' },
      ],
    ],
  })
  // Longer than each look takes, so that only the engine’s own messages can say it.
  bench.changeSettings({ idle_minutes: 0.1 })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Serve it')
  await expect(status(page)).toContainText('A command still runs in the background')
  await expect(status(page)).toContainText('Serve the page')
  bench.write('ended', '')
  await expect(status(page)).toContainText('It’s your turn.')
  bench.write('woke', '')
  await expect(status(page)).toContainText('It goes on by itself.')
  bench.write('slept', '')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('that Claude Code isn’t signed in stays in sight on a phone', async ({ page, create }) => {
  const bench = await create({ talk: [] })
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify({ turns: [], signed_out: true }))
  bench.changeSettings({ conversation: { engine: 'claude' } })
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 800 })
  await openTalk(page, bench)
  await expect(strip(page).getByText('Claude Code isn’t signed in.')).toBeInViewport({ ratio: 1 })
})

test('an installed Claude Code can be chosen, and its name stays at the field', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify({ turns: [[{ say: 'Done.' }]] }))
  await bench.serve()
  await openTalk(page, bench)
  await chooseEngine(page, 'Claude Code')
  await expect(choice(page)).toContainText('Claude Code')
  await write(page, 'Hello')
  await expect(wordsOf(answers(page).last())).toHaveText('Done.')
  await expect(choice(page)).toContainText('Claude Code')
})

const scripted = (name: string) =>
  join(process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'), 'debug', name)
