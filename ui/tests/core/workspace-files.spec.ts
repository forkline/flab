/** Workspaces that are files. How a file is read is tested in the core. */
import { execFileSync } from 'node:child_process'
import {
  closeSync,
  constants,
  existsSync,
  openSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  unlinkSync,
} from 'node:fs'
import type { Page } from '@playwright/test'
import { command, selectRun, slot, title, tool } from '../flab.ts'
import { fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { approve, write as writes } from './bench.ts'
import { fakeKubectl, pod, pods, setPods, total, writePanel } from './panels.ts'

const products = ['shop', 'billing']

const list = '- { id: list, tool: flab/run-list }'
const run = '- { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }'

/** Each column is given as its entries. */
const file = (heading: string, ...columns: (string | string[])[]) =>
  `title: ${heading}\nlayout:\n  columns:\n` +
  columns
    .map(
      (entries) =>
        `    - panels:\n${[entries]
          .flat()
          .map((one) => `        ${one}\n`)
          .join('')}`,
    )
    .join('')

const write = (bench: Bench, name: string, text: string) =>
  bench.write(`flab/workspaces/${name}.yaml`, text)

async function open(page: Page, bench: Bench, name: string) {
  const { url } = await bench.serve()
  await bench.openToday(page)
  await page.goto(new URL(`/#${name}`, url).href)
}

const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const nav = (page: Page) => page.getByRole('navigation', { name: 'Workspaces' })
const edges = async (page: Page, name: string) => {
  const box = await slot(page, name).boundingBox()
  if (!box) throw new Error(`${name} isn't shown`)
  return { left: box.x, top: box.y, right: box.x + box.width, bottom: box.y + box.height }
}

/** Leaves something in a frame, which is gone if the frame loads again. */
const mark = (page: Page, name: string) =>
  tool(page, name)
    .locator('body')
    .evaluate((body) => {
      body.dataset.mark = 'still here'
    })
const marked = (page: Page, name: string) =>
  expect(tool(page, name).locator('body')).toHaveAttribute('data-mark', 'still here')

test('ten lines are tools side by side that follow each other, and the file changes them in place', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(bench, 'requests', file('Requests', list, run))
  await open(page, bench, 'requests')
  await expect(heading(page)).toHaveText('Requests')
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([
    /Today/,
    /Work/,
    /Runs/,
    /Factories/,
    /R\s*Requests/,
    /Tools/,
  ])
  await bench.start()
  await selectRun(page, /Answer right/)
  await expect(title(page)).toHaveText('Answer right')
  const before = [await edges(page, 'Runs'), await edges(page, 'Run')]
  expect(before[0]?.right).toBeLessThanOrEqual(before[1]?.left ?? 0)
  await mark(page, 'Runs')
  await mark(page, 'Run')

  // Other places, another order, a third panel: what stays isn't loaded again.
  writePanel(bench, 'total', total)
  write(bench, 'requests', file('Requests', [run, '- { id: sum, tool: local/total }'], list))
  await expect(tool(page, 'Cost this week').locator('body')).toBeVisible()
  await expect
    .poll(async () => (await edges(page, 'Run')).left < (await edges(page, 'Runs')).left)
    .toBe(true)
  const [upper, lower] = [await edges(page, 'Run'), await edges(page, 'Cost this week')]
  expect(upper.bottom).toBeLessThanOrEqual(lower.top)
  expect(upper.left).toBeCloseTo(lower.left, 0)
  await marked(page, 'Runs')
  await marked(page, 'Run')
  await expect(title(page)).toHaveText('Answer right')

  // `Tab` goes in the order that one sees, which isn't the one in the page.
  await slot(page, 'Run').getByRole('button', { name: 'Close Run' }).focus()
  const reached: string[] = []
  for (let presses = 0; presses < 40 && !reached.includes('Runs'); presses++) {
    await page.keyboard.press('Tab')
    const at = await page.evaluate(
      () => document.activeElement?.closest('section')?.getAttribute('aria-label') ?? '',
    )
    if (at && reached.at(-1) !== at) reached.push(at)
  }
  expect(reached.indexOf('Cost this week')).toBeLessThan(reached.indexOf('Runs'))

  // What the person closed stays closed, until the file says something else.
  await slot(page, 'Cost this week').getByRole('button', { name: 'Close Cost this week' }).click()
  writePanel(bench, 'total', total.replace('since: 1w', 'since: 2w'))
  await expect(slot(page, 'Cost this week')).toHaveCount(0)
  write(
    bench,
    'requests',
    file('Requests', [run, '- { id: sum, tool: local/total }'], list).replace('Requests', 'Wishes'),
  )
  await expect(heading(page)).toHaveText('Wishes')
  await expect(slot(page, 'Cost this week')).toBeVisible()
  await marked(page, 'Run')
})

