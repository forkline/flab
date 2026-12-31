/** The rules for what came out since the person looked. See `tool/src/since.ts`. */
import type {
  ConnectionAgents,
  Run,
  RunSummary,
  Ticket,
  TicketChange,
  Work,
} from '@forkline/flab-tool'
import { expect, test } from '@playwright/test'
import type { Listener, Reader, Source } from '../shell/src/api.ts'
import { createData } from '../shell/src/data.ts'
import { needsYou, readFacts } from '../tool/src/attention.ts'
import { stateWord } from '../tool/src/checked.ts'
import { type SinceFacts, sinceYouLooked } from '../tool/src/since.ts'

const day = 86_400_000
const now = new Date(2026, 11, 24, 10, 0).getTime()
const since = now - day
const at = (time: number) => new Date(time).toISOString()
const fresh = at(now - 3_600_000)
const old = at(now - 5 * day)
const ref = <K extends string>(kind: K, id: string) => ({ connection: 'local', kind, id })
const address = 'https://github.com/acme/shop'

const work = (id: string, more: Partial<Work> = {}) =>
  ({
    ref: ref('flab/work', id),
    title: `Item ${id}`,
    state: 'open',
    created: old,
    changed: old,
    ...more,
  }) as Work
const run = (id: string, state: string, more: Partial<RunSummary> = {}) =>
  ({
    ref: ref('flab/run', id),
    title: `Run ${id}`,
    state,
    created: old,
    ...(state === 'finished' && { ended: fresh, result: 'succeeded' }),
    ...more,
  }) as RunSummary
const detail = (id: string, branch: string | null, visits: [string, string][] = []) =>
  [
    id,
    {
      ref: ref('flab/run', id),
      result: 'succeeded',
      branch: branch ? { name: branch, commit: 'c'.repeat(40) } : null,
      stages: [{ name: 'build', type: 'worker', checks: ['test'] }],
      visits: visits.map(([stage, outcome]) => ({ stage, outcome })),
    } as unknown as Run,
  ] as const
const pull = (n: number, change: Partial<TicketChange> = {}, more: Partial<Ticket> = {}) =>
  ({
    ref: ref('flab/ticket', `acme/shop#${n}`),
    id: `acme/shop#${n}`,
    type: 'change',
    title: `Pull ${n}`,
    url: `${address}/pull/${n}`,
    state: change.state && change.state !== 'open' ? 'closed' : 'open',
    opened: fresh,
    changed: fresh,
    changes: [{ id: `acme/shop#${n}`, url: `${address}/pull/${n}`, state: 'open', ...change }],
    ...more,
  }) as Ticket
const agents = (...rows: object[]): ConnectionAgents[] => [
  {
    ref: ref('flab/connection', 'cloud'),
    title: 'Forkline',
    state: 'ready',
    at: fresh,
    back_days: 2,
    agents: rows as ConnectionAgents['agents'],
  },
]
const agent = (id: string, state: string, more: object = {}) => ({
  id,
  ref: { connection: 'cloud', kind: 'flab/agent', id },
  title: `Agent ${id}`,
  state,
  ended: fresh,
  ...more,
})
const reported = (n: number) => ({
  reports: [{ what: 'pull_request', url: `${address}/pull/${n}` }],
})

const came = (facts: SinceFacts) => sinceYouLooked(facts, since, now)

test('a run, a pull request, an agent and a work item of one thing are one row', () => {
  const facts: SinceFacts = {
    works: [
      work('w', { title: 'Round to the cent', links: [{ url: `${address}/pull/7`, title: '' }] }),
    ],
    runs: [run('a', 'finished', { work: ref('flab/work', 'w') })],
    details: new Map([detail('a', 'flab/a', [['build', 'passed']])]),
    tickets: [
      pull(
        7,
        { state: 'merged', checks: 'passed' },
        { made_by: 'forkline', made_by_from: 'report' },
      ),
    ],
    agents: agents(agent('f', 'done', reported(7))),
  }
  const { rows, nothing } = came(facts)
  expect(nothing).toEqual([])
  expect(rows).toHaveLength(1)
  expect(rows[0]).toMatchObject({
    title: 'Round to the cent',
    state: 'Merged',
    url: `${address}/pull/7`,
  })
  expect(rows[0]?.said.join(' · ')).toBe(
    'acme/shop#7 was merged · Made by Forkline · Checks passed on GitHub · The run succeeded · branch flab/a · Flab’s checks passed · Forkline says done',
  )
})

