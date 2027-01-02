/** The map of agents, fed by an engine that follows a script. */
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Step, write as writes } from './bench.ts'
import { dialog } from './forms.ts'
import {
  asked,
  click,
  field,
  letItAsk,
  more,
  openList,
  openTalk,
  press,
  status as state,
  strip,
  talk,
  wordsOf,
  write,
} from './talking.ts'
import { add } from './work.ts'

const child = (id: string, title: string, more: object, parent = 's1'): Step => ({
  send: [
    'opencode/session/child_update',
    { rootSessionId: 's1', childSessionId: id, parentSessionId: parent, title, ...more },
  ],
})
const status = (id: string, title: string, state: string, parent?: string) =>
  child(id, title, { type: 'status', status: state }, parent)
const says = (id: string, title: string, text: string) =>
  child(id, title, {
    type: 'update',
    update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } },
  })
const asksAs = (id: string, title: string, command: string, parentID = 's1'): Step => ({
  request: {
    toolCallId: '1',
    name: 'shell',
    kind: 'execute',
    title: command,
    locations: [{ path: '/copy' }],
    rawInput: { command, cwd: '/copy' },
    _meta: { 'opencode/child-session': { id, parentID, title } },
  },
})

/** Three agents below the main one, one of them below another, and one that asks. */
const threeAgents: Step[] = [
  status('a', 'Find callers', 'running'),
  status('a', 'Find callers', 'completed'),
  status('b', 'Change shop', 'running'),
  status('b1', 'Run tests', 'running', 'b'),
  says('b1', 'Run tests', 'Two tests fail.'),
  status('c', 'Change billing', 'running'),
  asksAs('c', 'Change billing', 'pnpm db:migrate'),
  'answered',
  'end_turn' as unknown as Step,
  // The others go on, until the test has seen what it wanted.
  Bench.until('go'),
  status('b1', 'Run tests', 'completed', 'b'),
  status('b', 'Change shop', 'completed'),
  status('c', 'Change billing', 'completed'),
  { busy: false },
]

const agents = (page: Page) => tool(page, 'Agents')

/** The panels, from left to right. */
const panels = (page: Page) =>
  page.locator('iframe').evaluateAll((frames) => frames.map((frame) => frame.getAttribute('title')))
// Not the line of a turn that has ended, which counts the agents too: “Ran 1 command, 3 agents”.
const line = (page: Page) => talk(page).getByRole('button', { name: /^\d+ agents?/ })

/**
 * For 5 seconds after somebody typed or answered in Flab's own part, Flab takes the keyboard back from
 * any tool. A person reads for that long, and so does the test.
 */
const reads = (page: Page) => page.waitForTimeout(5_500)

test('a press that takes the keys from Flab’s field still does what it was on', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toHaveText('4 agents · 2 work · 1 asks you')
  await expect(line(page)).toBeInViewport({ ratio: 1 })
  await field(page).click()
  // Sooner after a press in the field, Flab takes it for one that was meant for the field.
  await page.waitForTimeout(700)
  // A person holds the button for a moment, and what they press stays under the pointer meanwhile.
  await line(page).click({ delay: 200 })
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
})

test('a new map has the keyboard, and the first key finds its tree', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  // Nothing may look into the map before the key: in WebKit, a test that does counts as somebody
  // who has used the map, and then the map can move the keyboard by itself. So the map says here
  // that its tree is drawn.
  await page.addInitScript(() => {
    if (!location.pathname.startsWith('/agents/')) return
    new MutationObserver((_, watch) => {
      if (!document.querySelector('[role=treeitem]')) return
      watch.disconnect()
      console.log('The tree is there.')
    }).observe(document, { childList: true, subtree: true })
  })
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toHaveText('4 agents · 2 work · 1 asks you')
  await reads(page)

  const drawn = page.waitForEvent('console', (message) => message.text() === 'The tree is there.')
  await line(page).click()
  await drawn
  await expect(page.locator('iframe[title="Agents"]')).toBeFocused()
  await page.keyboard.press('Home')
  await expect(agents(page).getByRole('treeitem', { name: /^Main agent/ })).toBeFocused()
})

