/**
 * Nobody says yes to what they haven't got to: a yes counts once the end of the text was in sight, as
 * in the question of an agent. See decision 0055.
 */
export class ToEnd {
  seen = $state(false)
  /** It wasn't from the start, so a line says why the yes waits. */
  isLong = $state(false)

  /** For an element right after the text, inside of what scrolls. Attached anew, all begins again. */
  readonly watch = (end: HTMLElement) => {
    const scroller = end.closest('.all') ?? document.documentElement
    this.seen = false
    this.isLong = false
    const look = () => {
      if (this.seen) return
      const box = scroller.getBoundingClientRect()
      const { height, bottom } = end.getBoundingClientRect()
      if (height === 0) return
      if (bottom > Math.min(box.bottom, innerHeight) + 1) this.isLong = true
      else {
        this.seen = true
        // Nobody scrolled: there was too little room only for a moment.
        if (scroller.scrollTop === 0) this.isLong = false
      }
    }
    // They come after the page has been laid out.
    const sizes = new ResizeObserver(look)
    sizes.observe(scroller)
    const sights = new IntersectionObserver(look)
    sights.observe(end)
    scroller.addEventListener('scroll', look, { passive: true })
    return () => {
      sizes.disconnect()
      sights.disconnect()
      scroller.removeEventListener('scroll', look)
    }
  }
}
