/**
 * Where the words lie that Flab says after a press. They come right after it, so what is below may not
 * move away under the next press, and nothing that somebody can press may be hidden. So they lie over
 * the title of the workspace and beside its buttons. Where that has no room, they are at the end.
 */

/** What somebody can press or write in. */
const controls = 'button, a, input, textarea, select, summary, .framed, [role="button"]'
/** Away from the edge, and from what can be pressed. */
const edge = 8
const beside = 4
/** The widest first, because lower words leave more of the title in sight. */
const widest = 560
const narrowest = 240

interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

const meet = (one: Box, other: Box) =>
  one.left < other.right + beside &&
  other.left < one.right + beside &&
  one.top < other.bottom + beside &&
  other.top < one.bottom + beside

/** Finds the place again whenever the page beside it changes, and says so each time. */
export function lieBeside(words: HTMLElement, onPut: () => void) {
  const room = words.closest<HTMLElement>('.room')
  if (!room) return
  let asked = 0
  const again = () => {
    cancelAnimationFrame(asked)
    asked = requestAnimationFrame(() => {
      put(words, room)
      onPut()
    })
  }
  put(words, room)
  const sizes = new ResizeObserver(again)
  sizes.observe(room)
  const changes = new MutationObserver((all) => {
    if (all.some(({ target }) => !words.contains(target))) again()
  })
  changes.observe(room, { childList: true, subtree: true, attributeFilter: ['hidden'] })
  return () => {
    cancelAnimationFrame(asked)
    sizes.disconnect()
    changes.disconnect()
  }
}

function put(words: HTMLElement, room: HTMLElement) {
  const place = find(words, room)
  words.classList.toggle('over', !!place)
  words.style.maxWidth = place ? `${place.width}px` : ''
  words.style.left = place ? `${place.left}px` : ''
  words.style.top = place ? `${place.top}px` : ''
}

function find(words: HTMLElement, room: HTMLElement) {
  words.classList.add('over')
  words.style.left = words.style.top = '0'
  const all = room.getBoundingClientRect()
  const isSeen = (one: Element) => one.checkVisibility({ visibilityProperty: true })
  const header = [...room.querySelectorAll('.workspace > header')].find(isSeen)
  const next = [...(header?.parentElement?.querySelectorAll('.slots') ?? [])].find(isSeen)
  const main = room.querySelector('main')
  // In a page that scrolls, other buttons would come to lie below them.
  if (!next || !main || main.scrollHeight > main.clientHeight + 1) return
  const end = next.getBoundingClientRect().top
  const others = [...room.querySelectorAll(controls)]
    .filter((one) => !words.contains(one) && isSeen(one))
    .map((one) => one.getBoundingClientRect())
  for (let width = Math.min(widest, all.width - 2 * edge); width >= narrowest; width -= 10) {
    words.style.maxWidth = `${width}px`
    const { width: wide, height: high } = words.getBoundingClientRect()
    for (let top = edge; all.top + top + high <= end - beside; top += 4) {
      for (let left = all.width - edge - wide; left >= edge; left -= 4) {
        const x = all.left + left
        const y = all.top + top
        const box = { left: x, top: y, right: x + wide, bottom: y + high }
        if (!others.some((other) => meet(box, other))) return { left, top, width }
      }
    }
  }
}