test('the folded line opens the map next to the conversation, and closing leads back', async ({
  page,
  create,
  browserName,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toHaveText('4 agents · 2 work · 1 asks you')
  // Flab's question takes most of the room, and the line is still whole.
  await expect(line(page)).toBeInViewport({ ratio: 1 })
  // The map is nowhere inside of the conversation.
  await expect(talk(page).getByRole('tree')).toHaveCount(0)

  await reads(page)
  // A person holds the button for a moment, and what they press stays under the pointer meanwhile.
  await line(page).click({ delay: 200 })
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
  const open = await panels(page)
  expect(open.indexOf('Agents')).toBe(open.indexOf('Conversation') + 1)
  await expect(slot(page, 'Conversation')).toBeInViewport({ ratio: 0.99 })
  await expect(slot(page, 'Agents')).toBeInViewport({ ratio: 0.99 })
  // Only the panels scroll: the heading and the navigation stay where they are.
  await expect(page.getByRole('heading', { level: 1 })).toBeInViewport({ ratio: 1 })
  // The keyboard is in the map. In WebKit, a map that nobody has used can't put it on a row by
  // itself, and the first key does that.
  const map = page.locator('iframe[title="Agents"]')
  await expect(map).toBeFocused()
  if (browserName === 'webkit') await page.keyboard.press('Home')
  await expect(agents(page).getByRole('treeitem', { name: /^Main agent/ })).toBeFocused()

  // Again, it goes to the one that is there. Wait until the line's message has brought the keyboard
  // there: a press on “Close” that is faster than it would be followed by the map again. The keyboard
  // leaves the map first, because WebKit tells the page later that it went to the line.
  await map.blur()
  await line(page).click()
  await expect(map).toBeFocused()
  await expect(map).toHaveCount(1)

  await slot(page, 'Agents').getByRole('button', { name: 'Close' }).click()
  await expect(line(page)).toBeFocused()

  await click(page, 'Allow once')
  await expect(line(page)).toHaveText('4 agents · 3 work')
  await reads(page)
  await line(page).click()
  await expect(agents(page).getByRole('treeitem', { name: /^Main agent/ })).toContainText(
    'Waits for 3 agents',
  )
  bench.let('go')
  await expect(line(page)).toHaveText('4 agents')
})

test('on a phone, the map is a tab of its own, and closing it leads back', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toHaveText('4 agents · 2 work · 1 asks you')
  await reads(page)
  await line(page).click()
  const tabs = page.getByRole('group', { name: 'Panels' })
  await expect(tabs.getByRole('button', { name: 'Agents' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.locator('iframe[title="Conversation"]')).toBeHidden()
  await slot(page, 'Agents').getByRole('button', { name: 'Close' }).click()
  // The conversation has the whole screen, without tabs above it.
  await expect(page.locator('iframe[title="Conversation"]')).toBeVisible()
  await expect(tabs).toHaveCount(0)
  await expect(line(page)).toBeFocused()
})

/** A tool of the person's own, which follows the talk and asks for maps of anything. */
function writeAsker(bench: Bench, inputs: string, more = '') {
  bench.write('flab/tools/asker/extension.yaml', `kind: tool\ntitle: Asker\n${inputs}`)
  bench.write(
    'flab/tools/asker/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
// Made up, each of them. Which conversation is meant, Flab knows from the panel.
const ref = (n: number) =>
  ({ connection: 'local', kind: 'flab/agent', id: 'x' + n + '/main' }) as const
for (const [name, after] of [['Now', 0], ['Later', 7000]] as const) {
  const button = document.createElement('button')
  button.textContent = name
  button.onclick = () =>
    setTimeout(async () => {
      const said = await Promise.all(Array.from({ length: 20 }, (_, n) => flab.show(ref(n))))
      document.body.dataset.said = String(said.includes(true))
    }, after)
  document.body.append(button)
}
${more}`,
  )
}

test('a tool gets the map only right after a press, one, of what its panel shows', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  writeAsker(bench, 'inputs:\n  conversation: flab/conversation\n')
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toBeVisible()
  await command(page, 'Open Asker')
  const asker = tool(page, 'Asker')
  await expect(asker.getByRole('button', { name: 'Now' })).toBeVisible()
  const before = await panels(page)
  await reads(page)
  // The person has the keyboard in the tool, and their press is long over.
  await asker.getByRole('button', { name: 'Later' }).click()
  // Not asked before that: Playwright's own look at the page counts as a press for the browser.
  await page.waitForTimeout(9_000)
  await expect(asker.locator('body')).toHaveAttribute('data-said', 'false')
  expect(await panels(page)).toEqual(before)
  await asker.getByRole('button', { name: 'Now' }).click()
  await expect(asker.locator('body')).toHaveAttribute('data-said', 'true')
  // Twenty asked for, with one press: one panel more, and nothing else has changed.
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
  const after = await panels(page)
  expect(after.toSorted()).toEqual([...before, 'Agents'].toSorted())
  expect(after.indexOf('Agents')).toBe(after.indexOf('Asker') + 1)
})

test('a tool gets the map also if the browser says of the press a moment later', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [threeAgents] })
  writeAsker(bench, 'inputs:\n  conversation: flab/conversation\n')
  await bench.serve()
  await page.addInitScript(() => {
    if (window !== top) return
    const real = navigator.userActivation
    let asked: number | undefined
    const late = {
      get isActive() {
        if (!document.body.dataset.late) return real.isActive
        asked ??= performance.now()
        return real.isActive && performance.now() - asked > 50
      },
    }
    Object.defineProperty(navigator, 'userActivation', { value: late })
  })
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toBeVisible()
  await command(page, 'Open Asker')
  const asker = tool(page, 'Asker')
  await expect(asker.getByRole('button', { name: 'Now' })).toBeVisible()
  await page.evaluate(() => {
    document.body.dataset.late = 'yes'
  })
  await asker.getByRole('button', { name: 'Now' }).click()
  await expect(asker.locator('body')).toHaveAttribute('data-said', 'true')
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
})

test('closing the map leads back to the tool that opened it, and that is no press there', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  const id = await add(bench, 'Fix the login')
  writeAsker(
    bench,
    'inputs:\n  conversation: flab/conversation\nreads: [flab/work]\nrequests: [flab/work.close]\n',
    `const work = { connection: 'local', kind: 'flab/work', id: '${id}' } as const
addEventListener('focus', () => {
  if (document.body.dataset.said) void flab.request('flab/work.close', work)
})
`,
  )
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toBeVisible()
  await command(page, 'Open Asker')
  const asker = tool(page, 'Asker')
  await asker.getByRole('button', { name: 'Now' }).click()
  await expect(asker.locator('body')).toHaveAttribute('data-said', 'true')
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
  await slot(page, 'Agents').getByRole('button', { name: 'Close' }).click()
  await expect(dialog(page)).toContainText('Fix the login')
  await expect(page.locator('iframe[title="Agents"]')).toHaveCount(0)
  expect(await bench.flab('show', id)).toMatchObject({ state: 'open' })
})

test('a tool whose panel shows no conversation gets no map', async ({ page, create }) => {
  const bench = await create()
  writeAsker(bench, '')
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Asker')
  const asker = tool(page, 'Asker')
  await asker.getByRole('button', { name: 'Now' }).click()
  await expect(asker.locator('body')).toHaveAttribute('data-said', 'false')
  await expect(page.locator('iframe[title="Agents"]')).toHaveCount(0)
})

test('a second panel to talk in has its own conversation', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [[{ say: 'One.' }], [{ say: 'Two.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Alpha')
  await expect(talk(page).first().locator('header')).toContainText('Alpha')
  await command(page, 'Another Conversation')
  const second = page.getByRole('region', { name: 'Conversation', exact: true }).nth(1)
  const frames = page.locator('iframe[title="Conversation"]')
  await expect(frames).toHaveCount(2)
  const shown = (at: number) => frames.nth(at).contentFrame().locator('#talk header')
  await expect(shown(1)).toBeHidden()
  await reads(page)
  const words = second.getByRole('textbox', { name: /^(First m|M)essage$/ })
  await words.fill('Beta')
  // Flab counts no button that has just moved, so the first press can be for nothing. Once it
  // counted, the field is empty and "Send" can't be pressed, however long the words take to show.
  await expect(async () => {
    const send = second.getByRole('button', { name: 'Send', exact: true })
    if ((await words.inputValue()) === 'Beta') await send.click({ timeout: 1_000 })
    await expect(shown(1)).toContainText('Beta', { timeout: 1_000 })
  }).toPass()
  await expect(shown(0)).toContainText('Alpha')
})

test('the question that the map leads to is that of the conversation it shows now', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  // The same agent asks the same in both. Each conversation has a session of its own.
  const turn = (session: string): Step[] => [
    status('c', 'Change billing', 'running', session),
    asksAs('c', 'Change billing', 'pnpm db:migrate', session),
    'answered',
  ]
  const bench = await create({ talk: [turn('s1'), turn('s2')] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Alpha')
  await expect(line(page)).toBeVisible()
  await command(page, 'Open Agents')
  const map = agents(page)
  const row = map.getByRole('treeitem', { name: /^Change billing/ })
  const show = map.getByRole('button', { name: 'Show the question' })
  await row.click()
  await expect(show).toBeVisible()
  await command(page, 'New conversation')
  await write(page, 'Beta')
  // A press that comes while something around the button moves doesn't count, and the words stay
  // in the field. A person presses again.
  await expect(async () => {
    const send = press(page, 'Send')
    if ((await field(page).inputValue()) === 'Beta') await send.click({ timeout: 1_000 })
    await expect(talk(page).locator('header')).toContainText('Beta', { timeout: 2_000 })
  }).toPass()
  await expect(row).toContainText('Asks you')
  await reads(page)
  await expect(async () => {
    await row.click()
    await expect(show).toBeVisible({ timeout: 1_000 })
  }).toPass()
  // Word for word what was said of the other one.
  await expect(map.getByRole('region', { name: 'Change billing' })).toContainText(
    'Started by Main agent',
  )
  await show.click()
  await expect(slot(page, 'Conversation')).toBeFocused()
  // Another conversation would take a moment to appear.
  await page.waitForTimeout(1_500)
  await expect(talk(page).locator('header')).toContainText('Beta')
})

test('an agent that failed without a reason says so, and shows its last words', async ({
  page,
  create,
}) => {
  const bench = await create({
    talk: [
      [
        { busy: true },
        status('a', 'Silent one', 'running'),
        status('a', 'Silent one', 'failed'),
        status('b', 'Talking one', 'running'),
        says('b', 'Talking one', 'The last thing I saw.'),
        status('b', 'Talking one', 'failed'),
        { busy: false },
      ],
    ],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Try it')
  await expect(line(page)).toHaveText('2 agents · 2 failed')
  await reads(page)
  await line(page).click()
  const map = agents(page)
  await map.getByRole('treeitem', { name: /^Silent one/ }).click()
  await expect(map.getByRole('region', { name: 'Silent one' })).toContainText(
    'Flab has nothing that it said or did.',
  )
  await expect(map.getByRole('treeitem', { name: /^Silent one/ })).toContainText('Failed')
  await map.getByRole('treeitem', { name: /^Talking one/ }).click()
  await expect(map.getByRole('region', { name: 'Talking one' })).toContainText(
    'The last thing I saw.',
  )
})

test('the tool follows the conversation, reads an agent and leads to its question', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await asked(bench)
  await expect(strip(page).getByRole('article', { name: /^May / })).toBeVisible()
  await command(page, 'Open Agents')
  const map = agents(page)
  await expect(map.getByRole('treeitem')).toHaveCount(5)

  await map.getByRole('treeitem', { name: /^Run tests/ }).click()
  const reading = map.getByRole('region', { name: 'Run tests' })
  await expect(reading).toContainText('Started by Change shop')
  await expect(reading).toContainText('Two tests fail.')
  await expect(reading).toContainText('The engine takes messages for the agent that you talk to')

  await map.getByRole('treeitem', { name: /^Change billing/ }).click()
  const asking = map.getByRole('region', { name: 'Change billing' })
  await expect(asking).toContainText('It asks you something.')
  await expect(map.getByRole('treeitem', { name: /^Change billing/ })).toBeInViewport({ ratio: 1 })
  // The map never answers: it has no button that could.
  await expect(asking.getByRole('button')).toHaveText(['Close', 'Show the question'])
  await asking.getByRole('button', { name: 'Show the question' }).click()
  // The conversation takes the focus, and never an answer or the field.
  await expect(slot(page, 'Conversation')).toBeFocused()
  await expect(strip(page).getByRole('article', { name: /^May / })).toBeInViewport()
})

test('the tool keeps showing the agents when the conversation that it follows is closed', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await asked(bench)
  await command(page, 'Open Agents')
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
  await more(page, 'Close this panel')
  await expect(page.locator('iframe[title="Conversation"]')).toHaveCount(0)
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
})

test('on a phone, the selected agent stays in sight above what is said about it', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 390, height: 640 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await openList(page)
  await command(page, 'Open Agents')
  const row = agents(page).getByRole('treeitem', { name: /^Change billing/ })
  await row.click()
  await expect(agents(page).getByRole('region', { name: 'Change billing' })).toBeVisible()
  await expect(row).toBeInViewport({ ratio: 1 })
})

test('one agent shows nothing of it, and the tool says that nothing is known', async ({
  page,
  create,
}) => {
  const bench = await create({ talk: [[{ say: 'Done.' }]] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Hello')
  await expect(wordsOf(talk(page).getByRole('article', { name: /^Answer/ }))).toHaveText('Done.')
  await expect(talk(page).getByRole('button', { name: /agents/ })).toHaveCount(0)
  await command(page, 'Open Agents')
  await expect(agents(page).getByRole('treeitem')).toHaveCount(1)
  await expect(agents(page).getByRole('status').first()).toContainText(
    'Either it started no others, or its engine doesn’t tell Flab about them.',
  )
})

test('the tool follows a run, with the agent of each stage on top', async ({ page, create }) => {
  const bench = await create({
    builder: [
      [
        { busy: true },
        status('a', 'Look through the code', 'running'),
        status('a', 'Look through the code', 'completed'),
        { run: 'echo right > answer' },
        { busy: false },
      ],
    ],
  })
  await bench.serve()
  const run = await bench.start('Fix the total')
  await bench.waitFor(run, 'waiting')
  await bench.open(page)
  await command(page, 'Open Agents')
  await tool(page, 'Runs')
    .getByRole('button', { name: /Fix the total/ })
    .click()
  const map = agents(page)
  // The run is on top, its stages below it, and their agents below those.
  await expect(map.getByRole('treeitem', { name: /^Fix the total\s*, a run/ })).toHaveAttribute(
    'aria-level',
    '1',
  )
  await expect(map.getByRole('treeitem', { name: /^build\s*, stage of/ })).toHaveAttribute(
    'aria-level',
    '2',
  )
  await expect(map.getByRole('treeitem', { name: /^Look through the code/ })).toHaveAttribute(
    'aria-level',
    '3',
  )
  const reading = map.getByRole('region', { name: 'Look through the code' })
  // A click right after its panel was scrolled into view can miss the frame.
  await expect(async () => {
    await map.getByRole('treeitem', { name: /^Look through the code/ }).click()
    await expect(reading).toContainText('A run keeps what the agent of a stage said', {
      timeout: 1_000,
    })
  }).toPass()
})

test('a map that shows a run is not taken for the map of a conversation', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  const run = await bench.start('Fix the total')
  await bench.waitFor(run, 'waiting')
  await bench.talk('Move the callers')
  await bench.open(page)
  await command(page, 'Open Conversation')
  // With the question open, the panel has room for the folded line only, and `choose` waits for
  // the messages.
  // This workspace has no panel with the list, so the tool has it.
  await talk(page)
    .getByRole('button', { name: /^Move the callers/ })
    .click()
  await expect(line(page)).toBeVisible()
  await command(page, 'Open Agents')
  // A run is selected there already, so the map shows that one.
  await expect(agents(page).getByRole('treeitem', { name: /^build\s*, stage of/ })).toBeVisible()
  await reads(page)
  await line(page).click()
  const maps = page.locator('iframe[title="Agents"]')
  await expect(maps).toHaveCount(2)
  // The new one is directly next to the conversation, before the one with the run.
  await expect(maps.first().contentFrame().getByRole('treeitem')).toHaveCount(5)
  // The conversation keeps room to be read, so the two maps share a column, with a tab for each.
  await page
    .getByRole('group', { name: 'Panels here' })
    .getByRole('button', { name: 'Agents' })
    .last()
    .click()
  await expect(
    maps
      .last()
      .contentFrame()
      .getByRole('treeitem', { name: /^build\s*, stage of/ }),
  ).toBeVisible()
})

test('a map that the person pinned is gone to, and never moved', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const turn = (session: string, name: string): Step[] => [
    { busy: true },
    status('a', name, 'completed', session),
    { busy: false },
  ]
  const bench = await create({ talk: [turn('s1', 'Alpha helper'), turn('s2', 'Beta helper')] })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Alpha')
  await command(page, 'Open Agents')
  const maps = page.locator('iframe[title="Agents"]')
  await expect(agents(page).getByRole('treeitem', { name: /^Alpha helper/ })).toBeVisible()
  await slot(page, 'Agents').getByRole('button', { name: 'Pin' }).click()
  await reads(page)
  await line(page).click()
  await expect(maps).toHaveCount(1)
  await command(page, 'New conversation')
  await write(page, 'Beta')
  await expect(talk(page).locator('header')).toContainText('Beta')
  await expect(line(page)).toBeVisible()
  await reads(page)
  await line(page).click()
  await expect(maps).toHaveCount(2)
  const shown = (at: number) => maps.nth(at).contentFrame().getByRole('tree')
  await expect(shown(0)).toContainText('Beta helper')
  // Both have the one place beside the conversation, so the pinned one is a tab behind it.
  await page.getByRole('group', { name: 'Panels here' }).getByRole('button').nth(1).click()
  await expect(shown(1)).toContainText('Alpha helper')
})

/** A tool that follows the talk, and lets go of its conversation a moment after a press. */
const chooser = {
  'extension.yaml': 'kind: tool\ntitle: Chooser\ninputs: { talk: flab/conversation }\n',
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'

const flab = await connect()
const answer = document.createElement('output')
const button = document.createElement('button')
button.textContent = 'Let go'
button.onclick = () => {
  answer.textContent = ''
  // Not by itself: the test says when, once what it is about is on the screen.
  Object.assign(window, {
    letGo: async () => {
      answer.textContent = (await flab.choose('talk', null)) ? 'let go' : 'refused'
    },
  })
}
document.body.append(button, answer)
flab.watch('talk', () => {})
`,
}

test('a tool switches no conversation below a form of Flab', async ({ page, create }) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [[{ say: 'So.' }]] })
  for (const [name, text] of Object.entries(chooser))
    bench.write(`flab/tools/chooser/${name}`, text)
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Round once')
  await expect(slot(page, 'Conversation')).toContainText('Round once')
  await command(page, 'Open Chooser')
  const frame = tool(page, 'Chooser')
  await reads(page)
  await frame.getByRole('button', { name: 'Let go' }).click()
  await more(page, 'Next step…')
  const form = page.getByRole('dialog')
  await expect(form).toBeVisible()
  const letGo = () =>
    frame.locator('body').evaluate(() => void (window as unknown as { letGo(): void }).letGo())
  // By then, only the form is in the way, and not that somebody has just pressed in Flab's part.
  await reads(page)
  await letGo()
  await expect(frame.locator('output')).toHaveText('refused', { timeout: 10_000 })
  await expect(form).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(form).toBeHidden()
  await expect(talk(page).locator('header')).toContainText('Round once')
  // Without the form the same call does switch, so it was the form that stopped it.
  await reads(page)
  await frame.getByRole('button', { name: 'Let go' }).click()
  await letGo()
  await expect(frame.locator('output')).toHaveText('let go', { timeout: 10_000 })
  await expect(talk(page).locator('header')).toBeHidden()
})

