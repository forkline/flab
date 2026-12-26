import { make } from './dom.ts'

interface Options {
  scroller: HTMLElement
  rowHeight: number
  /** Makes the element for a row, or brings an existing one up to date. */
  draw(index: number, element?: HTMLElement): HTMLElement
}

export interface VirtualRows {
  /** Holds the rows. As high as all of them together. */
  readonly element: HTMLElement
  /** Changes how many rows there are and draws the visible ones again. */
  update(count: number): void
  /** Like `update`, but only rows from this one on have changed. */
  extend(count: number, from: number): void
  /** The first rows went away. The rest stays as it was, also on screen. */
  dropFirst(dropped: number): void
  /** Puts a row at the top, or as near as possible to where it already is. */
  scrollTo(index: number, where: 'top' | 'nearest'): void
  /** Scrolls to a place in pixels and draws it now, without waiting for the scroll event. */
  setTop(top: number): void
  /** The first row that is at least partly visible. */
  firstVisible(): number
  isDrawn(index: number): boolean
  remove(): void
}

// How many rows at a time come and go, and how many are ready outside the visible part.
const step = 10
const margin = 30

/** Browsers can't make an element higher than about 33 million pixels. */
export const maxHeight = 33_000_000

/** Keeps only the rows near the visible part in the page, so that size doesn't affect speed. */
export function virtualRows({ scroller, rowHeight, draw }: Options): VirtualRows {
  const element = make('div', 'flab-rows')
  const part = make('div')
  part.setAttribute('role', 'presentation')
  element.append(part)
  let count = 0
  let drawn = new Map<number, HTMLElement>()
  let first = -1
  let last = -1

  /** Draws what is near the visible part. Rows from `stale` on are brought up to date. */
  function refresh(stale = Number.POSITIVE_INFINITY) {
    // A scroller without a limit would ask for every row at once. No screen shows more than this.
    const height = Math.min(scroller.clientHeight, innerHeight)
    const start = Math.floor(scroller.scrollTop / rowHeight / step) * step - margin
    const nextFirst = Math.max(0, Math.min(start, count - 1))
    const nextLast = Math.min(count, start + Math.ceil(height / rowHeight) + step + 2 * margin)
    if (nextFirst === first && nextLast === last && stale >= last) return
    if (nextFirst !== first) part.style.transform = `translateY(${nextFirst * rowHeight}px)`
    first = nextFirst
    last = nextLast
    for (const [index, row] of drawn) {
      if (index >= first && index < last) continue
      row.remove()
      drawn.delete(index)
    }
    let after: ChildNode | null = part.firstChild
    for (let index = first; index < last; index++) {
      const old = drawn.get(index)
      const row = old && index < stale ? old : draw(index, old)
      if (row === after) {
        after = after.nextSibling
        continue
      }
      if (row !== old) {
        if (old && old === after) after = after.nextSibling
        old?.remove()
        drawn.set(index, row)
      }
      part.insertBefore(row, after)
    }
  }

  const onScroll = () => refresh()
  scroller.addEventListener('scroll', onScroll, { passive: true })
  const resized = new ResizeObserver(onScroll)
  resized.observe(scroller)

  function setCount(next: number) {
    if (next !== count) element.style.height = `${next * rowHeight}px`
    count = next
  }

  return {
    element,
    update(next) {
      setCount(next)
      refresh(0)
    },
    extend(next, from) {
      setCount(next)
      refresh(from)
    },
    dropFirst(asked) {
      const dropped = Math.min(asked, count)
      const moved = new Map<number, HTMLElement>()
      for (const [index, row] of drawn) {
        if (index >= dropped) moved.set(index - dropped, row)
        else row.remove()
      }
      drawn = moved
      const top = Math.max(0, scroller.scrollTop - dropped * rowHeight)
      setCount(count - dropped)
      first = -1
      scroller.scrollTop = top
      refresh()
    },
    scrollTo(index, where) {
      const top = index * rowHeight
      if (where === 'top') return this.setTop(top)
      // Something can lie over the top of the rows, such as the head of a table.
      const cover = element.offsetTop
      const room = scroller.clientHeight - cover
      if (top < scroller.scrollTop) this.setTop(top)
      else if (top + rowHeight > scroller.scrollTop + room) this.setTop(top + rowHeight - room)
    },
    setTop(top) {
      scroller.scrollTop = top
      refresh()
    },
    firstVisible: () => Math.min(count - 1, Math.floor(scroller.scrollTop / rowHeight)),
    isDrawn: (index) => drawn.has(index),
    remove() {
      scroller.removeEventListener('scroll', onScroll)
      resized.disconnect()
    },
  }
}
