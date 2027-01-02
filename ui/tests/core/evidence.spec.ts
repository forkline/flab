/** Which tools can read evidence of runs and of conversations, and what `read` gives without it. */
import type { Entry, Ref } from '@forkline/flab-tool'
import type { Frame, Page } from '@playwright/test'
import { command, selectRun } from '../flab.ts'
import { frameOf } from '../look.ts'
import { type Bench, expect, test } from './base.ts'
import type { Step } from './bench.ts'
import { askCore } from './following.ts'
import { begin, done, large, mine, shows } from './previewing.ts'

/** The tool puts on its window what it got each time that it looked. */
interface Tool extends Window {
  views?: { read(ref: Ref): Promise<unknown>; list(kind: string): Promise<unknown> }[]
}

const code = (input?: string) => `import { connect } from '@forkline/flab-tool'
const flab = await connect<any>()
const views: unknown[] = []
Object.assign(window, { flab, views })
flab.watch(${input ? `'${input}', ` : ''}async (ref: any, view: any) => {
  views.push(view)
  if (ref) await view.read(ref)
})
document.body.append('ready')
`
const filesOf = (title: string, yaml: string, input?: string) => ({
  'extension.yaml': `kind: tool\ntitle: ${title}\n${yaml}\n`,
  'main.ts': code(input),
})
const tools = {
  Evidence: filesOf('Evidence', 'reads: [flab/evidence]'),
  Talks: filesOf('Talks', 'reads: [flab/conversation]'),
  Both: filesOf('Both', 'reads: [flab/evidence, flab/conversation]'),
  Neither: filesOf('Neither', 'reads: [flab/work]'),
  // What it follows counts as what it reads.
  Follows: filesOf(
    'Follows',
    'reads: [flab/evidence]\ninputs: { conversation: flab/conversation }',
    'conversation',
  ),
  Watcher: filesOf('Watcher', 'reads: [flab/evidence]\ninputs: { run: flab/run }', 'run'),
}

/** What the tool gets for each id: the text, or why not. */
const readAll = (frame: Frame, ids: string[], view = -1) =>
  frame.evaluate(
    async ([ids, at]) => {
      const view = (window as Tool).views?.at(at)
      const read = async (id: string) => {
        try {
          const got = await view?.read({ connection: 'local', kind: 'flab/evidence', id })
          return JSON.stringify(got)
        } catch (error) {
          return `Not given: ${(error as Error).message}`
        }
      }
      return Promise.all((ids as string[]).map(read))
    },
    [ids, view] as const,
  )

async function opened(page: Page, title: string) {
  await command(page, `Open ${title}`)
  const frame = await frameOf(page, title)
  await expect(frame.locator('body')).toHaveText('ready')
  return frame
}
const hasRead = (frame: Frame, times = 1) =>
  expect
    .poll(() => frame.evaluate(() => (window as Tool).views?.length ?? 0))
    .toBeGreaterThanOrEqual(times)

const change = (id: string, text: string) => ({
  toolCallId: id,
  title: 'Change the greeting',
  kind: 'edit',
  content: [
    { type: 'content', content: { type: 'text', text: `${'line\n'.repeat(4_000)}the end` } },
    { type: 'diff', path: '/copy/greeting.txt', oldText: 'hello\n', newText: `${text}\n` },
  ],
})
const turns: Step[][] = [
  [
    {
      send: [
        'session/update',
        {
          sessionId: 's1',
          update: { sessionUpdate: 'tool_call', status: 'completed', ...change('1', 'done') },
        },
      ],
    },
    { say: 'Changed.' },
  ],
  [
    { request: { ...change('2', 'proposed'), locations: [{ path: '/copy/greeting.txt' }] } },
    // Else the turn ends, and the message that waits is sent.
    'answered',
  ],
]

/** The ids of the long texts in a conversation. */
const evidenceIn = (entries: Entry[]) =>
  entries.flatMap((entry) => {
    const all = 'all_output' in entry && entry.all_output ? [entry.all_output] : []
    const along = 'along' in entry ? (entry.along ?? []) : []
    const changes = 'changes' in entry ? (entry.changes ?? []) : []
    return [...along, ...changes].map(({ evidence }) => evidence.id).concat(all.map(({ id }) => id))
  })