test('the run and its pull request are one by the branch that Flab left, and never by a title', () => {
  const same = { title: 'The same title' }
  const facts: SinceFacts = {
    runs: [run('a', 'finished', same), run('b', 'finished', same)],
    tickets: [pull(1, {}, { ...same, made_by_run: 'a' })],
  }
  expect(
    came(facts)
      .rows.map(({ key }) => key)
      .sort(),
  ).toEqual(['run a', 'run b'].sort())
})

test('every combination of facts is in one of the two lists, and never in both', () => {
  const runs = [undefined, 'waiting', 'unknown', 'running', 'queued', 'finished']
  const talks = [undefined, 'asking', 'working', 'ready', 'interrupted']
  const pulls = [undefined, 'open', 'review', 'checks', 'merged', 'closed']
  const there = [undefined, 'asking', 'working', 'done', 'failed', 'stopped']
  let compared = 0
  for (const runState of runs) {
    for (const talk of talks) {
      for (const change of pulls) {
        for (const agentState of there) {
          const item = work('w', { links: [{ url: `${address}/pull/1`, title: '' }] })
          const ofItem = { work: ref('flab/work', 'w') }
          const facts: SinceFacts = {
            works: [item],
            runs: runState ? [run('a', runState, ofItem)] : [],
            conversations: talk
              ? [
                  {
                    ref: ref('flab/conversation', 'c'),
                    title: 'Talk',
                    state: talk as 'ready',
                    changed: fresh,
                    work: 'w',
                    ...((talk === 'ready' || talk === 'working') && { answered: fresh }),
                  },
                ]
              : [],
            tickets: change
              ? [
                  pull(1, {
                    state: change === 'merged' || change === 'closed' ? change : 'open',
                    ...(change === 'review' && { asks_me: true }),
                    ...(change === 'checks' && { mine: true, checks: 'failed' }),
                  }),
                ]
              : [],
            agents: agentState
              ? agents(
                  agent('f', agentState, {
                    ...reported(1),
                    ...(agentState === 'stopped' && { word: 'stopped' }),
                  }),
                )
              : [],
          }
          const needs = needsYou(facts, now).map(({ key }) => key)
          const { rows, nothing } = came(facts)
          const here = [...rows, ...nothing].map(({ key }) => key)
          const asks =
            runState === 'waiting' ||
            runState === 'unknown' ||
            talk === 'asking' ||
            talk === 'interrupted' ||
            change === 'review' ||
            change === 'checks' ||
            agentState === 'asking' ||
            agentState === 'stopped'
          const cameOut =
            runState === 'finished' ||
            talk === 'ready' ||
            talk === 'working' ||
            change !== undefined ||
            agentState === 'done' ||
            agentState === 'failed'
          const what = { runState, talk, change, agentState }
          expect({ what, needs, here }).toEqual({
            what,
            needs: asks ? ['work w'] : [],
            here: !asks && cameOut ? ['work w'] : [],
          })
          compared++
        }
      }
    }
  }
  expect(compared).toBe(6 * 5 * 6 * 6)
})

const checkOf = (state: string, more: Partial<RunSummary> = {}) =>
  run('a', state, {
    factory: 'flab/check@0.0.0',
    ...(state === 'finished' && { checked_here: 'passed' }),
    of: {
      repository: 'github.com/acme/shop',
      ref: 'refs/pull/1/head',
      commit: 'c'.repeat(40),
      url: `${address}/pull/1`,
      opened_by: 'robin',
      from: 'outside',
    },
    ...more,
  })

test('a check of a branch says what was checked, and is one row with its pull request', () => {
  const alone = came({ runs: [checkOf('finished')] })
  expect(alone.nothing).toEqual([])
  expect(alone.rows.map(({ said, state }) => ({ said, state }))).toEqual([
    { said: ['Checks passed here, of robin’s pull request'], state: 'passed' },
  ])
  const both = came({ runs: [checkOf('finished')], tickets: [pull(1)] })
  expect(both.rows.map(({ said }) => said)).toEqual([
    ['acme/shop#1 was opened', 'Checks passed here, of robin’s pull request'],
  ])
})

test('a check and its pull request are never in both lists, and never in neither', () => {
  for (const state of ['waiting', 'unknown', 'finished']) {
    for (const change of ['open', 'review', 'checks', 'merged']) {
      const facts: SinceFacts = {
        runs: [checkOf(state)],
        tickets: [
          pull(1, {
            state: change === 'merged' ? 'merged' : 'open',
            ...(change === 'review' && { asks_me: true }),
            ...(change === 'checks' && { mine: true, checks: 'failed' }),
          }),
        ],
      }
      const needs = needsYou(facts, now).length
      const { rows, nothing } = came(facts)
      const what = { state, change }
      expect({ what, both: needs + rows.length + nothing.length }).toEqual({ what, both: 1 })
    }
  }
})

