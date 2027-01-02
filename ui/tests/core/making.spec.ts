/**
 * “Ask an agent” in Tools: a conversation, with what it makes beside it. The agent follows a script,
 * so no model is involved.
 */
import { existsSync, readFileSync } from 'node:fs'
import type { Page } from '@playwright/test'
import { command, untilItCounts } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { counter } from './asking.ts'
import { type Bench, expect, test } from './base.ts'
import { Bench as Benches } from './bench.ts'
import { askFor, dialog, goTo, log } from './forms.ts'
import {
  endedTurns,
  idOfMaking,
  keepMade,
  madeTool,
  openMaking,
  send,
  shows,
  side,
  stage,
  talked,
  wish,
} from './making.ts'
import { cost, writePanel } from './panels.ts'
import { asks, letItAsk, portIsLate, rowOf, wordIsLate } from './talking.ts'

const read = (bench: Bench, file: string) => readFileSync(bench.path(`flab/tools/${file}`), 'utf8')
const isPhone = (page: Page) => (page.viewportSize()?.width ?? 0) < 760
/** What a part of the page says that a person would have to look for there. */
const look = async (page: Page) => {
  if (isPhone(page)) await side(page, 'Look').click()
}

for (const [width, height] of [
  [1440, 900],
  [390, 844],
] as const)
  test(`from the first words to a tool that is kept, at ${width}`, async ({ page, create }) => {
    await page.setViewportSize({ width, height })
    const bench = await create({
      maker: [
        [
          { say: 'I’ll begin with the button.' },
          Benches.until('ready'),
          shows('counter', counter),
          { say: 'It counts how often you press it.' },
        ],
        [
          shows('counter', {
            ...counter,
            'extension.yaml': counter['extension.yaml'].replace('Counter', 'Presses'),
          }),
          { say: 'It has another title now.' },
        ],
      ],
    })
    await bench.serve(undefined, [])
    await bench.open(page)

    // Nothing to decide first: the field has the keyboard, and an example fills it in.
    await openMaking(page)
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await page.getByRole('button', { name: 'What waits for me, the oldest first' }).click()
    await expect(wish(page)).toHaveValue('What waits for me, the oldest first')
    await expect(wish(page)).toBeFocused()
    await send(page, 'Count something for me')
    const id = await idOfMaking(page)

    // What the agent says is there while it works, and so is a place to write.
    await expect(talked(page).getByText('I’ll begin with the button.')).toBeVisible()
    await wish(page).fill('And make it')
    if (!isPhone(page)) {
      await expect(stage(page)).toContainText('It appears here while the agent works')
    }
    bench.let('ready')
    if (isPhone(page)) {
      // It says that there is something, and never takes the person there by itself.
      await expect(side(page, 'Look')).toHaveText('Look 1 new')
      await expect(side(page, 'Talk')).toHaveAttribute('aria-pressed', 'true')
      await side(page, 'Look').click()
      await expect(side(page, 'Look')).toHaveText('Look')
    }
    await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
    await expect(wish(page)).toHaveValue('And make it')
    expect(existsSync(bench.path('flab/tools'))).toBe(false)
    await endedTurns(bench, id, 1)

    // The same conversation, at the same place, with what was written.
    await page.reload()
    await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
    await expect(wish(page)).toHaveValue('And make it')
    expect(await idOfMaking(page)).toBe(id)
    await send(page, 'Call it Presses')
    await expect(stage(page).getByRole('heading', { name: 'Presses' })).toBeVisible()

    await keepMade(page)
    await expect(stage(page)).toContainText('In your tools')
    // The dialog is done with, so one goes on in the field. On a phone, where that would open the keys,
    // the button is gone and the keyboard is at the name of what was kept.
    const heading = stage(page).getByRole('heading', { name: 'Presses' })
    await expect(isPhone(page) ? heading : wish(page)).toBeFocused()
    expect(read(bench, 'counter/extension.yaml')).toContain('title: Presses')
    expect(log(bench)).toHaveLength(2)

    // It stays there, and one press takes it back, also after a reload.
    await page.reload()
    const back = stage(page).getByRole('button', { name: 'Take it back' })
    await untilItCounts(back)
    await back.click()
    await dialog(page).getByRole('button', { name: 'Take it back' }).click()
    await expect(dialog(page)).toHaveCount(0)
    await expect.poll(() => existsSync(bench.path('flab/tools/counter'))).toBe(false)

    // Then it can be kept again, which the page knows from Flab.
    const again = stage(page).getByRole('button', { name: 'Keep', exact: true })
    await expect(again).toBeVisible()
    await page.reload()
    await expect(stage(page)).toContainText('Not kept yet')
    await expect(back).toHaveCount(0)
    await keepMade(page)
    await expect.poll(() => existsSync(bench.path('flab/tools/counter'))).toBe(true)
  })