/** A card, a change and an output of what was done, one that is asked for, and a waiting card. */
async function talkedAbout(bench: Bench, url: string, id: string) {
  const core = (path: string, body?: object) =>
    askCore(bench, url, `conversations/${id}${path}`, body)
  const state = async () => (await core('')).state
  const say = (text: string) =>
    core('/messages', {
      text,
      key: crypto.randomUUID(),
      along: [{ title: 'A card', text: `with “${text}”` }],
    })
  await expect.poll(state, { timeout: 30_000 }).toBe('ready')
  await say('Go on')
  await expect.poll(state, { timeout: 30_000 }).toBe('asking')
  await say('And then')
  const { waiting } = await core('')
  const { entries } = await core('/entries?agent=all')
  const all = [...new Set(evidenceIn(entries)), `${id}/${waiting[0].id}/along-0.txt`]
  const names = all.map((one) => one.split('/')[2]).sort()
  expect(names).toEqual([
    'along-0.txt',
    'along-0.txt',
    'change-1.diff',
    'change-1.diff',
    'output.txt',
  ])
  return all
}

const texts = [/with “Go on”/, /with “And then”/, /\+done/, /\+proposed/, /line\\nline/]
function expectAll(got: string[]) {
  expect(got.filter((text) => text.startsWith('Not given'))).toEqual([])
  for (const text of texts)
    expect(
      got.some((one) => text.test(one)),
      `${text}`,
    ).toBe(true)
}

/** The same words as for a conversation that isn't there. */
async function expectNone(frame: Frame, ids: string[], view = -1) {
  const made = ids.map((id) => id.replace(/^[^/]+/, 'nothing-has-this-id'))
  const [got, unknown] = [await readAll(frame, ids, view), await readAll(frame, made, view)]
  const plain = (all: string[], ids: string[]) =>
    all.map((text, at) => text.replaceAll(ids[at]?.split('/')[0] as string, '<id>'))
  for (const text of got) expect(text).toMatch(/^Not given: /)
  expect(plain(got, ids)).toEqual(plain(unknown, made))
}

test('evidence of a conversation needs both rights, and that of a run only its own', async ({
  page,
  create,
}) => {
  test.setTimeout(120_000)
  const bench = await create({ talk: turns })
  for (const [title, files] of Object.entries(tools))
    for (const [file, text] of Object.entries(files))
      bench.write(`flab/tools/${title.toLowerCase()}/${file}`, text)
  const run = await bench.start('Round totals once')
  await bench.waitFor(run, 'waiting')
  const { url } = await bench.serve(undefined, [])
  const conversation = (await bench.flab('talk', 'Change it', '--no-wait', '--product=shop')).ref
  const ids = await talkedAbout(bench, url, conversation.id)
  const { visits } = await askCore(bench, url, `runs/${run}`)
  const diff = visits[0].evidence.find(({ type }: { type: string }) => type === 'diff').id
  await bench.open(page)

  const evidence = await opened(page, 'Evidence')
  await hasRead(evidence)
  await expectNone(evidence, ids)
  expect(await readAll(evidence, [diff])).toEqual([expect.stringContaining('+right')])

  for (const title of ['Talks', 'Neither']) {
    const frame = await opened(page, title)
    await hasRead(frame)
    const why = 'Not given: Refused: “reads” in extension.yaml doesn’t have flab/evidence.'
    expect(new Set(await readAll(frame, [...ids, diff]))).toEqual(new Set([why]))
  }
  for (const title of ['Both', 'Follows']) {
    const frame = await opened(page, title)
    await hasRead(frame)
    expectAll(await readAll(frame, ids))
    expect(await readAll(frame, [diff])).toEqual([expect.stringContaining('+right')])
  }

  // What it got before the run changed still reads evidence, and the same of it.
  await selectRun(page, /Round totals once/)
  const follows = await opened(page, 'Watcher')
  await hasRead(follows)
  await bench.flab('answer', run, 'accept')
  await hasRead(follows, 2)
  for (const view of [0, -1]) {
    await expectNone(follows, ids, view)
    expect(await readAll(follows, [diff], view)).toEqual([expect.stringContaining('+right')])
  }
})

