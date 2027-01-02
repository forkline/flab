/**
 * What is decided about a picture before it goes to Flab, without anything of the browser. See
 * `docs/decisions/0057-the-field-is-flabs.md#pictures`.
 */

/** What Flab takes. See `docs/decisions/0061-a-conversation.md#pictures-in-a-message`. */
export const largest = { bytes: 3_750_000, side: 3_000 }
/** Up to here a picture goes as it is. Every later turn sends it again. */
export const small = 500_000
/** A usual longer side, which a model still gets most of. */
const longer = 2_000
/** What a long narrow one keeps for its shorter side, if there is room for it. */
const narrow = 1_000

export type Kind = 'image/png' | 'image/jpeg' | 'image/gif' | 'image/webp'

const text = (bytes: Uint8Array, at: number, length: number) =>
  String.fromCharCode(...bytes.subarray(at, at + length))

/** By its first bytes, as Flab looks at it. A name or a browser can be wrong. */
export function kindOf(bytes: Uint8Array): Kind | undefined {
  if (text(bytes, 0, 8) === '\x89PNG\r\n\x1a\n') return 'image/png'
  if (text(bytes, 0, 3) === '\xff\xd8\xff') return 'image/jpeg'
  if (/^GIF8[79]a$/.test(text(bytes, 0, 6))) return 'image/gif'
  if (text(bytes, 0, 4) === 'RIFF' && text(bytes, 8, 4) === 'WEBP') return 'image/webp'
  return undefined
}

/**
 * More than this isn't opened. A picture that is opened takes four bytes for each pixel, however
 * small its file is, so this is 256 MB. The largest photos of most phones have 50 million.
 */
export const mostPixels = 64_000_000

export interface Size {
  width: number
  height: number
}

/**
 * How large a picture says that it is, without opening it. Nothing if it doesn't say so, or if this
 * is no kind that is known here.
 */
export function sizeIn(bytes: Uint8Array): Size | undefined {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  try {
    const size = readSize(bytes, view)
    return size && size.width > 0 && size.height > 0 ? size : undefined
  } catch (error) {
    // It ends before its size.
    if (error instanceof RangeError) return undefined
    throw error
  }
}

function readSize(bytes: Uint8Array, view: DataView): Size | undefined {
  switch (kindOf(bytes)) {
    case 'image/png':
      if (text(bytes, 12, 4) !== 'IHDR') return undefined
      return { width: view.getUint32(16), height: view.getUint32(20) }
    case 'image/jpeg':
      return jpegSize(view)
    case 'image/gif':
      return gifSize(bytes, view)
    case 'image/webp':
      return webpSize(bytes, view)
    default:
  }
  // Both sides are signed here: a height below 0 only says that the first line is at the top.
  if (text(bytes, 0, 2) === 'BM')
    return { width: Math.abs(view.getInt32(18, true)), height: Math.abs(view.getInt32(22, true)) }
  // AVIF and HEIC
  return text(bytes, 4, 4) === 'ftyp' ? largestInside(bytes, view) : undefined
}

function jpegSize(view: DataView): Size | undefined {
  for (let at = 2; ; ) {
    if (view.getUint8(at) !== 0xff) return undefined
    const mark = view.getUint8(at + 1)
    // There can be more of these before a mark.
    if (mark === 0xff) at += 1
    // No mark. A browser reads on right after it, so its size could be another one.
    else if (mark === 0) return undefined
    // Marks without anything behind them.
    else if (mark === 0x01 || (mark >= 0xd0 && mark <= 0xd7)) at += 2
    else if (mark >= 0xc0 && mark <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(mark))
      return { height: view.getUint16(at + 5), width: view.getUint16(at + 7) }
    // The picture itself, or its end, and it hasn't said how large it is.
    else if (mark === 0xda || mark === 0xd9) return undefined
    else at += 2 + view.getUint16(at + 2)
  }
}