test('a conversation is a row until it is opened again, with the files of its last turn', () => {
  const talk = (more: object) =>
    came({
      conversations: [
        {
          ref: ref('flab/conversation', 'c'),
          title: 'Why?',
          state: 'ready',
          changed: fresh,
          ...more,
        },
      ],
    }).rows
  expect(talk({ answered: fresh, files: 2 })[0]?.said).toEqual(['Answered, 2 files changed'])
  expect(talk({ answered: fresh })[0]?.said).toEqual(['Answered'])
  expect(talk({ answered: fresh, opened: at(now) })).toEqual([])
  expect(talk({ answered: fresh, opened: at(now - 2 * 3_600_000) })).toHaveLength(1)
  expect(talk({ answered: old })).toEqual([])
  expect(talk({})).toEqual([])
})

test('what left nothing is apart, and what nobody could read is not said to be nothing', () => {
  const facts: SinceFacts = {
    runs: [run('a', 'finished'), run('b', 'finished'), run('c', 'finished', { result: 'failed' })],
    details: new Map([detail('a', null), detail('c', null)]),
    agents: agents(
      agent('quiet', 'done'),
      agent('said', 'done', { reports: [{ what: 'result', text: 'It is fine' }] }),
      // Workers are part of their run.
      agent('w', 'done', { parent: { connection: 'cloud', id: 'quiet' } }),
    ),
  }
  const { rows, nothing } = came(facts)
  expect(nothing.map(({ key }) => key).sort()).toEqual(['agent cloud/quiet', 'run a'])
  expect(rows.map(({ key }) => key).sort()).toEqual(['agent cloud/said', 'run b', 'run c'])
})

test('several tries are one row, and a long absence has all of it', () => {
  const item = work('w', { closing_suggested_by: ref('flab/run', 'b') })
  const of = { work: ref('flab/work', 'w') }
  const facts: SinceFacts = {
    works: [item],
    runs: [
      run('a', 'finished', { ...of, ended: at(now - 2 * day), result: 'failed' }),
      run('b', 'finished', of),
    ],
  }
  const { rows } = sinceYouLooked(facts, now - 3 * day, now)
  expect(rows).toHaveLength(1)
  expect(rows[0]?.said).toEqual(['The run succeeded', 'the last of 2 runs'])
  expect(rows[0]?.closable?.id).toBe('w')
})

test('a pull request is there when it was opened, merged or closed, and not for a later word', () => {
  const merged = (closed: string) =>
    came({
      tickets: [pull(1, { state: 'merged' }, { opened: old, more: { github: { closed } } })],
    }).rows
  expect(merged(fresh)).toHaveLength(1)
  expect(merged(old)).toEqual([])
  expect(came({ tickets: [pull(1, {}, { opened: old })] }).rows).toEqual([])
})

test('a connection that is gone is said, and since when', async () => {
  const view = {
    list: async (kind: string) => {
      expect(kind).toBe('flab/connection')
      return [
        { ref: ref('flab/connection', 'a'), title: 'Gone', state: 'failed', at: old },
        { ref: ref('flab/connection', 'b'), title: 'Busy', state: 'ready', wait_until: fresh },
        { ref: ref('flab/connection', 'c'), title: 'Slow', state: 'asking', asking: true },
        { ref: ref('flab/connection', 'd'), title: 'Fine', state: 'ready', at: fresh },
      ]
    },
    query: async () => ({ rows: [], connections: [] }),
  } as unknown as Parameters<typeof readFacts>[0]
  const { gaps } = await readFacts(view, ['flab/connection'])
  expect(gaps).toMatch(/“Gone” didn’t answer since .*, so something may be missing\./)
  expect(gaps).toContain('“Busy” asked Flab to wait until ')
  expect(gaps).toContain('Flab is still asking “Slow”.')
  expect(gaps).not.toContain('Fine')
})

/**
 * A page that is on the screen, for what looks every few seconds. That sees only the next time that
 * nobody reads any more. So this waits until then, or it would look in the middle of another test.
 */
function pageOnScreen() {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'document')
  let stops = () => {}
  const stopped = new Promise<void>((resolve) => (stops = resolve))
  Object.assign(globalThis, {
    document: { visibilityState: 'visible', addEventListener() {}, removeEventListener: stops },
  })
  return async () => {
    await stopped
    if (had) Object.defineProperty(globalThis, 'document', had)
    else Reflect.deleteProperty(globalThis, 'document')
  }
}

