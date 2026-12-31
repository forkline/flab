/**
 * How long the list of 1,000 conversations takes, with 100 entries each, and how large the index
 * of them is. See experiment 150. Run it with `node`, after `pnpm build:core`. For a release
 * build, or one of another commit, set `FLAB_TARGET` to a folder whose `debug` is a link to it.
 */
import { cpSync, readFileSync, rmSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { Bench, type Step } from './bench.ts'

const conversations = Number(process.env.CONVERSATIONS ?? 1_000)
const words = 'receipt total cent rounding export tax line currency invoice customer report'
const many = (count: number) => `${words} `.repeat(count)

// A long message, and then 50 answers with a command between them: 100 entries. The last answer
// and the message are longer than what a list has of them.
const turn: Step[] = []
for (let at = 0; at < 50; at++) {
  turn.push({ say: many(at === 49 ? 20 : 5) })
  if (at < 49) turn.push({ run: 'true' })
}
const bench = await Bench.create({ talk: [turn] })
// Without this, the engine would be a real one.
if (!readFileSync(join(bench.data, 'settings.json'), 'utf8').includes('fake-engine'))
  throw new Error('the settings don’t name the fake engine')
const server = await bench.serve('0', [])
const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
async function api(url: string, path: string, body?: object) {
  const answer = await fetch(`${url}/api/${path}`, {
    method: body ? 'POST' : 'GET',
    headers: {
      authorization: `Bearer ${token}`,
      ...(body && { 'content-type': 'application/json' }),
    },
    ...(body && { body: JSON.stringify(body) }),
  })
  if (!answer.ok) throw new Error(`${path}: ${answer.status} ${await answer.text()}`)
  return await answer.text()
}
const made = await api(server.url, 'conversations', { text: many(6), key: 'a' })
const { id } = (JSON.parse(made) as { ref: { id: string } }).ref
for (;;) {
  const now = JSON.parse(await api(server.url, `conversations/${id}`)) as {
    state?: string
    turns?: number
    runner?: boolean
  }
  if (now.state === 'ready' && now.turns === 1 && !now.runner) break
  await new Promise((resolve) => setTimeout(resolve, 100))
}
await server.stop()

const all = join(bench.data, 'conversations')
for (let at = 1; at < conversations; at++)
  cpSync(join(all, id), join(all, `m${String(at).padStart(7, '0')}`), { recursive: true })

async function timed(what: () => Promise<unknown>) {
  const start = performance.now()
  await what()
  return performance.now() - start
}
const median = (times: number[]) => times.toSorted((a, b) => a - b)[times.length >> 1] as number
const ms = (times: number[]) =>
  `median ${median(times).toFixed(0)} ms, ${Math.min(...times).toFixed(0)} to ${Math.max(...times).toFixed(0)} ms`
const size = (name: string) => {
  try {
    return statSync(join(bench.data, name)).size
  } catch {
    return 0
  }
}

// Making the index again reads every record, which is where the facts come from.
const first: number[] = []
const lists: Record<string, number[]> = {
  'conversations?limit=50': [],
  'conversations?limit=500': [],
}
let bytes = 0
let index = 0
for (let round = 0; round < 5; round++) {
  for (const name of ['flab.db', 'entries.db', 'search.db'])
    for (const end of ['', '-wal', '-shm'])
      rmSync(join(bench.data, `${name}${end}`), { force: true })
  let again = server
  first.push(
    await timed(async () => {
      again = await bench.serve('0', [])
      await api(again.url, 'conversations?limit=1')
    }),
  )
  for (const [path, times] of Object.entries(lists)) {
    for (let at = 0; at < 9; at++) times.push(await timed(() => api(again.url, path)))
  }
  bytes = (await api(again.url, 'conversations?limit=50')).length
  await again.stop()
  index = size('flab.db') + size('flab.db-wal')
}
console.log(`${conversations} conversations`)
console.log('start and first list, which reads every record:', ms(first))
for (const [path, times] of Object.entries(lists)) console.log(`${path}:`, ms(times))
console.log(`the answer with 50: ${(bytes / 1e3).toFixed(0)} kB`)
console.log(`flab.db: ${(index / 1e6).toFixed(1)} MB`)
// Not `close`, which would ask about each of the 1,000.
rmSync(bench.folder, { recursive: true, force: true })