test('nothing asks or warns, and what the tool may do is behind one press', async ({
  page,
  create,
}) => {
  const bench = await create({
    maker: [
      [
        shows('counter', {
          ...counter,
          'extension.yaml': `${counter['extension.yaml']}requests: [flab/run.cancel]\n`,
        }),
      ],
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(page.getByRole('main').getByRole('alert')).toHaveCount(0)
  await expect(stage(page)).not.toContainText(/reads|may ask/)
  await stage(page).getByRole('button', { name: 'It may' }).click()
  await expect(stage(page).getByRole('listitem')).toHaveText([
    /^Read: Run/,
    /^With your press in it: cancel a run/,
  ])
  await stage(page).getByRole('button', { name: 'Files' }).click()
  await expect(stage(page).getByText('kind: tool')).toBeVisible()
})

for (const [width, height] of [
  [320, 568],
  [1360, 820],
] as const)
  test(`keeping a tool begins with what it runs, at ${width}`, async ({ page, create }) => {
    await page.setViewportSize({ width, height })
    const commands = Array.from({ length: 12 }, (_, at) => `  count-${at}: echo ${at}\n`).join('')
    const bench = await create({
      maker: [
        [
          shows('counter', {
            ...counter,
            'extension.yaml': `${counter['extension.yaml']}commands:\n${commands}`,
          }),
        ],
      ],
    })
    await bench.serve(undefined, [])
    await bench.open(page)
    await openMaking(page)
    await send(page, 'Count something for me')
    if (isPhone(page)) await side(page, 'Look').click()
    await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
    const keep = stage(page).getByRole('button', { name: 'Keep', exact: true })
    await untilItCounts(keep)
    await keep.click()

    const all = dialog(page).getByRole('region', { name: 'What Flab will do' })
    await expect(all.locator('> :first-child')).toContainText('is also your yes to what it runs')
    const yes = dialog(page).getByRole('button', { name: 'Keep it' })
    const why = dialog(page).getByText('Scroll to the end of what it runs')
    const last = all.locator('pre').filter({ hasText: 'echo 11' }).first()
    if (isPhone(page)) {
      await expect(why).toBeInViewport({ ratio: 1 })
      await expect(yes).toHaveAttribute('aria-disabled', 'true')
      await yes.click({ force: true })
      await expect(why).toBeVisible()
      expect(existsSync(bench.path('flab/tools/counter'))).toBe(false)
      await all.getByText('It is for all commands of this tool').scrollIntoViewIfNeeded()
      await all.evaluate((element) => element.scrollBy(0, 40))
      await expect(why).toBeHidden()
    }
    await expect(last).toBeInViewport()
    await expect(yes).not.toHaveAttribute('aria-disabled', 'true')
    expect(await sticksOut(page)).toEqual(fits)
    await yes.click()
    await expect(dialog(page)).toHaveCount(0)
    await expect.poll(() => existsSync(bench.path('flab/tools/counter'))).toBe(true)
  })

test('what is unfinished is in Tools, and going back leads there', async ({ page, create }) => {
  const bench = await create({
    maker: [[Benches.until('ready'), shows('counter', counter)]],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  const id = await idOfMaking(page)
  await page.goBack()
  const open = page.getByRole('region', { name: 'What you asked for' })
  await expect(open.getByRole('link', { name: 'Count something for me' })).toBeVisible()
  bench.let('ready')
  await endedTurns(bench, id, 1)
  await open.getByRole('link').click()
  await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
  expect(await idOfMaking(page)).toBe(id)

  // Its place in the page is the one of all conversations that make something.
  await page.getByRole('link', { name: 'Tools', exact: true }).last().click()
  await openMaking(page)
  await expect(wish(page)).toHaveValue('')
})

test('one that makes a tool can be told apart in the list of conversations', async ({
  page,
  create,
}) => {
  const bench = await create({ maker: [[{ say: 'What should it count?' }]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  const id = await idOfMaking(page)
  await endedTurns(bench, id, 1)
  // With a press, as a person does. Right after somebody wrote, the keyboard stays there otherwise.
  await page
    .getByRole('link', { name: /^Work\b/ })
    .first()
    .click()
  const row = rowOf(page, /Count something for me/)
  await expect(row).toContainText('makes a tool')
  await row.click()
  await expect(page).toHaveURL(new RegExp(`#tools/make/${id}$`))
})

/** A tool with a field, and nothing else. */
const writer = {
  'extension.yaml': 'kind: tool\ntitle: Notes\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
await connect()
document.body.append(document.createElement('input'))
`,
}

async function typesInTheTool(page: Page, create: typeof Benches.create) {
  const bench = await create({ maker: [[shows('notes', writer)], [{ say: 'It is.' }]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'A field for my notes')
  await endedTurns(bench, await idOfMaking(page), 1)
  const field = madeTool(page).locator('input')

  await page.reload()
  await field.click()
  await page.keyboard.type('first', { delay: 30 })
  await expect(field).toHaveValue('first')
  await expect(wish(page)).toHaveValue('')

  // Right after a message too.
  await wish(page).click()
  await page.keyboard.type('Is it done?')
  const button = page.getByRole('button', { name: 'Send', exact: true })
  await untilItCounts(button)
  await page.keyboard.press('Enter')
  await expect(wish(page)).toHaveValue('')
  await field.click()
  await page.keyboard.press('End')
  await page.keyboard.type(' second', { delay: 30 })
  await expect(field).toHaveValue('first second')
  await expect(wish(page)).toHaveValue('')
}

test('who presses a field in the tool types there, also right after opening the page', ({
  page,
  create,
}) => typesInTheTool(page, create))

test('who presses a field in the tool types there, also when the port tells of the press late', async ({
  page,
  create,
}) => {
  await portIsLate(page)
  await typesInTheTool(page, create)
})

test('a conversation with a tool leaves the keyboard alone, and one without brings it to the field', async ({
  page,
  create,
}) => {
  const bench = await create({ maker: [[{ say: 'What for?' }], [shows('notes', writer)]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'A field for my notes')
  const id = await idOfMaking(page)
  await endedTurns(bench, id, 1)
  await page.reload()
  await expect(wish(page)).toBeFocused()

  await send(page, 'For today')
  await endedTurns(bench, id, 2)
  await page.reload()
  await expect(madeTool(page).locator('input')).toBeVisible()
  await expect(wish(page)).toBeVisible()
  await expect(wish(page)).not.toBeFocused()
})

test('without a tool in the end, it says so and what to do', async ({ page, create }) => {
  const bench = await create({ maker: [[{ say: 'What should it count, runs or work items?' }]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  await expect(stage(page)).toContainText('There is no tool yet')
  await expect(stage(page)).toContainText('Write what is missing, and the agent goes on.')
  await expect(stage(page).getByRole('button', { name: 'Keep', exact: true })).toHaveCount(0)
})

test('a tool that fails is one press from the agent', async ({ page, create }) => {
  const broken = {
    'extension.yaml': 'kind: tool\ntitle: Broken thing\n',
    'main.ts': `import '@forkline/flab-tool'\nthrow new Error('It broke')\n`,
  }
  const mended = { ...broken, 'main.ts': `document.body.textContent = 'All of it.'\n` }
  const bench = await create({ maker: [[shows('thing', broken)], [shows('thing', mended)]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Show me a thing')
  await expect(stage(page)).toContainText('main.ts:2: It broke')
  const fix = stage(page).getByRole('button', { name: 'Ask the agent to fix it' })
  await untilItCounts(fix)
  await fix.click()
  await expect(madeTool(page).getByText('All of it.')).toBeVisible()
  await expect(fix).toHaveCount(0)
})

/** A tool of the person's own, and its page to change it. */
async function changeCounter(page: Page, bench: Bench) {
  for (const [name, text] of Object.entries(counter))
    bench.write(`flab/tools/counter/${name}`, text)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Ask for a change in Counter')
  // It is the next thing to do, and the tool is beside it.
  await expect(wish(page)).toBeFocused()
  await look(page)
  await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
}

async function goesIntoTheTool(page: Page, create: typeof Benches.create) {
  const bench = await create()
  bench.write('flab/tools/counter/extension.yaml', counter['extension.yaml'])
  bench.write(
    'flab/tools/counter/main.ts',
    `import { connect } from '@forkline/flab-tool'
document.body.innerHTML = '<label>Name <input></label>'
await connect()
`,
  )
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await page.goto(new URL('/#tools/change/counter', page.url()).href)
  await expect(wish(page)).toBeFocused()
  const name = madeTool(page).getByRole('textbox', { name: 'Name' })
  await name.click()
  await page.keyboard.type('Ada Lovelace', { delay: 30 })
  await expect(name).toHaveValue('Ada Lovelace')
  await expect(wish(page)).toHaveValue('')
}

test('who goes from the field for a change into the tool writes there', ({ page, create }) =>
  goesIntoTheTool(page, create))

test('who goes from the field into the tool writes there, also when the port tells of the press late', async ({
  page,
  create,
}) => {
  await portIsLate(page)
  await goesIntoTheTool(page, create)
})

test('the first letter is in the tool, also when Flab hears of the press after the keyboard went there', async ({
  page,
  create,
}) => {
  await portIsLate(page)
  await wordIsLate(page, 20)
  await goesIntoTheTool(page, create)
})

test.describe('with a finger', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })
  test('a change begins without the keyboard of the phone', async ({ page, create }) => {
    const bench = await create()
    for (const [name, text] of Object.entries(counter))
      bench.write(`flab/tools/counter/${name}`, text)
    bench.commit('flab')
    await bench.serve(undefined, [])
    await bench.open(page)
    await page.goto(new URL('/#tools/change/counter', page.url()).href)
    await expect(page.getByRole('region', { name: 'What goes along' })).toContainText('Counter')
    await expect(wish(page)).toBeVisible()
    await expect(wish(page)).not.toBeFocused()
  })
})

test('at 320, “Talk” says that somebody waits for an answer', async ({ page, create }) => {
  await page.setViewportSize({ width: 320, height: 568 })
  const bench = await create({
    maker: [[shows('counter', counter), asks('cargo test'), 'answered', { say: 'It counts.' }]],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await letItAsk(page, page.getByRole('region', { name: 'Write to the engine' }))
  await send(page, 'Count something for me')
  await side(page, 'Look').click()
  await expect(side(page, 'Talk')).toHaveText('Talk asks you')
  expect(await sticksOut(page)).toEqual(fits)
  await expectReadable(page)
  await side(page, 'Talk').click()
  await expect(side(page, 'Talk')).toHaveText('Talk')
  const no = page.getByRole('button', { name: 'No', exact: true })
  await untilItCounts(no)
  await no.click()
  await side(page, 'Look').click()
  await expect(side(page, 'Talk')).toHaveText('Talk')
})

test('an agent that makes a tool begins with full access, and keeping the tool is still yours', async ({
  page,
  create,
}) => {
  const bench = await create({
    maker: [
      [shows('counter', counter), asks('cargo test'), 'answered'],
      [asks('cargo test'), 'answered'],
    ],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  const beside = page.getByRole('region', { name: 'Write to the engine' })
  const how = beside.getByRole('button', { name: /^Mode: / }).locator('.how')
  await expect(how).toHaveText('Full access')
  await send(page, 'Count something for me')
  const id = await idOfMaking(page)
  await endedTurns(bench, id, 1)
  await expect(talked(page).getByText('q1 allow_once')).toBeVisible()
  await expect(how).toHaveText('Full access')
  await expect(stage(page).getByText('Not kept yet', { exact: true })).toBeVisible()
  expect(existsSync(bench.path('flab/tools/counter'))).toBe(false)
  await letItAsk(page, beside)
  await send(page, 'Test it again')
  await expect(page.getByRole('button', { name: 'Allow once' })).toBeVisible()
})

test('what was put away says so', async ({ page, create }) => {
  const bench = await create({ maker: [[shows('counter', counter)]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  const button = (name: string) => stage(page).getByRole('button', { name, exact: true })
  const isNot = stage(page).getByText('Not kept yet', { exact: true })
  await expect(isNot).toBeVisible()
  await untilItCounts(button('Put it away'))
  await button('Put it away').click()
  await expect(stage(page).getByText('Put away', { exact: true })).toBeVisible()
  await expect(isNot).toHaveCount(0)
  await expect(button('Put it away')).toHaveCount(0)
})

test('what to try a tool with has room above it', async ({ page, create }) => {
  const about = `${counter['extension.yaml']}inputs: { product: flab/product }\n`
  const bench = await create({
    maker: [[shows('counter', { ...counter, 'extension.yaml': about })]],
  })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  const choice = stage(page).getByLabel('Try it with the product')
  await expect(choice).toBeVisible()
  const room = await choice.evaluate((element) => {
    const view = element.closest('.view')?.getBoundingClientRect().top ?? 0
    return element.getBoundingClientRect().top - view
  })
  expect(room).toBeGreaterThanOrEqual(8)
})

const point = (page: Page) => page.getByRole('button', { name: 'Point' })
/** The cards that go along with the message. */
const cards = (page: Page) => page.getByRole('region', { name: 'What goes along' })

test('you point at a part of your tool, and the agent changes it', async ({ page, create }) => {
  const bench = await create({
    maker: [
      [
        shows('counter', {
          ...counter,
          'extension.yaml': counter['extension.yaml'].replace('Counter', 'Sorted'),
        }),
      ],
    ],
  })
  await changeCounter(page, bench)
  const inside = madeTool(page)
  await point(page).click()
  await inside.getByRole('button', { name: 'Pressed 0' }).click()
  await expect(cards(page)).toContainText('Button “Pressed 0 times”')
  // The tool noticed nothing, and works again now.
  const count = inside.getByRole('button', { name: 'Pressed' })
  await expect(count).toHaveText('Pressed 0 times')
  await count.click()
  await expect(count).toHaveText('Pressed 1 times')

  await point(page).click()
  await inside.getByText('two').click()
  await expect(cards(page)).toContainText('Table “Numbers”')
  await send(page, 'Sort this')
  const id = await idOfMaking(page)
  await expect(stage(page).getByRole('heading', { name: 'Sorted' })).toBeVisible()
  await endedTurns(bench, id, 1)
  const { makes } = await bench.flab('show', id)
  expect(makes).toEqual({ tool: 'counter' })
  const { prompts } = JSON.parse(readFileSync(bench.path('maker.json'), 'utf8'))
  expect(prompts[0]).toContain('Sort this')
  expect(prompts[0]).toContain('means this one: the block "table".')
  expect(prompts[0]).toContain('It\'s made in "main.ts", line 12.')

  await keepMade(page)
  expect(read(bench, 'counter/extension.yaml')).toContain('title: Sorted')
})

test('you point with the keyboard, and Escape ends it', async ({ page, create }) => {
  const bench = await create({ maker: [] })
  await changeCounter(page, bench)
  const inside = madeTool(page)
  await point(page).focus()
  await page.keyboard.press('Enter')
  await expect(inside.locator('.flab-choosing')).toContainText('button: Pressed 0 times')
  await page.keyboard.press('Tab')
  await expect(inside.locator('.flab-choosing')).toContainText('table: Numbers')
  await page.keyboard.press('Escape')
  await expect(inside.locator('.flab-choosing')).toHaveCount(0)
  await expect(wish(page)).toBeFocused()
  await point(page).focus()
  await page.keyboard.press('Enter')
  await expect(inside.locator('.flab-choosing')).toBeVisible()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(cards(page)).toContainText('Table “Numbers”')
  await expect(inside.getByRole('button', { name: 'Pressed' })).toHaveText('Pressed 0 times')
})

test('on a small phone the tool has the room, and pointing leads back to the field', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 320, height: 568 })
  await changeCounter(page, await create({ maker: [] }))
  const inside = madeTool(page)
  await expect(wish(page)).toBeHidden()
  await side(page, 'Talk').click()
  await point(page).click()
  await expect(side(page, 'Look')).toHaveAttribute('aria-pressed', 'true')
  await inside.getByRole('button', { name: 'Pressed 0' }).click()
  await expect(cards(page)).toContainText('Button “Pressed 0 times”')
  await expect(wish(page)).toBeFocused()
  await expect(wish(page)).toBeInViewport({ ratio: 1 })

  await point(page).focus()
  await page.keyboard.press('Enter')
  await expect(inside.locator('.flab-choosing')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(inside.locator('.flab-choosing')).toHaveCount(0)
  await expect(wish(page)).toBeFocused()

  // Whoever writes keeps the field, also when a keyboard takes the room.
  await page.setViewportSize({ width: 390, height: 844 })
  await side(page, 'Look').click()
  await wish(page).fill('Another title')
  await page.setViewportSize({ width: 390, height: 520 })
  await expect(wish(page)).toBeVisible()
  await expect(wish(page)).toBeFocused()
})

test('what you changed meanwhile isn’t overwritten without a yes', async ({ page, create }) => {
  const theirs = cost.replace('Cost by factory', 'By the agent')
  const bench = await create({ maker: [[shows('cost', { 'extension.yaml': theirs })]] })
  writePanel(bench, 'cost', cost)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'tools/change/cost')
  await send(page, 'Another title')
  await expect(stage(page).getByRole('heading', { name: 'By the agent' })).toBeVisible()
  writePanel(bench, 'cost', cost.replace('Cost by factory', 'By hand'))
  const button = stage(page).getByRole('button', { name: 'Keep', exact: true })
  await untilItCounts(button)
  await button.click()
  const conflict = page.getByRole('alert', { name: 'The file has changed' })
  await expect(conflict).toContainText('By hand')
  expect(read(bench, 'cost/extension.yaml')).toContain('By hand')
  await conflict.getByRole('button', { name: 'Put the agent’s over it' }).click()
  await dialog(page).getByRole('button', { name: 'Keep it' }).click()
  await expect(stage(page)).toContainText('In your tools')
  expect(read(bench, 'cost/extension.yaml')).toContain('By the agent')
})

test('what you kept goes into a workspace from there', async ({ page, create }) => {
  const bench = await create({ maker: [[shows('counter', counter)]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await send(page, 'Count something for me')
  await keepMade(page)
  const into = stage(page).getByRole('button', { name: /into a workspace…$/i })
  await untilItCounts(into)
  await into.click()
  await stage(page).getByRole('button', { name: 'Runs', exact: true }).click()
  // Flab leads there once the panel is saved.
  await page.waitForURL(/#runs$/)
  const added = page.getByRole('main').getByRole('region', { name: 'Counter' })
  await expect(added.locator('iframe[title="Counter"]')).toBeVisible()
})

test('without its engine it says so there, and leads to Setup', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({ engines: { maker: [bench.path('not-there')] } })
  await bench.serve(undefined, [])
  await bench.open(page)
  await openMaking(page)
  await expect(page.getByRole('main')).toContainText('“maker” isn’t on this computer')
  await expect(page.getByRole('button', { name: 'What waits for me' })).toHaveCount(0)
  await page.getByRole('button', { name: 'Open Setup' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Setup')
})

test('a request from before is in the list, and opens as it was', async ({ page, create }) => {
  const bench = await create({ maker: [[{ say: 'I looked at it.' }]] })
  await bench.serve(undefined, [])
  await bench.open(page)
  await askFor(page, 'Costs of each factory')
  await expect(page.getByText('I looked at it.')).toBeVisible()
  await goTo(page, 'tools')
  const open = page.getByRole('region', { name: 'What you asked for' })
  await open.getByRole('link', { name: 'Costs of each factory' }).click()
  await page.waitForURL(/#tools\/ask\/.+/)
  await expect(page.getByText('I looked at it.')).toBeVisible()
})

for (const theme of ['paper', 'night'])
  for (const [width, height] of [
    [320, 568],
    [390, 844],
    [1360, 560],
    [1440, 900],
  ] as const)
    test(`it fits and can be read, in ${theme} at ${width} × ${height}`, async ({
      page,
      create,
    }) => {
      await page.setViewportSize({ width, height })
      await page.addInitScript((theme) => {
        if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
      }, theme)
      const long = 'A_very_long_name_without_any_place_to_break_it_into_two_line'
      const files = {
        ...counter,
        'extension.yaml': `kind: tool\ntitle: ${long}\nreads: [flab/run]\n`,
      }
      const bench = await create({ maker: [[shows('counter', files), { say: long }]] })
      await bench.serve(undefined, [])
      await bench.open(page)
      const fitsHere = async () => {
        await expectReadable(page)
        expect(await sticksOut(page)).toEqual(fits)
        if (isPhone(page)) expect(await lowControls(page)).toEqual([])
      }
      await openMaking(page)
      await fitsHere()
      await send(page, `${long} ${long}`)
      await endedTurns(bench, await idOfMaking(page), 1)
      await fitsHere()
      await look(page)
      await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeVisible()
      const keep = stage(page).getByRole('button', { name: 'Keep', exact: true })
      await expect(keep).toBeInViewport({ ratio: 1 })
      await expect(madeTool(page).getByRole('button', { name: 'Pressed 0' })).toBeInViewport({
        ratio: 1,
      })
      // Where there isn't enough for both, the field is with the conversation.
      if (height < 600 && isPhone(page)) {
        await expect(wish(page)).toBeHidden()
        await side(page, 'Talk').click()
      }
      await expect(wish(page)).toBeInViewport({ ratio: 1 })
      await fitsHere()
    })
