/** What was made from a conversation, and its runs as rows of the map of agents. */
import { expect, test } from '@playwright/test'
import { madeFrom, runRows, runsFrom } from '../tool/src/made.ts'
import type { Run } from '../tool/src/model.ts'
import { gathered } from '../tools/conversation/src/gather.ts'

const ref = <K extends string>(kind: K, id: string) => ({ connection: 'local', kind, id })
const at = (time: string) => `2026-01-01T${time}:00Z`

test('takes the work items of this conversation, and all of their runs', async () => {
  const lists = {
    'flab/work': [
      { ref: ref('flab/work', 'mine'), source: { kind: 'flab/conversation', id: 'talk' } },
      { ref: ref('flab/work', 'other'), source: { kind: 'flab/conversation', id: 'else' } },
      { ref: ref('flab/work', 'ticket') },
    ],
    'flab/run': ['mine', 'other', 'mine'].map((work, n) => ({
      ref: ref('flab/run', `r${n}`),
      work: ref('flab/work', work),
    })),
  }
  const reader = { list: async (kind: string) => lists[kind as keyof typeof lists] as never }
  const made = await madeFrom(reader, 'talk')
  expect(made.map(({ work, runs }) => [work.ref.id, runs.map((run) => run.ref.id)])).toEqual([
    ['mine', ['r0', 'r2']],
  ])
})

const run = {
  ref: ref('flab/run', 'r'),
  title: 'Move billing',
  state: 'waiting',
  question: { text: 'Go on?' },
  created: at('08:00'),
  asked: [
    { state: 'asking', from: at('09:00'), to: at('10:00') },
    { state: 'asking', from: at('12:00') },
  ],
  stages: [{ name: 'deploy', type: 'ask' }],
  visits: [
    {
      stage: 'build',
      state: 'waiting',
      started: at('08:00'),
      agents: [
        {
          ref: ref('flab/agent', 'r/build/main'),
          id: 'r/build/main',
          title: 'build',
          state: 'waiting',
          started: at('08:00'),
        },
      ],
    },
    {
      stage: 'deploy',
      state: 'finished',
      outcome: 'yes',
      started: at('11:00'),
      ended: at('11:01'),
    },
    { stage: 'build', state: 'finished', started: at('11:02') },
  ],
} as unknown as Run

test('the rows of a run claim no work while it asked you', () => {
  const [top, stage, decided, again] = runRows(run, ref('flab/agent', 'talk/main'))
  // The question counts once, on the run.
  expect(top).toMatchObject({ kind: 'run', state: 'asking', asks: 'Go on?' })
  expect([stage?.asks, decided?.asks, again?.asks]).toEqual([undefined, undefined, undefined])
  expect(stage?.spans).toEqual([
    { state: 'there', from: at('08:00'), to: at('09:00') },
    { state: 'there', from: at('10:00'), to: at('12:00') },
  ])
  // A person decided there, and nothing worked.
  expect(decided).toMatchObject({ kind: 'step', state: 'done', spans: [] })
  expect(again).toMatchObject({ kind: 'step', title: 'build (2)', state: 'unknown' })
  expect(again && 'spans' in again).toBe(false)
})

test('reads the runs in the order in which they began, and a finished one only once', async () => {
  const work = ref('flab/work', 'mine')
  const summaries = [
    { ref: ref('flab/run', 'late'), work, created: at('11:00'), state: 'running' },
    { ref: ref('flab/run', 'early'), work, created: at('09:00'), state: 'finished' },
    { ref: ref('flab/run', 'broken'), work, created: at('10:00'), state: 'finished' },
  ]
  const read: string[] = []
  const reader = {
    list: async (kind: string) =>
      (kind === 'flab/run'
        ? summaries
        : [{ ref: work, source: { kind: 'flab/conversation', id: 'talk' } }]) as never,
    read: async ({ id }: { id: string }) => {
      read.push(id)
      if (id === 'broken') throw new Error('It is gone.')
      return { ...summaries.find((one) => one.ref.id === id), stages: [], visits: ['whole'] }
    },
  }
  const kept = new Map<string, Run>()
  const runs = await runsFrom(reader, 'talk', kept)
  expect(runs.map((one) => one.ref.id)).toEqual(['early', 'broken', 'late'])
  // The one that can't be read is there, without its stages.
  expect(runs.map((one) => one.visits.length)).toEqual([1, 0, 1])
  read.length = 0
  await runsFrom(reader, 'talk', kept)
  // What goes on is read again, and so is what couldn't be read.
  expect(read).toEqual(['broken', 'late'])
})

test('what comes within a moment is done once, with what came last', async () => {
  const done: number[] = []
  const when: number[] = []
  const work = gathered(100, async (value: number) => {
    done.push(value)
    when.push(performance.now())
  })
  work.ask(1)
  // The first one is done at once.
  await expect.poll(() => done).toEqual([1])
  work.ask(2)
  work.ask(3)
  expect(done).toEqual([1])
  await expect.poll(() => done).toEqual([1, 3])
  // Not before the moment was over, give or take what a timer is early.
  expect((when[1] ?? 0) - (when[0] ?? 0)).toBeGreaterThan(90)
  work.ask(4)
  work.stop()
  work.ask(5)
  await expect.poll(() => done).toEqual([1, 3, 5])
})
