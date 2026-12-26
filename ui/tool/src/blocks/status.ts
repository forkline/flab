import { type Block, type BlockOptions, createBlock } from './block.ts'
import { make } from './dom.ts'
import { setPill, type Tones } from './tone.ts'

export type StatusOptions = BlockOptions & Tones

/** A state as a word with a colour. Sits in a line of text. */
export function status(place: Element, options: StatusOptions = {}): Block<string, StatusOptions> {
  const pill = make('span', 'flab-pill')
  return createBlock<string, StatusOptions>(
    place,
    'status',
    style,
    { empty: 'No state', ...options },
    {
      body: pill,
      isEmpty: (state) => state === null || state === '',
      draw: (state, { label, tones }) => {
        setPill(pill, String(state), tones)
        if (label) pill.prepend(make('span', 'flab-hidden-words', `${label}: `))
      },
    },
  )
}

const style = `
.flab-block.flab-status { container-type: normal; display: inline-block; width: auto; max-width: 100%; vertical-align: middle; }
.flab-status .flab-message { padding: 0; font-size: 13px; }
.flab-status .flab-problem { margin: 0; padding: 6px 11px; font-size: 13px; }
.flab-status .flab-problem p { flex-basis: auto; }
`
