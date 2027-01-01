/** What a conversation started on a fake Forkline on this computer, on the map. */
import { join } from 'node:path'
import type { Ref } from '@forkline/flab-tool'
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { frameOf } from '../look.ts'
import { expect, test } from './base.ts'
import type { Bench as Options, Step } from './bench.ts'
import { askCore } from './following.ts'
import { chooseEngine, openTalk, talk, write } from './talking.ts'
import { ago, allow, asking, connect, Forkline, run, startCall, there } from './there.ts'

test.describe.configure({ timeout: 90_000 })

let stop: (() => Promise<void>) | undefined

test.afterEach(async () => {
  await stop?.()
  stop = undefined
})

/** A foreman that asks, started from here as task `t1`, and one that somebody else started. */
function two(fake: Forkline) {
  asking(fake, { foreman: { root_task_id: 't1' } })
  fake.runs.push(run('r2', 'working', { title: 'Move to the new mailer' }))
}

async function open(
  page: Page,
  create: typeof Options.create,
  turns: Step[],
  prepare: (fake: Forkline) => void = two,
) {
  const fake = new Forkline()
  stop = await fake.start()
  prepare(fake)
  const bench = await create({ talk: [[...turns, { say: 'Started it.' }]] })
  connect(bench, fake)
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await bench.open(page)
  await allow(page)
  await command(page, 'New conversation')
  await openTalk(page, bench)
  await write(page, 'Fix the totals on Forkline')
  return { fake, bench }
}

const map = (page: Page) => tool(page, 'Agents')
const row = (page: Page, name: RegExp) => map(page).getByRole('treeitem', { name })
const line = (page: Page) => talk(page).locator('#agents')
/** For 5 seconds after somebody typed in Flab's own part, Flab takes the keyboard back from tools. */
const reads = (page: Page) => page.waitForTimeout(5_500)

test('a task that the answer to a start call names hangs below the agent, and opens', async ({
  page,
  create,
}) => {
  await open(page, create, startCall('f1', 't1'))
  await expect(line(page)).toHaveText(/1 asks you on Forkline/)
  await reads(page)
  await line(page).click()
  await expect(row(page, /^Elsewhere: Make the receipts add up/)).toBeVisible()
  // With its workers and their pull request.
  await expect(row(page, /^Elsewhere: Change shop/)).toContainText(
    'Forkline says: pull request #7 open',
  )
  // The other foreman may have nothing to do with this conversation.
  await expect(row(page, /new mailer/)).toHaveCount(0)
  await expect(row(page, /^Elsewhere: Forkline/)).toHaveCount(0)

  // The press opens it, and what the map said it asks is there.
  await row(page, /^Elsewhere: Make the receipts add up/).click()
  await expect(there(page)).toBeVisible()
  await expect(slot(page, 'Conversation')).toContainText('Staging')
  // The map stays, and leads back.
  await expect(row(page, /^Elsewhere: Make the receipts add up/)).toBeVisible()
  await map(page).getByRole('button', { name: 'This conversation' }).click()
  await expect(row(page, /^Main agent/)).toBeVisible()
  // Following the connection, its name isn't said on every line, and there is the same way back.
  await map(page).getByRole('button', { name: 'Forkline', exact: true }).click()
  const other = row(page, /new mailer/)
  await expect(other).toBeVisible()
  await expect(other.locator('.flab-place')).toBeEmpty()
  await other.click()
  await expect(there(page)).toBeVisible()
  await map(page).getByRole('button', { name: 'This conversation' }).click()
  await expect(row(page, /^Main agent/)).toBeVisible()
})

test('a call whose task nothing names leaves all of it in a group, which is folded', async ({
  page,
  create,
}) => {
  await open(page, create, startCall('f1'))
  await expect(line(page)).toHaveText(/1 asks you on Forkline/)
  await reads(page)
  await line(page).click()
  const group = row(page, /^Elsewhere: Forkline/)
  await expect(group).toContainText('Which were started here isn’t known')
  await expect(group).toContainText('1 asks you')
  await expect(row(page, /new mailer/)).toHaveCount(0)
  await group.click()
  await expect(row(page, /new mailer/)).toBeVisible()
  await expect(row(page, /^Elsewhere: Make the receipts/)).toBeVisible()
})

