/** An answer that one can use: what it says is copied, files lead to the change, and steps are few lines. */
import type { Page } from '@playwright/test'
import { allowClipboard, slot } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import {
  ended,
  letItAsk,
  openList,
  openTalk,
  press,
  ran,
  strip,
  talk,
  write,
} from './talking.ts'

const step = (page: Page, name: string) => talk(page).getByRole('article').filter({ hasText: name })
const line = (page: Page, name: string | RegExp) => talk(page).getByRole('button', { name })
const pasted = (page: Page) => page.evaluate(() => navigator.clipboard.readText())

const long = `let cents = ${'lines.iter().map(cents) + '.repeat(12)}0;`
const answer = `The total is rounded in \`src/receipt.ts\`, and not in \`src/other.ts\`.

\`\`\`rust
${long}
\`\`\`

| Receipt | Now |
| --- | ---: |
| 1041 | 12.35 |`

test('an answer and its pieces are copied, and long lines are broken from then on', async ({
  page,
  context,
  create,
}) => {
  await allowClipboard(context)
  const bench = await create({ talk: [[{ say: answer }], [{ say: answer }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is it so?')
  await ended(bench, 1)

  const code = talk(page).locator('.piece').filter({ hasText: 'let cents' })
  await code.getByRole('button', { name: 'Copy' }).click()
  await expect.poll(() => pasted(page)).toBe(long)
  const table = talk(page).locator('.piece').filter({ hasText: '1041' })
  await table.getByRole('button', { name: 'Copy' }).click()
  await expect.poll(() => pasted(page)).toContain('1041\t12.35')
  await line(page, 'Copy the answer').click()
  await expect.poll(() => pasted(page)).toBe(answer)

  const pre = code.locator('pre')
  const isCut = () => pre.evaluate((one) => one.scrollWidth > one.clientWidth + 1)
  expect(await isCut()).toBe(true)
  await code.hover()
  // What goes on below the buttons isn't seen through them.
  const solid = await code.locator('.corner').evaluate((corner) => {
    const { opacity, backgroundColor } = getComputedStyle(corner)
    const code = corner.parentElement?.querySelector('pre') as Element
    // No letter of a long line is between the buttons and the edge.
    const beside = code.getBoundingClientRect().right - corner.getBoundingClientRect().right
    return [opacity, backgroundColor === getComputedStyle(code).backgroundColor, beside <= 1]
  })
  expect(solid).toEqual(['1', true, true])
  // Scrolled to its end, and broken, the code stays free of the buttons in the corner.
  const isCovered = () =>
    code.evaluate((piece) => {
      const corner = piece.querySelector('.corner')?.getBoundingClientRect() as DOMRect
      const block = piece.querySelector('pre') as HTMLElement
      block.scrollLeft = block.scrollWidth
      const words = document.createRange()
      const all = document.createTreeWalker(block, NodeFilter.SHOW_TEXT)
      for (let text = all.nextNode(); text; text = all.nextNode()) {
        words.selectNodeContents(text)
        for (const one of words.getClientRects())
          if (one.right > corner.left && one.top < corner.bottom && one.width > 1) return true
      }
      return false
    })
  expect(await isCovered()).toBe(false)
  await code.getByRole('button', { name: 'Break lines' }).click()
  await expect.poll(isCut).toBe(false)
  expect(await isCovered()).toBe(false)
  // Also in the next one, and after a reload.
  await page.reload()
  await expect(pre.first()).toBeVisible()
  await expect.poll(() => pre.first().evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
})

test('code breaks its lines while the change is open beside it and leaves no room', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [[{ run: 'echo more > added.txt' }, { say: answer }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is it so?')
  await ended(bench, 1)
  const code = talk(page).locator('.piece').filter({ hasText: 'let cents' })
  const isCut = () => code.locator('pre').evaluate((one) => one.scrollWidth > one.clientWidth + 1)
  await expect.poll(isCut).toBe(true)
  await strip(page).getByRole('button', { name: '1 file changed' }).click()
  await expect.poll(isCut).toBe(false)
  // The button is as ever, and what it says stays so.
  await code.hover()
  const button = code.getByRole('button', { name: 'Break lines' })
  await expect(button).toHaveAttribute('aria-pressed', 'true')
  await button.click()
  await expect.poll(isCut).toBe(true)
})

test('what came while the person looked isn’t new after a reload', async ({ page, create }) => {
  const bench = await create({ talk: [[{ say: 'It is.' }, Bench.until('never')]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Is it so?')
  await expect(talk(page).getByText('It is.')).toBeVisible()
  await strip(page).getByRole('button', { name: 'Stop' }).click()
  await ended(bench, 1)
  await openList(page)
  const row = slot(page, 'Conversations').locator('[data-id]').first()
  await expect(row).toContainText('Is it so?')
  await page.waitForTimeout(500)
  await page.reload()
  await expect(row).toContainText('Is it so?')
  await expect(row).not.toContainText('New')
})

test('a name leads to the change also if what the turn changed is kept after it ended', async ({
  page,
  create,
}) => {
  const change = 'mkdir -p src; echo two > src/receipt.ts'
  const bench = await create({ talk: [[{ run: change }, { say: answer }]] })
  await bench.serve()
  await openTalk(page, bench)
  // As on a slow computer: the turn has ended, and there is no tree of its end yet.
  let isKept = false
  await page.route('**/api/conversations/*/changes*', (route) =>
    isKept ? route.fallback() : route.fulfill({ json: { files: [], more_files: 0, behind: true } }),
  )
  await write(page, 'Change it')
  await ended(bench, 1)
  await expect(talk(page).getByText('The total is rounded in')).toBeVisible()
  await page.waitForTimeout(500)
  isKept = true
  await expect(talk(page).getByRole('link', { name: 'src/receipt.ts' })).toBeVisible()
})

test('a file that it names leads to the change of it, if it changed it', async ({
  page,
  create,
}) => {
  const change = 'mkdir -p src; echo one > src/another.ts; echo two > src/receipt.ts'
  const bench = await create({ talk: [[{ run: change }, { say: answer }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Change it')
  await ended(bench, 1)
  const link = talk(page).getByRole('link', { name: 'src/receipt.ts' })
  await expect(link).toBeVisible()
  await expect(talk(page).getByRole('link', { name: 'src/other.ts' })).toHaveCount(0)
  // A person reads before they press. For 5 seconds after they wrote, Flab may take the keyboard back.
  await page.waitForTimeout(5_500)
  await link.click()
  const file = slot(page, 'Change')
    .frameLocator('iframe')
    .getByRole('button', {
      name: /receipt\.ts/,
    })
  await expect(file.first()).toBeVisible()
})

const asksFor = (id: string, command: string): Step => ({
  request: {
    toolCallId: id,
    name: 'shell',
    kind: 'execute',
    title: command,
    rawInput: { command, cwd: '/copy' },
  },
})

test('what one allowed is said at its step, and what one refused keeps its line', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        asksFor('a', 'pnpm test'),
        'answered',
        ran('a', 'pnpm test', '3 passed\n'),
        asksFor('b', 'pnpm deploy'),
        'answered',
        { say: 'I did not deploy it.' },
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Test it')
  await press(page, 'Allow once').click()
  await expect(strip(page).getByText('pnpm deploy').first()).toBeVisible()
  const test = step(page, 'pnpm test')
  await expect(test).toHaveCount(1)
  await expect(test).toContainText('allowed')
  await press(page, 'No').click()
  await ended(bench, 1)
  await expect(talk(page).locator('.request').filter({ hasText: 'pnpm deploy' })).toBeVisible()
})

test('a failure is told once', async ({ page, create }) => {
  const said = 'The model is not there any more.'
  const bench = await create({
    talk: [[...[1, 2].map((n) => ran(`${n}`, `cat ${n}`, '')), { fail: said }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Do it')
  await expect(page.locator('body').getByText(said)).toHaveCount(0)
  await expect(talk(page).getByText(said).or(strip(page).getByText(said))).toHaveCount(1)
})

test('marks at the edge lead to what one wrote', async ({ page, create }) => {
  const say = Array.from({ length: 50 }, (_, n) => `Line ${n}.`).join('\n\n')
  const bench = await create({ talk: [[{ say }], [{ say }], [{ say }, Bench.until('go')]] })
  bench.let('go')
  await page.setViewportSize({ width: 1440, height: 900 })
  await bench.serve()
  await openTalk(page, bench)
  for (const [n, words] of ['The first', 'The second', 'The third'].entries()) {
    await write(page, words)
    await ended(bench, n + 1)
  }
  const marks = talk(page).locator('#turns > button')
  await expect(marks).toHaveCount(3)
  await marks.first().click()
  await expect(
    talk(page).getByRole('main').getByText('The first', { exact: true }),
  ).toBeInViewport()
  await expect(marks.first()).toHaveClass(/now/)
})
