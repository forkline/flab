/** What a row of a list and a card on a board have in common. */
import { make, setAttribute, setChildren, setText } from './dom.ts'
import { type Format, fieldOf, format, textOf } from './format.ts'
import { setPill, type Tones } from './tone.ts'

export interface ListAction {
  /** What `onAction` receives. */
  name: string
  title: string
  /** Shows it only on rows where this field is true. */
  when?: string
  /** The one main action on the screen. Only the first row that has it shows it that way. */
  main?: boolean
  /** Only its words, without a shape, for what every row offers. */
  quiet?: boolean
}

export interface ItemOptions<Row> extends Tones {
  /** The field with the line you read first. `title` if you leave it out. */
  title?: string
  /** The field with the quiet second line. `note` if you leave it out. */
  note?: string
  /** How to write the second line, such as a date. */
  noteFormat?: Format
  /** The field with the state. `state` if you leave it out. */
  state?: string
  /** The field that tells rows apart. */
  id?: string
  /** The id of the selected row. */
  selected?: string | null
  /** Buttons on every row. Two at most. */
  actions?: readonly ListAction[]
  /** With this, rows can be selected. */
  onSelect?(row: Row): void
  /** If it returns a promise, the buttons of that row wait for it. */
  onAction?(name: string, row: Row): unknown
}

export interface Item {
  element: HTMLLIElement
  main: HTMLElement
  title: HTMLElement
  note: HTMLElement
  state: HTMLElement
  buttons: HTMLElement
}

function makeItem(selectable: boolean): Item {
  const element = make('li')
  const main = make(selectable ? 'button' : 'div', 'flab-item')
  if (main instanceof HTMLButtonElement) main.type = 'button'
  const title = make('span', 'flab-title')
  const note = make('small', 'flab-note')
  const state = make('span', 'flab-pill')
  const buttons = make('span', 'flab-actions')
  main.append(title, note, state)
  element.append(main, buttons)
  return { element, main, title, note, state, buttons }
}

export function checkActions({ actions }: { actions?: readonly ListAction[] }) {
  if ((actions?.length ?? 0) > 2) throw new Error('A row can have two actions at most.')
}

export interface Drawn {
  item: Item
  /** Whether one of its actions is the main one. */
  hasMain: boolean
}

/**
 * Draws a row into its old item, or into a new one. `mayBeMain` says whether an action can still be
 * the main one of the block.
 */
export function drawItem<Row extends object>(
  old: Item | undefined,
  row: Row,
  now: ItemOptions<Row>,
  mayBeMain: boolean,
  onSelect: () => void,
  /** The state can leave the words for the line of quiet buttons. */
  besideState = false,
): Drawn {
  const selectable = now.onSelect !== undefined
  const item =
    old && old.main instanceof HTMLButtonElement === selectable ? old : makeItem(selectable)
  const title = textOf(row, now.title ?? 'title') || 'Without a title'
  // Without an id, rows are told apart by their place, and another one can be in this place now.
  const isAnother = !textOf(row, now.id ?? 'id') && item.title.textContent !== title
  setText(item.title, title)
  const note = fieldOf(row, now.note ?? 'note')
  setText(item.note, note === undefined ? '' : format(note, now.noteFormat))
  const state = textOf(row, now.state ?? 'state')
  setPill(item.state, state, now.tones)
  item.state.hidden = !state
  item.note.hidden = !item.note.textContent
  item.main.onclick = selectable ? onSelect : null

  const actions = (now.actions ?? []).filter(({ when }) => !when || fieldOf(row, when) === true)
  item.buttons.hidden = actions.length === 0
  const isQuiet = actions.length > 0 && actions.every(({ quiet }) => quiet)
  item.element.classList.toggle('flab-quiet-actions', isQuiet)
  if (besideState && isQuiet && state) item.element.insertBefore(item.state, item.buttons)
  else if (item.state.parentElement !== item.main) item.main.append(item.state)
  // By name, so that no button turns into another action under a finger or the keyboard.
  const before = isAnother ? [] : ([...item.buttons.children] as HTMLButtonElement[])
  const hadKeyboard = item.buttons.contains(document.activeElement) ? document.activeElement : null
  let hasMain = false
  const buttons = actions.map((action) => {
    let button = before.find((one) => one.dataset.action === action.name)
    if (!button) {
      button = make('button', 'flab-button')
      button.type = 'button'
      button.dataset.action = action.name
      setAttribute(button, 'aria-disabled', item.buttons.ariaBusy === 'true' ? 'true' : undefined)
    }
    const isMain = action.main === true && mayBeMain && !hasMain
    if (isMain) hasMain = true
    button.classList.toggle('flab-main', isMain)
    setText(button, action.title)
    button.setAttribute('aria-label', `${action.title}: ${item.title.textContent}`)
    button.onclick = () => run(item, () => now.onAction?.(action.name, row))
    return button
  })
  setChildren(item.buttons, buttons)
  // The one with the keyboard is gone. It goes to the card, so that `Enter` starts nothing else.
  if (hadKeyboard && !hadKeyboard.isConnected) focusCard(item)
  return { item, hasMain }
}

/** Puts the keyboard on the row itself, also where it can't be selected. */
export function focusCard({ main }: Pick<Item, 'main'>) {
  if (!(main instanceof HTMLButtonElement)) main.tabIndex = -1
  main.focus({ preventScroll: true })
}

/** Runs an action once, however often somebody presses the button while it's still on its way. */
async function run({ buttons }: Item, action: () => unknown) {
  if (buttons.getAttribute('aria-busy') === 'true') return
  const busy = (is: boolean) => {
    setAttribute(buttons, 'aria-busy', is ? 'true' : undefined)
    for (const button of buttons.children) {
      setAttribute(button, 'aria-disabled', is ? 'true' : undefined)
    }
  }
  busy(true)
  try {
    await action()
  } finally {
    busy(false)
  }
}
