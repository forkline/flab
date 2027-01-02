/** Reading what came: the steps of a turn that ended fold into a line, and code has colours. */
import type { Page } from '@playwright/test'
import { command } from '../flab.ts'
import { frameOf } from '../look.ts'
import { expect, test } from './base.ts'
import { Bench, type Step } from './bench.ts'
import { choose, ended, openTalk, press, ran, strip, talk, write } from './talking.ts'

const steps = (count: number): Step[] =>
  Array.from({ length: count }, (_, n) => ran(`s${n}`, `cat part-${n}.txt`, `part ${n}\n`))
/** Each on a line of its own, and more than fit at once. */
const long = Array.from({ length: 60 }, (_, n) => `Line ${n} of the answer.`).join('\n\n')
/** `Bench.until` is a step too. */
const line = (page: Page, name: string | RegExp) => talk(page).getByRole('button', { name })
const step = (page: Page, name: string) => talk(page).getByRole('article').filter({ hasText: name })

/** How far below the top of the conversation this is, and whether that is in view. */
async function place(page: Page, words: string) {
  // Not the title above it.
  const found = talk(page).getByRole('article').getByText(words, { exact: true }).first()
  return found.evaluate((element) => {
    const { top, bottom } = element.getBoundingClientRect()
    return { top, isSeen: top >= 0 && bottom <= innerHeight }
  })
}

/** Waits until the wheel has moved it for the last time. */
async function stands(page: Page, words: string) {
  const where = () => place(page, words).then(({ top }) => top)
  let before = await where()
  await expect(async () => {
    await page.waitForTimeout(150)
    const now = await where()
    const isSame = now === before
    before = now
    expect(isSame).toBe(true)
  }).toPass()
}

for (const [size, width, height] of [
  ['a wide window', 1440, 900],
  ['a phone', 390, 844],
] as const) {
  test(`after 60 steps, a message and the beginning of its answer are seen at once on ${size}`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const bench = await create({ talk: [[...steps(60), { say: `The answer begins.\n\n${long}` }]] })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'Why is it so?')
    await ended(bench, 1)
    await expect(line(page, /^Ran 60 commands/)).toBeVisible()

    // Somebody comes back to it, from another one and from elsewhere.
    for (const leave of [() => command(page, 'New conversation'), () => page.reload()]) {
      // A phone has no button for commands.
      if (width > 1000) await leave()
      else await page.reload()
      await choose(page, /Why is it so/)
      await expect(line(page, /^Ran 60 commands/)).toBeVisible()
      await expect.poll(() => place(page, 'Why is it so?')).toMatchObject({ isSeen: true })
      await expect.poll(() => place(page, 'The answer begins.')).toMatchObject({ isSeen: true })
    }
  })
}

test('steps are seen while a turn works, and fold when it ends, until somebody opens them', async ({
  page,
  create,
}) => {
  const talks = [
    [
      { say: 'First I look.' },
      ...steps(4),
      Bench.until('go'),
      ran('bad', 'pnpm test', '1 failed\n', 1),
      { say: 'It is done.' },
    ],
    [{ say: 'Without a step.' }],
  ]
  const bench = await create({ talk: talks })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Do it')
  // Those that are done are one line already, and what it does now is below.
  const done = line(page, /^Ran 4 commands/)
  await expect(done).toHaveAttribute('aria-expanded', 'false')
  await expect(step(page, 'cat part-3.txt')).toBeHidden()
  await expect(step(page, 'for i in')).toBeVisible()
  await done.click()
  await expect(step(page, 'cat part-3.txt')).toBeVisible()
  await done.click()
  await expect(talk(page).getByText('First I look.')).toBeVisible()
  bench.let('go')

  const fold = line(page, /^Ran 5 commands/)
  await expect(fold).toHaveAttribute('aria-expanded', 'false')
  await expect(talk(page).getByText('It is done.')).toBeVisible()
  await expect(step(page, 'cat part-3.txt')).toBeHidden()
  await expect(talk(page).getByText('First I look.')).toBeHidden()
  // What went wrong is not behind a press.
  await expect(step(page, 'pnpm test')).toBeVisible()

  const before = await fold.boundingBox()
  // Without a press of a person, Flab takes the keyboard back from a tool.
  await talk(page).getByText('It is done.').click()
  await fold.press('Enter')
  await expect(fold).toHaveAttribute('aria-expanded', 'true')
  await expect(step(page, 'cat part-0.txt')).toBeVisible()
  await expect(talk(page).getByText('First I look.')).toBeVisible()
  expect((await fold.boundingBox())?.y).toBeCloseTo(before?.y ?? 0, 0)
  await fold.click()
  await expect(step(page, 'cat part-0.txt')).toBeHidden()
  await expect(fold).toBeFocused()

  await write(page, 'Thanks')
  await expect(talk(page).getByText('Without a step.')).toBeVisible()
  await expect(line(page, /^Ran/)).toHaveCount(1)
})

