/** How keys are written, and which ones count. */
import { expect, test } from '@playwright/test'
import { ACTIONS, type ActionId, chordOf, readChord, refusal, resolve } from '../shell/src/keys.ts'

const pressed = (key: string, more: Partial<KeyboardEvent> = {}) =>
  chordOf({ key, code: '', ...more } as KeyboardEvent)

test('a press and what somebody wrote come to the same words', () => {
  for (const [event, written] of [
    [pressed('k', { ctrlKey: true }), 'Ctrl+K'],
    [pressed('k', { metaKey: true }), 'ctrl+k'],
    [pressed('P', { ctrlKey: true, shiftKey: true }), 'Shift+Ctrl+p'],
    // With Alt, a Mac types another sign.
    [pressed('˜', { altKey: true, code: 'KeyN' }), 'Alt+N'],
    [pressed('!', { ctrlKey: true, shiftKey: true, code: 'Digit1' }), 'Ctrl+Shift+1'],
    [pressed('^', { ctrlKey: true, code: 'Backquote' }), 'Ctrl+`'],
    [pressed('+', { ctrlKey: true }), 'Ctrl++'],
    [pressed('f4'.toUpperCase()), 'f4'],
    [pressed(' ', { ctrlKey: true }), 'Ctrl+space'],
  ] as const) {
    expect(readChord(written)).toBe(event)
  }
  // ⌘ and the key above Tab is the Mac's.
  expect(pressed('`', { metaKey: true, code: 'Backquote' })).toBe('Meta+`')
  for (const broken of ['', 'Ctrl', 'Ctrl+', 'Cmd+K', 'Ctrl+Ctrl+K', 'Ctrl+KK', 'Ctrl K'])
    expect(readChord(broken), broken).toBeUndefined()
})

test('each action has its usual keys, which can always be used, and no two the same', () => {
  const usual = Object.entries(ACTIONS) as [ActionId, { usual: string }][]
  for (const [id, { usual: chord }] of usual) {
    expect(readChord(chord)).toBe(chord)
    expect(refusal(chord, id)).toBeUndefined()
  }
  expect(new Set(usual.map(([, action]) => action.usual)).size).toBe(usual.length)
})

test('what typing and the browser need is refused', () => {
  const refused = [
    ...['A', 'Shift+A', 'F5', 'F12', 'Tab', 'Escape', 'Ctrl+Enter', 'Alt+ArrowLeft', 'Ctrl+Space'],
    ...['Ctrl+W', 'Ctrl+T', 'Ctrl+N', 'Ctrl+L', 'Ctrl+R', 'Ctrl+F', 'Ctrl+P', 'Ctrl+S'],
    ...['Ctrl+1', 'Ctrl++', 'Ctrl+Shift+T', 'Ctrl+Shift+I', 'Alt+D', 'Alt+F4', 'Ctrl+F4'],
    ...['Ctrl+C', 'Ctrl+V', 'Ctrl+Z', 'Ctrl+Shift+V', 'Ctrl+Alt+E', 'Meta+`'],
  ]
  for (const chord of refused) expect(refusal(chord, 'commands'), chord).toBeTruthy()
  for (const chord of ['Ctrl+B', 'Ctrl+Shift+P', 'Alt+N', 'F2', 'F9', 'Ctrl+`', 'Ctrl+.'])
    expect(refusal(chord, 'commands'), chord).toBeUndefined()
})

test('of two actions with the same keys, one goes back to its usual ones', () => {
  const both = resolve({ commands: 'Alt+N', new_work: 'Alt+N' })
  expect([both.keys.commands, both.keys.new_work]).toEqual(['Alt+N', 'Ctrl+I'])
  expect(both.problems).toEqual(['“New work item”: Alt+N is taken by “Commands”. Ctrl+I counts.'])

  // The usual keys of another, which it doesn't have any more.
  const swapped = resolve({ commands: 'Ctrl+I', new_work: 'Ctrl+K' })
  expect([swapped.keys.commands, swapped.keys.new_work]).toEqual(['Ctrl+I', 'Ctrl+K'])
  expect(swapped.problems).toEqual([])

  // Going back can run into a third.
  const chain = resolve({ commands: 'Ctrl+I', arrange_undo: 'Ctrl+K' })
  expect(chain.keys.commands).toBe('Ctrl+K')
  expect(chain.keys.new_work).toBe('Ctrl+I')
  expect(chain.keys.arrange_undo).toBe('Ctrl+Z')
  expect(chain.problems).toHaveLength(2)
  expect([...chain.changed]).toEqual([])

  expect(resolve(null).problems).toEqual([])
  expect(resolve([]).problems).toHaveLength(1)
  expect(resolve(JSON.parse('{"__proto__": "Ctrl+B"}')).problems).toHaveLength(1)
})
