import { isGap, setPrinted } from '../printed.ts'
import { visibly } from '../visibly.ts'
import { type Block, type BlockOptions, createBlock } from './block.ts'
import { make, setText } from './dom.ts'
import { maxHeight, virtualRows } from './virtual.ts'

export interface LogOptions extends BlockOptions {
  /** How many lines to keep. The oldest ones go first. A million if you leave it out. */
  keep?: number
  /**
   * With this, an address of a web page in a line is a link that a press gives to it. A tool can't
   * open one by itself.
   */
  onLink?(target: string): void
  /**
   * Nothing more comes. Without it, an address at the end of a line that isn't ended yet is no
   * link, because it may go on.
   */
  ended?: boolean
  /** The first line begins in the middle, because what came before it isn't here. */
  startsInside?: boolean
}

export interface Log extends Block<string | readonly string[], LogOptions> {
  /**
   * Adds what just arrived. A piece of text can end in the middle of a line. A list has one whole
   * line in each place.
   */
  add(piece: string | readonly string[]): void
}

const rowHeight = 20
/** Beyond this a line is cut, because one line can be megabytes. */
const maxLine = 2_000
const maxStored = 100_000

/** Lines as they arrive. Follows the end until you scroll up. */
export function log(place: Element, options: LogOptions = {}): Log {
  const body = make('div', 'flab-scrolls')
  const gone = make('p', 'flab-small flab-quiet')
  const scroller = make('div', 'flab-scroller')
  const toEnd = make('button', 'flab-button flab-end')
  toEnd.type = 'button'
  scroller.tabIndex = 0
  scroller.setAttribute('role', 'log')
  // Reading out every line that arrives would never end.
  scroller.setAttribute('aria-live', 'off')

  let lines: string[] = []
  /** The last line may still get more text. */
  let open = false
  let width = 0
  let keep = 0
  let forgotten = 0
  /** Lines that were removed, and the first one that changed, since the last time it was drawn. */
  let dropped = 0
  let changed = 0
  let following = true
  let lastTop = 0
  let seen = 0
  let waiting = false

  let shown: LogOptions = options

  const virtual = virtualRows({
    scroller,
    rowHeight,
    draw(index, old) {
      const row = old ?? make('div', 'flab-line')
      const isFirst = index === 0 && forgotten === 0
      setPrinted(row, clean(lines[index] ?? ''), shown.onLink, {
        start: (isFirst && shown.startsInside) || isGap(lines[index - 1]),
        end: (index === lines.length - 1 && open && !shown.ended) || isGap(lines[index + 1]),
      })
      return row
    },
  })
  scroller.append(virtual.element)
  body.append(gone, scroller, toEnd)

  function push(line: string) {
    lines.push(line)
    measure(line)
  }

  function measure(line: string) {
    // The widest letters and tabs take more than one place. Only look when it can matter.
    if (line.length * 8 <= width) return
    const text = line.length > maxLine ? line.slice(0, maxLine) : line
    const wide = /[^\0-\x7f]/.test(text) ? 2 : 1
    width = Math.max(width, text.length * wide + (text.split('\t').length - 1) * 7)
  }

  function append(piece: string | readonly string[]) {
    changed = Math.min(changed, Math.max(0, lines.length - 1))
    if (typeof piece !== 'string') {
      for (const line of piece) push(String(line))
      open = false
    } else if (piece !== '') {
      const parts = piece.split('\n')
      const first = parts[0] as string
      if (open) {
        const longer = `${lines.pop()}${first}`
        // A progress bar writes over the same line again and again.
        const last = longer.length > maxStored ? longer.lastIndexOf('\r', longer.length - 2) : 0
        push(longer.slice(Math.max(0, last)).slice(0, maxStored))
      } else push(first)
      for (let index = 1; index < parts.length; index++) push(parts[index] as string)
      open = parts.at(-1) !== ''
      if (!open) lines.pop()
    }
    // Removing from the front moves everything, so do it for many lines at once.
    if (lines.length > keep * 1.1 + 1_000) forget(lines.length - keep)
  }

  function forget(count: number) {
    lines.splice(0, count)
    forgotten += count
    dropped += count
    changed = Math.max(0, changed - count)
  }

  /** Draws once per frame, however many pieces arrive in it. */
  function schedule() {
    if (waiting) return
    waiting = true
    requestAnimationFrame(() => {
      if (waiting) flush()
    })
  }

  function flush() {
    waiting = false
    if (lines.length > keep) forget(lines.length - keep)
    if (dropped > 0) {
      virtual.dropFirst(dropped)
      seen = Math.max(0, seen - dropped)
      dropped = 0
      lastTop = scroller.scrollTop
    }
    virtual.element.style.minWidth = `calc(${width}ch + 28px)`
    virtual.extend(lines.length, changed)
    changed = lines.length
    if (following) goToEnd()
    gone.hidden = forgotten === 0
    setText(
      gone,
      `The first ${forgotten.toLocaleString('en')} lines are gone, because this keeps ${keep.toLocaleString('en')}.`,
    )
    say()
  }

  function say() {
    if (following) seen = lines.length
    toEnd.hidden = following
    const more = lines.length - seen
    setText(toEnd, more > 0 ? `${more.toLocaleString('en')} new, go to the end` : 'Go to the end')
  }

  const end = () => scroller.scrollHeight - scroller.clientHeight

  function goToEnd() {
    virtual.setTop(end())
    lastTop = scroller.scrollTop
  }

  scroller.addEventListener(
    'scroll',
    () => {
      // Only going up stops it. Otherwise lines that arrive while it scrolls would stop it too.
      const isAtEnd = scroller.scrollTop >= end() - rowHeight / 2
      if (isAtEnd) following = true
      else if (scroller.scrollTop < lastTop) following = false
      lastTop = scroller.scrollTop
      say()
    },
    { passive: true },
  )
  // Following the end would take a link away from under the keyboard, or from under a press.
  function stay({ target }: Event) {
    if (!(target as Element).closest('a')) return
    following = false
    say()
  }
  scroller.addEventListener('focusin', stay)
  scroller.addEventListener('pointerdown', stay)
  toEnd.onclick = () => {
    following = true
    if (document.activeElement === toEnd) scroller.focus()
    goToEnd()
    say()
  }
  const resized = new ResizeObserver(() => {
    if (following) goToEnd()
  })
  resized.observe(scroller)

  function start() {
    lines = []
    open = false
    width = 0
    forgotten = 0
    dropped = 0
    changed = 0
    seen = 0
  }

  function setKeep(wanted = 1_000_000) {
    keep = Math.max(1, Math.min(wanted, Math.floor(maxHeight / rowHeight)))
  }
  setKeep(options.keep)

  const block = createBlock<string | readonly string[], LogOptions>(place, 'log', style, options, {
    body,
    isEmpty: () => lines.length === 0,
    changed(changes) {
      if ('keep' in changes) setKeep(changes.keep)
    },
    draw(_, options) {
      shown = options
      scroller.setAttribute('aria-label', options.label ?? 'Log')
      changed = 0
      flush()
    },
    remove() {
      waiting = false
      resized.disconnect()
      virtual.remove()
    },
  })

  return {
    ...block,
    show(data) {
      start()
      if (data !== undefined && data !== null) append(data)
      block.show(data)
    },
    loading() {
      start()
      following = true
      block.loading()
    },
    add(piece) {
      append(piece)
      if (block.element.dataset.state === 'ready') schedule()
      else block.show(lines)
    },
  }
}

