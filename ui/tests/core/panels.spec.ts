/** Panels: tools without code. What a query means is in `query.spec.ts` and in the core. */
import { existsSync, readFileSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import type { Page } from '@playwright/test'
import { chooseProduct, command, selectRun, slot, tool } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import { approve, type Turns, write } from './bench.ts'
import { panels } from './docs.ts'
import { cost, fakeKubectl, pod, pods, runs, setPods, writePanel } from './panels.ts'

/** With only one, there is nothing to select. */
const products = ['shop', 'billing']
const builder: Turns = [
  [{ cost: 0.25 }, write('right')],
  [{ cost: 0.5 }, write('right')],
]
const reviewer: Turns = approve(2).map((turn) => [{ cost: 0.1 }, ...turn])

const asked = (bench: Bench) => {
  const file = bench.path('home/asked')
  return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : []
}

async function open(page: Page, bench: Bench, title: string) {
  const server = await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, `Open ${title}`)
  return server
}

async function allow(page: Page, title: string) {
  await slot(page, title).getByRole('button', { name: 'Look at it' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Allow', exact: true }).click()
}

const product = chooseProduct

test('“Cost by factory” shows what runs cost, and updates by itself', async ({ page, create }) => {
  const bench = await create({ builder, reviewer })
  writePanel(bench, 'cost', cost)
  await open(page, bench, 'Cost by factory')
  const panel = tool(page, 'Cost by factory')
  await expect(panel.getByText('Nothing here yet.')).toBeVisible()

  await bench.waitFor(await bench.start(), 'waiting')
  await expect(panel.getByRole('listitem')).toHaveText([/feature.*\$0\.35/])
  await bench.waitFor(await bench.start(), 'waiting')
  await expect(panel.getByRole('listitem')).toHaveText([/feature.*\$0\.95/])

  // Another way to show the same, without opening it again.
  writePanel(bench, 'cost', cost.replace('show: bars', 'show: table'))
  await expect(panel.getByRole('columnheader')).toHaveText(['Factory', 'Cost'])
})

test('a panel can be removed, and nothing else notices', async ({ page, create }) => {
  const bench = await create()
  writePanel(bench, 'cost', cost)
  await open(page, bench, 'Cost by factory')
  await expect(tool(page, 'Cost by factory').getByText('Nothing here yet.')).toBeVisible()
  rmSync(bench.path('flab/tools/cost'), { recursive: true })
  await expect(page.getByText('The folder of this tool is gone').first()).toBeVisible()
  await page.reload()
  await bench.start()
  await selectRun(page, /Answer right/)
})

test('a wrong field name is explained in the panel, as `flab check` says it', async ({
  page,
  create,
}) => {
  const bench = await create()
  writePanel(bench, 'cost', cost)
  await open(page, bench, 'Cost by factory')
  await expect(tool(page, 'Cost by factory').getByText('Nothing here yet.')).toBeVisible()
  writePanel(bench, 'cost', cost.replace('group: factory', 'group: factroy'))
  const place = slot(page, 'Cost by factory')
  await expect(place).toContainText('A `flab/run` has no field `factroy`.')
  await expect(place).toContainText('Did you mean `factory`?')
})

test('“Pods” asks first, follows the product, and runs its command only when it has to', async ({
  page,
  create,
}) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench, pod('web-2', 'Pending'), pod('web-1', 'Running'))
  writePanel(bench, 'pods', pods)
  await open(page, bench, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.getByText('Select a product.')).toBeVisible()
  expect(asked(bench)).toEqual([])

  await product(page, 'shop')
  await expect(slot(page, 'Pods')).toContainText('wants to run the command pods')
  expect(asked(bench)).toEqual([])
  await allow(page, 'Pods')
  const items = panel.getByRole('listitem')
  await expect(items).toHaveText([/web-1.*Running/, /web-2.*Pending/])
  await expect(panel.getByText(/^As of /)).toBeVisible()
  const shop = 'get pods --namespace=shop -o json'
  expect(asked(bench)).toEqual([shop])

  // A new run changes nothing here.
  await bench.start()
  setPods(bench, pod('web-3', 'Running'))
  await page.waitForTimeout(1_500)
  expect(asked(bench)).toEqual([shop])
  await panel.getByRole('button', { name: 'Run again' }).click()
  await expect(items).toHaveText([/web-3/])
  expect(asked(bench)).toEqual([shop, shop])

  await product(page, 'billing')
  await expect.poll(() => asked(bench).at(-1)).toBe('get pods --namespace=billing -o json')
  expect(asked(bench)).toHaveLength(3)
})

test('a pod in a panel can be selected, and has its actions under ⋯', async ({ page, create }) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench, pod('web-1', 'Running'))
  writePanel(bench, 'pods', pods)
  await open(page, bench, 'Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  const row = tool(page, 'Pods').getByRole('button', { name: /web-1/ })
  await row.click()
  await expect(row).toHaveAttribute('aria-current', 'true')
  await page.getByRole('button', { name: 'More about Pods' }).click()
  // The yes to the tool was for all of its commands.
  await page.getByRole('dialog').getByRole('button', { name: 'Restart' }).click()
  await expect.poll(() => asked(bench).at(-1)).toBe('delete pod web-1')
})

