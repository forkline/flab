/** The rules for what needs you, and when something comes back. See `tool/src/attention.ts`. */
import type { RunSummary, Ticket, TicketChange, Work } from '@forkline/flab-tool'
import { expect } from '@playwright/test'
import { progressOf } from '../../examples/tools/tickets/progress.ts'
import { comesBack, isForgotten, needsYou, readFacts } from '../tool/src/attention.ts'
import { startOfDay } from '../tool/src/when.ts'
import { test } from './pressing.ts'

// The draft imports what every tool can, and that expects a page around it.
globalThis.addEventListener ??= () => {}
const { draftOf, wasClosedToday } = await import('../tools/day-end/src/draft.ts')

const day = 86_400_000
const now = new Date(2026, 11, 24, 10, 0).getTime()
const at = (time: number) => new Date(time).toISOString()
const ref = <K extends string>(kind: K, id: string) => ({ connection: 'local', kind, id })
const url = (id: string) => `https://git.example/${id}`

const work = (id: string, more: Partial<Work> = {}) =>
  ({
    ref: ref('flab/work', id),
    title: `Item ${id}`,
    text: `Item ${id}`,
    state: 'open',
    created: at(now - day),
    changed: at(now - day),
    ...more,
  }) as Work
const run = (id: string, state: string, more: Partial<RunSummary> = {}) =>
  ({
    ref: ref('flab/run', id),
    title: `Run ${id}`,
    state,
    created: at(now - 3_600_000),
    ...more,
  }) as RunSummary
const ticket = (id: string, changes: Partial<TicketChange>[], more: Partial<Ticket> = {}) =>
  ({
    ref: ref('flab/ticket', id),
    title: `Ticket ${id}`,
    url: url(id),
    state: 'open',
    changed: at(now - day),
    changes: changes.map((change, n) => ({
      id: `${id}!${n}`,
      url: url(`${id}/${n}`),
      state: 'open',
      ...change,
    })),
    ...more,
  }) as Ticket
const fromTicket = (id: string) =>
  ({ source: { ...ref('flab/ticket', id), url: url(id) } }) as Partial<Work>

test('a ticket, its work item and its runs are one row, with the most urgent reason', () => {
  const needs = needsYou(
    {
      works: [work('w', { ...fromTicket('t'), look_again: '2026-12-23' })],
      runs: [
        run('a', 'waiting', {
          work: ref('flab/work', 'w'),
          question: { text: 'Accept this change?' },
        } as Partial<RunSummary>),
        run('b', 'unknown', { work: ref('flab/work', 'w') }),
      ],
      tickets: [ticket('t', [{ asks_me: true }])],
    },
    now,
  )
  expect(needs).toHaveLength(1)
  expect(needs[0]).toMatchObject({
    title: 'Item w',
    reason: 'asks',
    question: 'Accept this change?',
    ref: { kind: 'flab/run', id: 'a' },
    work: { id: 'w' },
  })
  expect(needs[0]?.others).toEqual([
    'Your review is wanted: t!0',
    'A run stopped half way',
    'To look at again since Wed, 23 Dec 2026',
  ])
  // The row leads to the run, and not to the address of the pull request.
  expect(needs[0]?.url).toBeUndefined()
})

test('the most urgent is first, and whoever waits longest', () => {
  const needs = needsYou(
    {
      works: [work('again', { look_again: '2026-12-20' })],
      runs: [
        run('late', 'waiting', { created: at(now - 1_000) }),
        run('stopped', 'unknown'),
        run('early', 'waiting', { created: at(now - day) }),
        run('fine', 'running'),
        run('over', 'finished'),
      ],
      conversations: [
        {
          ref: ref('flab/conversation', 'c'),
          title: 'C',
          state: 'asking',
          changed: at(now - 5_000),
        },
        {
          ref: ref('flab/conversation', 'old'),
          title: 'Old',
          state: 'interrupted',
          changed: at(now - 8 * day),
        },
      ],
      tickets: [
        ticket('checks', [{ mine: true, checks: 'failed' }]),
        ticket('r', [{ asks_me: true }]),
      ],
    } as Parameters<typeof needsYou>[0],
    now,
  )
  expect(needs.map(({ key }) => key)).toEqual([
    'run early',
    'conversation c',
    'run late',
    `ticket ${url('r')}`,
    'run stopped',
    'work again',
    `ticket ${url('checks')}`,
  ])
})