test('`read` and a list give a tool of yours only the named fields of a conversation', async ({
  page,
  create,
}) => {
  test.setTimeout(120_000)
  const bench = await create({ talk: turns })
  for (const [file, text] of Object.entries(tools.Talks))
    bench.write(`flab/tools/talks/${file}`, text)
  const { url } = await bench.serve(undefined, [])
  const { ref } = await bench.flab('talk', 'Change it', '--no-wait', '--product=shop')
  await talkedAbout(bench, url, ref.id)
  await bench.open(page)
  const frame = await opened(page, 'Talks')
  await hasRead(frame)
  const got = await frame.evaluate((ref) => (window as Tool).views?.at(-1)?.read(ref), ref)

  // Each field that the core gives is here or below, so a new one is somebody's decision.
  const whole = await askCore(bench, url, `conversations/${ref.id}`)
  // `replies` is for Flab’s own notifications, and no tool is given it.
  const { allowed, harness, replies, wanted, came, opened: session, waiting, open, ...rest } = whole
  expect([wanted, came, session.modes, waiting, open]).toEqual([
    'And then',
    'Change the greeting',
    expect.arrayContaining([expect.objectContaining({ mode: 'plan' })]),
    [expect.objectContaining({ text: 'And then', along: [{ title: 'A card' }] })],
    [expect.objectContaining({ request: expect.anything() })],
  ])
  const [message] = waiting
  const [request] = open
  expect(got).toEqual({
    ...rest,
    opened: { at: session.at, mode: session.mode },
    waiting: [{ id: message.id, at: message.at, by: message.by }],
    open: [{ id: request.id, at: request.at, agent: request.agent, kind: 'permission' }],
  })
  expect(got).toMatchObject({ title: 'Change it', state: 'asking', product: 'shop' })
  // The new text of the change, the message that waits, and the name of its card.
  for (const words of ['proposed', 'And then', 'A card'])
    expect(JSON.stringify(got)).not.toContain(words)

  const listed = await frame.evaluate(() =>
    (window as Tool).views?.at(-1)?.list('flab/conversation'),
  )
  const { conversations } = await askCore(bench, url, 'conversations')
  const [{ harness: _, replies: __, wanted: last, came: asked, opened: latest, ...summary }] =
    conversations
  expect([last, asked, latest.modes]).toEqual([wanted, came, session.modes])
  expect(listed).toEqual([{ ...summary, opened: { at: latest.at, mode: latest.mode } }])
})

/** The same, with a field in each object that no tool knows yet. */
function grown(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(grown)
  if (typeof value !== 'object' || value === null) return value
  const all = Object.entries(value).map(([name, one]) => [name, grown(one)])
  return { ...Object.fromEntries(all), added_later: { path: 'later.txt' } }
}

