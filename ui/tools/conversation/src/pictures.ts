import { type Picture, visibly } from '@forkline/flab-tool'
import { button, make } from './make.ts'

type Read = (picture: string) => Promise<Blob>

const inPixels = ({ width, height }: Picture) =>
  [width, height].map((side) => side.toLocaleString('en-US')).join(' × ')

/**
 * The pictures of a message, each as a button that opens it large. One is read when it comes near
 * the screen. Its place has the right size before, so nothing moves.
 */
export function picturesOf(list: readonly Picture[], read: Read, signal: AbortSignal) {
  const all = make('div', list.length > 1 ? 'pictures several' : 'pictures')
  const near = new IntersectionObserver(
    (seen) => {
      for (const { target, isIntersecting } of seen) {
        if (!isIntersecting) continue
        near.unobserve(target)
        load.get(target)?.()
      }
    },
    { rootMargin: '400px' },
  )
  const load = new Map<Element, () => void>()
  signal.addEventListener('abort', () => near.disconnect())
  for (const picture of list) {
    const one = shown(picture, read, signal)
    load.set(one.element, one.load)
    all.append(one.element)
    near.observe(one.element)
  }
  return all
}

function shown(picture: Picture, read: Read, signal: AbortSignal) {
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

  function instead(why: string) {
    const words = `${about} It can’t be shown here. ${why}`
    element.replaceWith(make('p', 'small quiet', words))
  }

  async function load() {
    let blob: Blob
    try {
      blob = await read(picture.id)
    } catch (error) {
      return instead((error as Error).message)
    }
    if (signal.aborted) return
    const image = drawn(blob, '')
    // A photo can say that it lies on its side, and then it is drawn as high as Flab says it is wide.
    image.addEventListener('load', () => reserve(image.naturalWidth, image.naturalHeight))
    image.addEventListener('error', () => instead('This browser can’t read it.'))
    whole = blob
    element.replaceChildren(image)
  }

  return { element, load }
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