test('widths and heights of the file are shares of the room', async ({ page, create }) => {
  const bench = await create()
  write(
    bench,
    'shares',
    `title: Shares
layout:
  columns:
    - width: 3
      panels:
        - { id: a, tool: flab/run-list, title: Large, height: 3 }
        - { id: b, tool: flab/run-list, title: Small }
    - panels:
        - { id: c, tool: flab/run-list, title: Beside }
`,
  )
  await open(page, bench, 'shares')
  const size = async (name: string) => {
    const { left, right, top, bottom } = await edges(page, name)
    return { width: right - left, height: bottom - top }
  }
  await expect(slot(page, 'Beside')).toBeVisible()
  const [large, small, beside] = [await size('Large'), await size('Small'), await size('Beside')]
  expect(large.width / beside.width).toBeCloseTo(3, 0)
  expect(large.height / small.height).toBeCloseTo(3, 0)
  expect(beside.height).toBeGreaterThan(large.height + small.height)
})

test('what you open there gets a column of its own, and the file doesn’t take it away', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(bench, 'requests', file('Requests', list, run))
  await open(page, bench, 'requests')
  await expect(slot(page, 'Run')).toBeVisible()
  await command(page, 'Open Work items')
  const opened = slot(page, 'Work items')
  await expect
    .poll(async () => (await edges(page, 'Work items')).left)
    .toBeGreaterThan((await edges(page, 'Run')).right)
  await mark(page, 'Work items')
  write(bench, 'requests', file('Requests', list))
  await expect(slot(page, 'Run')).toHaveCount(0)
  await expect(opened).toBeVisible()
  await marked(page, 'Work items')
})

test('a mistake costs only what it is about', async ({ page, create }) => {
  const bench = await create()
  write(
    bench,
    'requests',
    file('Requests', list, ['- { id: gone, tool: local/nothing }', '- { id: later }']),
  )
  await open(page, bench, 'requests')
  await bench.start()
  await selectRun(page, /Answer right/)
  await expect(slot(page, 'nothing')).toContainText('There is no tool local/nothing.')
  await expect(slot(page, 'later')).toContainText("isn't written as Flab reads it")
  await mark(page, 'Runs')

  // Not YAML: the last one that worked, and a line with the mistake.
  write(bench, 'requests', 'title: [')
  await expect(
    page.getByRole('status').filter({ hasText: 'workspaces/requests.yaml' }),
  ).toContainText("isn't valid YAML")
  await expect(heading(page)).toHaveText('Requests')
  await expect(slot(page, 'nothing')).toBeVisible()
  await marked(page, 'Runs')
  // Also for a page that comes now.
  await page.reload()
  await expect(slot(page, 'Runs')).toBeVisible()

  write(bench, 'requests', file('Requests', list, run).replace('title:', 'titel:'))
  await expect(page.getByText('Did you mean `title`?')).toBeVisible()
  await expect(slot(page, 'Run')).toBeVisible()

  // A new file with mistakes is in the navigation with them.
  write(bench, 'broken', 'layout: 1')
  await nav(page).getByRole('link', { name: 'broken' }).click()
  await expect(page.getByText('workspaces/broken.yaml:1').first()).toBeVisible()
})