for (const became of ['read', 'next'] as const) {
  test(`a message that was added and became "${became}" is never folded away`, async ({
    page,
    create,
  }) => {
    const steered = { message: 'm2', state: became }
    const update = { sessionUpdate: 'session_info_update', _meta: { 'flab/steered': steered } }
    const [one, two, three, ...later] = steps(5) as [Step, Step, Step, ...Step[]]
    const script = [
      { busy: true },
      ...[one, two, three],
      { say: 'The first words.' },
      { until_added: 1 },
      { send: ['session/update', { sessionId: 's1', update }] } satisfies Step,
      ...later,
      Bench.until('go'),
      { say: 'The last words.' },
    ]
    const bench = await create({ talk: [script] })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'Do it')
    await expect(talk(page).getByText('The first words.')).toBeVisible()
    // The field can't say this yet.
    await page.route('**/api/conversations/*/messages', (route) =>
      route.continue({ postData: { ...route.request().postDataJSON(), add: true } }),
    )
    await write(page, 'Mind the door')
    await expect(line(page, /^Ran 2 commands/)).toBeVisible()
    await expect(talk(page).getByText('Mind the door')).toBeVisible()
    // The turn goes on, also above the message.
    await expect(line(page, /^Ran 3 commands/)).toBeVisible()
    await expect(talk(page).getByText('The first words.')).toBeVisible()
    bench.let('go')

    for (const again of [false, true]) {
      if (again) {
        await ended(bench, 1)
        await page.reload()
        await choose(page, /Do it/)
      }
      // With the one that waited.
      await expect(line(page, /^Ran 6 commands/)).toHaveAttribute('aria-expanded', 'false')
      for (const words of ['Do it', 'Mind the door', 'The last words.']) {
        await expect(talk(page).getByRole('article').getByText(words)).toBeVisible()
      }
      await expect(step(page, 'cat part-0.txt')).toBeHidden()
      await expect(step(page, 'cat part-4.txt')).toBeHidden()
      // It was the answer to the message before.
      const first = talk(page).getByText('The first words.')
      if (became === 'next') await expect(first).toBeVisible()
      else await expect(first).toBeHidden()
    }
  })
}

test('what somebody reads stays where it is when the steps above it fold', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[...steps(30), { say: long }, Bench.until('go')]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Tell me')
  await expect(talk(page).getByText('Line 59 of')).toBeVisible()
  await talk(page).getByText('Line 59 of').hover()
  const said = 'Line 20 of the answer.'
  await expect(async () => {
    await page.mouse.wheel(0, -200)
    expect((await place(page, said)).isSeen).toBe(true)
  }).toPass({ intervals: [50] })

  await stands(page, said)
  // Where it is in every frame from now on, so that a jump back isn't missed.
  const frame = await frameOf(page, 'Conversation')
  await frame.evaluate((words) => {
    const seen: number[] = []
    Object.assign(window, { seen })
    const line = [...document.querySelectorAll('p')].find((one) => one.textContent === words)
    const look = () => {
      seen.push(line?.getBoundingClientRect().top ?? 0)
      requestAnimationFrame(look)
    }
    look()
  }, said)
  bench.let('go')
  await ended(bench, 1)
  const fold = line(page, /^Ran 31 commands/)
  await expect(fold).toHaveAttribute('aria-expanded', 'false')
  await expect(step(page, 'cat part-3.txt')).toBeHidden()
  const tops = await frame.evaluate(async () => {
    await new Promise((done) => setTimeout(done, 200))
    return (window as unknown as { seen: number[] }).seen
  })
  expect(Math.max(...tops) - Math.min(...tops), tops.join(' ')).toBeLessThan(2)

  // And everything above it is still there to read.
  await expect(async () => {
    await page.mouse.wheel(0, -400)
    expect((await place(page, 'Tell me')).isSeen).toBe(true)
  }).toPass({ intervals: [50] })
})

