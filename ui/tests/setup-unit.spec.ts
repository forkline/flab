/** Which engine Setup waits for, and which one it offers. See `docs/decisions/0102`. */
import { expect, test } from '@playwright/test'
import type { ReadyEngine, ReadyState } from '../shell/src/ready.ts'
import { offered, pressToCheck, toDos, undecided } from '../shell/src/setup/todos.ts'

type Known = { rank?: number; ok?: boolean; isUsual?: boolean; title?: string }

function state(engines: Record<string, Known>, named?: string): ReadyState {
  const all = Object.entries(engines).map(([name, { rank, ok, isUsual, title }]) => ({
    name,
    title: title ?? name,
    ...(rank !== undefined && { rank }),
    missing: null,
    default: isUsual ?? false,
    tried: ok === undefined ? null : { ok, at: '2026-12-31T12:00:00Z' },
  }))
  const no = { value: null, set: false }
  const values = {
    'conversation.engine': named ? { value: named, set: true } : no,
    'conversation.model': no,
    'tool_maker.engine': no,
    'tool_maker.model': no,
  }
  return {
    git: { ok: true },
    flab: {},
    engines: all as unknown as ReadyEngine[],
    missing_engines: [],
    products: [{ name: 'shop', folder: '/shop' }],
    settings: { values },
    steps: { talked: false },
  } as unknown as ReadyState
}
const names = (engines: ReadyEngine[]) => engines.map(({ name }) => name)
const isDone = (now: ReadyState, going: string[]) => toDos(now, new Set(going)).length === 0

test('while none is named, one that comes before the usual one is waited for', () => {
  const now = state({ first: { rank: 0 }, second: { rank: 1, ok: true, isUsual: true } })
  expect(names(undecided(now, new Set(['first'])))).toEqual(['first'])
  expect(offered(now, new Set(['first']))?.name).toBe('second')
  expect(isDone(now, ['first'])).toBe(false)
  // Its try is over without an answer.
  expect(offered(now, new Set())).toBeUndefined()
  expect(isDone(now, [])).toBe(true)
})

test('one that comes after the usual one, or that has no rank, changes nothing', () => {
  const now = state({ first: { rank: 0, ok: true, isUsual: true }, second: { rank: 1 }, own: {} })
  expect(undecided(now, new Set(['second', 'own']))).toEqual([])
  expect(offered(now, new Set(['second', 'own']))).toBeUndefined()
  expect(isDone(now, ['second', 'own'])).toBe(true)
})

test('a named one is waited for alone, and another is offered once its own try failed', () => {
  const engines = (ok?: boolean) => ({
    first: { rank: 0, ok: true },
    mine: { isUsual: true, ...(ok !== undefined && { ok }) },
  })
  // Not tried at all, and being tried.
  expect(offered(state(engines(), 'mine'), new Set())).toBeUndefined()
  expect(offered(state(engines(), 'mine'), new Set(['mine']))).toBeUndefined()
  // It failed before, and is being tried again.
  expect(offered(state(engines(false), 'mine'), new Set(['mine']))).toBeUndefined()
  expect(offered(state(engines(false), 'mine'), new Set())?.name).toBe('first')
  expect(isDone(state(engines(true), 'mine'), ['first'])).toBe(true)
})

test('an engine that somebody added is offered if none that Flab knows answered', () => {
  const now = state({ first: { rank: 0, isUsual: true }, own: { ok: true } })
  expect(offered(now, new Set(['first']))?.name).toBe('own')
  expect(isDone(now, ['first'])).toBe(false)
  expect(offered(state({ own: { ok: true } }), new Set())?.name).toBe('own')
})

test('a name on the button shows what can’t be seen', () => {
  expect(pressToCheck(state({ one: { title: 'O\u202ene' } }))).not.toContain('\u202e')
})
