/** What is decided about a picture before it goes to Flab, and what a draft keeps of it. */
import { expect, test } from '@playwright/test'
import { parseMessage } from '../shell/src/messages.ts'
import { noPicturesWith } from '../shell/src/talk/engines.ts'
import {
  goAlong,
  isOver,
  isPictureKept,
  type KeptPicture,
  nameOf,
  nextOver,
} from '../shell/src/talk/kept-pictures.ts'
import {
  kindOf,
  mostPixels,
  moves,
  scaled,
  scaleOf,
  sizeIn,
} from '../shell/src/talk/picture-size.ts'
import { gif, png, vastPng } from './core/making-pictures.ts'

const latin = (text: string) => new Uint8Array(Buffer.from(text, 'latin1'))
const webp = (flags: number) => {
  const bytes = latin(`RIFF....WEBPVP8X....${' '.repeat(10)}`)
  bytes[20] = flags
  return bytes
}

test('a picture is known by its first bytes, whatever it is called', () => {
  expect(kindOf(png('a.gif', 1, 1).buffer)).toBe('image/png')
  expect(kindOf(gif('a.png', 1, 1, 1).buffer)).toBe('image/gif')
  expect(kindOf(latin('\xff\xd8\xff\xe0'))).toBe('image/jpeg')
  expect(kindOf(webp(0))).toBe('image/webp')
  for (const other of ['', 'GIF', 'GIF88a', '<svg xmlns=', 'RIFF....WAVE'])
    expect(kindOf(latin(other))).toBeUndefined()
})

test('one that moves is told from one that stands still', () => {
  expect(moves(gif('a', 9, 9, 1).buffer, 'image/gif')).toBe(false)
  expect(moves(gif('a', 9, 9, 2).buffer, 'image/gif')).toBe(true)
  expect(moves(webp(0), 'image/webp')).toBe(false)
  expect(moves(webp(2), 'image/webp')).toBe(true)
  const { buffer } = png('a', 9, 9)
  expect(moves(buffer, 'image/png')).toBe(false)
  // The mark of one that moves comes before the first picture.
  const mark = Buffer.concat([Buffer.of(0, 0, 0, 8), latin('acTL'), Buffer.alloc(12)])
  const moving = Buffer.concat([buffer.subarray(0, 33), mark, buffer.subarray(33)])
  expect(moves(moving, 'image/png')).toBe(true)
  // Cut off anywhere, looking at it still ends.
  for (const [bytes, kind] of [
    [gif('a', 9, 9, 2).buffer, 'image/gif'],
    [moving, 'image/png'],
  ] as const)
    for (let end = 0; end < bytes.length; end++) moves(bytes.subarray(0, end), kind)
})

test('a picture says how large it is before anybody opens it', () => {
  const size = (width: number, height: number) => ({ width, height })
  /** Numbers of so many bytes, the largest or the smallest part of each first. */
  const bytes = (length: number, ...numbers: number[]) =>
    Buffer.concat(
      numbers.map((number) => {
        const one = Buffer.alloc(length)
        one.writeUIntBE(number, 0, length)
        return one
      }),
    )
  const turned = (length: number, ...numbers: number[]) =>
    Buffer.concat(numbers.map((number) => bytes(length, number).reverse()))

  expect(sizeIn(png('a', 300, 20).buffer)).toEqual(size(300, 20))
  expect(sizeIn(vastPng('a', 12_000, 12_000).buffer)).toEqual(size(12_000, 12_000))
  expect(sizeIn(gif('a', 60, 40, 2).buffer)).toEqual(size(60, 40))
  // A first image that is larger than the page it stands on.
  const wide = Buffer.from(gif('a', 1, 1, 1).buffer)
  turned(2, 0, 0, 60_000, 50_000).copy(wide, wide.indexOf(0x2c, 19) + 1)
  expect(sizeIn(wide)).toEqual(size(60_000, 50_000))

  const start = Buffer.of(0xff, 0xd8)
  // Its colours, with what looks like a size in them, and marks that nothing follows.
  const before = Buffer.of(0xff, 0xc4, 0, 8, 0xff, 0xc0, 0, 9, 9, 9, 0xff, 0x01, 0xff)
  const frame = Buffer.concat([Buffer.of(0xff, 0xc2, 0, 17, 8), bytes(2, 3000, 4000)])
  expect(sizeIn(Buffer.concat([start, before, frame]))).toEqual(size(4000, 3000))
  expect(sizeIn(Buffer.concat([start, Buffer.of(0xff, 0xda, 0, 2), frame]))).toBeUndefined()

  // No mark, though what follows it looks like a part to jump over. A browser finds the frame in it.
  const hidden = Buffer.concat([Buffer.of(0xff, 0, 0, 2 + frame.length + 1, 0xff), frame])
  const small = Buffer.concat([Buffer.of(0xff, 0xc0, 0, 17, 8), bytes(2, 10, 10)])
  expect(sizeIn(Buffer.concat([start, hidden, small]))).toBeUndefined()

  const webpOf = (type: string, body: Buffer) =>
    Buffer.concat([latin(`RIFF....WEBP${type}....`), body])
  const canvas = Buffer.concat([Buffer.alloc(4), turned(3, 15_999, 299)])
  expect(sizeIn(webpOf('VP8X', canvas))).toEqual(size(16_000, 300))
  const lossy = Buffer.concat([Buffer.of(0, 0, 0, 0x9d, 1, 0x2a), turned(2, 0x4000 + 700, 500)])
  expect(sizeIn(webpOf('VP8 ', lossy))).toEqual(size(700, 500))
  const lossless = Buffer.concat([Buffer.of(0x2f), turned(4, 699 + (499 << 14))])
  expect(sizeIn(webpOf('VP8L', lossless))).toEqual(size(700, 500))

  const part = (width: number, height: number) =>
    Buffer.concat([latin('ispe'), bytes(4, 0, width, height)])
  const avif = Buffer.concat([latin('....ftypavif'), part(512, 512), part(4032, 3024), part(9, 9)])
  expect(sizeIn(avif)).toEqual(size(4032, 3024))
  const bmp = Buffer.concat([latin('BM'), Buffer.alloc(16), turned(4, 640, 2 ** 32 - 480)])
  expect(sizeIn(bmp)).toEqual(size(640, 480))

  for (const none of ['', 'BM', '<svg width="9" height="9">', 'II*\0', '....ftypavif'])
    expect(sizeIn(latin(none))).toBeUndefined()
  expect(sizeIn(png('a', 0, 5).buffer)).toBeUndefined()
  // Cut off anywhere, looking at it still ends.
  for (const whole of [png('a', 9, 9).buffer, wide, avif, Buffer.concat([start, before, frame])])
    for (let end = 0; end < whole.length; end++) sizeIn(whole.subarray(0, end))
  expect(50_000_000).toBeLessThan(mostPixels)
})

