/** The conversation on a phone, in both themes, with other agents, and as a copy of your own. */
import { readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, goToRuns, slot } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import type { Step } from './bench.ts'
import {
  asks,
  choose,
  click,
  field,
  letItAsk,
  more,
  openTalk,
  press,
  readAll,
  rowOf,
  status,
  strip,
  talk,
  write,
} from './talking.ts'

const long = Array.from({ length: 60 }, (_, n) => `Line ${n} of the answer.`).join('\n\n')

const isWhole = (page: Page, name: string) =>
  press(page, name).evaluate((button) => {
    const { left, right, top, bottom } = button.getBoundingClientRect()
    return left >= 0 && top >= 0 && right <= innerWidth && bottom <= innerHeight
  })

test('the list that comes with the first conversation marks it, and opens it again', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await expect(slot(page, 'Conversations')).toHaveCount(0)
  await write(page, 'Good morning')
  const row = rowOf(page, /^Good morning/)
  await expect(row).toHaveAttribute('aria-current', 'true')
  await expect(talk(page).getByText('Hello.')).toBeVisible()
  await command(page, 'New conversation')
  await expect(row).not.toHaveAttribute('aria-current', 'true')
  await expect(slot(page, 'Conversation')).toContainText('New conversation')
  await row.click()
  await expect(talk(page).getByText('Hello.')).toBeVisible()
  await expect(row).toHaveAttribute('aria-current', 'true')
})

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true })

  test('Work begins at the list, and at a new conversation while there is none', async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[asks('cargo test'), 'answered']] })
    await bench.serve()
    await bench.open(page)
    const work = page.getByRole('navigation', { name: 'Workspaces' }).getByRole('link', {
      name: /^\s*Work/,
    })
    await work.tap()
    await expect(field(page)).toBeVisible()
    await expect(slot(page, 'Conversations')).toHaveCount(0)
    await letItAsk(page)
    await write(page, 'Test it')
    await expect(press(page, 'Allow once')).toBeVisible()
    await more(page, 'New conversation')
    await expect(slot(page, 'Conversation')).toContainText('New conversation')
    await expect(field(page)).toBeVisible()
    await page.goBack()
    await expect(press(page, 'Allow once')).toBeVisible()
    await page.goForward()
    // Away and back, and in a tab that knows of no conversation.
    await goToRuns(page)
    await expect(page.getByRole('heading', { name: 'Runs', level: 1 })).toBeVisible()
    await work.tap()
    const row = rowOf(page, /^Test it/)
    await expect(row).toBeVisible()
    await expect(slot(page, 'Conversation')).toBeHidden()
    await page.reload()
    await expect(row).toBeVisible()
    await expect(slot(page, 'Conversation')).toBeHidden()
    await expect(work).toBeVisible()
    await page.getByRole('button', { name: 'New', exact: true }).tap()
    await expect(field(page)).toBeVisible()
    await choose(page, /^Test it/)
    await expect(press(page, 'Allow once')).toBeVisible()
  })

  test('a question takes the keyboard from a “Send” that makes room for it', async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[{ say: 'Hello.' }], [asks('cargo test'), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Hello')
    await expect(talk(page).getByText('Hello.', { exact: true })).toBeVisible()
    await field(page).fill('Test it')
    await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
    await press(page, 'Send').focus()
    await page.keyboard.press('Enter')
    await expect(press(page, 'Allow once')).toBeVisible()
    await expect(press(page, 'Send')).toBeHidden()
    const asked = strip(page).getByRole('region', { name: /asks/ })
    await expect(asked.locator('[id$="-title"]')).toBeFocused()
  })

  test('everything fits, and the field stays when the keyboard is open', async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[{ say: long }, 'until_cancelled']] })
    await bench.serve()
    await openTalk(page, bench)
    expect(await sticksOut(page)).toEqual(fits)
    expect(await lowControls(page)).toEqual([])
    await write(page, 'Write a lot, please')
    await expect(status(page)).toHaveText('It works.')
    await write(page, 'And more')
    await expect(press(page, 'Stop and send')).toBeVisible()
    await field(page).fill('One more')
    expect(await sticksOut(page)).toEqual(fits)
    expect(await sticksOut(await frameOf(page, 'Conversation'))).toMatchObject({ page: 0, main: 0 })

    // What is left of the page above the keyboard.
    await page.setViewportSize({ width: 390, height: 420 })
    for (const name of ['Stop', 'Stop and send', 'Send']) {
      await expect.poll(() => isWhole(page, name)).toBe(true)
    }
    await expect(field(page)).toBeInViewport({ ratio: 1 })
    // And something of the conversation too.
    const { height } = (await page.locator('iframe[title="Conversation"]').boundingBox()) ?? {}
    expect(height).toBeGreaterThan(40)
    await click(page, 'Stop')
  })

  test('a question can be read and answered while the keyboard is open', async ({
    page,
    create,
  }) => {
    const bench = await create({ talk: [[asks('make test '.repeat(40)), 'answered']] })
    await bench.serve()
    await openTalk(page, bench)
    await letItAsk(page)
    await write(page, 'Test it')
    await expect(press(page, 'Allow once')).toBeVisible()
    await page.setViewportSize({ width: 390, height: 420 })
    // “Allow” waits for the end of what is asked.
    await readAll(page)
    await press(page, 'No').scrollIntoViewIfNeeded()
    await expect.poll(() => isWhole(page, 'No')).toBe(true)
    await click(page, 'Allow once')
    await expect(talk(page).getByRole('article', { name: /^Answer, / })).toContainText('allow_once')
  })
})

