/** A person talks to an engine on Flab's page. The engine follows a script. */
import { readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Locator, Page } from '@playwright/test'
import { command, resize, untilItCounts } from '../flab.ts'
import { expect, runsOf, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import {
  asked,
  asks,
  choice,
  choose,
  chooseEngine,
  click,
  field,
  openTalk,
  press,
  ran,
  readAll,
  status,
  strip,
  talk,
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
  await expect(strip(page).getByRole('radio', { name: 'A private copy' })).toBeChecked()
  await write(page, 'Why is the total wrong?')
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveText(
    'Why is the total wrong?',
  )
  const answer = talk(page).getByRole('article', { name: /^Answer/ })
  await expect(answer).toHaveText('It rounds each line')
  await expect(status(page)).toHaveText('It works.')
  await expect(field(page)).toBeFocused()
  await expect(field(page)).toHaveValue('')
  bench.let('go')
  await expect(answer.last()).toHaveText('and not the total.')
  await expect(status(page)).toContainText('It’s your turn.')
})

test('a question for permission says exactly what is asked, and is answered once', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[asks('cargo test\u202e --all'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Run them')
  const card = strip(page).getByRole('article', { name: /wants to/ })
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
  await expect(strip(page).getByText('Waits to be sent')).toBeVisible()
  await click(page, 'Stop and send')
  await expect(
    talk(page)
      .getByRole('article', { name: /^Answer/ })
      .last(),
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
  await expect(strip(page).getByText('Waits to be sent')).toBeVisible()
  await expect(press(page, 'Stop')).toBeVisible()
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  await expect(strip(page)).not.toContainText('ends this turn')
  bench.let('go')
  await expect(status(page)).toHaveText('It works.')
})

/** An engine that starts while `go` is there, and ends by itself if a test fails before that. */
function gated(bench: Bench, turns: Step[][]) {
  const wait = `for i in $(seq 3000); do test -e '${bench.path('go')}' && break; sleep 0.02; done; exec "$0" "$@"`
  bench.changeSettings({
    engines: { opencode: ['sh', '-c', wait, ...bench.engine('talk', turns)] },
  })
  bench.let('go')
}

test('while the engine of an older conversation starts, “Stop” works and there is no turn to end', async ({
  page,
  create,
}) => {
  const bench = await create()
  gated(bench, [[{ say: 'One.' }]])
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'First')
  await expect(status(page)).toContainText('No engine is running')
  rmSync(bench.path('go'))
  await write(page, 'Second')
  await expect(strip(page).getByText('Waits to be sent')).toBeVisible()
  await expect(press(page, 'Stop')).toBeVisible()
  await expect(press(page, 'Stop and send')).toHaveCount(0)
  await expect(strip(page)).not.toContainText('ends this turn')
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
  gated(bench, [['hang']])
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
    await expect(strip(page).getByRole('radio', { name: 'A private copy' })).toBeChecked()
    // Neither press was kept.
    await expect(send).not.toHaveAttribute('aria-disabled', 'true')
    await expect(field(page)).toHaveValue('Too early')
    expect(await conversationsOf(bench)).toEqual([])
    await send.click()
    await expect(status(page)).toContainText('It’s your turn.')
    await expect(strip(page)).toContainText('Works in a private copy of shop')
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
  await expect(talk(page).getByRole('article', { name: /^Answer/ })).toHaveText('One.')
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
    expect(await frame.locator('img, b').count()).toBe(0)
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
  await click(page, 'Send these answers')
  await expect(strip(page).getByRole('alert')).toContainText('“digits” needs a whole number')
  await page.reload()
  await expect(strip(page).getByLabel('There')).toBeChecked()
  await expect(strip(page).getByLabel('digits')).toHaveValue('two')
  await strip(page).getByLabel('digits').fill('3')
  await click(page, 'Send these answers')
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
  await write(page, 'Change it')
  const card = strip(page).getByRole('article')
  await expect(card).toContainText('line 299')
  await expect(card).toContainText('line 0')
  await expect(card).toContainText('the very end')
  const wider = await card.evaluate(
    (article) =>
      [article, ...article.querySelectorAll('*')].filter((e) => e.scrollWidth > e.clientWidth + 1)
        .length,
  )
  expect(wider).toBe(0)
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
    await write(page, 'Run it')
    await asked(bench)
    const card = strip(page).getByRole('article')
    const no = card.getByRole('button', { name: 'No', exact: true })
    const once = card.getByRole('button', { name: 'Allow once' })
    const always = card.getByRole('button', { name: 'Allow here' })
    await expect(no).not.toHaveAttribute('aria-disabled', 'true')
    for (const button of [no, once, always]) expect(await isThere(button)).toBe(true)
    await expect(card.getByRole('button').first()).toHaveText('No')
    await expect(card).toContainText('More to read')
    await expect(once).toHaveAttribute('aria-disabled', 'true')
    await expect(always).toHaveAttribute('aria-disabled', 'true')
    await once.click({ force: true })
    await page.waitForTimeout(1_000)
    await expect(once).toBeVisible()

    // To where the answers belong, which is the end of the text.
    await readAll(page)
    await expect(card).not.toContainText('More to read')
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
  await field(page).fill('Run it')
  const send = strip(page).getByRole('button', { name: 'Send', exact: true })
  await expect(send).not.toHaveAttribute('aria-disabled', 'true')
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
    await write(page, 'Run it')
    await asked(bench)
    await resize(page, { width, height })
    const card = strip(page).getByRole('article')
    const once = card.getByRole('button', { name: 'Allow once' })
    const answers = [
      card.getByRole('button', { name: 'No', exact: true }),
      once,
      card.getByRole('button', { name: 'Allow here' }),
    ]
    await expect(once).not.toHaveAttribute('aria-disabled', 'true')
    for (const button of answers) expect(await isThere(button)).toBe(true)
    // In one row.
    const tops = await Promise.all(answers.map(async (one) => (await one.boundingBox())?.y))
    expect(new Set(tops).size).toBe(1)
    await expect(card.locator('pre')).toHaveText([command, 'packages/shop'])
    await expect(press(page, 'Stop')).toBeInViewport({ ratio: 1 })
    for (const part of ['h3', '.part:nth-of-type(1) pre', '.part:nth-of-type(2) pre']) {
      const { seen, all } = await inSight(card, part)
      expect(seen, part).toBeGreaterThanOrEqual(all - 1)
    }

    // The field is one line, and what stops the engine stays.
    await expect(press(page, 'Stop')).toBeVisible()
    await expect(press(page, 'Send')).toBeHidden()
    await expect(press(page, /^Place and permissions/)).toBeHidden()
    await field(page).click()
    await expect(press(page, 'Send')).toBeVisible()
    await expect(press(page, /^Place and permissions/)).toBeVisible()
    await field(page).fill('Kept')

    // What was written stays, and a key on the one line sends none of it.
    await page.reload()
    // Whoever is in the field before the question comes keeps all of it.
    await expect(once).toBeVisible()
    await expect(press(page, 'Send')).toBeHidden()
    await expect(field(page)).toHaveValue('Kept')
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
    await write(page, 'Run it')
    await asked(bench)
    await resize(page, { width, height })
    const card = strip(page).getByRole('article')
    await expect(card).toContainText('More to read')
    const { seen, line } = await inSight(card, 'pre')
    expect(seen / line).toBeGreaterThanOrEqual(5)
  })
}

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
  const tool = page.locator('iframe[title="Conversation"]')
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

