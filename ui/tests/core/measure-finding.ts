/**
 * How long a search takes in 1,000 conversations with 100 entries each, how long making the index
 * again takes, and how large it is. See experiment 42. Run it with `node`, after
 * `pnpm build:core`. For a release build, set `FLAB_TARGET` to a folder whose `debug` is a link to
 * it.
 */
import { cpSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { Bench, type Step } from './bench.ts'

const conversations = Number(process.env.CONVERSATIONS ?? 1_000)
const words = (
  'receipt total cent rounding export tax line currency invoice customer report stream memory ' +
  'test build check parser header column amount date month balance payment order'
).split(' ')
/** The same every time. */
let seed = 1
const random = () => {
  seed = (seed * 48271) % 2147483647
  return seed
}
const text = (count: number) =>
  Array.from({ length: count }, () => words[random() % words.length]).join(' ')

// One message, and then 50 answers with a command between them: 100 entries.
const turn: Step[] = []
for (let at = 0; at < 50; at++) {
  turn.push({ say: `${text(60)} kumquat` })
  if (at < 49) turn.push({ run: 'true' })
}
const bench = await Bench.create({ talk: [turn] })
// Without this, the engine would be a real one.
if (!readFileSync(join(bench.data, 'settings.json'), 'utf8').includes('fake-engine'))
  throw new Error('the settings don’t name the fake engine')
const server = await bench.serve()
const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
async function api(path: string, body?: object) {
  const answer = await fetch(`${server.url}/api/${path}`, {
    method: body ? 'POST' : 'GET',
    headers: {
      authorization: `Bearer ${token}`,
      ...(body && { 'content-type': 'application/json' }),
    },
    ...(body && { body: JSON.stringify(body) }),
  })
  if (!answer.ok) throw new Error(`${path}: ${answer.status} ${await answer.text()}`)
  return (await answer.json()) as unknown
}
const { ref } = (await api('conversations', { text: 'Why is a cent missing?', key: 'a' })) as never
const { id } = ref as { id: string }
for (;;) {
  const now = (await api(`conversations/${id}`)) as {
    state?: string
    turns?: number
    runner?: boolean
  }
  if (now.state === 'ready' && now.turns === 1 && !now.runner) break
  await new Promise((resolve) => setTimeout(resolve, 100))
}
const { entries } = (await api(`conversations/${id}/entries?limit=500`)) as { entries: unknown[] }

const all = join(bench.data, 'conversations')
const record = readFileSync(join(all, id, 'events.jsonl'), 'utf8')
for (let at = 1; at < conversations; at++) {
  const to = join(all, `m${String(at).padStart(7, '0')}`)
  cpSync(join(all, id), to, { recursive: true })
  // Every one has a word of its own.
  writeFileSync(join(to, 'events.jsonl'), record.replaceAll('kumquat', `kumquat${at}`))
}

async function timed(what: () => Promise<unknown>) {
  const start = performance.now()
  await what()
  return performance.now() - start
}
const search = (query: string) => () => api(`conversations/search?text=${query}`)
const ms = (time: number) => `${time.toFixed(0)} ms`
console.log(`${conversations} conversations with ${entries.length} entries each`)
console.log('the list, the first time:', ms(await timed(() => api('conversations?limit=1'))))
console.log('the first search, which makes the index:', ms(await timed(search('cent'))))

const queries = {
  'a word that is everywhere': 'cent',
  'two common words': 'tax%20line',
  'the beginning of a word': 'rou',
  'a word of one conversation': `kumquat${conversations >> 1}%20receipt`,
  'a word that is nowhere': 'marmalade',
}
for (const [name, query] of Object.entries(queries)) {
  const times: number[] = []
  for (let at = 0; at < 9; at++) times.push(await timed(search(query)))
  times.sort((a, b) => a - b)
  console.log(`${name}: median ${ms(times[4] as number)}, slowest ${ms(times[8] as number)}`)
}

const size = (name: string) => {
  try {
    return statSync(join(bench.data, name)).size
  } catch {
    return 0
  }
}
const mb = (bytes: number) => `${(bytes / 1e6).toFixed(1)} MB`
const records = statSync(join(all, id, 'events.jsonl')).size * conversations
for (const name of ['search.db', 'entries.db', 'flab.db'])
  console.log(`${name}: ${mb(size(name) + size(`${name}-wal`))}`)
console.log('the records that they are made from:', mb(records))

await server.stop()
for (const name of ['search.db', 'entries.db'])
  for (const end of ['', '-wal', '-shm']) rmSync(join(bench.data, `${name}${end}`), { force: true })
const again = await bench.serve(server.port)
console.log('making both again:', ms(await timed(search('cent'))))
await again.stop()
// Not `close`, which would ask about each of the 1,000.
rmSync(bench.folder, { recursive: true, force: true })
