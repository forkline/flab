/**
 * What a long conversation costs, how long a line takes from its file to a tool, and what grows
 * while somebody follows. The events are written by this script and not by an engine. For a `flab`
 * that is built for release, point FLAB_TARGET at a folder with `debug/flab` and
 * `debug/examples/fake-engine`.
 */
import { appendFileSync, closeSync, openSync, readFileSync, statSync, writeSync } from 'node:fs'
import { rm } from 'node:fs/promises'
import { join } from 'node:path'
import { chromium, type Frame } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { Bench, type Server } from './bench.ts'
import { askCore } from './following.ts'

const wait = { run: 'for i in $(seq 20000); do test -e "$HOME/../go" && break; sleep 0.02; done' }
const bench = await Bench.create({ talk: [[{ say: 'x' }], [wait]] })
let server: Server = await bench.serve(undefined, [])
const recordOf = (id: string) => join(bench.data, 'conversations', id, 'events.jsonl')
let events = 1_000_000
/** The fake engine counts them. Words of any other session are another agent's. */
let session = 's1'

const notified = (update: object) =>
  `${JSON.stringify({
    id: ++events,
    at: new Date().toISOString(),
    type: 'engine.notified',
    method: 'session/update',
    params: { sessionId: session, update },
  })}\n`
const piece = (text: string) =>
  notified({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } })
const call = (n: number) => {
  const toolCallId = `t${n}`
  const text = 'a line of the output\n'.repeat(100)
  return (
    notified({
      sessionUpdate: 'tool_call',
      toolCallId,
      title: `cargo test ${n}`,
      kind: 'execute',
    }) +
    notified({
      sessionUpdate: 'tool_call_update',
      toolCallId,
      status: 'completed',
      content: [{ type: 'content', content: { type: 'text', text } }],
    })
  )
}

// A long one that is over: an answer of 40 pieces and a tool call, again and again.
const long = await bench.talk('A long one')
await until(async () => (await bench.flab('show', long)).runner === false)
let text = ''
for (let n = 0; n < 2_500; n++) text += piece('abcd').repeat(40) + call(n)
appendFileSync(recordOf(long), text)
console.log(`The record has ${megabytes(statSync(recordOf(long)).size)}`)
const page50 = `conversations/${long}/entries?limit=50`
console.log(`First page, when the index is made: ${(await time(page50)).toFixed(0)} ms`)
await report('The last page', () => time(page50))
await report('A page in the middle', () => time(`${page50}&before=2500`))
await report('All of it but the entries', () => time(`conversations/${long}`))
await report(
  'A new title',
  () => time(`conversations/${long}/change`, { title: `T${events++}` }),
  20,
)
await server.stop()
server = await bench.serve(undefined, [])
console.log(`First page after a new start: ${(await time(page50)).toFixed(0)} ms`)

const id = await bench.talk('One that works')
session = 's2'
await until(
  async () => (await askCore(bench, server.url, `conversations/${id}/entries`)).entries.length > 1,
)
bench.write(
  'flab/tools/follower/extension.yaml',
  'kind: tool\ntitle: Follower\nreads: [flab/conversation]\n',
)
// Each piece says when it was written.
bench.write(
  'flab/tools/follower/main.ts',
  `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const mine = { late: [] as number[], length: 0, times: 0, go: () => {} }
Object.assign(window, { mine })
const ref = { connection: 'local', kind: 'flab/conversation', id: '${id}' } as const
flab.watch((_, view) => {
  mine.go = async () => {
    const { end } = await view.entries(ref, { limit: 1 })
    document.body.append('follows')
    await view.follow(ref, { after: end }, (parts) => {
      const now = Date.now()
      mine.times++
      for (const part of parts) {
        const text = 'add' in part ? part.add : 'text' in part ? part.text : ''
        mine.length += text.length
        for (const [at] of text.matchAll(/\\d{13}/g)) mine.late.push(now - Number(at))
      }
    })
  }
})
document.body.append('ready ')
`,
)
interface Mine {
  late: number[]
  length: number
  times: number
  go(): void
}
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext()).newPage()
await page.goto(await bench.link())
await command(page, 'Open Follower')
await tool(page, 'Follower').getByText('ready').waitFor()
const frame = (await (
  await page.locator('iframe[title="Follower"]').elementHandle()
)?.contentFrame()) as Frame
const mine = () =>
  frame.evaluate(() => {
    const { late, length, times } = (window as unknown as { mine: Mine }).mine
    return { late, length, times }
  })
