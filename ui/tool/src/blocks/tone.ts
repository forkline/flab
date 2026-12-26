import { make, setAttribute, setText } from './dom.ts'

/** What a state means. `quiet` has no colour of its own. */
export type Tone = 'good' | 'attention' | 'bad' | 'running' | 'quiet'

/** Which words mean what, in addition to the ones Flab knows, such as `{ Restarting: 'attention' }`. */
export interface Tones {
  tones?: Record<string, Tone>
}

const words: [Tone, string][] = [
  ['good', 'succeeded passed approved accept accepted merge merged done finished ready healthy'],
  ['attention', 'waiting unknown changes stuck warning'],
  ['bad', 'failed error rejected'],
  ['running', 'running'],
]
const known = new Map(words.flatMap(([tone, list]) => list.split(' ').map((word) => [word, tone])))

known.set('checks passed', 'good')

export function toneOf(state: string, tones?: Record<string, Tone>): Tone {
  if (tones && Object.hasOwn(tones, state)) return tones[state] as Tone
  return known.get(state.toLowerCase()) ?? 'quiet'
}

/** A state is always a word. The colour only helps to find it. */
export function setPill(pill: HTMLElement, state: string, tones?: Record<string, Tone>) {
  setText(pill, state)
  setAttribute(pill, 'data-tone', toneOf(state, tones))
}

export function makePill(state: string, tones?: Record<string, Tone>) {
  const pill = make('span', 'flab-pill')
  setPill(pill, state, tones)
  return pill
}
