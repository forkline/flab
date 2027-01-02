/**
 * Opening a row is harmless, so a press on one always opens: the row that was under the pointer when
 * it was pressed, also if the rows moved before it was let go. See
 * `docs/decisions/0061-a-conversation.md#the-list-beside-the-conversation`.
 */
import { on } from 'svelte/events'

/** Further than a hand moves while it presses, and as far as one that selects or drags. */
const still = 8

/** For `{@attach}` at a list whose buttons for a row have its id in `data-id`. */
export const rowPresses = (open: (id: string) => void) => (list: HTMLElement) => {
  let pressed: { id: string; x: number; y: number } | undefined
  /** What the click before this one was on, if it was a row. */
  let clicked: string | undefined
  function opens({ clientX, clientY }: MouseEvent, here?: string) {
    const one = pressed
    pressed = undefined
    // What helps somebody to press can send a click with no press before it.
    if (!one) return here && open(here)
    if (Math.hypot(clientX - one.x, clientY - one.y) < still) open(one.id)
  }
  const ended = new AbortController()
  const { signal } = ended
  const offs = [
    on(list, 'pointerdown', ({ target, button, clientX, clientY }) => {
      const id = (target as Element).closest<HTMLElement>('button[data-id]')?.dataset.id
      pressed = button === 0 && id ? { id, x: clientX, y: clientY } : undefined
    }),
    on(list, 'contextmenu', () => {
      pressed = undefined
    }),
    on(list, 'click', (event) => {
      // A key is for the row that has the keyboard, and so is a screen reader.
      const row = (event.target as Element).closest<HTMLElement>('button[data-id]')
      const before = clicked
      clicked = row?.dataset.id
      // The second click of a double click is for what the first one was on, and that one can be gone.
      if (event.detail > 1 && before !== row?.dataset.id) pressed = undefined
      else if (event.detail > 0) opens(event, row?.dataset.id)
      else if (row?.dataset.id) open(row.dataset.id)
    }),
  ]
  addEventListener('pointercancel', () => (pressed = undefined), { signal })
  addEventListener(
    'pointerup',
    (event) => {
      const mine = pressed
      if (!mine || event.pointerType !== 'mouse') return
      // The browser tells of no click if the button that was pressed isn't there any more.
      setTimeout(() => pressed === mine && opens(event))
    },
    { signal },
  )
  return () => {
    ended.abort()
    for (const off of offs) off()
  }
}
