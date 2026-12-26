/** A morning: what came out since the person looked, with a fake GitHub and a fake Forkline. */
import type { Page } from '@playwright/test'
import { resize, slot } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, test } from './base.ts'
import { approve, type Bench, type Step, write } from './bench.ts'
import { addSince, morning } from './since.ts'
import { talk } from './talking.ts'
import { allow, Forkline } from './there.ts'
import { part, parts, rows } from './today.ts'

test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

const day = 86_400_000
const gaps = (page: Page) => part(page, 'finished').locator('#gaps')

/** Another time on the clock of the page, and everybody looks at it. */
async function setClock(page: Page, time: number) {
  await page.clock.setFixedTime(time)
  for (const frame of page.frames()) {
    await frame.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  }
}

async function open(
  page: Page,
  create: typeof Bench.create,
  breaks: (fake: Forkline) => void = () => {},
) {
  const fake = new Forkline()
  stop = await fake.start()
  const bench = await create({
    builder: [[write('right')]],
    reviewer: approve(1),
    talk: [[edits, { say: 'It rounds each line.' }]],
  })
  await morning(bench, fake)
  breaks(fake)
  await page.setViewportSize({ width: 1440, height: 900 })
  await bench.openToday(page)
  await addSince(page)
  await allow(page)
  await page.reload()
  return { bench, fake }
}

const edits: Step = {
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: {
        sessionUpdate: 'tool_call',
        toolCallId: 'e1',
        status: 'completed',
        title: 'Edit',
        content: [{ type: 'diff', path: '/copy/total.sh', oldText: 'a\n', newText: 'b\n' }],
      },
    },
  ],
}

test('a morning shows all four kinds of rows, and says what it could not see', async ({
  page,
  create,
}) => {
  test.slow()
  await open(page, create)
  const came = rows(page, 'finished')
  const of = (words: RegExp) => came.filter({ hasText: words })
  await expect(of(/acme\/shop#8 was merged · The branch says Claude/)).toBeVisible()
  await expect(of(/Checks passed on GitHub/)).toBeVisible()
  await expect(of(/The run succeeded · branch flab\/.* · Flab’s checks passed/)).toBeVisible()
  await expect(of(/Answered, 1 file changed/)).toBeVisible()
  await expect(of(/Forkline says done · The mailer is moved/)).toBeVisible()
  // What asks or failed is only in the other list.
  await expect(rows(page, 'needs').filter({ hasText: /agent on Forkline asks you/ })).toBeVisible()
  await expect(of(/shop#9/)).toHaveCount(0)
  await expect(rows(page, 'needs').filter({ hasText: /shop#9/ })).toBeVisible()
  const left = part(page, 'finished').getByRole('button', { name: '1 left nothing' })
  await left.click()
  await expect(left).toHaveAttribute('aria-expanded', 'true')
  await expect(rows(page, 'finished', 'What left nothing')).toHaveText([/Look for dead links/])
  await expect(part(page, 'finished').locator('#claude')).toContainText('Claude’s cloud')
  // A reload within milliseconds would end the write before it has left the page.
  const kept = page.waitForResponse(
    (answer) =>
      answer.url().includes('/api/stored/') && !!answer.request().postData()?.includes('"closed"'),
  )
  await part(page, 'finished').getByRole('button', { name: 'Don’t say this again' }).click()
  await kept
  await page.reload()
  await expect(of(/was merged/)).toBeVisible()
  await expect(part(page, 'finished').locator('#claude')).toBeHidden()

  // Opened, a conversation is seen, and its row goes.
  await of(/Answered/).click()
  await expect(talk(page).locator('main')).toContainText('It rounds each line.')
  await page.getByRole('link', { name: 'Today' }).click()
  await expect(of(/was merged/)).toBeVisible()
  await expect(of(/Answered/)).toHaveCount(0)
})

for (const [name, breaks, said] of [
  ['doesn’t answer', 'lost', /“Forkline” didn’t answer, so something may be missing\./],
  ['says to wait', 'tooMany', /“Forkline” asked Flab to wait until /],
] as const) {
  test(`a source that ${name} is said, and nothing says that nothing happened`, async ({
    page,
    create,
  }) => {
    await open(page, create, (fake) => {
      fake[breaks] = true
    })
    await expect(gaps(page)).toContainText(said, { timeout: 45_000 })
    // What the others said is still there.
    await expect(rows(page, 'finished').filter({ hasText: /was merged/ })).toBeVisible()
    await expect(part(page, 'finished').locator('#since')).not.toContainText('Nothing came out')
    if (process.env.SHOTS) {
      await slot(page, parts.finished).scrollIntoViewIfNeeded()
      await page.screenshot({ path: `${process.env.SHOTS}/since-${breaks}.png` })
    }
  })
}

test('no connection is asked while the page is hidden or another workspace is open', async ({
  page,
  create,
}) => {
  await open(page, create)
  await expect(rows(page, 'finished').first()).toBeVisible()
  let looks = 0
  page.on('request', (request) => {
    if (request.url().endsWith('/api/agents/look')) looks++
  })
  await page.clock.install()
  await page.getByRole('link', { name: 'Work', exact: true }).click()
  await page.clock.runFor(20 * 60_000)
  expect(looks).toBe(0)
  // Back after more than five minutes, it asks at once.
  await page.getByRole('link', { name: 'Today' }).click()
  await page.clock.runFor(5_000)
  await expect.poll(() => looks).toBe(1)
})

test('three days away and a day that ends while the page is open', async ({ page, create }) => {
  await open(page, create)
  await expect(rows(page, 'finished').first()).toBeVisible()
  await setClock(page, Date.now() + 3 * day)
  await expect(part(page, 'finished').locator('#since')).toContainText(
    /(Flab knows of nothing that|Nothing) came out since|^Since/,
  )
  await expect(gaps(page)).toContainText('“Forkline” is read only 2 days back')
})

for (const [width, height] of [
  [1440, 900],
  [1280, 720],
  [390, 844],
] as const) {
  test(`it can be read and fits at ${width}x${height}, light and dark`, async ({
    page,
    create,
  }) => {
    test.slow()
    await open(page, create)
    await resize(page, { width, height })
    // By keyboard, from a row to what left nothing and back.
    const left = part(page, 'finished').getByRole('button', { name: '1 left nothing' })
    await left.focus()
    await page.keyboard.press('Enter')
    await expect(rows(page, 'finished', 'What left nothing')).toHaveCount(1)
    await page.keyboard.press('Tab')
    await expect(rows(page, 'finished', 'What left nothing').first()).toBeFocused()
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme })
      await expect(rows(page, 'finished').first()).toBeVisible()
      await slot(page, parts.finished).scrollIntoViewIfNeeded()
      if (process.env.SHOTS) {
        await page.screenshot({ path: `${process.env.SHOTS}/since-${width}-${colorScheme}.png` })
      }
      const frame = await frameOf(page, parts.finished)
      await expectReadable(frame, 1)
      expect(await sticksOut(frame)).toEqual(fits)
      if (width === 390) {
        expect(await sticksOut(page)).toEqual(fits)
        expect(await lowControls(frame)).toEqual([])
      }
    }
  })
}
