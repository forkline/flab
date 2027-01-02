/**
 * Makes a picture ready for Flab, in the page, where the person sees what goes: as it is if it is
 * small, and else smaller. See `docs/decisions/0057-the-field-is-flabs.md#pictures`.
 */
import { inPixels } from './kept-pictures.ts'
import {
  type Kind,
  kindOf,
  largest,
  mostPixels,
  moves,
  scaled,
  scaleOf,
  sizeIn,
  small,
} from './picture-size.ts'
import { sizeOf } from './words.ts'

export type Prepared =
  /** `small` is a `data:` address. `note` is what was changed about it. */
  { picture: Blob; small: string; note?: string } | { why: string }

/** More than this isn't read at all, or it would fill the memory of the page. */
const mostRead = 100_000_000
/** The longer side of the small one, for a place of about 48 pixels on a sharp screen. */
const smallSide = 160
/** Text stays sharp in the first ones. The last ones are for photos that are large all the same. */
const qualities = [0.92, 0.85, 0.8]
/** With the last of them, this is still fine. */
const fine = 1_000_000

const unread =
  'This browser can’t read it as a picture. PNG, JPEG, GIF and WebP work, and nothing else does for sure.'

export async function prepare(file: Blob): Promise<Prepared> {
  if (file.size === 0) return { why: 'It is empty.' }
  if (file.size > mostRead) return { why: `It has ${sizeOf(file.size)}, and that is too much.` }
  const bytes = await file.arrayBuffer().then(
    (all) => new Uint8Array(all),
    () => undefined,
  )
  // A small file can be a picture that fills the memory, so one that doesn't say its size stays closed.
  const size = bytes && sizeIn(bytes)
  if (!size) return { why: unread }
  if (size.width * size.height > mostPixels)
    return {
      why: `It has ${inPixels(size)} pixels, and this page opens up to ${mostPixels / 1_000_000} million. Make it smaller, and add it again.`,
    }
  const bitmap = await createImageBitmap(file).catch(() => undefined)
  if (!bitmap) return { why: unread }
  try {
    return await decide(file, bytes, bitmap)
  } catch {
    // Such as a canvas that is larger than the browser makes one.
    return { why: 'This browser couldn’t make it smaller.' }
  } finally {
    bitmap.close()
  }
}

async function decide(file: Blob, bytes: Uint8Array, bitmap: ImageBitmap): Promise<Prepared> {
  const { width, height } = bitmap
  const kind = kindOf(bytes)
  const scale = scaleOf(width, height)
  const longest = Math.max(width, height)
  const little = littleOf(bitmap)
  if (kind && scale === 1 && file.size <= small) return { picture: file, small: little }
  if (moves(bytes, kind)) {
    if (file.size <= largest.bytes && longest <= largest.side)
      return { picture: file, small: little }
    return {
      why: `It moves, and a smaller copy would stand still. Flab takes up to 3.75 MB and 3,000 pixels a side, and this one has ${sizeOf(file.size)} and ${inPixels(bitmap)}. Add a picture of the moment that counts.`,
    }
  }
  const { picture, by } = await smaller(bitmap, scale, kind)
  // One with a lot of detail can grow, and what goes shouldn't be worse and larger.
  if (by === 1 && kind && picture.size >= file.size && file.size <= largest.bytes)
    return { picture: file, small: little }
  const notes = [
    by < 1
      ? `Made smaller, from ${inPixels(bitmap)}.`
      : picture.size < file.size
        ? `Made smaller, from ${sizeOf(file.size)}.`
        : 'Changed into a kind that Flab takes.',
    by < 0.5 && 'Small text may be hard to read.',
  ]
  return { picture, small: little, note: notes.filter(Boolean).join(' ') }
}

function littleOf(bitmap: ImageBitmap) {
  const scale = Math.min(1, smallSide / Math.max(bitmap.width, bitmap.height))
  const little = drawn(bitmap, scale).toDataURL('image/webp', 0.8)
  if (little.startsWith('data:image/webp')) return little
  // Without WebP, the browser gives a PNG, which is several times as large in its storage.
  return drawn(bitmap, scale, 'white').toDataURL('image/jpeg', 0.8)
}

/** The best one that is small, and how much smaller its sides are. */
async function smaller(bitmap: ImageBitmap, scale: number, kind: Kind | undefined) {
  let by = scale
  for (let tries = 0; ; tries++) {
    const canvas = drawn(bitmap, by)
    // Without loss, unless it lost something already.
    if (kind !== 'image/jpeg') {
      const picture = await encoded(canvas, 'image/png')
      if (picture.size <= small) return { picture, by }
    }
    // Only made when the browser can't write WebP, because it has nothing for what is see-through.
    let white: HTMLCanvasElement | undefined
    let last: Blob | undefined
    for (const quality of qualities) {
      last = await encoded(canvas, 'image/webp', quality)
      if (last.type !== 'image/webp') {
        white ??= drawn(bitmap, by, 'white')
        last = await encoded(white, 'image/jpeg', quality)
      }
      if (last.size <= small) return { picture: last, by }
    }
    if (last && (last.size <= fine || tries === 4)) return { picture: last, by }
    by *= 0.75
  }
}

function drawn(bitmap: ImageBitmap, scale: number, behind?: string) {
  const canvas = document.createElement('canvas')
  canvas.width = scaled(bitmap.width, scale)
  canvas.height = scaled(bitmap.height, scale)
  const context = canvas.getContext('2d')
  if (!context) throw new Error('No canvas')
  if (behind) {
    context.fillStyle = behind
    context.fillRect(0, 0, canvas.width, canvas.height)
  }
  context.imageSmoothingQuality = 'high'
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height)
  return canvas
}

const encoded = (canvas: HTMLCanvasElement, type: string, quality?: number) =>
  new Promise<Blob>((resolve, reject) =>
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new Error('No picture'))),
      type,
      quality,
    ),
  )
