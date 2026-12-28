/** An agent writes `flab` blocks into its answer, and Flab draws them. The engine follows a script. */
import type { Page } from '@playwright/test'
import { expectReadable } from '../look.ts'
import { bars, fence, line, numbers, table, timeline } from './answers.ts'
import { expect, test } from './base.ts'
import type { Bench, Turns } from './bench.ts'
import { click, field, openTalk, press, status, talk, write } from './talking.ts'

const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer, / })
const drawn = (page: Page, label: string) =>
  talk(page).getByRole('group', { name: `${label}, from the agent` })

async function ask(page: Page, bench: Bench, text = 'How is it?') {
  await bench.serve()
  await openTalk(page, bench)
  await write(page, text)
}

const answering = (create: typeof Bench.create, ...says: string[]) =>
  create({ talk: says.map((say) => [{ say }]) as Turns })

test('each kind is drawn in an answer, with whose it is and as it was written', async ({
  page,
  create,
}) => {
  const say = [bars, line, numbers, timeline, table].map((block) => fence(block)).join('\n\n')
  await ask(page, await answering(create, `Here.\n\n${say}`))
  await expect(drawn(page, 'Build time').getByRole('list', { name: 'Build time' })).toContainText(
    'flab-core',
  )
  await expect(drawn(page, 'Build time')).toContainText('unknown')
  await expect(drawn(page, 'Minutes of CI on Mondays').getByRole('img')).toHaveAccessibleName(
    /macOS: lowest 17\.6.*1 unknown/,
  )
  const week = drawn(page, 'This week against last week')
  await expect(week.getByText('Time to review')).toHaveCount(1)
  await expect(week.getByText('Better')).toHaveCount(2)
  await expect(week.getByText('Worse')).toHaveCount(1)
  await expect(drawn(page, 'The night of the release')).toContainText('Run them again')
  // The agent's states are words with a mark, not the pills of Flab's own states.
  const state = drawn(page, 'The night of the release').getByText('failed', { exact: true })
  await expect(state).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
  await expect(state).toHaveCSS('font-weight', '400')
  const libraries = drawn(page, 'Libraries for charts')
  await expect(libraries.getByRole('table')).toContainText('uPlot')
  // Two values that would look the same get one digit more.
  await expect(libraries).toContainText('81.5%')
  await expect(libraries).toContainText('81.9%')
  await expect(talk(page).getByText('From the agent')).toHaveCount(5)
  await expect(talk(page).locator('.flab-answered pre')).toHaveCount(0)
  // For 5 seconds after somebody sent something, Flab takes the keyboard back from any tool. `press`
  // is no click, so its `Enter` could arrive in Flab's own part.
  await page.waitForTimeout(5_500)
  await drawn(page, 'Build time').getByText('As written').press('Enter')
  await expect(drawn(page, 'Build time').getByRole('group', { name: 'Code' })).toHaveText(
    JSON.stringify(bars, null, 1),
  )
})

test('what can’t be drawn is code with the reason, and code elsewhere stays code', async ({
  page,
  create,
}) => {
  const wrong = { show: 'bars', label: 'Build time', rows: [{ name: 'core', value: '74 s' }] }
  const quoted = fence(bars)
    .split('\n')
    .map((part) => `> ${part}`)
    .join('\n')
  const say = [
    fence(wrong),
    fence({ show: 'gantt', label: 'Until the release' }),
    quoted,
    `- ${fence(bars).replaceAll('\n', '\n  ')}`,
    `\`\`\`\`md\n${fence(bars)}\n\`\`\`\``,
    fence({ ...bars, label: 'Left out', onSelect: 'alert(1)', height: 9000 }),
  ].join('\n\n')
  // What a person writes is never drawn.
  await ask(page, await answering(create, say), fence(bars))
  await expect(answers(page)).toContainText(
    "This couldn't be drawn: row 1: value is a text, and should be a number.",
  )
  await expect(answers(page)).toContainText("This Flab can't draw gantt.")
  await expect(answers(page)).toContainText('"value": "74 s"')
  await expect(drawn(page, 'Left out')).toContainText(
    "Flab doesn't know onSelect and height, and left them out.",
  )
  await expect(talk(page).locator('.flab-bars')).toHaveCount(1)
  await expect(talk(page).getByRole('article', { name: /^You, / })).toContainText('"show": "bars"')
})