test('the conversation and the list of Work are next to each other on a small laptop', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Hello.' }]] })
  await bench.serve()
  await page.setViewportSize({ width: 1280, height: 720 })
  await openTalk(page, bench)
  await write(page, 'Hello')
  await expect(rowOf(page, /^Hello/)).toBeVisible()
  await expect(page.locator('main iframe:visible')).toHaveCount(1)
  expect(await sticksOut(page)).toEqual(fits)
  expect(await sticksOut(await frameOf(page, 'Conversation'))).toEqual(fits)
})

for (const theme of ['paper', 'night']) {
  test(`all of it can be read in ${theme}`, async ({ page, create }) => {
    const form = { form: { way: { type: 'string', enum: ['One', 'Two'], description: 'Which' } } }
    const bench = await create({
      talk: [
        [
          { say: `**Bold**, \`code\` and [a link](https://example.org)\n\n${long}` },
          asks('make'),
          form,
          'answered',
          'answered',
        ],
      ],
    })
    await bench.serve()
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    await openTalk(page, bench)
    await letItAsk(page)
    await expectReadable(page)
    await write(page, 'Test it')
    await expect(strip(page).getByRole('article')).toBeVisible()
    await field(page).fill('Something else')
    await expect(press(page, 'Allow once')).not.toHaveAttribute('aria-disabled', 'true')
    await expectReadable(page)
    await expectReadable(await frameOf(page, 'Conversation'))
    await press(page, 'The next question').click()
    await expect(strip(page).getByRole('form')).toBeVisible()
    await expectReadable(page)
    await more(page, 'About this conversation')
    await expectReadable(page)
  })
}

test('another agent is one line, and opens to what it said and did', async ({ page, create }) => {
  const child = (more: object): Step => ({
    send: [
      'opencode/session/child_update',
      {
        rootSessionId: 's1',
        childSessionId: 'c1',
        parentSessionId: 's1',
        depth: 1,
        title: 'Look for <b>rounding</b>',
        ...more,
      },
    ],
  })
  const says = (text: string) =>
    child({
      type: 'update',
      update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } },
    })
  const bench = await create({
    talk: [
      [
        { busy: true },
        child({ type: 'status', status: 'created' }),
        child({ type: 'status', status: 'running' }),
        says('It is in the receipt.'),
        child({ type: 'status', status: 'completed' }),
        { say: 'Found it.' },
        { busy: false },
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Look for it')
  const line = talk(page).locator('article.agent')
  await expect(line).toHaveCount(1)
  await expect(line.locator('summary').first()).toContainText(/Done.*Look for <b>rounding<\/b>/)
  await expect(line.getByText('It is in the receipt.')).toHaveCount(0)
  await line.locator('summary').first().click()
  await expect(line.getByText('It is in the receipt.')).toBeVisible()
})

test('your own copy of the tool can do all that Flab’s can', async ({ page, create }) => {
  test.setTimeout(90_000)
  const bench = await create({ talk: [[asks('make test'), 'answered']] })
  await bench.serve()
  await bench.open(page)
  await page.evaluate(() => {
    location.hash = 'tools'
  })
  await page
    .getByRole('button', { name: 'Make your own copy of Conversation', exact: true })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Make the copy' }).click()
  await expect(
    page.getByRole('button', { name: 'Back to the original of Conversation', exact: true }),
  ).toBeVisible()

  const file = 'flab/tools/conversation/extension.yaml'
  const manifest = readFileSync(bench.path(file), 'utf8')
  bench.write(file, manifest.replace('title: Conversation', 'title: My talks'))
  const main = readFileSync(bench.path('flab/tools/conversation/main.ts'), 'utf8')
  bench.write('flab/tools/conversation/main.ts', `${main}\ndocument.title = 'Changed by me'\n`)

  await expect(async () => {
    await command(page, 'New conversation')
    await expect(slot(page, 'My talks')).toBeVisible({ timeout: 2_000 })
  }).toPass()
  // Flab can still be building it, and then it opens again.
  await expect
    .poll(async () => (await frameOf(page, 'My talks')).title().catch(() => ''))
    .toBe('Changed by me')
  const mine = slot(page, 'My talks').getByRole('region', { name: 'Write to the engine' })
  await letItAsk(page, mine)
  await mine.getByRole('textbox', { name: 'First message' }).fill('Test it')
  const button = (name: string) => mine.getByRole('button', { name, exact: true })
  for (const name of ['Send', 'Allow once']) {
    await expect(button(name)).not.toHaveAttribute('aria-disabled', 'true')
    await button(name).click()
  }
  await expect(talk(page, 'My talks').getByRole('article', { name: /^Answer, / })).toContainText(
    'allow_once',
  )
})
