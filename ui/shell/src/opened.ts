/**
 * Calls `saw` when what is in `element` comes onto the screen, and again when it leaves it, so that
 * what arrived while the person looked counts as seen. Returns what ends it.
 */
export function whileSeen(element: Element, saw: () => void) {
  let isShown = false
  const isVisible = () => document.visibilityState === 'visible'
  const observer = new IntersectionObserver((entries) => {
    const was = isShown
    isShown = entries.at(-1)?.isIntersecting ?? false
    if (isVisible() && (isShown || was)) saw()
  })
  observer.observe(element)
  const turned = () => {
    if (isShown) saw()
  }
  document.addEventListener('visibilitychange', turned)
  return () => {
    observer.disconnect()
    document.removeEventListener('visibilitychange', turned)
    if (isShown && isVisible()) saw()
  }
}