test('a large one gets smaller, and a long narrow one keeps what makes it readable', () => {
  const sizeOf = (width: number, height: number) => {
    const scale = scaleOf(width, height)
    return [scaled(width, scale), scaled(height, scale)]
  }
  expect(sizeOf(1280, 800)).toEqual([1280, 800])
  expect(sizeOf(2000, 2000)).toEqual([2000, 2000])
  expect(sizeOf(3840, 2160)).toEqual([2000, 1125])
  // The screen of a phone, and a whole page.
  expect(sizeOf(1179, 2556)).toEqual([1000, 2168])
  expect(sizeOf(1280, 6000)).toEqual([640, 3000])
  expect(sizeOf(20_000, 1)).toEqual([3000, 1])
})

const kept = { id: 'a', name: 'a.png', mime: 'image/png', bytes: 5, width: 1, height: 1 }

test('a draft keeps only what has the right shape', () => {
  expect(isPictureKept(kept)).toBe(true)
  expect(isPictureKept({ ...kept, at: 1, small: 'data:image/png;base64,', note: 'x' })).toBe(true)
  // Not every picture has a name.
  const unnamed: KeptPicture = { ...kept }
  delete unnamed.name
  expect(isPictureKept(unnamed)).toBe(true)
  expect(nameOf(unnamed)).toBe('Picture without a name')
  for (const wrong of [
    null,
    'a',
    { ...kept, id: 5 },
    { ...kept, name: 5 },
    { ...kept, width: '1' },
    { ...kept, at: 'today' },
    { ...kept, gone: 'yes' },
    { ...kept, small: 'https://example.com/a.png' },
    { ...kept, small: 'data:text/html,' },
  ])
    expect(isPictureKept(wrong)).toBe(false)
})

test('a picture is over after a day, and one of a message never by itself', () => {
  const day = 24 * 60 * 60 * 1_000
  const now = 10 * day
  expect(isOver({ ...kept, at: now - day / 2 }, now)).toBe(false)
  expect(isOver({ ...kept, at: now - day }, now)).toBe(true)
  expect(isOver({ ...kept, of: 'c' }, now)).toBe(false)
  expect(isOver({ ...kept, of: 'c', gone: true }, now)).toBe(true)
  const soon = { ...kept, at: now - day / 2 }
  const at = nextOver([soon, { ...kept, at: now }, { ...kept, at: 0 }], now)
  expect(isOver(soon, at)).toBe(true)
  expect(isOver(soon, at - 1)).toBe(false)
  expect(nextOver([{ ...kept, of: 'c' }], now)).toBe(Number.POSITIVE_INFINITY)
})

test('what goes along is counted in words', () => {
  expect(goAlong(1, 0)).toBe('1 card goes along.')
  expect(goAlong(2, 0)).toBe('2 cards go along.')
  expect(goAlong(0, 1)).toBe('1 picture goes along.')
  expect(goAlong(1, 2)).toBe('1 card and 2 pictures go along.')
  expect(goAlong(0, 0)).toBe('')
})

test('only what an engine says of itself denies pictures', () => {
  const says = (state: string, reason?: string) =>
    noPicturesWith({ operations: { take_pictures: { state, ...(reason && { reason }) } } })
  expect(says('cannot', 'it can\u202e’t see.')).toBe(
    'This engine takes no pictures: it can⟨202E⟩’t see.',
  )
  expect(says('cannot')).toBe('This engine takes no pictures.')
  for (const state of ['can', 'unknown', 'only on Sundays']) expect(says(state)).toBeUndefined()
  expect(noPicturesWith(undefined)).toBeUndefined()
})

test('a tool asks for a picture with known fields only', () => {
  const ref = { connection: 'local', kind: 'flab/conversation', id: 'c' }
  const asks = { type: 'picture', id: 1, input: 'conversation', binding: 2, ref, picture: 'p' }
  expect(parseMessage({ ...asks, path: '/etc', mime: 'text/html' })).toEqual(asks)
  for (const wrong of [
    { ...asks, picture: 5 },
    { ...asks, picture: undefined },
    { ...asks, ref: 'c' },
    { ...asks, input: 1 },
  ])
    expect(parseMessage(wrong)).toBeUndefined()
})
