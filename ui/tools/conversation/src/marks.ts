/**
 * Marks at the edge of a long conversation, one for each message of the person, which lead there.
 * Whoever uses the keyboard or a screen reader has `n` and `p` and the headings for it.
 */
import { inTheMiddle } from './entries.ts'
import { gathered } from './gather.ts'
import { make } from './make.ts'

/** Below this, one sees where one is without them. */
const least = 3
/** More than this is too close together to hit, so older ones have none. */
const most = 40

export function turnMarks(main: HTMLElement, goTo: (n: number) => void) {
  const element = make('div')
  element.id = 'turns'
  element.hidden = true
  element.setAttribute('aria-hidden', 'true')
  const marks = new Map<number, HTMLButtonElement>()
  let waits = false

  const look = gathered(400, async () => {
    const all = [
      ...main.querySelectorAll<HTMLElement>(
        'main > div > .box > .message[data-n]:not(.gone, .over)',
      ),
    ].slice(-most)
    const now = new Set(all.map(({ dataset }) => Number(dataset.n)))
    for (const [n, mark] of marks) {
      if (now.has(n)) continue
      mark.remove()
      marks.delete(n)
    }
    for (const [at, message] of all.entries()) {
      const n = Number(message.dataset.n)
      let mark = marks.get(n)
      if (!mark) {
        mark = make('button')
        mark.type = 'button'
        mark.tabIndex = -1
        mark.title = message.querySelector('.flab-words')?.textContent?.trim().slice(0, 120) ?? ''
        mark.onclick = () => goTo(n)
        marks.set(n, mark)
      }
      if (element.children[at] !== mark) element.insertBefore(mark, element.children[at] ?? null)
    }
    element.hidden = all.length < least || main.scrollHeight <= main.clientHeight * 2
    here()
  })

  /** Which one is being read. */
  function here() {
    if (element.hidden) return
    const at = Number(inTheMiddle(main)?.dataset.n)
    if (Number.isNaN(at)) return
    const now = [...marks.keys()].filter((n) => n <= at).sort((a, b) => b - a)[0]
    for (const [n, mark] of marks) mark.classList.toggle('now', n === now)
  }
  main.addEventListener(
    'scroll',
    () => {
      if (waits) return
      waits = true
      requestAnimationFrame(() => {
        waits = false
        here()
      })
    },
    { passive: true },
  )

  return { element, look: () => look.ask(undefined) }
}