test('a name of Flab’s own, a link out of the folder, and strange titles', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(bench, 'tools', file('Also mine', list))
  write(bench, 'one', file('"Pay\\u202Eflab"', list))
  write(bench, 'two', file('Work', list))
  bench.write('outside.yaml', file('token', list))
  symlinkSync(bench.path('outside.yaml'), bench.path('flab/workspaces/link.yaml'))
  await open(page, bench, 'today')
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([
    /Today/,
    /Work\s*$/,
    /Runs/,
    /Factories/,
    /link/,
    /Pay⟨202E⟩flab/,
    /Work \(two\)/,
    /Tools/,
  ])
  const said = page.getByRole('status').filter({ hasText: 'workspaces/' })
  await expect(heading(page)).toHaveText('Today')
  await nav(page).getByRole('link', { name: 'link' }).click()
  await expect(said).toContainText('This is a link')
  await expect(page.getByRole('main')).not.toContainText('token')
  await nav(page).getByRole('link', { name: 'Tools' }).click()
  await expect(said).toContainText('`tools` is the name')
})

test('a file that disappears while you look at it stays as it was, and comes back', async ({
  page,
  create,
}) => {
  const bench = await create()
  const text = file('Requests', list)
  write(bench, 'requests', text)
  await open(page, bench, 'requests')
  await expect(tool(page, 'Runs').locator('body')).toBeVisible()
  await mark(page, 'Runs')
  rmSync(bench.path('flab/workspaces/requests.yaml'))
  await expect(page.getByText('is gone. You see it as it was.')).toBeVisible()
  await marked(page, 'Runs')
  write(bench, 'requests', text)
  await expect(page.getByText('is gone.')).toHaveCount(0)
  await marked(page, 'Runs')
  // After a reload, one that is gone is gone, and its address leads to Today.
  rmSync(bench.path('flab/workspaces/requests.yaml'))
  await expect(page.getByText('is gone.')).toBeVisible()
  await page.reload()
  await expect(heading(page)).toHaveText('Today')
})

test('an input says why it shows nothing', async ({ page, create }) => {
  const bench = await create()
  const viewer = (id: string, follow: string) =>
    `- { id: ${id}, tool: flab/run-viewer, title: ${id}, inputs: { run: { follow: ${follow} } } }`
  write(
    bench,
    'x',
    file(
      'X',
      list,
      [viewer('ring', 'round.run'), viewer('round', 'ring.run')],
      viewer('lost', 'list.work'),
    ),
  )
  await open(page, bench, 'x')
  await expect(slot(page, 'ring')).toContainText('goes round in a circle')
  await expect(slot(page, 'round')).toContainText('goes round in a circle')
  await expect(slot(page, 'lost')).toContainText('`list` selects no flab/run with that name.')
})

const asked = (bench: Bench) => readFileSync(bench.path('home/asked'), 'utf8')

test('a tool with commands waits until you open it, and again when the file gives it other values', async ({
  page,
  create,
}) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench, pod('web-1', 'Running'))
  bench.write('home/asked', '')
  writePanel(bench, 'pods', pods)
  const pinned = (product: string) =>
    file('Pods', `- { id: pods, tool: local/pods, inputs: { product: { pin: ${product} } } }`)
  write(bench, 'cluster', pinned('shop'))
  await open(page, bench, 'cluster')
  const place = slot(page, 'Pods')
  const openIt = place.getByRole('button', { name: 'Open it' })
  await expect(place).toContainText('kubectl get pods --namespace={product} -o json')
  await expect(place).toContainText('always shop')
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(0)
  // With the keyboard, like everything.
  await openIt.focus()
  await page.keyboard.press('Enter')
  await place.getByRole('button', { name: 'Look at it' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
  await expect(tool(page, 'Pods').getByText('web-1')).toBeVisible()
  expect(asked(bench)).toContain('--namespace=shop')

  // It's remembered on this computer.
  await page.reload()
  await expect(tool(page, 'Pods').getByText('web-1')).toBeVisible()

  // The command is allowed for every value, so the file alone mustn't choose one.
  write(bench, 'cluster', pinned('billing'))
  await expect(openIt).toBeVisible()
  await expect(place).toContainText('always billing')
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(0)
  await page.reload()
  await expect(openIt).toBeVisible()
  expect(asked(bench)).not.toContain('billing')
  await openIt.click()
  await expect.poll(() => asked(bench)).toContain('--namespace=billing')
})

