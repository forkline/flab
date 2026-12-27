/**
 * Draws the `flab` blocks of an answer of an agent. Give `answerCode` to `text` as `onCode`. It is
 * apart from `text`, so that a tool that only shows text doesn't carry all blocks.
 */
import { bars } from '../blocks/bars.ts'
import { addSharedStyle } from '../blocks/block.ts'
import { addStyle, make, setText } from '../blocks/dom.ts'
import { line } from '../blocks/line.ts'
import { number } from '../blocks/number.ts'
import { table } from '../blocks/table.ts'
import { type CodeBlock, codeBlock } from '../blocks/text.ts'
import { timeline } from '../blocks/timeline.ts'
import { visibly } from '../visibly.ts'
import { type Asked, type Asking, ask, askStyle } from './ask.ts'
import { digits } from './digits.ts'
import { asksFor, type Lives, madeFrom, panelShow } from './live.ts'
import { plan, planStyle } from './plan.ts'
import { type Drawable, type LiveBlock, leftOut, readCode } from './read.ts'
import { mostAsking, mostLive, oldAfter } from './table.ts'
import { coded } from './words.ts'

export type { Asking } from './ask.ts'
export { type Lives, lives, type Source } from './live.ts'
export { oldAfter } from './table.ts'

/** What each element shows, so that it isn't drawn again when more text comes. */
const drawn = new WeakMap<HTMLElement, string>()
/** Those that ask something. */
const asked = new WeakMap<Element, Asked>()

export interface Answer {
  /** Whether more of the answer can still come. */
  arriving: boolean
  /** How words get into Flab's field. Without it, there is nothing to press. */
  asking?: Asking | undefined
  /** The first message of a person after the answer, if one came. */
  reply?: string | undefined
  /** Asks Flab for the blocks with a `query`. Without it, they are shown as written. */
  live?: Lives | undefined
  /** When the answer was written. */
  written?: string | undefined
}

/** Tells the blocks of an answer that somebody has answered. */
export function answered(place: Element, reply: string | undefined) {
  for (const element of place.querySelectorAll('[data-asks]')) asked.get(element)?.replied(reply)
}

/** The block of an answer that asks. Any further one is shown as written. */
const firstAsking = new WeakMap<Answer, number>()
/** The blocks of an answer that have a `query`. Only so many of them ask. */
const liveOnes = new WeakMap<Answer, Set<number>>()

/**
 * The element for a `flab` block, or nothing for other code. `shown` is what it gave for this block
 * before. Give the same `answer` for all blocks of one answer.
 */
export function answerCode(
  code: CodeBlock,
  answer: Answer,
  shown?: HTMLElement,
): HTMLElement | undefined {
  if (code.language !== 'flab') return
  addSharedStyle()
  addStyle(style + planStyle + askStyle)
  if (code.index === 0) {
    firstAsking.delete(answer)
    liveOnes.delete(answer)
  }
  const reading = readCode(code, answer.arriving)
  if ('drawing' in reading) {
    const old = shown?.dataset.state === 'drawing' ? shown : undefined
    const element = old ?? make('div', 'flab-answered')
    element.dataset.state = 'drawing'
    say(element, reading.drawing)
    return element
  }
  // The same source that is whole, or whose answer has ended, reads the same every time.
  let isFurther = false
  if ('block' in reading && (reading.block.show === 'choice' || reading.block.show === 'form')) {
    isFurther = firstAsking.has(answer)
    if (!isFurther) firstAsking.set(answer, code.index)
  }
  if ('live' in reading) {
    const all = liveOnes.get(answer) ?? new Set<number>()
    liveOnes.set(answer, all)
    isFurther = !all.has(code.index) && all.size >= mostLive
    if (!isFurther) all.add(code.index)
  }
  const sign = `${code.isWhole} ${code.index} ${isFurther} ${code.source}`
  if (shown && drawn.get(shown) === sign) return shown
  const element = make('div', 'flab-answered')
  drawn.set(element, sign)
  if ('why' in reading) {
    element.dataset.state = 'wrong'
    element.append(sentence('flab-why', reading.why), codeBlock(code.source))
  } else if (isFurther || ('live' in reading && !answer.live)) {
    element.dataset.state = 'written'
    const why = !('live' in reading)
      ? 'Only the first question of an answer can be pressed.'
      : isFurther
        ? `An answer can have ${mostLive} blocks that ask Flab, and this is one more.`
        : 'Only in the conversation itself does a block ask Flab.'
    element.append(make('p', 'flab-left', why), codeBlock(code.source))
  } else if ('live' in reading) {
    element.dataset.state = 'drawn'
    element.dataset.live = ''
    liveBlock(element, reading.live, reading.left, code.source, answer)
  } else {
    element.dataset.state = 'drawn'
    block(element, reading.block, reading.left, code.source, answer)
  }
  return element
}