// Colours and cursor movements for a terminal: "ESC [ … letter", "ESC ] … BEL" and short ones.
const terminalCodes =
  // biome-ignore lint/suspicious/noControlCharactersInRegex: finding them is the point
  /\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[ -/]+[0-~]|[0-Z\\^_`a-z])/g

/** A line as a terminal would leave it, without colours. Other control characters become visible. */
export function clean(line: string) {
  let text = line.length > maxLine * 10 ? line.slice(0, maxLine * 10) : line
  if (text.includes('\x1b')) text = text.replace(terminalCodes, '')
  if (text.includes('\r')) {
    // "10 %\r20 %\r" leaves the last one. A pattern for the ones at the end tries each of thousands.
    let end = text.length
    while (text[end - 1] === '\r') end--
    text = text.slice(0, end)
    text = text.slice(text.lastIndexOf('\r') + 1)
  }
  text = visibly(text)
  if (text.length <= maxLine && line.length <= maxLine * 10) return text
  return `${text.slice(0, maxLine)}… (${(line.length - maxLine).toLocaleString('en')} more characters)`
}

/**
 * What a program or a model wrote, as plain text: without the codes for colours, and with the
 * characters visible that hide or reorder others. For a short text where `log` is too much.
 */
export const plain = (text: string) => text.split('\n').map(clean).join('\n')

const style = `
.flab-log .flab-scrolls { position: relative; }
.flab-log .flab-scroller {
  border-radius: var(--flab-shape-item); background: var(--flab-code);
  font: var(--flab-type-size-code) / ${rowHeight}px var(--flab-type-code); font-variant-ligatures: none; overflow-wrap: normal;
}
.flab-log .flab-scroller { border-block: 10px solid var(--flab-code); }
.flab-log .flab-rows { contain: strict; }
.flab-log .flab-line { height: ${rowHeight}px; padding: 0 14px; white-space: pre; }
.flab-log p { padding-bottom: 6px; }
.flab-log .flab-end { position: absolute; right: 14px; bottom: 14px; box-shadow: inset 0 0 0 1px var(--flab-line); }
`