test('who follows an answer sees its end when the turn ends', async ({ page, create }) => {
  await page.setViewportSize({ width: 1024, height: 768 })
  const table = '| Receipt | Before | Now |\n| --- | ---: | ---: |\n| 1041 | 12.34 | 12.35 |'
  // A line that is broken into several, which nobody knows before it is laid out.
  const code = `\`\`\`rust\nlet cents = ${'lines.iter().map(cents) + '.repeat(12)}0;\n\`\`\``
  const say = [long, code, table, 'That is the end.'].join('\n\n')
  const bench = await create({ talk: [[...steps(12), { say }, Bench.until('go')]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Why is it so?')
  await expect(talk(page).getByText('That is the end.')).toBeAttached()
  await stands(page, 'That is the end.')
  const main = (await frameOf(page, 'Conversation')).locator('main')
  const isBelow = () => main.evaluate((one) => one.scrollHeight - one.scrollTop - one.clientHeight)
  expect(await isBelow()).toBeLessThan(2)

  bench.let('go')
  await ended(bench, 1)
  await expect(line(page, /^Ran 13 commands/)).toBeAttached()
  await stands(page, 'That is the end.')
  expect(await isBelow()).toBeLessThan(2)
})

/** As an engine says it while the step runs, and then that it is done. */
const runs = (toolCallId: string): Step => ({
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: {
        sessionUpdate: 'tool_call',
        toolCallId,
        title: 'pnpm build',
        kind: 'execute',
        status: 'in_progress',
      },
    },
  ],
})
const built = (toolCallId: string): Step => ({
  send: [
    'session/update',
    {
      sessionId: 's1',
      update: { sessionUpdate: 'tool_call_update', toolCallId, status: 'completed' },
    },
  ],
})

// The page keeps its entries in boxes, and a line can only say the steps of one.
test('the steps of a turn that works are one line, however they reach the page', async ({
  page,
  create,
}) => {
  const turn = [
    ...steps(30),
    runs('b'),
    Bench.until('built'),
    built('b'),
    ...steps(30).map((_, n) => ran(`t${n}`, `ls ${n}`, '')),
    { say: long },
    Bench.until('go'),
  ]
  const bench = await create({ talk: [turn] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Tell me')
  // One that runs when it comes to the page, after more than a box holds. Each `Bench.until` counts.
  await expect(talk(page).getByText('pnpm build').first()).toBeVisible()
  bench.let('built')
  await expect(talk(page).getByText('Line 59 of')).toBeVisible()
  await expect(line(page, /^Ran /)).toHaveText(['Ran 62 commands'])
  // Opened later, when all of them are there: the newest come first, and then the older ones.
  await page.reload()
  await expect(talk(page).getByText('Line 59 of')).toBeVisible()
  await expect(line(page, /^Ran /)).toHaveText(['Ran 62 commands'])
})

// A slow page reads it only then, and one that is opened later begins where the turn does.
test('what you just began is at its end, also if the turn ended before the page read it', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: long }]] })
  await bench.serve()
  await openTalk(page, bench)
  let read = () => {}
  const held = new Promise<void>((done) => {
    read = done
  })
  await page.route(/\/api\/conversations\/[^/?]+(\/entries)?(\?|$)/, async (route) => {
    if (route.request().method() === 'GET') await held
    await route.continue()
  })
  await write(page, 'Tell me')
  await ended(bench, 1)
  read()
  await expect(talk(page).getByText('Line 59 of')).toBeInViewport()
  // Opened again, it begins with the message.
  await page.reload()
  await expect(talk(page).getByText('Line 0 of')).toBeInViewport()
  await expect(talk(page).getByText('Line 59 of')).not.toBeInViewport()
})

