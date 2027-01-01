/** How full a context is, in words. */
import { expect, test } from '@playwright/test'
import { contextOf, fullLine, isOldIn, shareOf } from '../shell/src/talk/context.ts'

const of = (used: number, size = 200_000) => ({ used, size })
const unsure = { used: 190_000, size: 200_000, size_unsure: true as const }

test('a share is only there if the size is known, and never says more than there is', () => {
  expect(shareOf(of(128_000))).toBe(64)
  // Rounded down, so that nothing is full before it is.
  expect(shareOf(of(159_999))).toBe(79)
  expect(shareOf(of(199_999))).toBe(99)
  expect(shareOf(of(0))).toBe(0)
  // An engine can count more than its model has.
  expect(shareOf(of(230_000))).toBe(100)
  for (const nothing of [undefined, unsure, of(5, 0)]) expect(shareOf(nothing)).toBeUndefined()
})

test('it says both numbers, and what is not certain or not known', () => {
  expect(contextOf(of(128_000), 'OpenCode', false)).toEqual({
    main: 'Context: 64% full',
    more: 'OpenCode says that 128,000 of 200,000 tokens are used.',
  })
  expect(contextOf(unsure, 'OpenCode', false)).toEqual({
    main: 'Context: 190,000 tokens used',
    more: 'How much room there is isn’t certain. OpenCode can say 200,000 without knowing it.',
  })
  expect(contextOf({ ...unsure, used: 1 }, 'OpenCode', false).main).toBe('Context: 1 token used')
  for (const nothing of [undefined, of(5, 0)])
    expect(contextOf(nothing, 'OpenCode', true)).toEqual({
      main: 'Context: not known',
      more: 'If OpenCode says how full it is, that comes after a turn.',
    })
  expect(contextOf(of(1), 'OpenCode', true).more).toBe(
    'OpenCode says that 1 of 200,000 tokens are used. That is from when OpenCode last said it, and can have changed since.',
  )
})

test('the line comes from 80 % on, and never from a size that is not certain', () => {
  expect(fullLine(of(159_999), 'OpenCode', false)).toBeUndefined()
  expect(fullLine(of(160_000), 'OpenCode', false)).toBe(
    'The context is 80% full. OpenCode may soon sum up what was said earlier, and details can get lost.',
  )
  expect(fullLine(of(164_000), 'OpenCode', true)).toMatch(
    /^The context was 82% full when OpenCode last said it\./,
  )
  for (const nothing of [undefined, unsure, of(5, 0)])
    expect(fullLine(nothing, 'OpenCode', false)).toBeUndefined()
})

test('a number is an old one while a turn works, and after one that brought no new one', () => {
  for (const state of ['working', 'asking', 'interrupted'] as const)
    expect(isOldIn({ state })).toBe(true)
  expect(isOldIn({ state: 'ready' })).toBe(false)
  // Its reason can be empty.
  expect(isOldIn({ state: 'ready', failed: '' })).toBe(true)
  // The turn ended well, and the engine didn’t say it again.
  const usage = {
    tokens: null,
    cost: null,
    without_agents: 0,
    context: { ...of(1), earlier: true as const },
  }
  expect(isOldIn({ state: 'ready', usage })).toBe(true)
})

test('the name of an engine can’t hide or turn anything', () => {
  const name = 'My\u202e engine'
  for (const text of [
    contextOf(of(1), name, false).more,
    contextOf(unsure, name, false).more,
    contextOf(undefined, name, false).more,
    fullLine(of(200_000), name, false),
  ]) {
    expect(text).toContain('My⟨202E⟩ engine')
    expect(text).not.toContain('\u202e')
  }
})