test('a tool of yours gets the named fields inside of a field, and no names of files', async ({
  page,
  create,
}) => {
  test.setTimeout(120_000)
  // The engine goes on with the same script in the second conversation.
  const bench = await create({ talk: [...turns, [{ say: 'There.' }]] })
  for (const title of ['Talks', 'Neither'] as const)
    for (const [file, text] of Object.entries(tools[title]))
      bench.write(`flab/tools/${title.toLowerCase()}/${file}`, text)
  bench.write('shop/notes.txt', 'mine\n')
  const { url } = await bench.serve(undefined, [])
  const begun = (type: string, more = {}) =>
    askCore(bench, url, 'conversations', {
      text: 'Change it',
      product: 'shop',
      key: crypto.randomUUID(),
      place: { type, ...more },
    })
  const { ref: copy } = await begun('copy', { taken: ['notes.txt'] })
  await talkedAbout(bench, url, copy.id)
  const { ref: folder } = await begun('folder')
  const core = (id: string) => askCore(bench, url, `conversations/${id}`)
  await expect.poll(async () => (await core(folder.id)).state, { timeout: 30_000 }).toBe('ready')

  const removed = { at: '2026-12-01T10:00:00Z', files: 2 }
  await page.route(/\/api\/conversations(\/[^/?]+)?(\?|$)/, async (route) => {
    if (route.request().method() !== 'GET') return route.fallback()
    const response = await route.fetch()
    const json = await response.json()
    const left = [{ path: 'left.txt', why: 'It is in use.' }]
    const more = json.place?.type === 'copy' && { copy_removed: { ...removed, left } }
    await route.fulfill({ response, json: grown({ ...json, ...more }) })
  })
  await bench.open(page)
  const frame = await opened(page, 'Talks')
  await hasRead(frame)
  const read = (frame: Frame, ref: Ref) =>
    frame.evaluate(async (ref) => {
      const asked = (window as Tool).views?.at(-1)?.read(ref)
      return asked?.catch((error: Error) => error.message)
    }, ref) as Promise<Record<string, unknown>>

  const inCopy = await core(copy.id)
  expect(inCopy.place).toMatchObject({ type: 'copy', taken: ['notes.txt'] })
  const { type, repository, commit } = inCopy.place
  const { usage, agents, started_by, mode } = inCopy
  const got = await read(frame, copy)
  expect(got).toMatchObject({ title: 'Change it', state: 'asking' })
  // Exactly these, so without what was added inside of them.
  for (const [name, value] of Object.entries({
    place: { type, repository, commit },
    copy_removed: removed,
    usage,
    agents,
    started_by,
    mode,
  }))
    expect(got[name], name).toEqual(value ?? undefined)

  const inFolder = await core(folder.id)
  expect(inFolder.place).toMatchObject({
    type: 'folder',
    changed: ['notes.txt'],
    top: expect.stringMatching(/\/shop$/),
    git: expect.stringMatching(/\/shop\/\.git$/),
  })
  // The repository that the folder is in is for Flab alone.
  const { changed, top, git, ...where } = inFolder.place
  expect((await read(frame, folder)).place).toEqual(where)

  const all = [got, await read(frame, folder)]
  all.push(
    (await frame.evaluate(() =>
      (window as Tool).views?.at(-1)?.list('flab/conversation'),
    )) as Record<string, unknown>,
  )
  for (const words of ['added_later', 'later.txt', 'notes.txt', 'left.txt'])
    expect(JSON.stringify(all)).not.toContain(words)

  const neither = await opened(page, 'Neither')
  await hasRead(neither)
  for (const ref of [copy, folder])
    expect(await read(neither, ref)).toBe(
      'Refused: “reads” in extension.yaml doesn’t have flab/conversation.',
    )
})

for (const title of ['Evidence', 'Both'] as const)
  test(`a preview of a tool reads the same evidence as the tool: ${title}`, async ({
    page,
    create,
  }) => {
    test.setTimeout(120_000)
    const talk = [[shows(title.toLowerCase(), tools[title])], [{ say: 'Read' }]]
    const { bench } = await begin(page, create, talk)
    await done(page, bench, 1)
    const { conversations } = await askCore(bench, new URL(page.url()).origin, 'conversations')
    const { id } = conversations[0].ref
    const core = (path: string, body?: object) =>
      askCore(bench, new URL(page.url()).origin, `conversations/${id}${path}`, body)
    const along = [{ title: 'A card', text: 'What is on it' }]
    await core('/messages', { text: 'Look', key: crypto.randomUUID(), along })
    await done(page, bench, 2)
    const { entries } = await core('/entries?agent=all')
    const ids = evidenceIn(entries)
    expect(ids).toHaveLength(1)

    await mine(page)
    await large(page)
    const region = page.getByRole('region', { name: 'Preview', exact: true })
    const frame = await (await region.getByTitle(title).elementHandle())?.contentFrame()
    if (!frame) throw new Error('The preview has no frame')
    await expect(frame.locator('body')).toHaveText('ready')
    await hasRead(frame)
    if (title === 'Evidence') await expectNone(frame, ids)
    else expect(await readAll(frame, ids)).toEqual([expect.stringContaining('What is on it')])
  })