test('nor can another panel that it follows change under it', async ({ page, create }) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench)
  writePanel(bench, 'pods', pods)
  const choose = (name: string) =>
    `title: ${name}\nselects: { product: flab/product }\nquery: { from: flab/product }\nshow: list\n`
  writePanel(bench, 'choose', choose('Choose'))
  writePanel(bench, 'other', choose('Other'))
  const both = (from: string) =>
    file(
      'Pods',
      `- { id: from, tool: local/${from} }`,
      '- { id: pods, tool: local/pods, inputs: { product: { follow: from.product } } }',
    )
  write(bench, 'cluster', both('choose'))
  await open(page, bench, 'cluster')
  const openIt = slot(page, 'Pods').getByRole('button', { name: 'Open it' })
  await openIt.click()
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(1)
  write(bench, 'cluster', both('other'))
  await expect(openIt).toBeVisible()
  await expect(page.locator('iframe[title="Pods"]')).toHaveCount(0)
})

test('only Flab’s page can open one', async ({ create }) => {
  const bench = await create({ products })
  writePanel(bench, 'pods', pods)
  write(bench, 'cluster', file('Pods', '- { id: pods, tool: local/pods }'))
  const { url } = await bench.serve()
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' }
  const address = url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
  const listed = async () =>
    (await (await fetch(`${address}/api/workspaces`, { headers })).json()) as {
      workspaces: { columns: { panels: { key: string; opened: boolean }[] }[] }[]
    }
  const key = (await listed()).workspaces[0]?.columns[0]?.panels[0]?.key
  const answer = await fetch(`${address}/api/workspaces/cluster/open`, {
    method: 'POST',
    headers,
    body: JSON.stringify({ key }),
  })
  expect(answer.status).toBe(403)
  expect((await listed()).workspaces[0]?.columns[0]?.panels[0]?.opened).toBe(false)
})

test('a phone shows one panel at a time, in the order of the file', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  const bench = await create()
  write(bench, 'requests', file('Requests', list, run))
  await open(page, bench, 'requests')
  // Not "Arrange", which is at the end of their row.
  const tabs = page.getByRole('group', { name: 'Panels' }).locator('button[aria-pressed]')
  await expect(tabs).toHaveText(['Runs', 'Run'])
  write(bench, 'requests', file('Requests', run, list))
  await expect(tabs).toHaveText(['Run', 'Runs'])
  await expect(nav(page).getByRole('list').getByRole('link')).toHaveText([/Today/, /Work/, /Runs/])
  await command(page, 'Go to Today')
  await command(page, 'Go to Requests')
  await expect(heading(page)).toHaveText('Requests')
  expect(await lowControls(page)).toEqual([])
  expect(await sticksOut(page)).toEqual(fits)
})

/** A tool that runs a command with the run that it's given. */
const look = `kind: tool
title: Show
inputs: { run: flab/run }
commands:
  look: kubectl get pods {run}
query: { from: look, sort: metadata.name }
show: { list: { title: metadata.name, id: metadata.name } }
`

/** The run list of one product, and so with its runs selected. */
const runsOf = (id: string, product: string) =>
  `- { id: ${id}, tool: flab/run-list, title: ${id}, inputs: { product: { pin: ${product} } } }`
const followsA = '- { id: t, tool: local/show, inputs: { run: { follow: a.run } } }'

/** Two runs that wait, one for each product, and the tool above. */
async function twoRuns(create: typeof Bench.create) {
  const bench = await create({
    products,
    builder: [[writes('right')]],
    reviewer: approve(2),
  })
  fakeKubectl(bench)
  setPods(bench)
  bench.write('home/asked', '')
  writePanel(bench, 'show', look)
  const shop = await bench.start('Answer right', 'shop')
  const billing = await bench.start('Answer right', 'billing')
  return { bench, shop, billing }
}

const openIt = (page: Page) => slot(page, 'Show').getByRole('button', { name: 'Open it' })