test('runs made from the conversation are branches of its map, and appear live', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({
    builder: [[Bench.until('go'), writes('right')]],
    talk: [[{ say: 'So once.' }]],
  })
  await bench.serve()
  await openTalk(page, bench)
  await write(page, 'Round once, at the total')
  await expect(state(page)).toContainText('It’s your turn.')
  await more(page, 'Next step…')
  const make = page
    .getByRole('dialog', { name: 'Next step' })
    .getByRole('button', { name: 'Make the work item', exact: true })
  await expect(make).not.toHaveAttribute('aria-disabled', 'true')
  await make.click()
  await expect(strip(page).getByText('Made the work item.')).toBeVisible()
  // One agent and a work item without a run: nothing of the line.
  await expect(line(page)).toBeHidden()

  // Started elsewhere, and later, for the work item that came from here.
  const [item] = (await bench.flab('work')).work
  await bench.flab('run', '--work', item.ref.id)
  await expect(line(page)).toHaveText('1 agent in a run · 1 works')
  await command(page, 'Open Agents')
  const map = agents(page)
  const run = map.getByRole('treeitem', { name: /, a run/ })
  await expect(run).toHaveAttribute('aria-level', '2')
  await run.click()
  const reading = map.locator('#reading')
  await expect(reading).toContainText('Made from this conversation')
  await expect(reading).not.toContainText('Started by')
  await expect(map.getByRole('treeitem', { name: /^build\s*, stage of/ })).toContainText('Working')

  bench.let('go')
  // The run's own question, which counts once, and the agents of both stages.
  await expect(line(page)).toHaveText('2 agents in a run · 1 asks you')
  await expect(run).toContainText('“Accept this change?”')
  await expect(map.getByRole('treeitem', { name: /^ship/ })).toBeVisible()
  await run.click()
  // With little to say, the pane leaves the room to the lanes.
  await expect(map.getByRole('button', { name: 'Show the question' })).toBeVisible()
  const share = await map
    .locator('#reading')
    .evaluate((pane) => pane.clientHeight / document.body.clientHeight)
  expect(share).toBeLessThan(0.45)
  await map.getByRole('button', { name: 'Time', exact: true }).click()
  await expect(run).toBeInViewport({ ratio: 1 })
  await expect(run).toContainText(/Asks you since \d\d:\d\d/)
  await expect(map.getByRole('treeitem', { name: /^build\s*, stage of/ })).toContainText(
    /Ended \d\d:\d\d/,
  )
  await reads(page)
  await map.getByRole('button', { name: 'Show the question' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await expect(
    page.frameLocator('iframe[title="Run"]').getByText('Accept this change?').first(),
  ).toBeVisible()
})

test('without the runs, the agents stay, and both say that the runs are missing', async ({
  page,
  create,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 })
  const bench = await create({ talk: [threeAgents] })
  await bench.serve()
  await page.route(/\/api\/work(\?|$)/, (route) =>
    route.fulfill({ status: 500, json: { error: 'broken' } }),
  )
  await openTalk(page, bench)
  await letItAsk(page)
  await write(page, 'Move the callers')
  await expect(line(page)).toHaveText('4 agents · 2 work · 1 asks you · its runs can’t be read')
  await command(page, 'Open Agents')
  await expect(agents(page).getByRole('treeitem')).toHaveCount(5)
  await expect(agents(page).getByText('The runs of this conversation can’t be read.')).toBeVisible()
})