const forget = () =>
  frame.evaluate(() => {
    Object.assign((window as unknown as { mine: Mine }).mine, { late: [], length: 0, times: 0 })
  })
await page.waitForTimeout(3_000)
await processor('It works and nobody follows', 10_000)
// It ends with the tool, so nobody waits for it here.
await frame.evaluate(() => void (window as unknown as { mine: Mine }).mine.go())
await tool(page, 'Follower').getByText('follows').waitFor()
await processor('Somebody follows and nothing comes', 10_000)

for (const speed of [250, 2_500]) {
  await forget()
  const before = ticks()
  const start = performance.now()
  let written = 0
  while (performance.now() - start < 20_000) {
    const due = Math.floor(((performance.now() - start) / 1_000) * speed)
    let batch = ''
    for (; written < due; written++) batch += piece(` ${Date.now()}`)
    if (batch) appendFileSync(recordOf(id), batch)
    await new Promise((resolve) => setTimeout(resolve, 1))
  }
  const used = (ticks() - before) / 20
  await until(async () => (await mine()).late.length === written)
  const { late, times } = await mine()
  show(`${speed} pieces a second, from the file to the tool`, late)
  console.log(`  ${written} pieces came ${times} times, ${used.toFixed(0)} % of one processor`)
}

// 40 minutes at 250 pieces a second, or as many as asked for, with a tool call after every 2,000.
const shell = await page.context().newCDPSession(page)
const inside = await page.context().newCDPSession(frame)
const all = Number(process.argv[2] ?? 40) * 60 * 250
const tenth = all / 10
await forget()
const file = openSync(recordOf(id), 'a')
const start = performance.now()
let length = 0
for (let done = 0; done < all; ) {
  let batch = ''
  for (let n = 0; n < 2_000; n++, done++) batch += piece('abcd')
  length += 8_000
  writeSync(file, batch + call(100_000 + done))
  // As fast as somebody can follow, but never far ahead.
  await until(async () => (await mine()).length >= length)
  if (done % tenth === 0) {
    const memory = [await heap(shell), await heap(inside), resident()].map(megabytes)
    console.log(`${done} pieces: page ${memory[0]}, tool ${memory[1]}, core ${memory[2]}`)
  }
}
closeSync(file)
console.log(`${all} pieces in ${((performance.now() - start) / 1_000).toFixed(0)} s`)
const { length: got } = await mine()
if (got !== length) throw new Error(`${got} characters arrived instead of ${length}`)

await browser.close()
await server.stop()
for (const end of ['', '-wal', '-shm']) {
  await rm(join(bench.data, `entries.db${end}`), { force: true })
}
server = await bench.serve(undefined, [])
const path = `conversations/${id}/entries?limit=50`
console.log(
  `A new index of ${megabytes(statSync(recordOf(id)).size)}: ${(await time(path)).toFixed(0)} ms`,
)
await bench.close()

async function until(what: () => Promise<boolean>) {
  const start = performance.now()
  while (!(await what())) {
    if (performance.now() - start > 60_000) throw new Error('It took too long')
    await new Promise((resolve) => setTimeout(resolve, 5))
  }
}

async function time(path: string, body?: object) {
  const start = performance.now()
  await askCore(bench, server.url, path, body)
  return performance.now() - start
}

async function report(what: string, once: () => Promise<number>, count = 100) {
  const times: number[] = []
  for (let n = 0; n < count; n++) times.push(await once())
  show(what, times)
}

function show(what: string, times: number[]) {
  const sorted = times.toSorted((a, b) => a - b)
  const at = (part: number) => (sorted[Math.floor((sorted.length - 1) * part)] ?? 0).toFixed(1)
  console.log(`${what}: ${at(0.5)} ms, p95 ${at(0.95)} ms, longest ${at(1)} ms`)
}

async function processor(what: string, time: number) {
  const before = ticks()
  await page.waitForTimeout(time)
  console.log(`${what}: ${((ticks() - before) / (time / 1_000)).toFixed(1)} % of one processor`)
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

function resident() {
  const status = readFileSync(`/proc/${server.pid}/status`, 'utf8')
  return Number(/VmRSS:\s+(\d+)/.exec(status)?.[1]) * 1024
}

async function heap(session: typeof shell) {
  await session.send('HeapProfiler.collectGarbage')
  return (await session.send('Runtime.getHeapUsage')).usedSize
}

function megabytes(bytes: number) {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}