/** A sentence of Flab's, with what is between backticks as code. */
function sentence(className: string, words: string) {
  const element = make('p', className)
  words.split('`').forEach((piece, index) => {
    element.append(index % 2 ? make('code', '', piece) : piece)
  })
  return element
}

function say(element: HTMLElement, { label, lines }: { label?: string; lines: number }) {
  let words = element.firstElementChild as HTMLElement | null
  if (!words) {
    words = make('p', 'flab-drawing')
    words.append('Drawing ', make('bdi'), make('span'))
    element.append(words)
  }
  const [name, rest] = words.children as unknown as [HTMLElement, HTMLElement]
  setText(name, label ?? 'a block')
  name.classList.toggle('flab-named', label !== undefined)
  setText(rest, lines ? `, ${lines} ${lines === 1 ? 'line' : 'lines'}` : '')
}

function block(
  element: HTMLElement,
  data: Drawable,
  left: string[],
  source: string,
  answer: Answer,
) {
  const place = make('div', 'flab-place')
  element.append(heading(data.label), place)
  if (left.length) element.append(sentence('flab-left', leftOut(left)))
  group(element, data.label, 'the agent')
  const foot = make('div', 'flab-from')
  foot.append(make('span', '', 'From the agent'), asWritten(source))
  element.append(foot)
  if (data.show !== 'choice' && data.show !== 'form') return void fill(place, data)
  element.dataset.asks = data.show
  const asks = ask(place, data, answer.asking)
  asked.set(element, asks)
  asks.replied(answer.reply)
}

const heading = (label: string) => coded(make('h3', 'flab-heading'), label)

