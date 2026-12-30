/** How soon the command of a tool ends when nobody waits for it. See experiment 20. */
import { existsSync, readFileSync, rmSync } from 'node:fs'
import { chromium, type Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { Bench } from './bench.ts'

const rounds = 20
/** Both write the time every 10 ms, and end by themselves after a few seconds. */
const loop = (name: string, times: number) =>
  `for i in $(seq ${times}); do date +%s%N >> "$HOME/${name}"; sleep 0.01; done`

const bench = await Bench.create()
bench.write(
  'flab/tools/tasks/extension.yaml',
  `kind: tool
title: Tasks
commands:
  nothing: 'true'
  direct: ./nothing.sh
  ticks: bash ticks.sh
  leaves: bash leaves.sh
`,
)
bench.write('flab/tools/tasks/nothing.sh', '#!/bin/sh\n')
bench.write('flab/tools/tasks/ticks.sh', `${loop('ticks', 500)}\n`)
bench.write('flab/tools/tasks/leaves.sh', `(${loop('child', 150)}) &\n${loop('ticks', 500)}\n`)
bench.write(
  'flab/tools/tasks/main.ts',
  `import { connect } from '@forkline/flab-tool'
const flab = await connect()
for (const name of ['nothing', 'direct', 'ticks', 'leaves']) {
  const button = document.body.appendChild(document.createElement('button'))
  button.textContent = name
  button.onclick = async () => { button.title = (await flab.run(name)).result }
}
`,
)

let server = await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const context = await browser.newContext()
let page = await context.newPage()
await bench.open(page)
await openTasks(page)
// One yes is for all commands of the tool. Each runs once before anything is measured.
await press(page, 'nothing')
await slot(page, 'Tasks').getByRole('button', { name: 'Look at it' }).click()
await page.getByRole('button', { name: 'Allow', exact: true }).click()
await page.getByRole('dialog').waitFor({ state: 'detached' })
for (const name of ['direct', 'ticks', 'leaves']) await press(page, name)
await slot(page, 'Tasks').getByRole('button', { name: /^Stop/ }).click()
await wait(500)

const token = readFileSync(`${bench.data}/token`, 'utf8').trim()
const run = (name: string, signal?: AbortSignal) =>
  fetch(`${server.url.replace('localhost', '127.0.0.1')}/api/tools/tasks/commands/${name}/run`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: '{}',
    signal: signal ?? null,
  }).then((answer) => answer.json())

for (const name of ['nothing', 'direct']) {
  const times: number[] = []
  for (let round = 0; round < rounds; round++) {
    const start = performance.now()
    const { result } = await run(name)
    if (result !== 'done') throw new Error(result)
    times.push(performance.now() - start)
  }
  report(`${name}, from the request to the answer`, times)
}
const many = await Promise.all(Array.from({ length: 200 }, () => run('direct')))
const failed = many.filter(({ result }) => result !== 'done')
console.log(`200 starts of a new script at once: ${failed.length} failed`, failed[0] ?? '')

await measure('the request is dropped', async () => {
  const end = new AbortController()
  run('ticks', end.signal).catch(() => {})
  return () => end.abort()
})
await measure('the tool is closed', async () => {
  await openTasks(page)
  await press(page, 'ticks')
  return () => page.getByRole('button', { name: 'Close Tasks' }).click({ noWaitAfter: true })
})
await measure('the page is closed', async () => {
  page = await context.newPage()
  await bench.open(page)
  await openTasks(page)
  await press(page, 'ticks')
  return () => page.close()
})
await measure('flab serve ends', async () => {
  run('ticks').catch(() => {})
  return async () => {
    await server.stop()
    server = await bench.serve(undefined, [])
  }
})

for (const name of ['ticks', 'child']) rmSync(bench.path(`home/${name}`), { force: true })
const leaves = new AbortController()
run('leaves', leaves.signal).catch(() => {})
await written('child')
const dropped = Date.now()
leaves.abort()
await wait(4000)
console.log(
  `with a child of its own: the command ended after ${last('ticks') - dropped} ms, ` +
    `its child by itself after ${last('child') - dropped} ms`,
)
await browser.close()
await bench.close()

async function openTasks(page: Page) {
  if ((await page.locator('iframe[title="Tasks"]').count()) === 0) {
    await command(page, 'Open Tasks')
  }
  await tool(page, 'Tasks').getByRole('button', { name: 'ticks' }).waitFor()
}

/** Right after a frame appears, a click with the mouse sometimes doesn't reach it. */
async function press(page: Page, name: string) {
  const button = tool(page, 'Tasks').getByRole('button', { name })
  await button.evaluate((button: HTMLElement) => button.click())
}

/** `start` starts the command, and gives back what makes it unwanted. */
async function measure(what: string, start: () => Promise<() => unknown>) {
  const times: number[] = []
  for (let round = 0; round < rounds; round++) {
    rmSync(bench.path('home/ticks'), { force: true })
    const end = await start()
    await written('ticks')
    const at = Date.now()
    await end()
    await wait(300)
    times.push(Math.max(0, last('ticks') - at))
  }
  report(what, times)
}

function report(what: string, times: number[]) {
  times.sort((a, b) => a - b)
  const [middle, most] = [times[times.length >> 1] ?? 0, times.at(-1) ?? 0]
  console.log(`${what}: ${middle.toFixed(1)} ms in the middle, ${most.toFixed(1)} ms at most`)
}

function lines(name: string) {
  const file = bench.path(`home/${name}`)
  return existsSync(file) ? readFileSync(file, 'utf8').trim().split('\n') : []
}
function last(name: string) {
  return Number(BigInt(lines(name).at(-1) ?? 0) / 1_000_000n)
}
async function written(name: string) {
  while (lines(name).length < 5) await wait(5)
}
function wait(time: number) {
  return new Promise((resolve) => setTimeout(resolve, time))
}