test('steps that somebody reads stay open when the turn ends', async ({ page, create }) => {
  const bench = await create({ talk: [[...steps(60), { say: long }, Bench.until('go')]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Tell me')
  await expect(talk(page).getByText('Line 59 of')).toBeVisible()
  await line(page, /^Ran 60 commands/).click()
  await talk(page).getByRole('main').hover()
  await expect(async () => {
    await page.mouse.wheel(0, 400)
    await expect(step(page, 'cat part-30.txt')).toBeInViewport({ timeout: 10 })
  }).toPass({ intervals: [50] })
  await stands(page, 'cat part-30.txt')
  const before = await step(page, 'cat part-30.txt').boundingBox()
  bench.let('go')
  await ended(bench, 1)
  await expect(line(page, /^Ran 61 commands/)).toHaveAttribute('aria-expanded', 'true')
  const after = await step(page, 'cat part-30.txt').boundingBox()
  expect(after?.y).toBeCloseTo(before?.y ?? 0, 0)
})

const what = 'How should half a cent be rounded?'
/** How each engine asks, which was read from what they send. */
const engines = {
  'Claude Code': {
    message: what,
    choices: [
      { const: 'Up', title: 'Up: 0.005 becomes 0.01' },
      { const: 'Even', title: 'Even: 0.005 becomes 0.00' },
    ],
    own: {
      q0_own: { type: 'string', title: 'In your own words', _meta: { 'flab/own_words': 'q0' } },
    },
  },
  OpenCode: {
    message: 'Questions',
    choices: [
      { const: 'Up', title: 'Up', description: '0.005 becomes 0.01' },
      { const: 'Even', title: 'Even', description: '0.005 becomes 0.00' },
    ],
    own: { q0_custom: { type: 'string', title: 'Type your own answer' } },
  },
}
for (const [name, { message, choices, own }] of Object.entries(engines)) {
  test(`an answered question of ${name} stays in the conversation with its answer`, async ({
    page,
    create,
  }) => {
    const fields = {
      q0: { type: 'string', title: 'Rounding', description: what, oneOf: choices },
      ...own,
    }
    const ask = { question: [message, fields] } satisfies Step
    const bench = await create({
      talk: [[...steps(3), ask, 'answered', { say: 'I round it up.' }]],
    })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'Ask me')
    await strip(page).getByRole('radio', { name: /^Up/ }).check()
    await press(page, /^(Answer|Send the answers)$/).click()
    await ended(bench, 1)
    await expect(line(page, /^Ran 3 commands/)).toBeVisible()
    const answered = talk(page).locator('.answered')
    await expect(answered).toBeVisible()
    await expect(answered).toContainText(what)
    await expect(answered.locator('.reply')).toHaveText(/^Up/)
    await expect(answered).not.toContainText(/Even|"|q0/)
  })
}

test('code in an answer has colours, and is copied as it was written', async ({ page, create }) => {
  const source = Array.from(
    { length: 130 },
    (_, n) => `const line${n} = round(${n}) // "${n}"${n % 7 ? '' : '\n'}`,
  ).join('\n')
  const fence = (language: string, code: string) => `\`\`\`${language}\n${code}\n\`\`\``
  const nested = '- One:\n\n  ```py\n  return None\n  ```'
  const answer = [fence('ts', source), fence('', 'const plain = 1'), nested].join('\n\n')
  // In pieces, as it comes from a model.
  const parts = answer.match(/[\s\S]{1,500}/g) ?? []
  const bench = await create({ talk: [[...parts.map((say) => ({ say })), { say: '\n\nDone.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Show me')
  await expect(talk(page).getByText('Done.')).toBeVisible()
  const code = talk(page).getByRole('group', { name: 'Code' })
  await expect(code).toHaveCount(3)
  const [first, plain, last] = [code.nth(0), code.nth(1), code.nth(2)]
  await expect(first.locator('.is-k')).toHaveCount(130)
  await expect(first.locator('.is-c').last()).toHaveText('// "129"')
  await expect(plain.locator('code span span')).toHaveCount(0)
  await expect(last.locator('.is-k')).toHaveText('return')
  expect(await first.evaluate((element) => element.textContent)).toBe(source)
  const copied = await first.evaluate((element) => {
    getSelection()?.selectAllChildren(element)
    return getSelection()?.toString()
  })
  expect(copied?.trimEnd()).toBe(source)
})
