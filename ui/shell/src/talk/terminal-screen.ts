/**
 * The screen of a terminal: what xterm.js draws, and what a person types into it. It comes with the
 * library, so this file is only loaded when somebody opens a terminal. See
 * `docs/decisions/0110-a-terminal-is-a-part-of-flab.md`.
 */
import '@xterm/xterm/css/xterm.css'
import { addressesIn } from '@forkline/flab-tool/printed'
import type { Theme } from '@forkline/flab-tool/protocol'
import { FitAddon } from '@xterm/addon-fit'
import { type IBufferRange, type ILink, type ITheme, Terminal } from '@xterm/xterm'
import { chosenKeys } from '../keys.svelte.ts'
import { shortcut } from '../keys.ts'
import { openWindow } from '../press.ts'
import type { TerminalSize } from './source.ts'

/** Flab keeps 1 MiB of what was printed, which is about so many lines. */
const scrollback = 10_000
/** An address that goes over more rows isn't one that somebody presses. */
const mostRows = 24
const ESC = '\x1b'
/**
 * What the library says by itself when a program asks the terminal something: what it is, where the
 * cursor stands, which modes and colours it has.
 */
const answer = new RegExp(`^${ESC}(?:\\[[?>=]?[\\d;]*(?:\\$y|[cnRt])|[P\\]])`)

export type Screen = ReturnType<typeof createScreen>

interface Options {
  theme: Theme
  /** What goes to the shell. `isAnswer`: the library says it, and nobody typed it. */
  onInput(data: string, isAnswer: boolean): void
}

/** Draws in the letters of the theme from the start, or it would measure others. */
export async function lettersOf({ variables }: Theme) {
  const font = `${variables['--flab-type-size-code']} ${variables['--flab-type-code']}`
  await Promise.all(
    ['', 'bold '].map((weight) => document.fonts.load(weight + font).catch(() => [])),
  )
}

/** `host` has to have its size already. */
export function createScreen(host: HTMLElement, { theme, onInput }: Options) {
  const screen = new Terminal({
    ...look(theme),
    cursorBlink: !matchMedia('(prefers-reduced-motion: reduce)').matches,
    scrollback,
    // Programs choose colours for a dark screen, and here it can be a light one.
    minimumContrastRatio: 4.5,
    // Nobody can tell who uses a screen reader, so it always has something to read.
    screenReaderMode: true,
    macOptionClickForcesSelection: true,
  })
  const fit = new FitAddon()
  screen.loadAddon(fit)
  screen.open(host)
  const { element, textarea } = screen
  if (!element || !textarea) throw new Error('The terminal has no place on the page.')
  textarea.setAttribute('autocomplete', 'off')

  // A program could show one address and lead to another one. What is written is what opens.
  screen.parser.registerOscHandler(8, () => true)
  screen.onData((data) => onInput(data, answer.test(data)))
  screen.registerLinkProvider({ provideLinks: (row, give) => give(linksAt(screen, row)) })

  function copy() {
    if (!textarea) return
    textarea.value = screen.getSelection()
    textarea.select()
    document.execCommand('copy')
    textarea.value = ''
    // So that the next Ctrl+C stops a program again.
    screen.clearSelection()
  }

  const isWindows = navigator.platform.startsWith('Win')
  const hidesIt = (event: KeyboardEvent) => chosenKeys.actionFor(event) === 'terminal'
  screen.attachCustomKeyEventHandler((event) => {
    // The page hides the terminal with it. All other keys belong to the shell.
    if (hidesIt(event)) return false
    const { ctrlKey, shiftKey, altKey, metaKey } = event
    if (!ctrlKey || altKey || metaKey) return true
    const key = event.key.toLowerCase()
    if (key === 'c' && (shiftKey || screen.hasSelection())) {
      event.preventDefault()
      event.stopPropagation()
      if (event.type === 'keydown' && screen.hasSelection()) copy()
      return false
    }
    // The browser pastes, and the library says to the shell that it was pasted.
    return !(key === 'v' && (shiftKey || isWindows))
  })

  /*
   * For a screen reader, the library leaves what is typed in its field and reads the keys. What comes
   * without one, such as from a list of emoji, it would lose.
   */
  let isKey = false
  for (const type of ['keydown', 'keyup'])
    textarea.addEventListener(
      type,
      () => {
        isKey = type === 'keydown'
      },
      true,
    )
  textarea.addEventListener('input', (event) => {
    if (!(event instanceof InputEvent) || event.inputType !== 'insertText' || isKey) return
    if (event.data) screen.input(event.data)
    textarea.value = ''
  })
  // No other key of the page does anything while somebody types here.
  element.addEventListener('keydown', (event) => {
    if (!event.ctrlKey && !event.metaKey && !hidesIt(event)) event.stopPropagation()
  })
  scrollsByTouch(screen, element)

  return {
    /** Done when it has read all of it, which for a lot is a moment later. */
    write: (data: Uint8Array | string) => new Promise<void>((done) => screen.write(data, done)),
    /** Types it, as if somebody had pressed the keys. */
    input: (data: string) => screen.input(data),
    arrow: (to: 'A' | 'B' | 'C' | 'D') =>
      screen.input(`${ESC}${screen.modes.applicationCursorKeysMode ? 'O' : '['}${to}`),
    focus: () => screen.focus(),
    /** What a screen reader is told of it, and the keys that hide it. */
    name(label: string, keys: string) {
      textarea.setAttribute('aria-label', label)
      textarea.setAttribute('aria-keyshortcuts', shortcut(keys))
    },
    get hasFocus() {
      return document.activeElement === textarea
    },
    get size(): TerminalSize {
      return { columns: screen.cols, rows: screen.rows }
    },
    resize({ columns, rows }: TerminalSize) {
      if (columns !== screen.cols || rows !== screen.rows) screen.resize(columns, rows)
    },
    /** As many letters as there is room for. */
    fit() {
      fit.fit()
    },
    async setTheme(theme: Theme) {
      await lettersOf(theme)
      Object.assign(screen.options, look(theme))
      fit.fit()
    },
    close() {
      screen.dispose()
    },
  }
}