test('a message that can’t be sent needs you, however old it is', () => {
  const one = (id: string, more: object) => ({
    ref: ref('flab/conversation', id),
    title: id,
    state: 'ready' as const,
    changed: at(now - 30 * day),
    ...more,
  })
  const conversations = [
    // A query says only that it is held, and a list can say it without words.
    one('query', { held: 'yes' }),
    one('list', { held: '', changed: at(now - 20 * day) }),
    one('half way', { held: 'no engine', state: 'interrupted', changed: at(now) }),
    one('asking', { held: 'no engine', state: 'asking' }),
    one('sent', {}),
  ]
  const needs = needsYou({ conversations }, now)
  expect(needs.map(({ key, reason, why }) => [key, reason, why])).toEqual([
    ['conversation asking', 'asks', 'An agent can’t go on without your answer'],
    ['conversation half way', 'stopped', 'Your message wasn’t sent'],
    ['conversation list', 'stopped', 'Your message wasn’t sent'],
    ['conversation query', 'stopped', 'Your message wasn’t sent'],
  ])
})

test('what is under “Needs you” on the board is here too, and nothing else of its tickets', () => {
  const states = ['open', 'merged', 'closed']
  const some = [undefined, true, false]
  const checks = [undefined, 'passed', 'failed', 'running']
  const runs = ['waiting', 'unknown', 'running', 'queued', 'finished', undefined]
  let compared = 0
  for (const ticketState of ['open', 'closed'] as const) {
    for (const state of states) {
      for (const asks_me of some) {
        for (const mine of some) {
          for (const draft of some) {
            for (const check of checks) {
              for (const runState of runs) {
                const change = { state, asks_me, mine, draft, checks: check }
                const one = ticket('t', [change as Partial<TicketChange>], { state: ticketState })
                const ofWork = runState ? [run('a', runState, { work: ref('flab/work', 'w') })] : []
                const facts = { works: [work('w', fromTicket('t'))], runs: ofWork, tickets: [one] }
                const isOnBoard = progressOf(one, ofWork).name === 'Needs you'
                const isHere = needsYou(facts, now).length === 1
                // On the board, a closed ticket is done whatever its run says. Here the run still asks.
                const runAsks = runState === 'waiting' || runState === 'unknown'
                expect({ change, runState, isHere }).toEqual({
                  change,
                  runState,
                  isHere: isOnBoard || runAsks,
                })
                compared++
              }
            }
          }
        }
      }
    }
  }
  expect(compared).toBe(2 * 3 * 27 * 4 * 6)
})

test('a day is for the whole day, and a moment is a moment', () => {
  const back = (look_again: string, then = now) => comesBack(work('w', { look_again }), then)?.when
  const midnight = startOfDay(now)
  expect(back('2026-12-24')).toBe('today')
  expect(back('2026-12-24', midnight)).toBe('today')
  expect(back('2026-12-24', startOfDay(now, 1) - 1)).toBe('today')
  expect(back('2026-12-24', startOfDay(now, 1))).toBe('now')
  expect(back('2026-12-24', midnight - 1)).toBeUndefined()
  const ten = at(now)
  expect(back(ten, now - 1)).toBe('today')
  expect(back(ten, now)).toBe('now')
  // The clock was set back: it's still to come.
  expect(back(ten, now - 2 * day)).toBeUndefined()
  // Written as another text for the same moment.
  const offset = '2026-12-24T23:30:00+14:00[Pacific/Kiritimati]'
  expect(back(offset, Date.parse('2026-12-24T09:30:00Z'))).toBe('now')
  expect(back(offset, Date.parse('2026-12-24T09:29:00Z'))).not.toBe('now')
  // One that is closed never comes back.
  expect(comesBack(work('w', { look_again: '2026-12-01', state: 'closed' }), now)).toBeUndefined()
  // The date that it waits for counts too.
  const waiting = work('w', { waiting_for: { type: 'date', date: '2026-12-23' } } as Partial<Work>)
  expect(comesBack(waiting, now)).toMatchObject({ when: 'now', isWait: true })
})