/**
 * A page in the back, for what looks at connections every few seconds. Giving it back waits for the
 * last look, which finds that nobody reads any more, or it would come in the middle of another test.
 */
function pageInTheBack() {
  const had = Object.getOwnPropertyDescriptor(globalThis, 'document')
  let looked = () => {}
  const document = {
    get visibilityState() {
      looked()
      return 'hidden'
    },
  }
  Object.assign(globalThis, { document })
  return async (readers: Reader[]) => {
    for (const reader of readers) reader.close()
    await new Promise<void>((resolve) => (looked = resolve))
    if (had) Object.defineProperty(globalThis, 'document', had)
    else Reflect.deleteProperty(globalThis, 'document')
  }
}

test('a connection is asked only while somebody has it on the screen', async () => {
  let core: Listener | undefined
  let asked = 0
  let isSeen = false
  const source = {
    async list(_: string, of: unknown) {
      if (of) asked++
      return [{ ref: ref('flab/connection', 'a'), title: 'Cloud' }]
    },
    follow(listener: Listener) {
      core = listener
      listener.connection('live')
      return () => {}
    },
  } as unknown as Source
  const giveBack = pageOnScreen()
  const data = createData(source)
  const within = ref('flab/within', '300')
  const reader = data.reader(
    'flab',
    () => {},
    () => isSeen,
  )
  const first = (await reader.list('flab/connection', within)) as { state: string }[]
  // Nobody takes this for "nothing there".
  expect(first[0]?.state).toBe('asking')
  core?.changed('connection.changed', ref('flab/connection', 'a'))
  await new Promise((resolve) => setTimeout(resolve, 2_500))
  expect(asked).toBe(0)
  isSeen = true
  await expect.poll(() => asked, { timeout: 5_000 }).toBe(1)
  // And not again before its time.
  await new Promise((resolve) => setTimeout(resolve, 2_500))
  expect(asked).toBe(1)
  reader.close()
  await giveBack()
})

test('after a change, the page asks for a few of many answers at a time', async () => {
  let core: Listener | undefined
  let [now, most, asked] = [0, 0, 0]
  const answers =
    <T>(gives: T) =>
    async () => {
      asked++
      most = Math.max(most, ++now)
      await new Promise((resolve) => setTimeout(resolve, 5))
      now--
      return gives
    }
  const source = {
    query: answers({ rows: [], more: 0, missing: [] }),
    list: answers([]),
    read: answers({}),
    follow(listener: Listener) {
      core = listener
      listener.connection('live')
      return () => {}
    },
  } as unknown as Source
  const ways: Record<string, (reader: Reader, n: number) => Promise<unknown>> = {
    query: (reader, n) => reader.query({ from: 'flab/run', limit: n + 1 }),
    list: (reader, n) => reader.list('flab/run', ref('flab/product', `p${n}`)),
    read: (reader) => reader.read(ref('flab/run', 'r1')),
  }
  const giveBack = pageInTheBack()
  const data = createData(source)
  for (const [way, get] of Object.entries(ways)) {
    const reader = data.reader('flab', () => {})
    const count = way === 'read' ? 1 : 100
    for (let n = 0; n < count; n++) await get(reader, n)
    ;[most, asked] = [0, 0]
    core?.changed('run.changed', ref('flab/run', 'r1'))
    await expect.poll(() => asked, way).toBe(count)
    expect(most, way).toBeLessThanOrEqual(20)
    reader.close()
  }
  // And all of them together, with some that are asked elsewhere.
  const reader = data.reader('flab', () => {})
  for (let n = 0; n < 50; n++) {
    await ways.query?.(reader, n)
    await ways.list?.(reader, n)
    await reader.list('flab/connection', ref('flab/conversation', `c${n}`))
  }
  ;[most, asked] = [0, 0]
  core?.reset()
  await expect.poll(() => asked).toBe(150)
  expect(most).toBeLessThanOrEqual(20)
  await giveBack([reader])
})

/** Reads whatever `hangs` says never come back. Counts what is on its way, by where it goes. */
function slowly() {
  let core: Listener | undefined
  const going = { here: 0, there: 0 }
  const seen: string[] = []
  const state = { hangs: (_id: string) => false, version: 0 }
  const source = {
    async list(kind: string, of: { id: string } | null) {
      const id = of?.id ?? ''
      const where = kind === 'flab/connection' ? 'there' : 'here'
      seen.push(id)
      going[where]++
      if (state.hangs(id)) await new Promise(() => {})
      await new Promise((resolve) => setTimeout(resolve, 1))
      going[where]--
      return [state.version]
    },
    follow(listener: Listener) {
      core = listener
      listener.connection('live')
      return () => {}
    },
  } as unknown as Source
  const here = (reader: Reader, id: string) => reader.list('flab/run', ref('flab/product', id))
  const there = (reader: Reader, id: string) =>
    reader.list('flab/connection', ref('flab/conversation', id))
  /** Everything may have changed, and has. */
  const change = () => {
    seen.length = 0
    state.version++
    core?.reset()
  }
  return { data: createData(source), state, going, seen, here, there, change }
}

