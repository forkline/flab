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

/** Whether it has more than one picture, of which a smaller copy would only have the first. */
export function moves(bytes: Uint8Array, kind: Kind | undefined): boolean {
  if (kind === 'image/gif') return gifMoves(bytes)
  if (kind === 'image/png') return pngMoves(bytes)
  // The second bit of the flags in the first part.
  return kind === 'image/webp' && text(bytes, 12, 4) === 'VP8X' && ((bytes[20] ?? 0) & 2) !== 0
}

/**
 * Whether a camera wrote something into it, such as which side is up, which not every reader looks
 * at, and where it was taken, which hardly anybody means to send.
 */
export function hasNotes(bytes: Uint8Array, kind: Kind | undefined) {
  if (kind !== 'image/jpeg') return false
  // Each part has its length after its mark, until the picture itself begins.
  for (let at = 2; bytes[at] === 0xff && bytes[at + 1] !== 0xda; ) {
    if (bytes[at + 1] === 0xe1 && text(bytes, at + 4, 4) === 'Exif') return true
    at += 2 + ((bytes[at + 2] ?? 0) << 8) + (bytes[at + 3] ?? 0)
  }
  return false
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

function gifMoves(bytes: Uint8Array) {
  const byte = (at: number) => bytes[at] ?? 0
  /** The bytes of a table of colours, if these flags say that there is one. */
  const colours = (flags: number) => (flags & 0x80 ? 3 * 2 ** ((flags & 7) + 1) : 0)
  let at = 13 + colours(byte(10))
  /** Parts of at most 255 bytes, until an empty one. */
  const skip = () => {
    while (at < bytes.length && byte(at) !== 0) at += byte(at) + 1
    at += 1
  }
  let images = 0
  while (at < bytes.length) {
    const what = byte(at)
    if (what === 0x21) {
      at += 2
      skip()
    } else if (what === 0x2c) {
      images += 1
      if (images > 1) return true
      at += 10 + colours(byte(at + 9)) + 1
      skip()
    } else return false
  }
  return false
}

/** How much smaller each side becomes, at most 1. */
export function scaleOf(width: number, height: number) {
  const long = Math.max(width, height)
  const short = Math.min(width, height)
  return Math.min(1, Math.max(longer / long, Math.min(largest.side / long, narrow / short)))
}

export const scaled = (side: number, scale: number) => Math.max(1, Math.round(side * scale))