async function allow(page: Page) {
  await slot(page, 'Show').getByRole('button', { name: 'Look at it' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
}

test('another order of the panels asks again, also where the file names no input', async ({
  page,
  create,
}) => {
  const { bench, shop, billing } = await twoRuns(create)
  const t = '- { id: t, tool: local/show }'
  write(bench, 'x', file('X', [runsOf('a', 'shop'), runsOf('b', 'billing'), t]))
  await open(page, bench, 'x')
  await openIt(page).click()
  await allow(page)
  await expect.poll(() => asked(bench)).toContain(shop)
  write(bench, 'x', file('X', [runsOf('b', 'billing'), runsOf('a', 'shop'), t]))
  await expect(openIt(page)).toBeVisible()
  await page.reload()
  await expect(openIt(page)).toBeVisible()
  expect(asked(bench)).not.toContain(billing)
  // Back to what was opened before, which counts again.
  write(bench, 'x', file('X', [runsOf('a', 'shop'), runsOf('b', 'billing'), t]))
  await expect(openIt(page)).toHaveCount(0)
})

test('what you opened there yourself waits again when the file connects something else', async ({
  page,
  create,
}) => {
  const { bench, shop, billing } = await twoRuns(create)
  write(bench, 'x', file('X', runsOf('a', 'shop')))
  await open(page, bench, 'x')
  await expect(slot(page, 'a')).toBeVisible()
  await command(page, 'Open Show')
  await allow(page)
  await expect.poll(() => asked(bench)).toContain(shop)
  // A title isn't what is connected.
  write(bench, 'x', file('Y', runsOf('a', 'shop')))
  await expect(heading(page)).toHaveText('Y')
  await expect(openIt(page)).toHaveCount(0)
  write(bench, 'x', file('Y', runsOf('a', 'billing')))
  await expect(openIt(page)).toBeVisible()
  await expect(slot(page, 'Show')).toContainText('since you opened it')
  await expect(page.locator('iframe[title="Show"]')).toHaveCount(0)
  expect(asked(bench)).not.toContain(billing)
  await openIt(page).click()
  await expect(page.locator('iframe[title="Show"]')).toHaveCount(1)
})

test('what the file connected to a panel that you close is given to no other', async ({
  page,
  create,
}) => {
  const { bench, billing } = await twoRuns(create)
  // Nothing is selected in it, so its follower has nothing to keep.
  write(bench, 'x', file('X', [runsOf('a', 'empty'), followsA, runsOf('b', 'billing')]))
  await open(page, bench, 'x')
  await openIt(page).click()
  const why = slot(page, 'Show').getByText('`run` follows `a`, which you closed.')
  await slot(page, 'a').getByRole('button', { name: 'Close a' }).click()
  await expect(why).toBeVisible()
  // Nor later, when something about the tools changes.
  writePanel(bench, 'total', total)
  await command(page, 'Open Cost this week')
  await expect(slot(page, 'Cost this week')).toBeVisible()
  await expect(why).toBeVisible()
  expect(await slot(page, 'Show').getByRole('button', { name: 'Look at it' }).count()).toBe(0)
  expect(asked(bench)).not.toContain(billing)
})

test('a waiting place says the whole way to what its tool gets', async ({ page, create }) => {
  const { bench } = await twoRuns(create)
  const passes = `kind: tool
title: Passes
inputs: { run: flab/run }
selects: { run: flab/run }
`
  // A tool with code, which may pass on what it's given.
  writePanel(bench, 'passes', passes)
  bench.write('flab/tools/passes/main.ts', 'export {}\n')
  const step = (id: string, on: string) =>
    `- { id: ${id}, tool: local/passes, title: Harmless ${id}, inputs: { run: { follow: ${on}.run } } }`
  write(bench, 'x', file('X', [runsOf('a', 'billing'), followsA]))
  write(
    bench,
    'far',
    file('Far', [runsOf('z', 'billing'), step('c', 'z'), step('b', 'c'), step('a', 'b'), followsA]),
  )
  await open(page, bench, 'x')
  await expect(slot(page, 'Show')).toContainText(
    'what is selected in “a” (flab/run-list), which always shows billing',
  )
  await command(page, 'Go to Far')
  const far = page.getByRole('region', { name: 'Show', exact: true }).locator('visible=true')
  await expect(far).toContainText(
    'what is selected in “Harmless a” (local/passes), which follows what is selected in “Harmless b” (local/passes)',
  )
  await expect(far).toContainText(
    '“Harmless c” (local/passes), which follows what is selected in “z” (flab/run-list)',
  )
  await expect(far).toContainText('(and 1 more, further up)')
})

test('the same mistake twice on one line', async ({ page, create }) => {
  const bench = await create()
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  write(
    bench,
    'twin',
    'title: Twin\nlayout: { columns: [ { panels: [ { id: a, tool: x }, { id: b, tool: x } ] } ] }\n',
  )
  await open(page, bench, 'twin')
  await expect(heading(page)).toHaveText('Twin')
  await expect(page.getByText("`x` can't be the name of a tool.")).toHaveCount(2)
  await nav(page).getByRole('link', { name: 'Today' }).click()
  await expect(heading(page)).toHaveText('Today')
  expect(errors).toEqual([])
})

test('names that every object has, and an address that names nothing', async ({ page, create }) => {
  const bench = await create()
  write(bench, 'constructor', file('One', list))
  write(bench, 'toString', file('Two', list))
  await open(page, bench, 'nope')
  await expect(page.getByText('There is no workspace “nope”.')).toBeVisible()
  await expect(page).toHaveURL(/#today$/)
  await expect(nav(page).getByRole('link', { name: 'One' })).toHaveText(/^O\s*One\s*$/)
  await expect(nav(page).getByRole('link', { name: 'Two' })).toHaveText(/^T\s*Two\s*$/)
  for (const name of ['One', 'Two']) {
    await nav(page).getByRole('link', { name }).click()
    await expect(heading(page)).toHaveText(name)
  }
  await command(page, 'Open Work items')
  await expect(slot(page, 'Work items')).toBeVisible()
})

test('what is kept of workspaces that are gone doesn’t pile up', async ({ create }) => {
  const bench = await create()
  for (let at = 0; at < 130; at++) write(bench, `w${at}`, file('W', list))
  const { url } = await bench.serve()
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const address = url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
  const read = () =>
    fetch(`${address}/api/workspaces`, { headers: { Authorization: `Bearer ${token}` } })
  const kept = () => readdirSync(`${bench.data}/workspaces`).length
  await read()
  expect(kept()).toBe(130)
  for (let at = 0; at < 130; at++) rmSync(bench.path(`flab/workspaces/w${at}.yaml`))
  await read()
  expect(kept()).toBe(100)
})

test('one that is being read while files go doesn’t bring back what is kept of them', async ({
  create,
}) => {
  const bench = await create()
  for (let at = 0; at < 130; at++) write(bench, `w${at}`, file('W', list))
  const { url } = await bench.serve()
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const address = url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
  const read = () =>
    fetch(`${address}/api/workspaces`, { headers: { Authorization: `Bearer ${token}` } })
  const kept = () =>
    readdirSync(`${bench.data}/workspaces`).filter((name) => name.endsWith('.json')).length
  // The order of the workspaces is read after the files are, and before anything of them is kept.
  // As a pipe that nothing is written to yet, it holds a reader there.
  const order = `${bench.data}/workspace-order.json`
  execFileSync('mkfifo', [order])
  const first = read()
  let pipe = 0
  await expect
    .poll(() => {
      try {
        // It opens only while somebody reads.
        pipe = openSync(order, constants.O_WRONLY | constants.O_NONBLOCK)
        return true
      } catch {
        return false
      }
    })
    .toBe(true)
  unlinkSync(order)
  for (let at = 0; at < 130; at++) rmSync(bench.path(`flab/workspaces/w${at}.yaml`))
  const second = read()
  // It waits for the first one, or is done before that one goes on.
  await Promise.race([second, new Promise((resolve) => setTimeout(resolve, 2_000))])
  closeSync(pipe)
  await Promise.all([first, second])
  expect(kept()).toBeLessThanOrEqual(100)
})

/** A panel without code, as a tool's folder and a file of a workspace hold it. */
const waiting = `title: Waiting runs
inputs: { product: { kind: flab/product, follow: workspace.product } }
selects: { run: flab/run }
query: { from: flab/run, where: { product: '{product}' } }
show: list`

const indented = (text: string, by: number) =>
  text.trimEnd().replaceAll('\n', `\n${' '.repeat(by)}`)

const own = (id: string, part: string) => `- id: ${id}\n          ${indented(part, 10)}`

const viewer = '- { id: after, tool: flab/run-viewer, inputs: { run: { follow: waiting.run } } }'

const frameOf = (page: Page, title: string) => slot(page, title).locator(`iframe[title="${title}"]`)

test('a panel without code in the file, followed like a tool', async ({ page, create }) => {
  const bench = await create({ products, builder: [[writes('right')]], reviewer: approve(1) })
  await bench.start('Answer right', 'shop')
  write(bench, 'x', file('X', [own('waiting', waiting), viewer]))
  await open(page, bench, 'x')
  const list = frameOf(page, 'Waiting runs').contentFrame()
  await list.getByText('Answer right').click()
  await expect(frameOf(page, 'Run').contentFrame().locator('body')).toContainText('Answer right')
  // A change builds it again, and moving it in the file doesn't.
  const before = await frameOf(page, 'Waiting runs').getAttribute('src')
  const version = (src: string | null) => src?.split('/').at(-2)
  write(bench, 'x', file('X', [viewer], [own('waiting', waiting)]))
  await page.reload()
  await expect(frameOf(page, 'Waiting runs')).toBeVisible()
  expect(version(await frameOf(page, 'Waiting runs').getAttribute('src'))).toBe(version(before))
  write(bench, 'x', file('X', [own('waiting', waiting.replace('Waiting runs', 'All runs'))]))
  await expect(frameOf(page, 'All runs').contentFrame().getByText('Answer right')).toBeVisible()
  // It is in the file, and in no list of tools.
  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Find a command' }).fill('Open All runs')
  await expect(page.getByRole('option', { name: /All runs/ })).toHaveCount(0)
})

test('the same panel in tools/ and in a workspace gives the same page', async ({ create }) => {
  const bench = await create()
  const asTool = waiting.replace(/\{ kind: flab\/product[^}]*\}/, 'flab/product')
  writePanel(bench, 'waiting', `kind: tool\n${asTool}\n`)
  write(bench, 'x', file('X', own('waiting', waiting)))
  const { url } = await bench.serve()
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const address = url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
  const read = async (path: string) => {
    const headers = { Authorization: `Bearer ${token}` }
    return (await fetch(`${address}/api/${path}`, { headers })).json()
  }
  const pageOf = (name: string) => {
    const folder = `${bench.data}/tools/${name}`
    const [version] = existsSync(folder)
      ? readdirSync(folder).filter((one) => one.length === 16)
      : []
    return version && readFileSync(`${folder}/${version}/files/main.js`, 'utf8')
  }
  await expect
    .poll(async () => {
      await read('workspaces')
      await read('tools')
      return Boolean(pageOf('waiting') && pageOf('x.waiting'))
    })
    .toBe(true)
  expect(pageOf('x.waiting')).toBe(pageOf('waiting'))
})

test('20 panels without code at once', async ({ page, create }) => {
  const bench = await create()
  const panels = Array.from({ length: 20 }, (_, at) =>
    own(`p${at}`, waiting.replace('Waiting runs', `Runs ${at}`)),
  )
  write(bench, 'x', file('X', panels.slice(0, 10), panels.slice(10)))
  const started = Date.now()
  await open(page, bench, 'x')
  await expect(page.locator('iframe[title^="Runs "]')).toHaveCount(20, { timeout: 30_000 })
  console.log(`20 panels without code were there after ${Date.now() - started} ms`)
})

// Decision 0089 wants a board of tickets, in columns by lines of its own. Flab has neither yet, so
// runs stand for them, in columns by their state.
test('a board in the file, and beside it the map of agents that follows it', async ({
  page,
  create,
}) => {
  const bench = await create({ products, builder: [[writes('right')]], reviewer: approve(1) })
  await bench.start('Answer right', 'shop')
  const board = `title: Requests
selects: { run: flab/run }
query: { from: flab/run }
show:
  board: { columns: state }`
  const map = '- { id: map, tool: flab/agents, inputs: { run: { follow: requests.run } } }'
  write(bench, 'x', file('X', own('requests', board), map))
  await open(page, bench, 'x')
  await frameOf(page, 'Requests').contentFrame().getByText('Answer right').click()
  await expect(frameOf(page, 'Agents').contentFrame().locator('body')).toContainText('Answer right')
})

test('no two panels of the page have the same id, whichever workspace they are in', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(bench, 'one', file('One', list, run))
  write(bench, 'two', file('Two', list, run))
  await open(page, bench, 'one')
  await expect(slot(page, 'Run')).toBeVisible()
  await nav(page).getByRole('link', { name: 'Two' }).click()
  await expect(heading(page)).toHaveText('Two')
  const ids = await page
    .locator('section[id^="slot-"]')
    .evaluateAll((all) => all.map(({ id }) => id))
  // Those of Today and of both files.
  expect(ids.length).toBeGreaterThan(4)
  expect(new Set(ids).size).toBe(ids.length)
})

test('tabs and columns within a column, and a tab comes to the front without a frame loading again', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(
    bench,
    'x',
    `title: X
layout:
  columns:
    - panels:
        - { id: list, tool: flab/run-list }
    - panels:
        - tabs:
            - { id: items, tool: flab/work-list }
            - { id: run, tool: flab/run-viewer, inputs: { run: { follow: list.run } } }
            - { id: gone, tool: local/nothing }
        - columns:
            - panels: [{ id: left, tool: flab/factory-list }]
            - panels: [{ id: right, tool: flab/notes }]
`,
  )
  await open(page, bench, 'x')
  await bench.start()
  const tabs = page.getByRole('group', { name: 'Panels here' }).getByRole('button')
  await expect(tabs).toHaveText([/Work items/, /Run/, /nothing.*has a mistake/])
  await expect(slot(page, 'Work items')).toBeVisible()
  await expect(slot(page, 'Run')).toBeHidden()
  const [left, right] = [await edges(page, 'Factories'), await edges(page, 'Product notes')]
  expect(left.right).toBeLessThanOrEqual(right.left)
  expect(left.top).toBeGreaterThanOrEqual((await edges(page, 'Work items')).bottom)
  await mark(page, 'Work items')
  // What the person selects comes to the front.
  await selectRun(page, /Answer right/)
  await expect(slot(page, 'Run')).toBeVisible()
  await expect(slot(page, 'Work items')).toBeHidden()
  await mark(page, 'Run')
  await tabs.first().click()
  await expect(slot(page, 'Work items')).toBeVisible()
  await marked(page, 'Work items')
  await tabs.nth(1).click()
  await marked(page, 'Run')
})