/** The colours and letters of the theme. */
function look({ variables }: Theme) {
  const of = (name: string) => variables[`--flab-${name}`] ?? ''
  const text = of('text')
  const colors = {
    black: of('text-quiet'),
    red: of('bad-text'),
    green: of('good-text'),
    yellow: of('attention-text'),
    blue: of('selected-text'),
    magenta: of('kinds-factory'),
    cyan: of('kinds-experiment'),
    white: text,
  }
  const theme: ITheme = {
    ...colors,
    brightBlack: of('text-quiet'),
    brightRed: colors.red,
    brightGreen: colors.green,
    brightYellow: colors.yellow,
    brightBlue: colors.blue,
    brightMagenta: colors.magenta,
    brightCyan: colors.cyan,
    brightWhite: text,
    background: of('panel'),
    foreground: text,
    cursor: text,
    cursorAccent: of('panel'),
    selectionBackground: `${of('accent-fill').slice(0, 7)}40`,
    scrollbarSliderBackground: `${of('text-quiet').slice(0, 7)}33`,
    scrollbarSliderHoverBackground: `${of('text-quiet').slice(0, 7)}66`,
    scrollbarSliderActiveBackground: `${of('text-quiet').slice(0, 7)}80`,
  }
  return {
    theme,
    fontFamily: of('type-code'),
    fontSize: Number.parseFloat(of('type-size-code')),
  }
}

/** The library has nothing for a finger. */
function scrollsByTouch(screen: Terminal, element: HTMLElement) {
  let last: number | undefined
  let rest = 0
  element.addEventListener(
    'touchstart',
    ({ touches }) => {
      last = touches.length === 1 ? touches[0]?.clientY : undefined
      rest = 0
    },
    { passive: true },
  )
  element.addEventListener(
    'touchmove',
    (event) => {
      const now = event.touches[0]?.clientY
      if (last === undefined || now === undefined) return
      event.preventDefault()
      rest += last - now
      last = now
      const row = element.clientHeight / screen.rows
      const rows = Math.trunc(rest / row)
      if (rows !== 0) screen.scrollLines(rows)
      rest -= rows * row
    },
    { passive: false },
  )
}

/** The addresses that touch this row. One that goes on in the next row is one address. */
function linksAt(screen: Terminal, row: number): ILink[] | undefined {
  const { active } = screen.buffer
  const lineAt = (index: number) => active.getLine(index)
  let first = row - 1
  while (lineAt(first)?.isWrapped && row - first < mostRows) first--
  let last = row - 1
  while (lineAt(last + 1)?.isWrapped && last - row < mostRows) last++

  let text = ''
  /** Where each letter of `text` stands. */
  const cells: { x: number; y: number }[] = []
  for (let index = first; index <= last; index++) {
    const line = lineAt(index)
    for (let x = 0; x < (line?.length ?? 0); x++) {
      const cell = line?.getCell(x)
      // The second half of a wide letter.
      if (!cell || cell.getWidth() === 0) continue
      const letters = cell.getChars() || ' '
      text += letters
      for (const _ of letters.split('')) cells.push({ x: x + 1, y: index + 1 })
    }
  }
  // A program that breaks its lines itself can cut an address, and then there is none.
  const isFull = (index: number) =>
    !/^\s?$/.test(
      lineAt(index)
        ?.getCell(screen.cols - 1)
        ?.getChars() ?? '',
    )
  const goesOn = (index: number) => !/^\s?$/.test(lineAt(index)?.getCell(0)?.getChars() ?? '')
  const cut = {
    start: lineAt(first)?.isWrapped === true || (isFull(first - 1) && goesOn(first)),
    end: lineAt(last + 1)?.isWrapped === true || (isFull(last) && goesOn(last + 1)),
  }
  const links = addressesIn(text, cut).flatMap(({ from, to, target }): ILink[] => {
    const [start, end] = [cells[from], cells[to - 1]]
    if (!start || !end) return []
    const range: IBufferRange = { start, end }
    return [
      {
        range,
        text: text.slice(from, to),
        activate(event) {
          // Who selects a part of it doesn't want to go there.
          if (event.button === 0 && !screen.hasSelection()) openWindow(target)
        },
      },
    ]
  })
  return links.length > 0 ? links : undefined
}
