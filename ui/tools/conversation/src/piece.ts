/** Code or a table in an answer, with what one can do with it in its corner. */
import { copyButton, small } from './copy.ts'
import { make } from './make.ts'

interface Store {
  get<T>(key: string): Promise<T | undefined>
  set(key: string, value: unknown): Promise<unknown>
}

const key = 'break-lines'
let breaks = false
let keep: Store | undefined

function show() {
  document.documentElement.classList.toggle('breaks', breaks)
  for (const one of document.querySelectorAll('.piece .break'))
    one.setAttribute('aria-pressed', String(breaks))
}

/** Whether long lines of code are broken is the same for all of it, and stays for the next visit. */
export function rememberBreaks(store: Store) {
  keep = store
  void store.get<boolean>(key).then(
    (isOn) => {
      breaks = isOn === true
      show()
    },
    () => {},
  )
}

function piece(inside: HTMLElement, ...buttons: HTMLElement[]) {
  const element = make('div', 'piece')
  const corner = make('div', 'corner')
  corner.append(...buttons)
  element.append(inside, corner)
  return element
}

/** Without a pointer that could be at it, code is measured when it comes into view. */
const seen = matchMedia('(hover: none)').matches
  ? new IntersectionObserver((all) => {
      for (const { target, isIntersecting } of all)
        if (isIntersecting) target.dispatchEvent(new Event('pointerenter'))
    })
  : undefined

export function codePiece(code: HTMLElement, source: () => string) {
  const { element: toggle } = small('breaks', 'Break lines')
  toggle.classList.add('break')
  toggle.setAttribute('aria-pressed', String(breaks))
  toggle.onclick = () => {
    breaks = !breaks
    show()
    // Only for the next visit, so it doesn't matter if Flab can't keep it.
    keep?.set(key, breaks).catch(() => {})
  }
  const element = piece(
    code,
    toggle,
    copyButton('Copy', () => ({ text: source() })),
  )
  // Only code that is wider than its room has lines to break. Nobody asks before they are at it.
  const look = () => element.classList.toggle('wide', breaks || code.scrollWidth > code.clientWidth)
  element.addEventListener('pointerenter', look)
  element.addEventListener('focusin', look)
  seen?.observe(element)
  return element
}

export function tablePiece(scroller: HTMLElement) {
  const table = scroller.querySelector('table')
  return piece(
    scroller,
    copyButton('Copy', () => {
      const rows = [...(table?.rows ?? [])].map((row) =>
        [...row.cells].map(({ textContent }) => textContent?.replace(/\s+/g, ' ').trim() ?? ''),
      )
      // For a sheet and for a document, each in its own way.
      const html = make('table')
      for (const cells of rows) {
        const row = make('tr')
        row.append(...cells.map((words) => make('td', '', words)))
        html.append(row)
      }
      return { text: rows.map((cells) => cells.join('\t')).join('\n'), html: html.outerHTML }
    }),
  )
}
