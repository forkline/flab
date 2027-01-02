import { type Picture, visibly } from '@forkline/flab-tool'
import { button, make } from './make.ts'

/** What is shown of one. */
type Shown = Pick<Picture, 'id' | 'width' | 'height' | 'name'>

type Read = (picture: string) => Promise<Blob>

const inPixels = ({ width, height }: Shown) =>
  [width, height].map((side) => side.toLocaleString('en-US')).join(' × ')

/** So often one is tried again by itself, each time that it comes back near the screen. */
const mostTries = 3
/** What Flab says to a tool that isn't its own. Another try gets the same answer. */
const never = /^Refused: only Flab/

/**
 * The pictures of a message, each as a button that opens it large. One is read when it comes near
 * the screen. Its place has the right size before, so nothing moves.
 */
export function picturesOf(list: readonly Shown[], read: Read, signal: AbortSignal) {
  const all = make('div', list.length > 1 ? 'pictures several' : 'pictures')
  const comes = new Map<Element, (isNear: boolean) => void>()
  const near = new IntersectionObserver(
    (seen) => {
      for (const { target, isIntersecting } of seen) comes.get(target)?.(isIntersecting)
    },
    { rootMargin: '400px' },
  )
  signal.addEventListener('abort', () => near.disconnect())
  const watch: Watch = (element, tell) => {
    comes.set(element, tell)
    near.observe(element)
    return () => {
      comes.delete(element)
      near.unobserve(element)
    }
  }
  for (const picture of list) all.append(shown(picture, read, watch, signal))
  return all
}

/** Tells whether it is near the screen, at once and with each change. Gives back how to end that. */
type Watch = (element: Element, tell: (isNear: boolean) => void) => () => void

function shown(picture: Shown, read: Read, watch: Watch, signal: AbortSignal) {
  // Whoever made the file chose its name, and can have given it none.
  const given = visibly(picture.name ?? '')
  const name = given || 'Picture without a name'
  const about = `${given ? `Picture “${given}”` : name}, ${inPixels(picture)}.`
  let whole: Blob | undefined
  const element = button('', () => {
    if (whole) openLarge(name, whole, signal)
  })
  element.className = 'picture'
  element.setAttribute('aria-label', `${about} Open it large.`)
  element.title = name
  const reserve = (width: number, height: number) => {
    element.style.setProperty('--width', String(width))
    element.style.setProperty('--height', String(height))
  }
  reserve(picture.width, picture.height)

  /** What stands there instead of it. */
  let words: HTMLElement | undefined
  let tries = 0
  let isReading = false

  function instead(why: string, isOver: boolean) {
    const now = make('p', 'small quiet', `${about} It can’t be shown here. ${why}`)
    const hadKeyboard = words?.contains(document.activeElement)
    ;(words ?? element).replaceWith(now)
    words = now
    if (isOver) return
    const again = button('Try again', () => {
      if (isReading) return
      end()
      again.textContent = 'Reading it…'
      void load()
    })
    again.setAttribute('aria-label', `Try again: ${name}`)
    now.append(' ', again)
    if (hadKeyboard) again.focus({ preventScroll: true })
    // Not while it stays in sight, or it would be tried without a pause.
    let wasAway = false
    const end = watch(now, (isNear) => {
      if (!isNear) wasAway = true
      else if (wasAway && !isReading && tries < mostTries) {
        end()
        tries += 1
        void load()
      }
    })
  }

  async function load() {
    isReading = true
    let blob: Blob
    try {
      blob = await read(picture.id)
    } catch (error) {
      const { message } = error as Error
      if (!signal.aborted) instead(message, never.test(message))
      return
    } finally {
      isReading = false
    }
    if (signal.aborted) return
    const image = drawn(blob, '')
    // A photo can say that it lies on its side, and then it is drawn as high as Flab says it is wide.
    image.addEventListener('load', () => reserve(image.naturalWidth, image.naturalHeight))
    image.addEventListener('error', () => instead('This browser can’t read it.', true))
    whole = blob
    element.replaceChildren(image)
    if (!words) return
    const hadKeyboard = words.contains(document.activeElement)
    words.replaceWith(element)
    words = undefined
    if (hadKeyboard) element.focus({ preventScroll: true })
  }

  const end = watch(element, (isNear) => {
    if (!isNear) return
    end()
    void load()
  })
  return element
}

/** Its address is given back as soon as it is drawn. */
function drawn(blob: Blob, alt: string) {
  const image = make('img')
  image.alt = alt
  const address = URL.createObjectURL(blob)
  const done = () => URL.revokeObjectURL(address)
  image.addEventListener('load', done)
  image.addEventListener('error', done)
  image.src = address
  return image
}

function openLarge(name: string, blob: Blob, signal: AbortSignal) {
  const dialog = make('dialog', 'large')
  dialog.setAttribute('aria-label', name)
  const head = make('header')
  head.append(
    make('h2', '', name),
    button('Close', () => dialog.close()),
  )
  dialog.append(head, drawn(blob, name))
  // The browser gives the keyboard back to the small one.
  dialog.addEventListener('close', () => dialog.remove())
  const close = () => dialog.close()
  signal.addEventListener('abort', close)
  dialog.addEventListener('close', () => signal.removeEventListener('abort', close))
  document.body.append(dialog)
  dialog.showModal()
}