test('an id that Forkline doesn’t have places nothing, and is asked for once', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, startCall('f1', 'made-up'))
  await reads(page)
  await command(page, 'Open Agents')
  const asked = () => fake.asked.filter((path) => path === '/v1/tasks/made-up').length
  await expect.poll(asked, { timeout: 45_000 }).toBe(1)
  // Two more looks, and it isn't asked for again.
  await page.waitForTimeout(12_000)
  expect(asked()).toBe(1)
  await expect(line(page)).toBeHidden()
  await expect(row(page, /^Elsewhere/)).toHaveCount(0)
})

test('a run that ended before Flab saw it shows as the task that the call named, read once', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, startCall('f1', 't9'), (fake) => {
    two(fake)
    fake.runs.push(run('r9', 'finished', { foreman: { root_task_id: 't9' }, ended_at: ago(5) }))
    fake.tasks.t9 = { task_id: 't9', status: 'completed', completed_at: ago(5) }
  })
  await command(page, 'Open Agents')
  await expect(line(page)).toHaveText(/1 agent elsewhere/, { timeout: 60_000 })
  await expect(row(page, /^Elsewhere: Task t9/)).toContainText('Done')
  await page.waitForTimeout(12_000)
  expect(fake.asked.filter((path) => path === '/v1/tasks/t9')).toHaveLength(1)
})

test('the map follows a connection by a command, without a conversation that started anything', async ({
  page,
  create,
}) => {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  const bench = await create()
  connect(bench, fake)
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await bench.open(page)
  await allow(page)
  await page.reload()
  await command(page, 'Agents on Forkline')
  // Those that ask are first.
  await expect(map(page).getByRole('treeitem').first()).toContainText('receipts')
  await expect(row(page, /new mailer/)).toBeVisible()
  await expect(map(page).locator('#as-of')).toHaveText(/^Forkline, as of \d\d:\d\d$/)

  fake.lost = true
  const asOf = map(page).locator('#as-of')
  await expect(asOf).toContainText(/No connection since \d\d:\d\d\. You see the last state\./, {
    timeout: 60_000,
  })
  await expect(asOf.locator('.technical')).toBeHidden()
  await asOf.getByRole('button', { name: 'Details' }).click()
  await expect(asOf.locator('.technical')).toBeVisible()
  await expect(row(page, /new mailer/)).toBeVisible()
})

test('a conversation that started nothing there asks Forkline nothing', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, [])
  await expect(talk(page).locator('main')).toContainText('Started it.')
  await command(page, 'Open Agents')
  await expect(row(page, /^Main agent/)).toBeVisible()
  await expect(line(page)).toBeHidden()
  await page.waitForTimeout(6_000)
  // Runs was on the screen first, with what starts by itself. That reads the routines, once.
  expect(fake.asked.filter((path) => path !== '/v1/routines')).toEqual([])
})

test('without a product, the agents of a connection show from the Tools page too', async ({
  page,
  create,
}) => {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  const bench = await create({ products: [] })
  bench.write('flab/README.md', 'Flab\n')
  bench.git('flab', 'init', '--quiet', '--initial-branch=main')
  bench.commit('flab')
  bench.settings({ flab_repository: bench.path('flab'), repositories: {} })
  connect(bench, fake)
  await bench.serve()
  await page.setViewportSize({ width: 1280, height: 900 })
  await bench.openToday(page)
  await allow(page)
  await page.getByRole('link', { name: 'Tools' }).click()
  await command(page, 'Agents on Forkline')
  await expect(row(page, /new mailer/)).toBeVisible()
  await page.waitForTimeout(2_000)
  await expect(slot(page, 'Agents')).toBeInViewport({ ratio: 0.9 })
})

