/**
 * How long it takes until another tool sees what one saved or said, and what it costs to have many
 * shared things. For a `flab` that is built for release, point FLAB_TARGET at a folder with
 * `debug/flab` and `debug/examples/fake-engine`.
 */
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { rm } from 'node:fs/promises'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { Bench, type Server } from './bench.ts'

const count = 40
const bench = await Bench.create()
bench.write(
  'flab/tools/says/extension.yaml',
  'kind: tool\ntitle: Says\nwrites: [acme/time]\nevents: [acme/time.told]\n',
)
bench.write(
  'flab/tools/says/main.ts',
  `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const about = { connection: 'local', kind: 'acme/time', id: 'now' }
let revision = 0
const button = (name: string, press: () => Promise<unknown>) => {
  const made = document.body.appendChild(document.createElement('button'))
  made.textContent = name
  made.onclick = press
}
button('Save', async () => {
  const data = { at: Date.now() }
  const saved = await (revision
    ? flab.change(about, revision, data)
    : flab.create('acme/time', data, 'now'))
  if (saved.result === 'done') revision = saved.revision
})
button('Tell', () => flab.publish('acme/time.told', about, { at: Date.now() }))
`,
)
bench.write(
  'flab/tools/hears/extension.yaml',
  'kind: tool\ntitle: Hears\nreads: [acme/time]\nlistens: [acme/time.told]\n',
)
bench.write(
  'flab/tools/hears/main.ts',
  `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const took = (id: string, at: unknown) => {
  const line = document.getElementById(id) ?? document.body.appendChild(document.createElement('p'))
  line.id = id
  line.textContent = (line.textContent ?? '') + ' ' + (Date.now() - Number(at))
}
flab.watch(async (_, view) => {
  const [now] = await view.list('acme/time')
  if (now) took('saved', now.data.at)
})
flab.on('acme/time.told', ({ data }) => took('told', data.at))
document.body.append('ready')
`,
)
let server: Server = await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext()).newPage()
await page.goto(await bench.link())
await command(page, 'Open Says')
await tool(page, 'Says').getByRole('button', { name: 'Save' }).waitFor()
await command(page, 'Open Hears')
await tool(page, 'Hears').getByText('ready').waitFor()
for (const [button, id, what] of [
  ['Save', 'saved', 'From saving to seeing it in another tool'],
  ['Tell', 'told', 'From publishing an event to hearing it'],
] as const) {
  const line = tool(page, 'Hears').locator(`#${id}`)
  const times = async () => ((await line.textContent()) ?? '').trim().split(' ').map(Number)
  for (let n = 1; n <= count; n++) {
    // Not always at the same moment of its look.
    await page.waitForTimeout(150 + ((n * 37) % 200))
    await tool(page, 'Says').getByRole('button', { name: button }).click()
    await line.waitFor()
    while ((await times()).length < n) await page.waitForTimeout(5)
  }
  report(what, await times())
}

const folder = join(bench.data, 'records/acme/many')
mkdirSync(folder, { recursive: true })
let there = 0
for (const many of [0, 1_000, 5_000]) {
  for (; there < many; there++) {
    const data = { text: `Number ${there}`, about: 'x'.repeat(200) }
    const at = new Date(1_700_000_000_000 + there * 1_000).toISOString()
    writeFileSync(
      join(folder, `n${there}.jsonl`),
      `${JSON.stringify({ at, type: 'record.created', by: { who: 'person', through: 'page' }, data })}\n`,
    )
  }
  await ask('records')
  // Asks about something else, so that only the look at the files grows.
  const looks: number[] = []
  for (let n = 0; n < 30; n++) looks.push(await ask('work'))
  report(`${many} things: any request`, looks)
  const lists: number[] = []
  for (let n = 0; n < 10; n++) lists.push(await ask('records/acme/many'))
  report(`${many} things: the list of them`, lists)
  await page.waitForTimeout(1_000)
  const before = ticks()
  await page.waitForTimeout(10_000)
  console.log(
    `${many} things: ${((ticks() - before) / 10).toFixed(1)} % of one processor, one page`,
  )
}

// Without the database, everything comes from the files.
await browser.close()
await server.stop()
for (const end of ['', '-wal', '-shm']) {
  await rm(join(bench.data, `flab.db${end}`), { force: true })
}
server = await bench.serve(undefined, [])
console.log(`A new database from ${there} files: ${(await ask('records')).toFixed(0)} ms`)
await bench.close()

/** How long a request takes, in milliseconds. */
async function ask(path: string) {
  const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
  const start = performance.now()
  const answer = await fetch(`${server.url}/api/${path}`, {
    headers: { Authorization: `Bearer ${token}` },
  })
  await answer.arrayBuffer()
  if (!answer.ok) throw new Error(`${path}: ${answer.status}`)
  return performance.now() - start
}

/** Processor time of the core, in hundredths of a second. */
function ticks() {
  const stat = readFileSync(`/proc/${server.pid}/stat`, 'utf8')
  const [user, system] = stat
    .slice(stat.lastIndexOf(')') + 2)
    .split(' ')
    .slice(11, 13)
  return Number(user) + Number(system)
}

function report(what: string, times: number[]) {
  const sorted = times.toSorted((a, b) => a - b)
  const at = (part: number) => (sorted[Math.floor((sorted.length - 1) * part)] ?? 0).toFixed(1)
  console.log(`${what}: ${at(0.5)} ms (from ${at(0)} to ${at(1)} ms)`)
}