test('what a command says goes wrong is in the panel', async ({ page, create }) => {
  const bench = await create({ products })
  bench.program('kubectl', 'echo "no such cluster" >&2; exit 1\n')
  writePanel(bench, 'pods', pods)
  await open(page, bench, 'Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.getByRole('alert')).toContainText('no such cluster')

  bench.program('kubectl', 'echo NAME READY\n')
  await panel.getByRole('button', { name: 'Run again' }).click()
  await expect(panel.getByRole('alert')).toContainText("isn't JSON")

  fakeKubectl(bench)
  setPods(bench, { metadata: { nam: 'web-1' } })
  await panel.getByRole('button', { name: 'Run again' }).click()
  await expect(panel.getByText('Nothing here has a field “metadata.name”.')).toBeVisible()
})

test('after a no, the panel doesn’t ask again by itself', async ({ page, create }) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench)
  writePanel(bench, 'pods', pods)
  await open(page, bench, 'Pods')
  await product(page, 'shop')
  await slot(page, 'Pods').getByRole('button', { name: 'Look at it' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Don’t allow' }).click()
  await expect(tool(page, 'Pods').getByRole('alert')).toContainText('You didn’t allow “pods”')
  await expect(slot(page, 'Pods')).not.toContainText('wants to run')
  expect(asked(bench)).toEqual([])
})

test('another tool follows what is selected in a panel', async ({ page, create }) => {
  const bench = await create()
  writePanel(bench, 'latest', runs)
  await bench.waitFor(await bench.start('Round it once'), 'waiting')
  await open(page, bench, 'Latest runs')
  await tool(page, 'Latest runs')
    .getByRole('row', { name: /Round it once/ })
    .click()
  await page.getByRole('button', { name: 'More about Run', exact: true }).click()
  await expect(page.getByRole('dialog')).toContainText('Latest runs')
})

test('what a command prints is only ever text', async ({ page, create }) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench, pod('<img src=x onerror="document.title=1">', '<b>Up</b>'))
  writePanel(bench, 'pods', pods)
  await open(page, bench, 'Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.getByText('<img src=x onerror="document.title=1">')).toBeVisible()
  await expect(panel.locator('img, b')).toHaveCount(0)
})

test('hidden characters are seen in what a panel says, and where a person agrees', async ({
  page,
  create,
}) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  // It reads like "web-1", and the end of the line would come first.
  setPods(bench, pod('web\u200b-1\u202e', 'Running'))
  writePanel(bench, 'pods', pods.replace('sort: metadata.name', 'sort: "metadata.na\\u200bme"'))
  const { url } = await open(page, bench, 'Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.getByText('Nothing here has a field “metadata.na⟨200B⟩me”.')).toBeVisible()

  await panel.getByRole('listitem').getByRole('button').click()
  await page.getByRole('button', { name: 'More about Pods' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('web⟨200B⟩-1⟨202E⟩')
  // Taken back somewhere else, so it asks once more.
  const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
  const taken = await fetch(`${url}/api/tools/pods/commands/pods/withdraw`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: '{}',
  })
  expect(taken.ok, await taken.text()).toBe(true)
  await dialog.getByRole('button', { name: 'Restart' }).click()
  await expect(dialog.getByText('Allow “restart”?')).toBeVisible()
  await dialog.getByText('Details', { exact: true }).click()
  await expect(dialog).toContainText('web⟨200B⟩-1⟨202E⟩')
  await page.keyboard.press('Escape')

  bench.program('kubectl', 'printf "no \u202eaccess\\n" >&2; exit 1\n')
  await panel.getByRole('button', { name: 'Run again' }).click()
  await allow(page, 'Pods')
  await expect(panel.getByRole('alert')).toContainText('no ⟨202E⟩access')
})

test('hidden characters of a shared thing are seen in the messages', async ({ page, create }) => {
  const bench = await create()
  writePanel(
    bench,
    'spent',
    'kind: tool\ntitle: Spent\nquery: { from: acme/bill, measure: { sum: price } }\nshow: number\n',
  )
  const server = await bench.serve(undefined, [])
  const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
  for (const currency of ['EUR', 'EUR\u200b']) {
    const saved = await fetch(`${server.url}/api/records/acme/bill`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ data: { price: { amount: 1, currency } } }),
    })
    expect(saved.ok).toBe(true)
  }
  await bench.open(page)
  await command(page, 'Open Spent')
  await expect(tool(page, 'Spent').getByRole('alert')).toContainText('EUR and EUR⟨200B⟩')
})