test('after a change, connections that hang hold up nothing else', async () => {
  const giveBack = pageInTheBack()
  const { data, state, going, here, there, change } = slowly()
  let told = 0
  const slow = data.reader('flab', () => {})
  for (let n = 0; n < 30; n++) {
    await there(slow, `c${n}`)
    await here(
      data.reader('flab', () => told++),
      `p${n}`,
    )
  }
  state.hangs = (id) => id.startsWith('c')
  change()
  await expect.poll(() => told).toBe(30)
  expect(going).toEqual({ here: 0, there: 5 })
  await giveBack([slow])
})

test('after a change, nothing that tools read holds up what Flab shows', async () => {
  const giveBack = pageInTheBack()
  const { data, state, going, seen, here, there, change } = slowly()
  const told: string[] = []
  const reader = (what: string, isTool: boolean) =>
    data.reader(isTool ? ['flab/run'] : 'flab', () => told.push(what))
  const ofTool = reader('tool', true)
  for (let n = 0; n < 100; n++) {
    await here(ofTool, `t${n}`)
    await there(ofTool, `t${n}`)
  }
  await here(reader('run', false), 'mine')
  await there(reader('connection', false), 'mine')
  state.hangs = (id) => id.startsWith('t')
  change()
  await expect.poll(() => told.toSorted()).toEqual(['connection', 'run'])
  // A browser has six connections to Flab.
  expect(going.here + going.there).toBeLessThanOrEqual(4)

  // What a tool waits for in its turn is Flab's as soon as Flab shows it too.
  expect(seen).not.toContain('t99')
  state.hangs = (id) => id.startsWith('t') && id !== 't99'
  await here(reader('both', false), 't99')
  change()
  await expect.poll(() => told).toContain('both')
  await giveBack([ofTool])
})

test('evidence for a tool is of runs only, unless it reads conversations too', async () => {
  const asked: unknown[] = []
  const source = {
    async read(ref: { id: string }, _: number, onlyOfRuns: boolean) {
      asked.push([ref.id, onlyOfRuns])
    },
    follow: () => () => {},
  }
  const data = createData(source as unknown as Source)
  const reads: Record<string, 'flab' | string[]> = {
    tool: ['flab/evidence'],
    both: ['flab/evidence', 'flab/conversation'],
    none: [],
    page: 'flab',
  }
  for (const [id, kinds] of Object.entries(reads)) {
    const reader = data.reader(kinds, () => {})
    await reader.read({ connection: 'local', kind: 'flab/evidence', id })
    reader.close()
  }
  expect(asked).toEqual([
    ['tool', true],
    ['both', false],
    ['none', true],
    ['page', false],
  ])
})

test('no tool has a connection asked more often than once in a minute', async () => {
  const asked: unknown[] = []
  const source = {
    async list(_: string, of: { id: string } | null) {
      asked.push(of?.id)
      return []
    },
    follow(listener: Listener) {
      listener.connection('live')
      return () => {}
    },
  } as unknown as Source
  const giveBack = pageOnScreen()
  const reader = createData(source).reader('flab', () => {})
  for (const id of ['0', '0.001', '-1', 'now', '1', '59'])
    await reader.list('flab/connection', ref('flab/within', id))
  await new Promise((resolve) => setTimeout(resolve, 4_500))
  expect(asked).toEqual(['60'])
  await reader.list('flab/connection', ref('flab/within', '300'))
  expect(asked).toEqual(['60', '300'])
  reader.close()
  await giveBack()
})

test('a run that only checked is not said to have succeeded', () => {
  const run = {
    state: 'finished',
    result: 'succeeded',
    factory: 'flab/check@0',
    of: {},
  } as RunSummary
  expect(stateWord({ ...run, checked_here: 'passed' })).toBe('checks passed')
  expect(stateWord({ ...run, checked_here: 'unknown' })).toBe('checks not known')
  expect(stateWord({ ...run, result: 'failed', checked_here: 'failed' })).toBe('failed')
  expect(stateWord({ ...run, factory: 'feature@0' })).toBe('succeeded')
})
