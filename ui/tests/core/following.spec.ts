/** A tool follows a conversation: every piece once and in order, whatever happens on the way. */
import type { Frame, Page } from '@playwright/test'
import { openRaw, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import { Bench, type Server, type Step, type Turns } from './bench.ts'
import { askCore, changeTitle, type Follower, followerIn, openFollower, pick } from './following.ts'

const other = (text: string): Step => ({
  send: [
    'session/update',
    {
      sessionId: 'a',
      update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text } },
    },
  ],
})
/** The main agent and another one, both at the same time. */
const words = (from: number, to: number): Step[] =>
  Array.from({ length: to - from }, (_, at) => from + at).flatMap((n) => [
    { say: `main${n} ` },
    other(`other${n} `),
  ])
/** The engine can be asked whether anything still works. */
const end: Step[] = [{ busy: true }, { busy: false }]

const said = (entries: { type: string; agent: string; text?: string }[], isMain: boolean) =>
  entries
    .filter(({ type, agent }) => type === 'answer' && (agent === 'main') === isMain)
    .map(({ text }) => text)
    .join('')
const expected = (name: string, count: number) =>
  Array.from({ length: count }, (_, n) => `${name}${n} `).join('')

/** The page shows exactly what the core has. */
async function expectAll(bench: Bench, server: Server, frame: Frame, id: string, count: number) {
  await expect
    .poll(async () => said((await followerIn(frame)).all, false), { timeout: 20_000 })
    .toBe(expected('other', count))
  await expect
    .poll(async () => said((await followerIn(frame)).main, true))
    .toBe(expected('main', count))
  for (const agent of ['main', 'all'] as const) {
    // The state of an agent can change after its last word.
    await expect(async () => {
      const path = `conversations/${id}/entries?agent=${agent}&limit=500`
      const { entries } = await askCore(bench, server.url, path)
      expect((await followerIn(frame))[agent]).toEqual(entries)
    }).toPass()
  }
  const { main, errors } = await followerIn(frame)
  expect(errors).toEqual([])
  expect(main.every(({ agent }) => agent === 'main')).toBe(true)
}

async function open(page: Page, bench: Bench, title = 'Why is it wrong?') {
  await bench.open(page)
  const frame = await openFollower(page, bench)
  // The first click in a tab in the background only gives it the focus.
  await expect(async () => {
    await pick(page, title)
    await expect.poll(async () => (await followerIn(frame)).ready, { timeout: 1_000 }).toBe(true)
  }).toPass({ timeout: 20_000 })
  return frame
}

const talk = (...gates: string[]): Turns => {
  const parts = gates.map((name, at) => [Bench.until(name), ...words((at + 1) * 20, (at + 2) * 20)])
  return [[...words(0, 20), ...parts.flat(), ...end]]
}

test('every piece arrives once and in order, also in a slow tool', async ({ page, create }) => {
  const bench = await create({ talk: talk('one', 'two') })
  const server = await bench.serve()
  const id = await bench.talk()
  const frame = await open(page, bench)
  bench.let('one')
  await expect
    .poll(async () => said((await followerIn(frame)).main, true))
    .toBe(expected('main', 40))

  // A new title makes `watch` run again, and what is followed goes on.
  const before = await followerIn(frame)
  await changeTitle(bench, server.url, id, 'Another title')
  await expect.poll(async () => (await followerIn(frame)).title).toBe('Another title')
  expect((await followerIn(frame)).watched).toBeGreaterThan(before.watched)

  // What was said is read with the view from before, too: with an old one, and while it changes.
  const again = () =>
    frame.evaluate(() => (window as unknown as { follower: Follower }).follower.readAgain())
  expect(await again()).toBeGreaterThan(0)
  const [counts] = await Promise.all([
    Promise.all(Array.from({ length: 40 }, again)),
    ...[1, 2, 3].map((n) => changeTitle(bench, server.url, id, `Title ${n}`)),
  ])
  expect(counts.every((count) => count > 0)).toBe(true)

  // While it is busy, nothing piles up: it gets the rest in one or two pieces.
  const call = (what: 'hold' | 'letGo') =>
    frame.evaluate((what) => (window as unknown as { follower: Follower }).follower[what](), what)
  await call('hold')
  const { times } = await followerIn(frame)
  bench.let('two')
  await expect.poll(async () => (await bench.flab('show', id)).state).toBe('ready')
  expect((await followerIn(frame)).times).toBeLessThanOrEqual(times + 2)
  await call('letGo')
  await expectAll(bench, server, frame, id, 60)
})

test('what comes from another conversation never gets into this one', async ({ page, create }) => {
  const bench = await create({ talk: [...talk('one'), [{ say: 'only this' }]] })
  const server = await bench.serve()
  const first = await bench.talk('First')
  const frame = await open(page, bench, 'First')
  const second = await bench.talk('Second')
  await expect.poll(async () => (await bench.flab('show', second)).state).toBe('ready')
  // The first one goes on while the tool looks at the second.
  bench.let('one')
  await pick(page, 'Second')
  await expect.poll(async () => said((await followerIn(frame)).main, true)).toBe('only this')
  await expect.poll(async () => (await followerIn(frame)).title).toBe('Second')
  await expect.poll(async () => (await bench.flab('show', first)).state).toBe('ready')
  const { entries } = await askCore(bench, server.url, `conversations/${second}/entries`)
  expect((await followerIn(frame)).main).toEqual(entries)
  await pick(page, 'First')
  // It's ready for the second one too, so first it has to have the first one.
  await expect.poll(async () => (await followerIn(frame)).title).toBe('First')
  await expect.poll(async () => (await followerIn(frame)).ready).toBe(true)
  await expectAll(bench, server, frame, first, 40)
})