test('a condition on a name that every object has is a condition', async ({ page, create }) => {
  const bench = await create({ products })
  fakeKubectl(bench)
  setPods(bench, pod('web-1', 'Running'))
  const where = 'where: { __proto__: x }, sort: constructor'
  writePanel(bench, 'pods', pods.replace('sort: metadata.name', where))
  await open(page, bench, 'Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.getByText('Nothing here has a field “__proto__”.')).toBeVisible()
  await expect(panel.getByText('Nothing here has a field “constructor”.')).toBeVisible()
  await expect(panel.getByRole('listitem')).toHaveCount(0)
})

test('the panels in the docs work as they are written there', async ({ page, create }) => {
  const bench = await create({ builder, reviewer, products })
  fakeKubectl(bench)
  setPods(bench, pod('web-1', 'Running'))
  for (const [path, text] of Object.entries(panels())) bench.write(`flab/${path}`, text)
  expect((await bench.flab('check', bench.path('flab'))).problems).toEqual([])
  await bench.waitFor(await bench.start(), 'waiting')
  await open(page, bench, 'Cost by factory')
  await expect(tool(page, 'Cost by factory').getByRole('listitem')).toHaveText([/feature.*\$0\.35/])
  await command(page, 'Open Pods')
  await product(page, 'shop')
  await allow(page, 'Pods')
  await expect(tool(page, 'Pods').getByRole('listitem')).toHaveText([/web-1/])
})

test('a board has work items by their state, and runs by any field', async ({ page, create }) => {
  const bench = await create({ builder, reviewer })
  bench.write('flab/tools/work/extension.yaml', panels()['tools/work/extension.yaml'] ?? '')
  await open(page, bench, 'My work')
  const panel = tool(page, 'My work')
  await expect(panel.getByText('Nothing here yet.')).toBeVisible()
  await bench.waitFor(await bench.start('Round it once'), 'waiting')
  const open_ = panel.getByRole('list', { name: 'open 1' })
  await expect(open_.getByRole('listitem')).toHaveText([/^Round it once/])
  await open_.getByRole('button').click()
  await expect(open_.locator('[aria-current]')).toHaveText(/^Round it once/)
  // A list that others follow is narrow, and a board isn't.
  const widthOf = async (title: string) => (await slot(page, title).boundingBox())?.width ?? 0
  expect(await widthOf('Runs')).toBe(300)
  expect(await widthOf('My work')).toBeGreaterThanOrEqual(700)

  const board = (rest: string) =>
    `kind: tool\ntitle: My work\nquery: { from: flab/run }\nshow: { board: { ${rest} } }\n`
  writePanel(bench, 'work', board('columns: factory, order: [solo]'))
  await page.setViewportSize({ width: 2_000, height: 820 })
  await expect(panel.locator('h3')).toHaveText(['solo 0', /^feature.* 1$/])
  await expect(panel.getByRole('listitem')).toHaveText(['Round it oncewaiting'])
})

test('a board of what a command prints loses nothing', async ({ page, create }) => {
  const bench = await create()
  bench.program(
    'kubectl',
    `echo '[{"name":"a","phase":"Up"},{"name":"b","phase":"Down","note":7},{"name":"c"}]'\n`,
  )
  const yaml = (columns: string) =>
    `kind: tool\ntitle: Pods\ncommands: { pods: kubectl get }\nquery: { from: pods }\n` +
    `show: { board: { columns: ${columns}, order: [Up, Lost], title: name, tones: { Down: bad } } }\n`
  writePanel(bench, 'pods', yaml('phase'))
  await page.setViewportSize({ width: 2_400, height: 820 })
  await open(page, bench, 'Pods')
  await allow(page, 'Pods')
  const panel = tool(page, 'Pods')
  await expect(panel.locator('h3')).toHaveText(['Up 1', 'Lost 0', 'Down 1', 'unknown 1'])
  await expect(panel.getByRole('listitem')).toHaveText(['a', 'b7', 'c'])
  // Nobody can check the field of a command in the file.
  writePanel(bench, 'pods', yaml('phrase'))
  await expect(panel.getByText('Nothing here has a field “phrase”.')).toBeVisible()
  await expect(panel.locator('h3')).toHaveText(['Up 0', 'Lost 0', 'unknown 3'])
})

for (const theme of ['paper', 'night']) {
  test(`a panel on a phone, in ${theme}`, async ({ page, create }) => {
    await page.setViewportSize({ width: 390, height: 844 })
    await page.addInitScript((theme) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }, theme)
    const bench = await create({ products })
    fakeKubectl(bench)
    setPods(bench, pod(`web-${'long-'.repeat(12)}1`, 'Running'), pod('web-2', 'Pending'))
    writePanel(bench, 'pods', pods)
    await open(page, bench, 'Pods')
    await product(page, 'shop')
    await allow(page, 'Pods')
    await expect(tool(page, 'Pods').getByRole('listitem')).toHaveCount(2)
    const frame = await frameOf(page, 'Pods')
    await expectReadable(frame)
    expect(await lowControls(frame)).toEqual([])
    expect(await sticksOut(frame)).toEqual(fits)
  })
}