test('an old item counts after four weeks without anything', () => {
  const old = { created: at(now - 60 * day), changed: at(now - 28 * day) }
  const of = (more: Partial<Work>, runs: RunSummary[] = []) =>
    isForgotten(work('w', { ...old, ...more }), runs, now)
  expect(of({})).toBe(true)
  expect(of({ changed: at(now - 28 * day + 1) })).toBe(false)
  expect(of({ look_again: '2027-02-01' })).toBe(false)
  expect(of({ state: 'closed' })).toBe(false)
  const mine = { work: ref('flab/work', 'w') }
  expect(of({}, [run('a', 'finished', { ...mine, ended: at(now - day) })])).toBe(false)
  expect(of({}, [run('a', 'finished', { ended: at(now - day) })])).toBe(true)
  const long = { ...mine, created: at(now - 50 * day), ended: at(now - 49 * day) }
  expect(of({}, [run('a', 'finished', long)])).toBe(true)
  expect(of({}, [run('a', 'waiting', long)])).toBe(false)
})

test('a source that fails is named, and the others still count', async () => {
  const works = [work('w', { look_again: '2026-12-23' })]
  const view = {
    list: (kind: string) =>
      kind === 'flab/work' ? Promise.resolve(works) : Promise.reject(new Error('no')),
    query: ({ from }: { from: string }) =>
      from === 'flab/ticket'
        ? Promise.resolve({
            rows: [],
            connections: [
              { state: 'ready', title: 'Fine' },
              { state: 'broken', title: 'Ours\u202e' },
              { state: 'asking', title: 'Slow' },
            ],
          })
        : Promise.reject(new Error('no')),
  } as unknown as Parameters<typeof readFacts>[0]
  const kinds = ['flab/work', 'flab/run', 'flab/conversation', 'flab/ticket'] as const
  const { facts, gaps } = await readFacts(view, kinds)
  expect(needsYou(facts, now)).toHaveLength(1)
  expect(facts.runs).toBeUndefined()
  expect(gaps).toContain('the runs')
  expect(gaps).toContain('the conversations')
  expect(gaps).toContain('“Ours')
  expect(gaps).not.toContain('\u202e')
  expect(gaps).toContain('Flab is still asking for the tickets of “Slow”.')
  expect(gaps).not.toContain('Fine')
})

test('the draft of a day has what happened on that day and nothing else', () => {
  const today = at(startOfDay(now) + 1_000)
  const yesterday = at(startOfDay(now) - 1_000)
  const facts = {
    works: [
      work('done', { state: 'closed', changed: today, title: 'Round\nto the <b>cent</b>' }),
      work('changed later', { state: 'closed', changed: today }),
      work('fresh', { created: today, title: 'Fresh' }),
      work('next', { look_again: '2026-12-25', title: 'Next' }),
      work('after', { look_again: '2026-12-26', title: 'After' }),
    ],
    runs: [
      run('new', 'finished', { ended: today, result: 'failed', title: 'New' }),
      run('old', 'finished', { ended: yesterday, result: 'failed', title: 'Old' }),
      run('its', 'finished', {
        ended: today,
        result: 'succeeded',
        title: 'Its',
        work: ref('flab/work', 'done'),
      }),
    ],
  }
  expect(draftOf(facts, new Set(['done']), now)).toBe(`## Thursday 24 December

**Done**
- Round to the <b>cent</b>

**Runs that finished**
- New (failed)

**New**
- Fresh

**Tomorrow**
- Next`)
  expect(draftOf({}, new Set(), now)).toBe('')
  const many = Array.from({ length: 25 }, (_, n) => work(`m${n}`, { created: today }))
  expect(draftOf({ works: many }, new Set(), now)).toContain('- and 5 more')
})

test('an item was closed today only if that was its last change of state', () => {
  const change = (time: number, after?: string) =>
    ({ at: at(time), fields: after ? { state: { after } } : { title: { after: 'x' } } }) as never
  const midnight = startOfDay(now)
  expect(wasClosedToday([change(midnight + 1, 'closed')], now)).toBe(true)
  expect(wasClosedToday([change(midnight - 1, 'closed'), change(now)], now)).toBe(false)
  expect(wasClosedToday([change(now - 9, 'closed'), change(now - 5, 'open')], now)).toBe(false)
  expect(wasClosedToday([], now)).toBe(false)
})