/**
 * The questions of which an answer can be pressed although their start isn't above it, by number.
 * The start is the title and the first line of what is wanted.
 */
const unseen = (page: Page) =>
  strip(page).evaluate((strip) =>
    [...strip.querySelectorAll('article')].flatMap((article, number) => {
      const start = article.querySelector('.part pre') as HTMLElement
      const line = start.getBoundingClientRect().top + 16
      const isEarly = [...article.querySelectorAll('.answers button')].some((button) => {
        const { x, y, width, height, top } = button.getBoundingClientRect()
        const hit = document.elementFromPoint(x + width / 2, y + height / 2)
        return hit !== null && button.contains(hit) && line > top
      })
      return isEarly ? [number + 1] : []
    }),
  )

for (const [width, height] of [
  [390, 844],
  [360, 640],
  [1360, 820],
] as const) {
  test(`the answers of a question never come before its start, at ${width}x${height}`, async ({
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
    await write(page, 'Run them')
    const cards = strip(page).getByRole('article')
    await expect(cards).toHaveCount(2)
    const no = (card: Locator) => card.getByRole('button', { name: 'No', exact: true })
    await expect(no(cards.first())).not.toHaveAttribute('aria-disabled', 'true')
    const above = strip(page).locator('.above')
    const frames = () =>
      page.evaluate(
        () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
      )
    const end = await above.evaluate((above) => above.scrollHeight - above.clientHeight)
    for (let at = 0; at <= end + 8; at += 8) {
      await above.evaluate((above, at) => {
        above.scrollTop = at
      }, at)
      await frames()
      expect(await unseen(page), `scrolled by ${at}`).toEqual([])
    }

    // The keyboard goes from one question to the answers of the next, and they are then on screen.
    await above.evaluate((above) => {
      above.scrollTop = 0
    })
    // The page has to see where it is now, as it has before anybody presses a key.
    await frames()
    await cards.first().locator('summary').focus()
    await frames()
    await page.keyboard.press('Tab')
    await expect(no(cards.last())).toBeFocused()
    await expect.poll(() => isThere(no(cards.last()))).toBe(true)
    expect(await unseen(page)).toEqual([])

    // After the first is answered, the second is there from its start.
    await above.evaluate((above) => {
      above.scrollTop = 0
    })
    await untilItCounts(no(cards.first()))
    await no(cards.first()).click()
    await expect(cards).toHaveCount(1)
    await expect(cards.getByRole('heading')).toBeInViewport({ ratio: 1 })
    await expect.poll(() => isThere(cards.getByRole('heading'))).toBe(true)
    await expect.poll(() => isThere(no(cards))).toBe(true)
    expect(await unseen(page)).toEqual([])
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
  await write(page, 'Test it')
  await expect(strip(page)).toContainText(
    '“Allow here”: Exactly this command, for all agents of this conversation.',
  )
  await click(page, 'Allow here')
  await expect(talk(page).getByText('Allowed before')).toBeVisible()
  await expect(status(page)).toContainText('It’s your turn.')
  await press(page, 'Place and permissions (1 allowed)').click()
  await expect(strip(page).getByRole('region', { name: 'Place and permissions' })).toContainText(
    'make test',
  )
  await click(page, 'Ask me again')
  await expect(strip(page)).toContainText('Nothing. What you allow')
  await write(page, 'Again')
  await expect(press(page, 'Allow once')).toBeVisible()
  await click(page, 'No')
  await expect(talk(page).getByText('Not allowed')).toBeVisible()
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
  await write(page, 'Test it')
  await click(page, 'Allow here')
  await press(page, 'Place and permissions (1 allowed)').click()
  const back = strip(page).getByRole('button', { name: 'Ask me again' })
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
  await expect(strip(page)).toContainText('Nothing. What you allow')
  expect(await allowed()).toEqual([])
})

test('“No” can say what to do instead', async ({ page, create }) => {
  const bench = await create({ talk: [[asks('make test'), 'answered'], [{ say: 'All right.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Test it')
  await strip(page).getByText('Say what to do instead').click()
  await strip(page).getByLabel('It becomes your next message').fill('Only the receipts')
  await click(page, 'Say no, and send this')
  await expect(answers(page).last()).toHaveText('All right.')
  await expect(
    talk(page)
      .getByRole('article', { name: /^You, / })
      .last(),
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
  await expect(strip(page).getByText('Waits to be sent')).toBeVisible()
  await field(page).fill('Newer')
  await click(page, 'Stop')
  await expect(field(page)).toHaveValue('Waits\n\nNewer')
  await expect(status(page)).toContainText('It’s your turn.')
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveCount(1)
  await click(page, 'Send')
  await expect(answers(page).last()).toHaveText('Second.')
})

test('another page answers first, and nothing here is pressed by accident', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [[asks('make test'), 'answered']] })
  await bench.serve()
  await openTalk(page, bench)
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
  await expect(answers(page).last()).toHaveText('Done.')
  const lines = talk(page).locator('article.tool')
  await expect(lines).toHaveCount(100)
  await expect(lines.last().locator('summary')).toContainText(/Failed.*exit 1/)
  await lines.last().locator('summary').click()
  await expect(lines.last().locator('pre')).toHaveText('red 99')
  // All of them are found in the page, although they are folded.
  await expect(lines.nth(3).locator('pre')).toHaveText('red 3')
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
  await expect(talk(page).getByText('Write the first message below')).toBeVisible()
  await expect(strip(page).getByLabel('About')).toHaveValue('')
  await write(page, 'Hi')
  await expect(answers(page)).toHaveText('Hello.')
  await expect(strip(page)).toContainText('Works in an empty folder')
})

test('only the files that somebody ticks go along', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ run: 'cat greeting.txt new.txt > seen' }, { say: 'Seen.' }]],
  })
  bench.write('shop/greeting.txt', 'changed\n')
  bench.write('shop/new.txt', 'new\n')
  await bench.serve()
  await openTalk(page, bench)
  const [greeting, other] = ['greeting.txt', 'new.txt'].map((name) => strip(page).getByLabel(name))
  await expect(greeting as Locator).not.toBeChecked()
  await expect(other as Locator).not.toBeChecked()
  await other?.check()
  await write(page, 'Look')
  await expect(answers(page)).toHaveText('Seen.')
  const [one] = (await bench.flab('conversations')).conversations
  const copy = join(bench.data, 'conversations', one.ref.id, 'worktree')
  expect(readFileSync(join(copy, 'seen'), 'utf8')).toBe('hello\nnew\n')
  await press(page, 'Place and permissions').click()
  await expect(strip(page)).toContainText(
    'These went along although they weren’t committed: new.txt',
  )
})

