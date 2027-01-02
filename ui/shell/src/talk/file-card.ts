/** A file that goes along with a message as a card with its text, cut as Flab cuts all cards. */

import { visibly } from '../visibly.ts'
import type { Card } from './source.ts'
import { sizeOf } from './words.ts'

/** How much of it is on the card, in bytes. The core has the same. */
const mostOnCard = 20 * 1024
/** How much the engine can read afterwards. */
const mostKept = 200_000
const longestTitle = 200

const bytes = new TextEncoder()
const isInside = (byte: number | undefined) => byte !== undefined && (byte & 0xc0) === 0x80

/** Bytes that are no text are an error. */
function read(from: Uint8Array) {
  const text = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true }).decode(from)
  if (text.includes('\0')) throw new TypeError('no text')
  return text
}

/** The beginning and the end, in whole characters, with how much is missing. */
async function cut(
  size: number,
  part: (from: number, to: number) => Promise<Uint8Array>,
  most: number,
) {
  const half = Math.floor((most - 100) / 2)
  const first = await part(0, half + 1)
  let end = half
  while (isInside(first[end])) end--
  const last = await part(size - half, size)
  let skipped = 0
  while (isInside(last[skipped])) skipped++
  const missing = size - half + skipped - end
  const middle = `\n[… Flab left out ${missing} bytes here …]\n`
  return read(first.subarray(0, end)) + middle + read(last.subarray(skipped))
}

const cutText = (text: string, most: number) => {
  const all = bytes.encode(text)
  return cut(all.length, async (from, to) => all.subarray(from, to), most)
}

/** The card, or why there is none. */
export async function cardOfFile(file: File): Promise<Card | string> {
  const name = visibly(file.name).replaceAll(/\s+/g, ' ').trim() || 'a file without a name'
  if (file.size === 0) return `“${name}” is empty`
  const part = async (from: number, to: number) =>
    new Uint8Array(await file.slice(from, to).arrayBuffer())
  const title = Array.from(`File: ${name}`).slice(0, longestTitle).join('')
  try {
    if (file.size <= mostKept) {
      const text = read(await part(0, file.size))
      if (file.size <= mostOnCard) return { title, text }
      return { title, text: await cutText(text, mostOnCard), whole: text }
    }
    const note = `[This is ${file.size} bytes long. Flab has only its beginning and its end.]\n`
    const room = mostKept - note.length
    const whole = note + (await cut(file.size, part, room))
    return { title, text: await cutText(whole, mostOnCard), whole, lost: file.size - room }
  } catch (error) {
    return error instanceof TypeError
      ? `“${name}” is neither a picture nor text (${sizeOf(file.size)})`
      : `“${name}” can’t be read`
  }
}

/** Some systems give no type. The bytes say later whether it really is one. */
export const isPicture = ({ type, name }: File) =>
  type
    ? type.startsWith('image/')
    : !name || /\.(avif|bmp|gif|hei[cf]|jpe?g|png|tiff?|webp)$/i.test(name)