function gifSize(bytes: Uint8Array, view: DataView): Size {
  // A browser makes room for a first image that is larger than what the file says of itself.
  const [first] = imagesOf(bytes)
  const side = (whole: number, from: number, length: number) =>
    Math.max(
      view.getUint16(whole, true),
      first === undefined
        ? 0
        : view.getUint16(first + from, true) + view.getUint16(first + length, true),
    )
  return { width: side(6, 1, 5), height: side(8, 3, 7) }
}

function webpSize(bytes: Uint8Array, view: DataView): Size | undefined {
  const type = text(bytes, 12, 4)
  // Three bytes for each side, less one.
  if (type === 'VP8X')
    return {
      width: (view.getUint32(24, true) & 0xffffff) + 1,
      height: (view.getUint32(26, true) >>> 8) + 1,
    }
  // The upper two bits of each say how to show it.
  if (type === 'VP8 ')
    return {
      width: view.getUint16(26, true) & 0x3fff,
      height: view.getUint16(28, true) & 0x3fff,
    }
  if (type !== 'VP8L') return undefined
  // 14 bits for each side, less one.
  const sides = view.getUint32(21, true)
  return { width: (sides & 0x3fff) + 1, height: ((sides >>> 14) & 0x3fff) + 1 }
}

/** It can have parts and a small copy, and each says its size. The whole one is the largest. */
function largestInside(bytes: Uint8Array, view: DataView): Size | undefined {
  let largest: Size | undefined
  for (let at = 0; at + 16 <= bytes.length; at++) {
    // `ispe`
    if (bytes[at] !== 0x69 || view.getUint32(at) !== 0x69737065) continue
    const size = { width: view.getUint32(at + 8), height: view.getUint32(at + 12) }
    if (!largest || size.width * size.height > largest.width * largest.height) largest = size
  }
  return largest
}

/** Whether it has more than one picture, of which a smaller copy would only have the first. */
export function moves(bytes: Uint8Array, kind: Kind | undefined): boolean {
  if (kind === 'image/gif') return gifMoves(bytes)
  if (kind === 'image/png') return pngMoves(bytes)
  // The second bit of the flags in the first part.
  return kind === 'image/webp' && text(bytes, 12, 4) === 'VP8X' && ((bytes[20] ?? 0) & 2) !== 0
}

function pngMoves(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  for (let at = 8; at + 8 <= bytes.length; ) {
    const type = text(bytes, at + 4, 4)
    if (type === 'acTL') return true
    if (type === 'IDAT') return false
    at += view.getUint32(at) + 12
  }
  return false
}

const gifMoves = (bytes: Uint8Array) => [...imagesOf(bytes, 2)].length > 1

/** Where the first images of a GIF begin. */
function* imagesOf(bytes: Uint8Array, most = 1) {
  const byte = (at: number) => bytes[at] ?? 0
  /** The bytes of a table of colours, if these flags say that there is one. */
  const colours = (flags: number) => (flags & 0x80 ? 3 * 2 ** ((flags & 7) + 1) : 0)
  let at = 13 + colours(byte(10))
  /** Parts of at most 255 bytes, until an empty one. */
  const skip = () => {
    while (at < bytes.length && byte(at) !== 0) at += byte(at) + 1
    at += 1
  }
  for (let images = 0; at < bytes.length && images < most; ) {
    const what = byte(at)
    if (what === 0x21) {
      at += 2
      skip()
    } else if (what === 0x2c) {
      images += 1
      yield at
      at += 10 + colours(byte(at + 9)) + 1
      skip()
    } else return
  }
}

/** How much smaller each side becomes, at most 1. */
export function scaleOf(width: number, height: number) {
  const long = Math.max(width, height)
  const short = Math.min(width, height)
  return Math.min(1, Math.max(longer / long, Math.min(largest.side / long, narrow / short)))
}

export const scaled = (side: number, scale: number) => Math.max(1, Math.round(side * scale))