test('nothing that was written becomes part of the page', async ({ page, create }) => {
  const bad = '<img src=x onerror=alert(1)><a href="javascript:alert(1)">x</a>\u202e'
  const say = [
    fence({
      show: 'table',
      label: bad,
      onClick: bad,
      rows: [{ [bad]: bad, href: 'http://x.invalid' }],
    }),
    fence({ show: 'bars', label: 'L', rows: [{ name: bad, value: 1, note: bad }] }),
    fence({
      show: 'timeline',
      label: 'T',
      rows: [{ title: bad, start: '2026-12-24', state: bad }],
    }),
    fence(bad),
    fence({ show: bad, label: bad }),
  ].join('\n\n')
  const asked: string[] = []
  page.on('request', (request) => asked.push(request.url()))
  page.on('dialog', () => asked.push('dialog'))
  await ask(page, await answering(create, say))
  await expect(answers(page).locator('.flab-answered')).toHaveCount(5)
  await expect(answers(page).locator(':is(img, a, script, iframe, form, input)')).toHaveCount(0)
  await expect(answers(page)).toContainText('⟨202E⟩')
  await expect(answers(page)).not.toContainText('\u202e')
  expect(asked.filter((url) => url === 'dialog' || url.includes('x.invalid'))).toEqual([])
})

