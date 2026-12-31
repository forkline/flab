/**
 * Brings the keyboard to `target` if the button that had it is gone, and leaves it with whoever took
 * it somewhere else meanwhile. `from` is where the button was.
 */
export function goTo(target: HTMLElement | null | undefined, from: Element | null | undefined) {
  const at = document.activeElement
  if (at && at !== document.body && !from?.contains(at)) return
  target?.focus({ preventScroll: true })
}