test('a press in the picker counts when the list is read during it', async ({ page, create }) => {
  const bench = await create({ talk: [...talk('one'), [{ say: 'only this' }]] })
  await bench.serve()
  await bench.talk('First')
  const frame = await open(page, bench, 'First')
  const second = await bench.talk('Second')
  await expect.poll(async () => (await bench.flab('show', second)).state).toBe('ready')
  const picker = tool(page, 'Picker')
  const looks = async () => Number(await picker.locator('body').getAttribute('data-looks'))

  await picker.getByRole('button', { name: 'Second' }).hover()
  await page.mouse.down()
  const before = await looks()
  // The first one ends, and the list says so.
  bench.let('one')
  await expect.poll(looks).toBeGreaterThan(before)
  await page.mouse.up()
  await expect.poll(async () => (await followerIn(frame)).title).toBe('Second')
})

test('it goes on after a new start of the core and a lost connection', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: talk('one', 'two') })
  let server = await bench.serve()
  const id = await bench.talk()
  const frame = await open(page, bench)
  await server.stop()
  bench.let('one')
  server = await bench.serve(server.port)
  await expect
    .poll(async () => said((await followerIn(frame)).main, true), { timeout: 20_000 })
    .toBe(expected('main', 40))

  await context.setOffline(true)
  bench.let('two')
  await expect.poll(async () => (await bench.flab('show', id)).state).toBe('ready')
  await context.setOffline(false)
  await expectAll(bench, server, frame, id, 60)
})

test('two tabs that follow the same thing both get all of it', async ({ context, create }) => {
  const bench = await create({ talk: talk('one') })
  const server = await bench.serve()
  const id = await bench.talk()
  const pages = [await context.newPage(), await context.newPage()] as [Page, Page]
  const frames: Frame[] = []
  for (const page of pages) frames.push(await open(page, bench))
  bench.let('one')
  for (const frame of frames) await expectAll(bench, server, frame, id, 40)
})

test('a tool that never takes the first parts gets no others', async ({ page, create }) => {
  const bench = await create({ talk: talk('one', 'two') })
  const server = await bench.serve()
  const id = await bench.talk()
  await expect
    .poll(async () => {
      const { entries } = await askCore(bench, server.url, `conversations/${id}/entries`)
      // Right after the start there are none yet.
      return entries.at(-1)?.type
    })
    .toBe('tool')
  const { end } = await askCore(bench, server.url, `conversations/${id}/entries`)
  let asked = 0
  page.on('request', (request) => {
    if (request.url().includes('since=')) asked++
  })
  await bench.open(page)
  const raw = await openRaw(page)
  const send = (request: object) =>
    raw.evaluate((request) => window.port.postMessage(request), request)
  const got = () =>
    raw.evaluate(() => window.received.filter(({ type }) => type === 'parts').length)
  const binding = await raw.evaluate(() => window.start.inputs['']?.binding ?? 0)
  const ref = { connection: 'local', kind: 'flab/conversation', id }
  const follow = { type: 'follow', input: '', binding, ref, after: end }
  await send({ ...follow, id: 1 })
  bench.let('one')
  await expect.poll(got).toBe(1)
  bench.let('two')
  await expect.poll(async () => (await bench.flab('show', id)).state).toBe('ready')
  const before = asked
  // The end of the conversation arrived in the page, because the list of the others has it.
  await expect
    .poll(async () => (await bench.flab('conversations')).conversations[0].state)
    .toBe('ready')
  expect(await got()).toBe(1)
  expect(asked).toBe(before)

  // Then all of the rest comes at once.
  await send({ type: 'got', id: 1 })
  await expect.poll(got).toBe(2)
  // It ends when the tool doesn't want it any more, and that gets its answer.
  await send({ type: 'got', id: 1 })
  await send({ type: 'stop', id: 1 })
  const answer = (id: number) =>
    raw.evaluate((id) => window.received.find((one) => one.id === id && one.type !== 'parts'), id)
  await expect.poll(() => answer(1)).toMatchObject({ type: 'reply' })

  // Only what grows, and only what the tool may read.
  await send({ ...follow, id: 2, ref: { ...ref, kind: 'flab/run' } })
  await expect.poll(() => answer(2)).toMatchObject({ type: 'error' })
  await send({ ...follow, id: 3, ref: { ...ref, kind: 'flab/product' } })
  await expect.poll(async () => (await answer(3))?.message).toContain('Refused: “reads”')
  await send({ ...follow, id: 4, after: 'elsewhere' })
  await expect.poll(async () => (await answer(4))?.message).toContain('Read the entries again')
})
