/** An address in what a command printed opens with a press, by mouse and by keyboard. */
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { BrowserContext, Locator, Page } from '@playwright/test'
import { expect, question, start, test, viewer } from './base.ts'
import { type Step, type Turns, write } from './bench.ts'
import { openTalk, ran, write as send, talk } from './talking.ts'

/** Nothing has to listen there: the test answers for all of it, and counts what was asked. */
const port = '5999'
/** The numbers of this computer that no policy can name, so it never opens in Flab. */
const local = `http://[::1]:${port}/`

async function elsewhere(context: BrowserContext) {
  const asked: string[] = []
  await context.route(
    (url) => url.port === port || url.hostname.endsWith('.example'),
    (route) => {
      asked.push(route.request().url())
      return route.fulfill({ body: 'elsewhere' })
    },
  )
  return asked
}

/** Presses it and gives the page that opened, which knows nothing of Flab. */
async function opens(page: Page, address: string, press: () => Promise<void>) {
  const [other] = await Promise.all([page.context().waitForEvent('page'), press()])
  await expect(other.locator('body')).toHaveText('elsewhere')
  expect(other.url()).toBe(address)
  expect(await other.evaluate(() => [window.opener, document.referrer])).toEqual([null, ''])
  await other.close()
}

/** By keyboard, from what stands before it. */
async function tabTo(page: Page, link: Locator) {
  await expect(async () => {
    await page.keyboard.press('Tab')
    await expect(link).toBeFocused({ timeout: 200 })
  }).toPass({ intervals: [50], timeout: 20_000 })
}

test('an address that a step printed opens with a press', async ({
  page,
  create,
  context,
  browserName,
}) => {
  const asked = await elsewhere(context)
  const printed = [
    `  Local:   \x1b[36mhttp://[::1]:\x1b[1m${port}\x1b[22m/\x1b[0m`,
    `  Network: http://0.0.0.0:${port}/.`,
    `  (http://[::1]:${port}/a?b=c#d)`,
    'Not these: http://localhost@evil.example/ http://evil.example/\u202egpj',
    '',
  ].join('\n')
  const bench = await create({ talk: [[ran('1', 'npm run dev', printed), { say: 'Started.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Start the server')
  const line = talk(page).locator('article.tool')
  const summary = line.locator('summary')
  await summary.click()
  const output = line.locator('pre:not(.exact)')
  const links = output.getByRole('link')
  await expect(links).toHaveText([local, `http://0.0.0.0:${port}/`, `http://[::1]:${port}/a?b=c#d`])
  // It reads, and copies, as it did without links.
  await expect(output).toContainText(`  Network: http://0.0.0.0:${port}/.`)
  // Beside it, the same text without links. A browser leaves out the break at the very end.
  const selected = await output.evaluate((element) => {
    const read = (of: Element) => {
      const selection = of.ownerDocument.getSelection()
      selection?.selectAllChildren(of)
      return selection?.toString()
    }
    const plain = element.cloneNode() as Element
    plain.textContent = element.textContent
    element.after(plain)
    const both = [read(element), read(plain)]
    plain.remove()
    return both
  })
  expect(selected[0]).toBe(selected[1])
  expect(selected[0]).toContain(`(http://[::1]:${port}/a?b=c#d)\nNot these: http://localhost@`)
  expect(asked).toEqual([])

  await opens(page, local, () => links.first().click())
  // WebKit goes nowhere at 0.0.0.0 (experiment 159), so no page opens there to look at. Everywhere
  // else such a page opens beside it: `local-page.spec.ts`.
  await expect(links.nth(1)).toHaveAttribute('href', `http://0.0.0.0:${port}/`)
  if (browserName !== 'webkit') {
    await links.nth(1).click()
    const beside = page.getByRole('region', { name: `The page at 0.0.0.0:${port}`, exact: true })
    await expect(beside).toContainText(`Nothing answers at 0.0.0.0:${port}.`)
    expect(asked).toEqual([local])
    await beside.getByRole('button', { name: /^Close/ }).click()
    await summary.click()
    await summary.click()
  }
  await summary.focus()
  await tabTo(page, links.nth(2))
  await opens(page, `http://[::1]:${port}/a?b=c#d`, () => page.keyboard.press('Enter'))
})

test('a press opens while the server goes on printing', async ({ page, create, context }) => {
  await elsewhere(context)
  const bench = await create()
  const update = (sessionUpdate: string, output: string): Step => ({
    send: [
      'session/update',
      {
        sessionId: 's1',
        update: {
          sessionUpdate,
          toolCallId: '1',
          title: 'npm run dev',
          kind: 'execute',
          status: 'in_progress',
          rawOutput: { output },
        },
      },
    ],
  })
  // Long enough that the box scrolls, and nothing on the page moves when more arrives.
  const first = `ready on ${local}\n${'GET /\n'.repeat(40)}`
  const turns: Turns = [
    [
      update('tool_call', first),
      { until_exists: bench.path('go') },
      update('tool_call_update', `${first}GET /after\n`),
      { until_exists: bench.path('end') },
    ],
  ]
  const { engines } = JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  bench.changeSettings({ engines: { ...engines, opencode: bench.engine('talk', turns) } })
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Start the server')
  const line = talk(page).locator('article.tool')
  await line.locator('summary').click()
  const output = line.locator('pre:not(.exact)')
  const link = output.getByRole('link')
  await expect(link).toHaveText([local])

  await opens(page, local, async () => {
    await link.hover()
    await page.mouse.down()
    bench.let('go')
    await expect(output).toContainText('GET /after')
    await page.mouse.up()
  })
  bench.let('end')
})

test('in all of a long output, an address opens too', async ({ page, create, context }) => {
  await elsewhere(context)
  const printed = `${'building a part of it\n'.repeat(600)}ready on ${local}end\n`
  const bench = await create({ talk: [[ran('1', 'npm run build', printed), { say: 'Built.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Build it')
  const line = talk(page).locator('article.tool')
  await line.locator('summary').click()
  await expect(line.locator('pre:not(.exact)').getByRole('link')).toHaveText([`${local}end`])
  await line.getByRole('button', { name: 'Show all of it' }).click()
  const all = line.getByRole('log', { name: 'All that it printed' })
  await opens(page, `${local}end`, () => all.getByRole('link').click())
})

test('an address that a check printed opens from its output and from the question', async ({
  page,
  create,
  context,
}) => {
  await elsewhere(context)
  // The check prints the answer, and fails without the word `right`.
  const bench = await create({ builder: Array.from({ length: 8 }, () => [write(local)]) })
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  const limit = viewer(page).getByRole('region', { name: 'The run reached a limit' })
  await expect(limit).toBeVisible({ timeout: 60_000 })
  await expect(question(page)).toHaveCount(0)
  await opens(page, local, () => limit.getByRole('link', { name: local }).first().click())
  const log = viewer(page).getByRole('log', { name: 'Output of test' }).first()
  await opens(page, local, () => log.getByRole('link').click())
})