test('a page that flows fills each column on its own', async ({ page, create }) => {
  const bench = await create()
  write(
    bench,
    'x',
    `title: X
flows: true
phone: [a, c, b]
layout:
  columns:
    - panels:
        - { id: a, tool: flab/run-list, title: a }
        - { id: b, tool: flab/run-list, title: b }
    - panels:
        - { id: c, tool: flab/run-list, title: c }
`,
  )
  for (let n = 0; n < 4; n++) await bench.start()
  await open(page, bench, 'x')
  await expect
    .poll(async () => (await edges(page, 'b')).top - (await edges(page, 'a')).bottom)
    .toBeLessThan(30)
  await expect
    .poll(async () => (await edges(page, 'b')).top - (await edges(page, 'a')).bottom)
    .toBeGreaterThan(0)
  expect((await edges(page, 'c')).left).toBeGreaterThan((await edges(page, 'a')).right)
  expect((await edges(page, 'c')).top).toBeCloseTo((await edges(page, 'a')).top, 0)
  await page.setViewportSize({ width: 390, height: 844 })
  await expect
    .poll(async () => (await edges(page, 'c')).top < (await edges(page, 'b')).top)
    .toBe(true)
})

test('a file takes the place of Flab’s own Today only when you say so here', async ({
  page,
  create,
}) => {
  const bench = await create()
  write(bench, 'today', file('Mine', list))
  await open(page, bench, 'today')
  const said = page.getByRole('status').filter({ hasText: 'workspaces/today.yaml' })
  await expect(said).toContainText('You see Flab’s own.')
  await expect(heading(page)).toHaveText('Today')
  await expect(slot(page, 'Needs you')).toBeVisible()
  await said.getByRole('button', { name: 'Use the file' }).click()
  await expect(heading(page)).toHaveText('Mine')
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Needs you')).toHaveCount(0)
  await page.reload()
  await expect(heading(page)).toHaveText('Mine')
  await said.getByRole('button', { name: 'Show Flab’s own' }).click()
  await expect(slot(page, 'Needs you')).toBeVisible()
  await expect(heading(page)).toHaveText('Today')

  // Not for a program that has the token.
  const { url } = await bench.serve()
  const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
  const address = url.replace('localhost', '127.0.0.1').replace(/\/$/, '')
  const answer = await fetch(`${address}/api/workspaces/today/use`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ use: true }),
  })
  expect(answer.status).toBe(403)
})
