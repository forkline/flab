import { count, type Look, setCounts } from './draw.ts'
import { make, setText } from './make.ts'

/** Lines on a field of 24 by 24. */
export const mark = {
  fold: 'm7 20 5-5 5 5M7 4l5 5 5-5',
  unfold: 'm7 15 5 5 5-5M7 9l5-5 5 5',
  columns: 'M4 5h16v14H4zM12 5v14',
  wraps: 'M4 6h16M4 12h13a3 3 0 0 1 0 6h-4m2.5-2.5L13 18l2.5 2.5M4 18h4',
  space: 'M13 4v16M17 4v16M19 4h-9a4.5 4.5 0 0 0 0 9h3',
  find: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4',
  up: 'm6 15 6-6 6 6',
  down: 'm6 9 6 6 6-6',
  close: 'M6 6l12 12M18 6 6 18',
}

export function icon(label: string, path: string, onclick: () => void) {
  const button = make('button', 'icon')
  button.type = 'button'
  button.onclick = onclick
  name(button, label, path)
  return button
}

const svg = 'http://www.w3.org/2000/svg'
function name(button: HTMLButtonElement, label: string, path: string) {
  button.title = label
  button.setAttribute('aria-label', label)
  const picture = document.createElementNS(svg, 'svg')
  const line = document.createElementNS(svg, 'path')
  line.setAttribute('d', path)
  const looks = {
    'aria-hidden': 'true',
    width: '17',
    height: '17',
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    'stroke-width': '1.8',
    'stroke-linecap': 'round',
    'stroke-linejoin': 'round',
  }
  for (const [key, value] of Object.entries(looks)) picture.setAttribute(key, value)
  picture.append(line)
  button.replaceChildren(picture)
}

type Scope = 'newest' | 'all' | number

interface Shown {
  scope: Scope
  turns: number
  look: Look
  files: number
  seen: number
  lines: { added: number; removed: number }
  isListOpen: boolean
  isFolded: boolean
}

/** What one chooses and how one wants to read it, in one line. */
export function bar(hear: {
  onScope(scope: Scope): void
  onFiles(): void
  onFold(): void
  onLook(change: Partial<Look>): void
  onFind(): void
}) {
  const element = make('div')
  element.id = 'bar'
  const scopes = make('div', 'scope')
  scopes.setAttribute('role', 'group')
  scopes.setAttribute('aria-label', 'Which change')
  const button = (words: string, scope: Scope) => {
    const one = make('button', '', words)
    one.type = 'button'
    one.onclick = () => hear.onScope(scope)
    return one
  }
  const newest = button('This turn', 'newest')
  const all = button('All', 'all')
  const earlier = make('select')
  earlier.id = 'earlier'
  earlier.setAttribute('aria-label', 'An earlier turn')
  earlier.title = 'An earlier turn'
  earlier.onchange = () => {
    if (earlier.value) hear.onScope(Number(earlier.value))
  }
  scopes.append(newest, all, earlier)

  const list = make('button')
  list.type = 'button'
  list.id = 'list-of-files'
  list.onclick = hear.onFiles
  const howMany = make('span')
  const total = make('span', 'total')
  list.append(howMany, total)

  let look: Look | undefined
  const fold = icon('Fold all files', mark.fold, hear.onFold)
  const columns = icon('Two columns', mark.columns, () =>
    hear.onLook({ columns: look?.columns === 2 ? 1 : 2 }),
  )
  columns.classList.add('columns')
  const wraps = icon('Break long lines', mark.wraps, () => hear.onLook({ wraps: !look?.wraps }))
  wraps.classList.add('wraps')
  const space = icon('Leave out white space', mark.space, () =>
    hear.onLook({ ignoresSpace: !look?.ignoresSpace }),
  )
  const find = icon('Find', mark.find, hear.onFind)
  const looks = make('div', 'looks')
  looks.append(fold, columns, wraps, space, find)
  element.append(scopes, list, looks)

  let hasTurns = 0
  function show(shown: Shown) {
    look = shown.look
    const { scope, turns, files } = shown
    newest.setAttribute('aria-pressed', String(scope === 'newest'))
    all.setAttribute('aria-pressed', String(scope === 'all'))
    earlier.hidden = turns < 2
    if (turns !== hasTurns) {
      const option = (words: string, value: string) => {
        const one = make('option', '', words)
        one.value = value
        return one
      }
      const before = Array.from({ length: Math.max(0, turns - 1) }, (_, index) => turns - 1 - index)
      const none = option('', '')
      none.hidden = true
      earlier.replaceChildren(none, ...before.map((turn) => option(`Turn ${turn}`, String(turn))))
      hasTurns = turns
    }
    earlier.value = typeof scope === 'number' ? String(scope) : ''
    earlier.classList.toggle('chosen', typeof scope === 'number')

    list.hidden = files === 0
    list.setAttribute('aria-expanded', String(shown.isListOpen))
    const inAll = files === 1 ? '1 file' : `${count(files)} files`
    setText(howMany, shown.seen > 0 ? `${count(shown.seen)} of ${inAll} seen` : inAll)
    setCounts(total, shown.lines)
    looks.hidden = turns === 0
    if (shown.isFolded) name(fold, 'Unfold all files', mark.unfold)
    else name(fold, 'Fold all files', mark.fold)
    columns.setAttribute('aria-pressed', String(look.columns === 2))
    wraps.setAttribute('aria-pressed', String(look.wraps))
    space.setAttribute('aria-pressed', String(look.ignoresSpace))
  }
  return { element, show }
}
