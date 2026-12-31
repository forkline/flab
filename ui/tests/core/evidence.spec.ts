/** Which tools can read evidence: that of runs, and that of conversations. */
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
  views?: { read(ref: Ref): Promise<unknown> }[]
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