/** Names the box, with whose it is. */
function group(element: HTMLElement, label: string, from: string) {
  element.setAttribute('role', 'group')
  element.setAttribute('aria-label', `${label.replaceAll('`', '')}, from ${from}`)
}

function asWritten(source: string) {
  const written = make('details')
  written.append(make('summary', '', 'As written'))
  written.addEventListener('toggle', () => {
    if (written.open && written.childElementCount === 1) written.append(codeBlock(source))
  })
  return written
}

/** `at 09:12`, or with the day if that isn't today. */
function when(at: Date) {
  const time = at.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' })
  if (at.toDateString() === new Date().toDateString()) return time
  const day = at.toLocaleDateString('en-GB', { day: 'numeric', month: 'short', year: 'numeric' })
  return `${time} on ${day}`
}

const full = (text: string) => (/[.!?]$/.test(text) ? text : `${text}.`)

/** A block whose rows Flab is asked for, while it is in sight. */
function liveBlock(
  element: HTMLElement,
  data: LiveBlock,
  left: string[],
  source: string,
  answer: Answer,
) {
  const asks = sentence('flab-left flab-asks', asksFor(data))
  const state = make('p', 'flab-left flab-state')
  state.setAttribute('role', 'status')
  const place = make('div', 'flab-place')
  const notes = make('p', 'flab-left flab-notes')
  const now = make('button', 'flab-now', 'Show how it is now')
  now.type = 'button'
  now.hidden = true
  notes.hidden = true
  element.append(heading(data.label), asks, state, now, place, notes)
  if (left.length) element.append(sentence('flab-left', leftOut(left)))
  group(element, data.label, 'Flab')

  const from = make('span', '', 'Not asked yet')
  if (answer.written) from.dataset.written = when(new Date(answer.written))
  const keep = make('button', 'flab-keep', 'Make a panel of it')
  keep.type = 'button'
  const foot = make('div', 'flab-from')
  foot.append(from, ...(answer.live?.keep ? [keep] : []), asWritten(source))
  element.append(foot)

  let filled: Filled | undefined
  let drawn = ''
  let asOf: Date | undefined
  const said = () => {
    const written = from.dataset.written
    const first = asOf ? `From Flab, as of ${when(asOf)}` : 'Not asked yet'
    setText(from, written ? `${first}. The answer was written at ${written}.` : first)
  }
  said()
  const say = (words: string) => {
    state.hidden = words === ''
    setText(state, words)
  }
  say('')

  answer.live?.watch(element, data.query, {
    asking() {
      now.hidden = true
      if (!asOf) say('Asking Flab…')
    },
    answered(found, at) {
      now.hidden = true
      asOf = at
      said()
      const { data: next, notes: more } = madeFrom(data, found)
      notes.hidden = more.length === 0
      setText(notes, more.join(' '))
      say(next ? '' : 'Flab has nothing that matches this now.')
      const sign = JSON.stringify(next)
      if (sign === drawn) return
      drawn = sign
      // Kept, so that the scroll position and the focus stay. Numbers are only words.
      if (next && filled?.show === next.show && next.show !== 'numbers') filled.update(next)
      else {
        place.replaceChildren()
        filled = next && fill(place, next)
      }
    },
    failed(why) {
      now.hidden = true
      say(`Flab couldn’t answer this. ${full(visibly(why))}`)
    },
    waits(why) {
      // What it showed stays, with when that was.
      now.hidden = why !== 'old'
      if (why === 'turn' && !asOf)
        say(`Flab asks for ${mostAsking} blocks at once. This one waits.`)
      else if (why === 'old' && !asOf) {
        say(`This answer is older than the last ${oldAfter}, so it asks only when you say so.`)
      }
    },
  })
  now.addEventListener('click', () => answer.live?.press(element))
  keep.addEventListener('click', async () => {
    const why = await answer.live?.keep?.(
      data.label.replaceAll('`', ''),
      data.query,
      panelShow(data),
    )
    if (why) say(full(visibly(why)))
  })
}

interface Filled {
  show: Drawable['show']
  update(next: Exclude<Drawable, { show: 'choice' | 'form' }>): void
}

type Shown = Exclude<Drawable, { show: 'choice' | 'form' }>

function fill(place: HTMLElement, data: Shown): Filled {
  const { label } = data
  const made = (update: (next: Shown) => void): Filled => ({ show: data.show, update })
  switch (data.show) {
    case 'table': {
      const columnsOf = ({ columns, rows }: typeof data) =>
        columns.map((column) =>
          column.format === 'percent'
            ? { ...column, decimals: digits(rows.map((row) => row[column.field])) }
            : column,
        )
      const block = table(place, {
        label,
        columns: columnsOf(data),
        sort: data.sort,
        keepFirst: true,
      })
      block.show(data.rows)
      return made((next) => {
        const now = next as typeof data
        block.change({ columns: columnsOf(now) })
        block.show(now.rows)
      })
    }
    case 'bars': {
      const of = ({ show: _, rows, label: __, ...options }: typeof data) => ({
        ...options,
        decimals: digits(rows.map((row) => row.value)),
        group: rows.some((row) => row.group !== undefined) ? 'group' : undefined,
      })
      const block = bars(place, { label, ...of(data), note: 'note' })
      block.show(data.rows)
      return made((next) => {
        block.change(of(next as typeof data))
        block.show((next as typeof data).rows)
      })
    }
    case 'line': {
      const of = ({ show: _, rows, label: __, ...options }: typeof data) => ({
        ...options,
        decimals: digits([...rows.map((row) => row.value), options.limit]),
        group: rows.some((row) => row.group !== undefined) ? 'group' : undefined,
      })
      const block = line(place, { label, ...of(data) })
      block.show(data.rows)
      return made((next) => {
        block.change(of(next as typeof data))
        block.show((next as typeof data).rows)
      })
    }
    case 'numbers': {
      const all = make('div', 'flab-numbers')
      place.append(all)
      for (const { name, value, before, note, ...options } of data.rows) {
        const decimals = digits([value, before])
        number(all, { label: name, ...options, decimals }).show({ value, before, note })
      }
      return made(() => {})
    }
    case 'timeline': {
      const block = timeline(place, { label })
      block.show(data.rows)
      return made((next) => block.show((next as typeof data).rows))
    }
    case 'plan': {
      const all = make('div', 'flab-block flab-plan')
      place.append(all)
      plan(all, label, data.rows)
      return made(() => {})
    }
  }
}

const style = `
.flab-answered { min-width: 0; font: var(--flab-type-size) / 1.5 var(--flab-type-text); }
.flab-answered > * + * { margin-top: 6px; }
.flab-answered p { margin: 0; }
.flab-answered h3 { margin: 0; overflow-wrap: anywhere; unicode-bidi: isolate; }
.flab-answered[data-state=drawn] { padding: 12px 14px 6px; border: 1px solid var(--flab-line); border-radius: var(--flab-shape-item); }
.flab-answered[data-state=drawn] > h3 + * { margin-top: 10px; }
.flab-words > * + .flab-answered, .flab-words > .flab-answered + * { margin-top: 14px; }
.flab-answered :is(.flab-drawing, .flab-left, .flab-from) { color: var(--flab-text-quiet); font-size: var(--flab-type-size-small); }
.flab-answered .flab-named { font-style: italic; }
/* A state here is the agent's word, so it looks quieter than one of Flab's: no pill, a small mark. */
.flab-answered .flab-pill[data-tone] {
  --flab-mark: var(--flab-text-quiet); padding: 0 0 0 14px; border-radius: 0; color: var(--flab-text); font-weight: 400;
  background: radial-gradient(circle closest-side, var(--flab-mark) 92%, transparent) left center / 8px 8px no-repeat;
}
.flab-answered .flab-pill[data-tone=good] { --flab-mark: var(--flab-good-text); }
.flab-answered .flab-pill[data-tone=attention] { --flab-mark: var(--flab-attention-text); }
.flab-answered .flab-pill[data-tone=bad] { --flab-mark: var(--flab-bad-text); }
.flab-answered .flab-pill[data-tone=running] { --flab-mark: var(--flab-selected-text); }
.flab-answered .flab-why {
  padding: 6px 12px; border-radius: var(--flab-shape-item);
  background: var(--flab-attention-fill); color: var(--flab-attention-text);
}
.flab-answered .flab-why code { background: none; color: inherit; padding: 0; }
.flab-answered .flab-from { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 20px; }
.flab-answered .flab-from details { min-width: 0; margin: 0; }
.flab-answered[data-live] :is(.flab-state, .flab-notes)[hidden], .flab-answered .flab-now[hidden] { display: none; }
.flab-answered .flab-asks { overflow-wrap: anywhere; }
.flab-answered .flab-from > span { flex: 0 1 auto; min-width: 0; max-width: var(--flab-reading-width, 70ch); }
.flab-answered .flab-keep {
  border: 0; padding: 0; background: none; color: inherit; font: inherit; min-height: 24px;
  text-decoration: underline; text-underline-offset: 3px; cursor: pointer;
}
@media (pointer: coarse) { .flab-answered .flab-keep, .flab-answered .flab-now { min-height: 44px; } }
.flab-answered .flab-from details[open] { flex-basis: 100%; }
.flab-answered .flab-from summary { min-height: 24px; cursor: default; text-decoration: underline; text-underline-offset: 3px; }
.flab-answered .flab-from summary::before { content: none; }
.flab-answered .flab-from details > pre { margin: 4px 0 0; color: var(--flab-text); }
@media (pointer: coarse) { .flab-answered .flab-from summary { min-height: 44px; line-height: 44px; } }
/* What the text around it says about lists isn't meant for the lists of a block. */
.flab-words .flab-answered .flab-block :is(ul, ol) { margin: 0; padding: 0; list-style: none; }
.flab-words .flab-answered .flab-block li { margin: 0; }
.flab-words .flab-answered .flab-timeline.flab-block li { margin: 0 -10px; }
.flab-answered .flab-table .flab-cell:first-child { padding-left: 0; }
.flab-answered .flab-table .flab-cell:last-child { padding-right: 0; }
.flab-answered .flab-table .flab-scroller { max-height: min(420px, 100vh - 2 * var(--flab-space-frame, 10px)); }
/* A line chart is drawn once it has a width. Its room is there before, so that nothing moves. */
.flab-answered .flab-line .flab-plot { min-height: 200px; }
.flab-answered .flab-numbers { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 140px), 1fr)); gap: 12px 24px; }
`