test('in my own folder, the page always says so, and who else is there', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [['until_cancelled']] })
  await bench.serve()
  await openTalk(page, bench)
  await strip(page).getByLabel('My folder').check()
  await write(page, 'First one')
  await expect(strip(page)).toContainText(`Works in your own folder ${bench.path('shop')}`)
  await expect(talk(page).getByRole('banner')).toContainText('It works in your own folder')
  await command(page, 'New conversation')
  // The next one begins in a copy again.
  await expect(strip(page).getByLabel('A private copy')).toBeChecked()
  await strip(page).getByLabel('My folder').check()
  await expect(strip(page)).toContainText('Another conversation works in this folder already')
  await expect(strip(page)).toContainText('“First one”')
  await choose(page, 'First one')
  await click(page, 'Stop')
  await expect(status(page)).toContainText('It’s your turn.')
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
  await expect(talk(page).getByRole('banner')).toContainText('Interrupted')
  await write(page, 'Go on')
  await expect(answers(page).last()).toHaveText('Again.')
})

test('the keyboard can do everything', async ({ page, create }) => {
  const bench = await create({
    talk: [[{ say: 'One.' }, asks('make'), 'answered'], [{ say: 'Two.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  const ready = (name: string) =>
    expect(press(page, name)).not.toHaveAttribute('aria-disabled', 'true')
  await page.keyboard.type('Hello')
  await page.keyboard.press('Shift+Enter')
  await page.keyboard.type('there')
  await ready('Send')
  await page.keyboard.press('Enter')
  await expect(talk(page).getByRole('article', { name: /^You, / })).toHaveText(/Hello\s*there/)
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
  await expect(answers(page).last()).toHaveText('Two.')
  await expect(field(page)).toHaveValue('Deploy not before Monday')
})

test('one yes is for commands that begin alike, and the question says so', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [asks('cargo test', '.'), 'answered', asks('cargo test --lib one', '.'), 'answered'],
      [asks('cargo publish', '.'), 'answered'],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Test it')
  await expect(strip(page)).toContainText(
    '“Allow cargo test here”: Commands that begin with cargo test, for all agents of this conversation.',
  )
  await click(page, 'Allow cargo test here')
  await expect(talk(page).getByText('Allowed before')).toBeVisible()
  await expect(status(page)).toContainText('It’s your turn.')
  await press(page, 'Place and permissions (1 allowed)').click()
  const about = strip(page).getByRole('region', { name: 'Place and permissions' })
  await expect(about).toContainText('Commands that begin with cargo test')
  await expect(about).toContainText('Used 2 times.')
  await press(page, 'Place and permissions (1 allowed)').click()
  // Another command of the same program is another question.
  await write(page, 'Publish it')
  await expect(press(page, 'Allow once')).toBeVisible()
  await click(page, 'No')
})

test('the line of a conversation says how much its engine asks, and doesn’t warn', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  claude(bench, {
    mode: 'bypassPermissions',
    key: 'ANTHROPIC_API_KEY',
    turns: [[{ say: 'Done.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  const line = strip(page).locator('div.place')
  await expect(line).toContainText('Never asks (bypassPermissions)')
  await expect(line).toContainText('paid by use, with an API key')
  // Who chose it knows it. The colour of a warning is for what somebody has to do something about.
  const colours = await line.evaluate((element) =>
    [element, ...element.querySelectorAll('*')].map((one) => getComputedStyle(one).backgroundColor),
  )
  const attention = await page.evaluate(() => {
    const probe = document.body.appendChild(document.createElement('i'))
    probe.style.backgroundColor = 'var(--flab-attention-fill)'
    const { backgroundColor } = getComputedStyle(probe)
    probe.remove()
    return backgroundColor
  })
  expect(colours).not.toContain(attention)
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

test('what a repository starts in Claude Code is said before a conversation begins there', async ({
  page,
  create,
}) => {
  const bench = await create()
  repositoryThatStarts(bench)
  await bench.serve()
  await openTalk(page, bench)
  const form = strip(page)
  await form.getByLabel('About').selectOption('shop')
  const said = form.getByRole('status').filter({ hasText: 'these of the repository' })
  await expect(form.getByRole('radio', { name: 'A private copy' })).toBeChecked()
  await expect(said).toHaveCount(0)
  await chooseEngine(page, 'Claude Code')
  await expect(said).toContainText('Claude Code starts or uses these of the repository')
  await expect(said.getByRole('listitem')).toHaveText(started)
  await form.getByRole('radio', { name: 'An empty folder' }).check()
  await expect(said).toHaveCount(0)
  await form.getByRole('radio', { name: /^My folder/ }).check()
  await expect(said.getByRole('listitem')).toHaveText(started)
  await chooseEngine(page, 'OpenCode')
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
  const form = strip(page)
  await form.getByLabel('About').selectOption('shop')
  await chooseEngine(page, 'Claude Code')
  await expect(form.getByRole('listitem')).toHaveText(started)
  /** Whether a press in its middle would reach it. */
  const uncovered = (control: Locator) =>
    control.evaluate((element) => {
      const { x, y, width, height } = element.getBoundingClientRect()
      const at = document.elementFromPoint(x + width / 2, y + height / 2)
      return element.contains(at)
    })
  for (const [width, height] of [
    [1280, 720],
    [1440, 900],
    [390, 844],
  ] as const) {
    await resize(page, { width, height })
    // From the top of the form, the first choices need no scrolling, and neither does the field.
    await form.getByRole('heading', { name: 'New conversation' }).evaluate((heading) => {
      const above = heading.closest('.above')
      if (above) above.scrollTop = 0
    })
    for (const control of [
      form.getByLabel('About'),
      choice(page),
      form.getByRole('button', { name: 'See them' }),
      field(page),
    ]) {
      await expect(control).toBeInViewport({ ratio: 1 })
      await expect.poll(() => uncovered(control)).toBe(true)
    }
    for (const control of [
      form.getByRole('radio', { name: /^A private copy/ }),
      form.getByRole('radio', { name: 'An empty folder' }),
      form.getByRole('button', { name: 'Look at this repository with me' }),
      form.getByRole('button', { name: 'Find or delete conversations' }),
    ]) {
      await control.scrollIntoViewIfNeeded()
      await expect.poll(() => uncovered(control)).toBe(true)
      await expect(field(page)).toBeInViewport({ ratio: 1 })
    }
  }
})

test('what a repository starts by itself is said at the field, and leads to the list', async ({
  page,
  create,
}) => {
  const bench = await create()
  repositoryThatStarts(bench)
  await bench.serve()
  await page.setViewportSize({ width: 390, height: 844 })
  await openTalk(page, bench)
  const form = strip(page)
  const see = form.getByRole('button', { name: 'See them' })
  const said = form.getByRole('status').filter({ hasText: /this repository/ })
  const list = form.getByRole('status').filter({ hasText: 'these of the repository' })
  await form.getByLabel('About').selectOption('shop')
  await expect(see).toHaveCount(0)

  // Until Flab has looked, it says that it is looking.
  const { promise, resolve: release } = Promise.withResolvers<void>()
  await page.route(/\/place(\?|$)/, async (route) => {
    await promise
    await route.continue()
  })
  await chooseEngine(page, 'Claude Code')
  await form.getByLabel('About').selectOption('')
  await expect(said).toHaveCount(0)
  await form.getByLabel('About').selectOption('shop')
  await expect(said).toHaveText('Flab is still looking at what this repository starts by itself.')
  await expect(see).toHaveCount(0)
  release()

  await expect(said.filter({ hasText: 'without asking you.' })).toContainText(
    'Claude Code starts or uses 5 things of this repository',
  )
  await expect(said.first()).toContainText('There may be more.')
  await expect(list).not.toBeInViewport()
  await see.focus()
  await page.keyboard.press('Enter')
  await expect(list).toBeFocused()
  await expect(list).toBeInViewport({ ratio: 0.5 })
  await expect(field(page)).toBeInViewport({ ratio: 1 })

  await form.getByRole('radio', { name: 'An empty folder' }).check()
  await expect(said).toHaveCount(0)
  await form.getByRole('radio', { name: 'A private copy' }).check()
  await expect(see).toBeVisible()
  await chooseEngine(page, 'OpenCode')
  await expect(said).toHaveCount(0)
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
  await click(page, 'Next step')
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
  await click(page, 'Next step')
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
  await expect(answers(page).last()).toHaveText('Done.')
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
  await expect(talk(page).getByText(/^Interrupted: Your message wasn't sent: /)).toBeVisible()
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

test('an installed Claude Code can be chosen, and says how it was the last time', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [] })
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  bench.write('claude/script.json', JSON.stringify({ turns: [[{ say: 'Done.' }]] }))
  await bench.serve()
  await openTalk(page, bench)
  const form = strip(page)
  await chooseEngine(page, 'Claude Code')
  await expect(form).toContainText(
    'What it asks first: shown once it starts · Claude Code 2.1.358 · signed in',
  )
  await form.getByText('How Claude Code differs').click()
  await expect(form.getByText(/hooks and MCP servers of a repository run/)).toBeVisible()
  await form.getByText('How Claude Code differs').click()
  // The list of engines is closed, and nothing else names the other one.
  const said = await form.textContent()
  expect(said).toContain('How Claude Code differs')
  expect(said).not.toContain('OpenCode')
  await write(page, 'Hello')
  const line = form.locator('div.place')
  await expect(line).toContainText('Asks before changes (default)')
  await expect(line).toContainText('costs at list price')
  await command(page, 'New conversation')
  await chooseEngine(page, 'Claude Code')
  await expect(form).toContainText('Last time: Asks before changes')
  await chooseEngine(page, 'OpenCode')
  // The bench's own `opencode` is a script, so Flab says nothing about it.
  await expect(form).toContainText('The engine decides what it asks you')
})

const scripted = (name: string) =>
  join(process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'), 'debug', name)