test('a connection with nothing on it says so once', async ({ page, create }) => {
  const fake = new Forkline()
  stop = await fake.start()
  const bench = await create()
  connect(bench, fake)
  await bench.serve()
  await bench.open(page)
  await allow(page)
  await page.reload()
  await command(page, 'Agents on Forkline')
  await expect(
    map(page).getByText('Nothing is open there, and nothing ended lately.'),
  ).toBeVisible()
  await expect(map(page).getByText('No agents here yet.')).toHaveCount(0)
})

test('a tool of the person’s own learns how a lost connection is, and not why', async ({
  page,
  create,
}) => {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  const bench = await create()
  connect(bench, fake)
  bench.write(
    'flab/tools/reader/extension.yaml',
    'kind: tool\ntitle: Reader\nreads: [flab/connection]\n',
  )
  bench.write(
    'flab/tools/reader/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.watch(async (_, view) => {
  const list = await view.list('flab/connection')
  if (!list[0]) return
  document.body.textContent = JSON.stringify([...list, await view.read(list[0].ref)])
})
`,
  )
  await bench.serve()
  await bench.open(page)
  await allow(page)
  await command(page, 'Open Reader')
  const body = tool(page, 'Reader').locator('body')
  await expect(body).toContainText('Move to the new mailer', { timeout: 45_000 })
  fake.lost = true
  await expect(body).toContainText('"state":"failed"', { timeout: 60_000 })
  await expect(body).not.toContainText('problem')
  await expect(body).not.toContainText('todo')
  await expect(body).not.toContainText(fake.url)
  await command(page, 'Go to Tools')
  await expect(page.getByRole('region', { name: 'Your tools' })).toContainText(
    'See the titles and questions of your agents on Forkline',
  )
})

/** A tool that puts its view on the window, for the test to list with. */
const lists = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.watch(async (_, view) => {
  Object.assign(window, { view })
  document.body.textContent = 'ready'
})
`
interface Lists extends Window {
  view?: { list(kind: string, of: Ref): Promise<unknown[]> }
}

test('the agents that a conversation started need both rights', async ({ page, create }) => {
  const { bench } = await open(page, create, startCall('f1', 't1'))
  await expect(line(page)).toHaveText(/1 asks you on Forkline/)
  const { origin } = new URL(page.url())
  const { id } = (await askCore(bench, origin, 'conversations')).conversations[0].ref
  const state = async () => (await askCore(bench, origin, `conversations/${id}`)).state
  await expect.poll(state, { timeout: 30_000 }).toBe('ready')
  const tools = {
    Alone: 'reads: [flab/connection]',
    Both: 'reads: [flab/connection, flab/conversation]',
    Follows: 'reads: [flab/connection]\ninputs: { conversation: flab/conversation }',
  }
  for (const [title, yaml] of Object.entries(tools)) {
    const folder = `flab/tools/${title.toLowerCase()}`
    bench.write(`${folder}/extension.yaml`, `kind: tool\ntitle: ${title}\n${yaml}\n`)
    bench.write(`${folder}/main.ts`, lists)
  }
  /** The agents that the tool gets for a conversation, or why not. */
  const listed = async (title: string, id: string) => {
    // They have one place in Work, and only the one in front is seen.
    const tabs = page.getByRole('group', { name: 'Panels here', exact: true })
    await tabs.getByRole('button', { name: title, exact: true }).click()
    const frame = await frameOf(page, title)
    return frame.evaluate(async (id) => {
      const of = { connection: 'local', kind: 'flab/conversation', id }
      try {
        return JSON.stringify(await (window as Lists).view?.list('flab/connection', of))
      } catch (error) {
        return (error as Error).message
      }
    }, id)
  }
  const refused = 'Refused: “reads” in extension.yaml doesn’t have flab/conversation.'

  await reads(page)
  for (const title of Object.keys(tools)) {
    await command(page, `Open ${title}`)
    await expect(tool(page, title).locator('body')).toHaveText('ready')
  }
  for (const title of ['Both', 'Follows'])
    expect(await listed(title, id)).toContain('Make the receipts add up')
  const alone = [await listed('Alone', id), await listed('Alone', 'nothing-has-this-id')]

  const { sure } = await askCore(bench, origin, `conversations/${id}/delete`, {})
  await askCore(bench, origin, `conversations/${id}/delete`, { sure })
  await expect(askCore(bench, origin, `conversations/${id}`)).rejects.toThrow('404')
  alone.push(await listed('Alone', id))
  // The same words, whether it is there or not.
  expect(alone).toEqual([refused, refused, refused])
})

test('the session and the task of an agent elsewhere need both rights', async ({
  page,
  create,
}) => {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  fake.runs.push(run('r3', 'working', { title: 'Sort it', client_session_id: 'session-of-r3' }))
  const bench = await create()
  connect(bench, fake)
  const tools = { Alone: '[flab/connection]', Both: '[flab/connection, flab/conversation]' }
  for (const [title, reads] of Object.entries(tools)) {
    const folder = `flab/tools/${title.toLowerCase()}`
    bench.write(`${folder}/extension.yaml`, `kind: tool\ntitle: ${title}\nreads: ${reads}\n`)
    bench.write(`${folder}/main.ts`, lists)
  }
  await bench.serve()
  await bench.open(page)
  await allow(page)
  await command(page, 'Agents on Forkline')
  await expect(row(page, /Sort it/)).toBeVisible()

  type Row = Record<string, unknown>
  for (const title of Object.keys(tools)) {
    await command(page, `Open ${title}`)
    await expect(tool(page, title).locator('body')).toHaveText('ready')
  }
  const agents = async (title: string) => {
    const frame = await frameOf(page, title)
    const [connection] = (await frame.evaluate(() => {
      const of = { connection: 'local', kind: 'flab/within', id: '300' }
      return (window as Lists).view?.list('flab/connection', of)
    })) as { agents: Row[] }[]
    return connection?.agents ?? []
  }
  const ofIt = (all: Row[]) => all.find(({ id }) => id === 'r3') ?? {}
  const names = (all: Row[]) => [...new Set(all.flatMap((one) => Object.keys(one)))].sort()
  // A look can end between the two.
  await expect(async () => {
    const alone = await agents('Alone')
    const both = await agents('Both')
    expect(ofIt(alone)).toMatchObject({ title: 'Sort it' })
    expect(ofIt(both)).toMatchObject({ title: 'Sort it', session: 'session-of-r3' })
    // The run that asks was started with this task.
    expect(both.map(({ task }) => task)).toContain('t1')
    expect(names(both)).toEqual([...names(alone), 'session', 'task'].sort())
    for (const name of ['why', 'unread', 'url', 'reports']) expect(names(both)).not.toContain(name)
  }).toPass({ timeout: 30_000 })
})

test('a connection that wants to be left alone says so, on the map of the conversation too', async ({
  page,
  create,
}) => {
  const { fake } = await open(page, create, startCall('f1', 't1'))
  await reads(page)
  await line(page).click()
  await expect(row(page, /^Elsewhere: Make the receipts add up/)).toBeVisible()
  const asOf = map(page).locator('#as-of')
  await expect(asOf).toBeEmpty()
  fake.tooMany = true
  // Shortly before midnight, that is on the next day.
  await expect(asOf).toHaveText(
    /^Forkline asked Flab to wait until (\d+ \w+, )?\d\d:\d\d\. You see the state of \d\d:\d\d\.$/,
    { timeout: 45_000 },
  )
  await expect(line(page)).toHaveText(/Forkline as of \d\d:\d\d/)
  await map(page).getByRole('button', { name: 'Forkline', exact: true }).click()
  await expect(asOf).toHaveText(/^Forkline asked Flab to wait until/)
})

/** A tool that tries to have conversations of the connection, and says what it got. */
const prying = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const ref = (id: string) => ({ connection: 'fl', kind: 'flab/conversation', id }) as const
let asked = false
flab.watch(async (_, view) => {
  if (asked) return
  asked = true
  const said: string[] = []
  const tried = async (name: string, read: () => Promise<unknown>) => {
    try {
      said.push(name + ' got ' + JSON.stringify(await read()))
    } catch (error) {
      said.push(name + ' refused ' + (error as Error).message)
    }
  }
  if (document.title === 'Reader') await view.list('flab/connection').catch(() => {})
  await tried('listed', () => view.read(ref('r1')))
  await tried('entries', () => view.entries(ref('r1')))
  await tried('invented', () => view.read(ref('made-up')))
  await tried('its agent', () => view.entries(ref('r1'), { agent: 'made-up' }))
  await tried('followed', () => view.follow(ref('r1'), { after: '', agent: 'made-up' }, () => {}))
  document.body.textContent = said.join('\\n') + '\\nEND'
})
`

async function pry(page: Page, create: typeof Options.create, reads: string) {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  const bench = await create()
  connect(bench, fake)
  bench.write('flab/tools/reader/extension.yaml', `kind: tool\ntitle: Reader\nreads: [${reads}]\n`)
  bench.write('flab/tools/reader/main.ts', prying)
  await bench.serve()
  await bench.open(page)
  await allow(page)
  // Somebody looks at the connection, so its agents are listed.
  await page.reload()
  await command(page, 'Agents on Forkline')
  await expect(row(page, /new mailer/)).toBeVisible()
  fake.asked.length = 0
  await command(page, 'Open Reader')
  const body = tool(page, 'Reader').locator('body')
  await expect(body).toContainText('END', { timeout: 60_000 })
  return { fake, body }
}

test('a tool that only reads conversations gets none of a connection', async ({ page, create }) => {
  const { body } = await pry(page, create, 'flab/conversation')
  for (const name of ['listed', 'entries', 'invented', 'its agent', 'followed'])
    await expect(body).toContainText(`${name} refused`)
  await expect(body).not.toContainText('receipts')
})

test('a tool that reads both gets what is listed, without the address, and has nothing asked', async ({
  page,
  create,
}) => {
  const { fake, body } = await pry(page, create, 'flab/connection, flab/conversation')
  await expect(body).toContainText('listed got')
  await expect(body).toContainText('receipts')
  await expect(body).toContainText('entries got')
  await expect(body).toContainText('invented refused No look at this connection has listed it.')
  for (const name of ['its agent', 'followed'])
    await expect(body).toContainText(
      `${name} refused No look at this connection has listed this agent.`,
    )
  await expect(body).not.toContainText('127.0.0.1')
  await expect(body).not.toContainText('"presses"')
  expect(fake.asked.filter((path) => path.includes('made-up'))).toEqual([])
})

test('Claude Code’s start call hangs its task below the agent too', async ({ page, create }) => {
  const fake = new Forkline()
  stop = await fake.start()
  two(fake)
  const bench = await create({ talk: [] })
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = scripted('examples/fake-claude')
  const answer = [{ type: 'text', text: JSON.stringify({ task_id: 't1' }) }]
  const turn = [
    { tool: { id: 'f1', name: 'mcp__forkline__start_task', input: { prompt: 'Fix' } } },
    { done: { tool_use_id: 'f1', content: answer } },
    { say: 'Started it.' },
  ]
  bench.write('claude/script.json', JSON.stringify({ turns: [turn] }))
  connect(bench, fake)
  await bench.serve()
  await page.setViewportSize({ width: 1440, height: 900 })
  await bench.open(page)
  await allow(page)
  await command(page, 'New conversation')
  await openTalk(page, bench)
  await chooseEngine(page, 'Claude Code')
  await write(page, 'Fix the totals on Forkline')
  await expect(line(page)).toHaveText(/1 asks you on Forkline/)
  await reads(page)
  await line(page).click()
  await expect(row(page, /^Elsewhere: Make the receipts add up/)).toBeVisible()
})

const scripted = (name: string) =>
  join(process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target'), 'debug', name)