test('while it arrives one line says what is coming, and it is drawn once', async ({
  page,
  create,
}) => {
  const whole = fence(bars)
  const cut = whole.indexOf('"flab-runner"')
  const long = Array.from({ length: 30 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  const bench = await create()
  // Not `Bench.until`: that is a tool call, and an answer ends where one begins.
  const until = (name: string) => ({ until_exists: bench.path(name) })
  const script = [
    { say: `${long}\n\n${whole.slice(0, cut)}` },
    until('closed'),
    { say: `${whole.slice(cut)}\n\nAfter it.` },
    until('end'),
    { say: '\n\nAnd [more][1].\n\n[1]: https://example.org' },
  ]
  bench.changeSettings({ engines: { opencode: bench.engine('talk', [script]) } })
  await ask(page, bench)
  const main = talk(page).getByRole('main')
  const scrolled = () => main.evaluate((element) => element.scrollTop)
  // The browser scrolls after the wheel has returned, and `To the end` can be there before it has.
  const wheelUp = async (by: number) => {
    const from = await scrolled()
    await page.mouse.wheel(0, -by)
    await expect.poll(scrolled).toBe(from - by)
  }
  await expect(answers(page).getByText(/^Drawing Build time, \d+ lines$/)).toBeVisible()
  await expect(drawn(page, 'Build time')).toHaveCount(0)
  await expect(answers(page).locator('pre')).toHaveCount(0)
  // What is below the conversation is lower once the engine runs than while it starts, and can say
  // that after the first words of the answer are there. The conversation gets its height from it.
  await expect(status(page)).toHaveText('It works.')
  // Somebody reads further up, and nothing moves for them.
  await main.hover()
  await wheelUp(400)
  await expect(talk(page).getByRole('button', { name: 'To the end' })).toBeVisible()
  const read = answers(page).getByText('Paragraph 20.')
  const at = () => read.evaluate((element) => element.getBoundingClientRect().top)
  const before = await at()
  bench.let('closed')
  await expect(drawn(page, 'Build time')).toContainText('flab-build')
  await expect(answers(page)).toContainText('After it.')
  expect(await at()).toBe(before)
  // What somebody opened and pressed stays as it is, however much more comes. Right after Flab
  // took the keys, a click in a tool doesn't get them back yet.
  const summary = drawn(page, 'Build time').getByText('As written')
  await expect(async () => {
    await summary.click()
    await expect(summary).toBeFocused({ timeout: 500 })
  }).toPass({ timeout: 20_000 })
  const written = drawn(page, 'Build time').getByRole('group', { name: 'Code' })
  if (!(await written.isVisible())) await summary.press('Enter')
  await expect(written).toBeVisible()
  // Away from the end again, where the page would follow what is new.
  await main.hover()
  await wheelUp(200)
  await expect(talk(page).getByRole('button', { name: 'To the end' })).toBeVisible()
  await drawn(page, 'Build time').evaluate((element) => {
    ;(element as { kept?: boolean }).kept = true
  })
  const then = await at()
  bench.let('end')
  // A link that is defined at the end draws all of the text again, but not the block.
  await expect(answers(page)).toContainText('And more')
  expect(
    await drawn(page, 'Build time').evaluate((element) => (element as { kept?: boolean }).kept),
  ).toBe(true)
  await expect(summary).toBeFocused()
  await expect(written).toBeVisible()
  expect(await at()).toBe(then)
})

test('who goes up right after the part below changed its size stays there', async ({
  page,
  create,
}) => {
  const long = Array.from({ length: 40 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  await ask(page, await answering(create, long))
  await expect(answers(page)).toContainText('Paragraph 39.')
  // Nothing more comes, and what is below the conversation has its size.
  await expect(status(page)).toContainText('It’s your turn.')
  const main = talk(page).getByRole('main')
  await main.evaluate(async (main) => {
    const drawn = () =>
      new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
    // The part below is higher, so the conversation is lower.
    main.style.marginBottom = '100px'
    await drawn()
    // The next time the size changes, somebody goes to the top right after the conversation heard
    // of it, and before the browser says that the page moved.
    let goUp = () => {}
    const sizes = new ResizeObserver(() => goUp())
    sizes.observe(main)
    await drawn()
    const went = new Promise<void>((done) => {
      goUp = () => {
        main.scrollTop = 10
        sizes.disconnect()
        done()
      }
    })
    // Lower again, which also moves the page.
    main.style.marginBottom = ''
    await went
    await drawn()
    main.style.marginBottom = '100px'
    await drawn()
  })
  expect(await main.evaluate((main) => main.scrollTop)).toBe(10)
  await expect(talk(page).getByRole('button', { name: 'To the end' })).toBeVisible()
})

test('who goes up while the part below gets higher stays there', async ({ page, create }) => {
  const long = Array.from({ length: 40 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  await ask(page, await answering(create, long))
  await expect(answers(page)).toContainText('Paragraph 39.')
  await expect(status(page)).toContainText('It’s your turn.')
  const main = talk(page).getByRole('main')
  await main.evaluate(async (main) => {
    // Both before the browser says that the page moved.
    main.scrollTop = 10
    main.style.marginBottom = '100px'
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
  })
  expect(await main.evaluate((main) => main.scrollTop)).toBe(10)
  await expect(talk(page).getByRole('button', { name: 'To the end' })).toBeVisible()
})

test('one that the answer ended in the middle of says so', async ({ page, create }) => {
  const open = fence(bars).slice(0, -20)
  await ask(page, await answering(create, open, 'Again.'))
  await expect(answers(page)).toContainText('It ended before it was complete.')
  await expect(answers(page).getByRole('group', { name: 'Code' })).toContainText('flab-core')
  // Also an older one, after the next turn and a reload.
  await write(page, 'Again')
  await expect(answers(page)).toHaveCount(2)
  await page.reload()
  await expect(answers(page).first()).toContainText('It ended before it was complete.')
  await expect(talk(page).locator('.flab-drawing')).toHaveCount(0)
})

for (const theme of ['paper', 'night']) {
  test(`${theme}: on a phone a wide table scrolls inside itself and keeps its first column`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const say = [table, numbers, line, timeline].map((block) => fence(block)).join('\n\n')
    await ask(page, await answering(create, say))
    const block = drawn(page, 'Libraries for charts')
    const scroller = block.getByRole('table')
    const first = block.getByRole('rowheader', { name: 'uPlot' })
    await expect(first).toBeVisible()
    await expect(block.locator('.flab-keeps')).toHaveAttribute('data-more', '')
    const left = (await first.boundingBox())?.x
    await scroller.evaluate((element) => element.scrollTo(2000, 0))
    await expect(block.locator('.flab-keeps')).not.toHaveAttribute('data-more', '')
    expect((await first.boundingBox())?.x).toBe(left)
    const main = talk(page).getByRole('main')
    expect(await main.evaluate((main) => main.scrollWidth - main.clientWidth)).toBe(0)
    const frame = await (
      await page.locator('iframe[title="Conversation"]').elementHandle()
    )?.contentFrame()
    if (!frame) throw new Error('No frame')
    await expectReadable(frame)
    await field(page).focus()
  })
}

test('a search shows the words of a block as they were written, and leads to the drawing', async ({
  page,
  create,
}) => {
  const block = fence({ ...bars, rows: [{ name: '<img src=x> zebra', value: 3 }] })
  const long = Array.from({ length: 40 }, (_, n) => `Paragraph ${n}.`).join('\n\n')
  await ask(page, await answering(create, `${block}`, long))
  await expect(drawn(page, 'Build time')).toBeVisible()
  await expect(status(page)).toContainText('It’s your turn.')
  await write(page, 'More')
  await expect(talk(page).getByText('Paragraph 39.')).toBeInViewport()
  await click(page, /^Place and permissions/)
  await press(page, 'Search all').click()
  const finder = page.getByRole('dialog', { name: 'All conversations' })
  await finder.getByRole('searchbox').fill('zebra')
  const hit = finder.getByRole('button', { name: /The engine wrote/ })
  await expect(hit).toContainText('<img src=x>')
  await expect(finder.locator('img')).toHaveCount(0)
  await hit.click()
  await expect(talk(page).locator('article.sought .flab-answered')).toHaveCount(1)
  await expect(drawn(page, 'Build time')).toBeInViewport()
  await expect(drawn(page, 'Build time')).toContainText('<img src=x> zebra')
})
