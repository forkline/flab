/**
 * How long the queries of panels take with many runs, and how often panels ask. See experiment 21.
 * For a `flab` that is built for release, point FLAB_TARGET at a folder with `debug/flab` and
 * `debug/examples/fake-engine`.
 */
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { answer, type Query, type QueryAnswer } from '@forkline/flab-tool/query'
import { chromium } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { cost, perDay, runs, total, writePanel } from './panels.ts'

const queries: Record<string, Query> = {
  'cost by factory': { from: 'flab/run', group: 'factory', measure: { sum: 'cost' } },
  'runs per day, 4 weeks': { from: 'flab/run', since: '4w', group: { started: 'day' } },
  'the last 50 runs': { from: 'flab/run', limit: 50 },
  '1,000 runs by cost': { from: 'flab/run', sort: '-cost', limit: 1_000 },
}
const timeZone = Intl.DateTimeFormat().resolvedOptions().timeZone

const bench = await Bench.create({
  builder: [
    [{ cost: 0.25 }, write('right')],
    [{ cost: 0.5 }, write('right')],
  ],
  reviewer: approve(2).map((turn) => [{ cost: 0.1 }, ...turn]),
})
const first = await bench.start()
await bench.waitFor(first, 'waiting')
await bench.flab('answer', first, 'accept')
await bench.waitFor(first, 'succeeded')

let server = await bench.serve(undefined, [])
const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
let there = 1
for (const many of [1, 1_000, 5_000]) {
  for (; there < many; there++) copyRun(there)
  // The first look reads all new folders.
  const start = performance.now()
  await ask('work')
  console.log(`${many} runs: the first look at them took ${since(start)} ms`)
  await times(`${many} runs: a request about something else`, () => ask('records/acme/none'))
  for (const [name, query] of Object.entries(queries)) {
    let size = 0
    await times(`${many} runs: ${name}`, async () => {
      size = (await ask('query', { query, time_zone: timeZone })).length
    })
    console.log(`  ${size} bytes`)
  }
}

// As after an update of Flab that changes what the database has.
await server.stop()
for (const end of ['', '-wal', '-shm']) rmSync(join(bench.data, `flab.db${end}`), { force: true })
server = await bench.serve(undefined, [])
const again = performance.now()
await ask('work')
console.log(`${there} runs: a new database took ${since(again)} ms`)

// The same rules in the page, for as many rows from a command.
for (const many of [1_000, 5_000]) {
  const rows = Array.from({ length: many }, (_, n) => ({
    data: { factory: `f${n % 7}`, cost: n % 10 ? n / 100 : undefined, title: `Row ${n}` },
  }))
  const query: Query = { from: 'rows', group: 'factory', measure: { sum: 'cost' } }
  let last: QueryAnswer | undefined
  await times(`${many} rows in the page: cost by factory`, async () => {
    last = answer(query, rows, { now: Date.now(), timeZone })
  })
  if (last?.rows.length !== 7) throw new Error('The answer is wrong.')
}

for (const [name, yaml] of Object.entries({ cost, runs, perDay, total })) {
  writePanel(bench, name, yaml)
}
writePanel(bench, 'again', cost.replace('Cost by factory', 'The same again'))
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext()).newPage()
let asked = 0
page.on('request', (request) => {
  if (request.url().endsWith('/api/query')) asked++
})
await page.goto(await bench.link())
const file = join(bench.data, 'runs', first, 'origin.json')
const origin = JSON.parse(readFileSync(file, 'utf8'))
let changes = 0
for (const titles of [
  ['Cost by factory'],
  ['The same again', 'Latest runs', 'Runs per day', 'Cost this week'],
]) {
  for (const title of titles) {
    await command(page, `Open ${title}`)
    await tool(page, title).locator('.flab-panel-foot').waitFor({ state: 'attached' })
  }
  await page.waitForTimeout(3_000)
  const open = titles.length === 1 ? 'one panel' : 'five panels'
  asked = 0
  await page.waitForTimeout(10_000)
  console.log(`${open}, nothing happens for 10 s: ${asked} questions`)
  asked = 0
  // A run that changes ten times a second.
  for (let n = 0; n < 100; n++) {
    origin.work.title = `Change ${++changes}`
    writeFileSync(file, JSON.stringify(origin))
    await page.waitForTimeout(100)
  }
  console.log(`${open}, 100 changes in 10 s: ${asked} questions`)
}
await browser.close()
await server.stop()
// Otherwise the bench asks about each of them.
for (let n = 1; n < there; n++) rmSync(join(bench.data, 'runs', copyName(n)), { recursive: true })

await bench.close()

function copyName(n: number) {
  return `copy${String(n).padStart(6, '0')}`
}

/** A finished run like the first one, on another day and with another factory. */
function copyRun(n: number) {
  const runs = join(bench.data, 'runs')
  const id = copyName(n)
  mkdirSync(join(runs, id))
  const read = (name: string) => readFileSync(join(runs, first, name), 'utf8')
  const request = JSON.parse(read('run.json'))
  request.factory.name = `feature${n % 7}`
  writeFileSync(join(runs, id, 'run.json'), JSON.stringify(request))
  const created = new Date(Date.now() - (n % 60) * 86_400_000 - n * 1_000).toISOString()
  const origin = { ...JSON.parse(read('origin.json')), created }
  // Each has a work item of its own, as real runs do.
  origin.work.ref.id = `w${id}`
  delete origin.key
  writeFileSync(join(runs, id, 'origin.json'), JSON.stringify(origin))
  writeFileSync(join(runs, id, 'events.jsonl'), read('events.jsonl'))
}

async function ask(path: string, body?: object) {
  const reply = await fetch(`${server.url}/api/${path}`, {
    method: body ? 'POST' : 'GET',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: body && JSON.stringify(body),
  })
  const text = await reply.text()
  if (!reply.ok) throw new Error(`${path}: ${reply.status} ${text}`)
  return text
}

async function times(what: string, act: () => Promise<unknown>) {
  const took: number[] = []
  for (let n = 0; n < 30; n++) {
    const start = performance.now()
    await act()
    took.push(performance.now() - start)
  }
  took.sort((a, b) => a - b)
  const at = (part: number) => (took[Math.floor((took.length - 1) * part)] ?? 0).toFixed(1)
  console.log(`${what}: ${at(0.5)} ms (from ${at(0)} to ${at(1)} ms)`)
}

function since(start: number) {
  return (performance.now() - start).toFixed(0)
}
