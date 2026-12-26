import { type Block, type BlockOptions, createBlock } from './block.ts'
import { make, setText } from './dom.ts'
import { amountOf, type Format, format } from './format.ts'

/** `null` is a value that nobody reported. It's shown as unknown, never as zero. */
export type NumberData = Amount | { value: Amount; before?: Amount; note?: string }
type Amount = number | { amount: number; currency: string } | null

export interface NumberOptions extends BlockOptions, Format {
  /** What `before` stands for, such as `yesterday`. */
  before?: string
  /** Which way is good. Without it a change is neither good nor bad. */
  better?: 'lower' | 'higher'
}

/** One value with a label and a comparison. */
export function number(
  place: Element,
  options: NumberOptions = {},
): Block<NumberData, NumberOptions> {
  const body = make('dl')
  const label = make('dt', 'flab-quiet flab-small')
  const value = make('dd', 'flab-value')
  const compared = make('dd', 'flab-small flab-quiet')
  const words = make('span')
  const verdict = make('span', 'flab-pill')
  const note = make('dd', 'flab-small flab-quiet')
  compared.append(words, verdict)
  body.append(label, value, compared, note)

  return createBlock<NumberData, NumberOptions>(place, 'number', style, options, {
    body,
    draw(data, options) {
      const full = data !== null && typeof data === 'object' && 'value' in data
      const now = full ? data : { value: data as Amount }
      setText(label, options.label ?? 'Value')
      label.classList.toggle('flab-hidden-words', !options.label)
      setText(value, capital(format(now.value, options)))
      value.classList.toggle('flab-unknown', amountOf(now.value) === undefined)

      const change = compare(now.value, now.before, options)
      compared.hidden = !change
      setText(words, change?.words ?? '')
      verdict.hidden = !change?.verdict
      setText(verdict, change?.verdict ?? '')
      verdict.dataset.tone = change?.verdict === 'Better' ? 'good' : 'attention'
      note.hidden = !now.note
      setText(note, now.note ?? '')
    },
  })
}

function compare(value: Amount, before: Amount | undefined, options: NumberOptions) {
  if (before === undefined) return
  const then = options.before ?? 'before'
  const from = amountOf(before)
  const to = amountOf(value)
  if (from === undefined || to === undefined) {
    return {
      words:
        from === undefined ? `${capital(then)} is unknown` : `${format(before, options)} ${then}`,
    }
  }
  if (
    typeof before === 'object' &&
    typeof value === 'object' &&
    before?.currency !== value?.currency
  ) {
    return { words: `${format(before, options)} ${then}` }
  }
  if (from === to) return { words: `Same as ${then}` }
  const size = Math.abs(to - from)
  // Further apart than the largest number that there is.
  if (!Number.isFinite(size)) return { words: `${format(before, options)} ${then}` }
  const written = format(
    typeof before === 'object' && before ? { ...before, amount: size } : size,
    options,
  )
  const share = from > 0 ? ` (${format(size / from, { format: 'percent' })})` : ''
  const verdict =
    options.better && ((options.better === 'higher') === to > from ? 'Better' : 'Worse')
  return { words: `${written}${share} ${to > from ? 'more' : 'less'} than ${then}`, verdict }
}

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)

const style = `
.flab-number .flab-value {
  font-family: var(--flab-type-title); font-size: 30px; font-weight: 600; letter-spacing: -0.02em; line-height: 1.3;
  font-variant-numeric: tabular-nums;
}
.flab-number .flab-unknown { color: var(--flab-text-quiet); }
.flab-number dd .flab-pill { margin-left: 8px; }
`
