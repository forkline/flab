/** Pictures for the tests, made here, and how they get into the field. */
import { crc32, deflateSync } from 'node:zlib'
import type { Page } from '@playwright/test'
import { press } from './talking.ts'

export interface Given {
  name: string
  mimeType: string
  buffer: Buffer
}

const part = (type: string, data: Buffer) => {
  const body = Buffer.concat([Buffer.from(type, 'latin1'), data])
  const length = Buffer.alloc(4)
  length.writeUInt32BE(data.length)
  const sum = Buffer.alloc(4)
  sum.writeUInt32BE(crc32(body))
  return Buffer.concat([length, body, sum])
}

/** Stripes, so that one sees which side is up. */
export function png(name: string, width: number, height: number, hue = 90): Given {
  const row = width * 3 + 1
  const pixels = Buffer.alloc(row * height)
  for (let y = 0; y < height; y++) {
    const shade = (Math.floor(y / 20) % 2) * 60
    for (let x = 0; x < width; x++) pixels.set([hue, 100 + shade, 160], y * row + 1 + x * 3)
  }
  return pngOf(name, width, height, 'colours', pixels)
}

/** What each pixel is, from 0 to 255: red, green, blue, and how much of it covers what is behind. */
export function paintedPng(
  name: string,
  width: number,
  height: number,
  paint: (x: number, y: number) => [number, number, number, number],
): Given {
  const row = width * 4 + 1
  const pixels = Buffer.alloc(row * height)
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) pixels.set(paint(x, y), y * row + 1 + x * 4)
  return pngOf(name, width, height, 'see-through', pixels)
}

/** Says that it is this large, and is a small file with next to nothing in it. */
export const vastPng = (name: string, width: number, height: number) =>
  pngOf(name, width, height, 'colours', Buffer.alloc(1_000))

function pngOf(
  name: string,
  width: number,
  height: number,
  kind: 'colours' | 'see-through',
  pixels: Buffer,
): Given {
  const about = Buffer.alloc(13)
  about.writeUInt32BE(width, 0)
  about.writeUInt32BE(height, 4)
  // Eight bits of each colour.
  about.set([8, kind === 'colours' ? 2 : 6, 0, 0, 0], 8)
  const parts = [part('IHDR', about), part('IDAT', deflateSync(pixels)), part('IEND', Buffer.of())]
  const buffer = Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), ...parts])
  return { name, mimeType: 'image/png', buffer }
}

/** Has so many pictures of one pixel, one after the other, on a page of this size. */
export function gif(name: string, width: number, height: number, images: number): Given {
  const head = Buffer.alloc(13)
  head.write('GIF89a', 'latin1')
  head.writeUInt16LE(width, 6)
  head.writeUInt16LE(height, 8)
  head[10] = 0x80
  const colours = Buffer.of(255, 255, 255, 200, 40, 40)
  const image = Buffer.concat([
    Buffer.of(0x21, 0xf9, 4, 0, 50, 0, 0, 0),
    Buffer.of(0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0),
    Buffer.of(2, 2, 0x4c, 1, 0),
  ])
  const all = Array.from({ length: images }, () => image)
  const buffer = Buffer.concat([head, colours, ...all, Buffer.of(0x3b)])
  return { name, mimeType: 'image/gif', buffer }
}

/**
 * A photo as a phone writes it that is held upright: stored on its side, with a mark that says so. Its
 * left half is red as it is stored, and its right half blue.
 */
export async function photo(
  page: Page,
  name: string,
  width: number,
  height: number,
): Promise<Given> {
  const stored = await page.evaluate(
    ({ width, height }) => {
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const on = canvas.getContext('2d') as CanvasRenderingContext2D
      on.fillStyle = 'rgb(255 0 0)'
      on.fillRect(0, 0, width / 2, height)
      on.fillStyle = 'rgb(0 0 255)'
      on.fillRect(width / 2, 0, width / 2, height)
      return canvas.toDataURL('image/jpeg', 0.9).split(',')[1] ?? ''
    },
    { width, height },
  )
  const whole = Buffer.from(stored, 'base64')
  // One entry of EXIF: which way up it is meant, a quarter turn to the right.
  const mark = Buffer.from(
    'ffe100224578696600004d4d002a00000008000101120003000000010006000000000000',
    'hex',
  )
  const buffer = Buffer.concat([whole.subarray(0, 2), mark, whole.subarray(2)])
  return { name, mimeType: 'image/jpeg', buffer }
}

/** How large a picture is when it is drawn, and the colours at these places, each from 0 to 1. */
export const pixelsOf = (
  page: Page,
  given: { mimeType: string; data: string } | undefined,
  places: [number, number][],
) =>
  page.evaluate(
    async ({ mimeType, data, places }) => {
      const bytes = Uint8Array.from(atob(data), (one) => one.charCodeAt(0))
      const image = new Image()
      image.src = URL.createObjectURL(new Blob([bytes], { type: mimeType }))
      await image.decode()
      URL.revokeObjectURL(image.src)
      const { naturalWidth: width, naturalHeight: height } = image
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const on = canvas.getContext('2d') as CanvasRenderingContext2D
      on.drawImage(image, 0, 0)
      const pixels = places.map(([x, y]) => [
        ...on.getImageData(Math.floor(x * width), Math.floor(y * height), 1, 1).data,
      ])
      return { width, height, pixels }
    },
    { mimeType: given?.mimeType ?? '', data: given?.data ?? '', places },
  )

/** Takes them in the chooser that the button opens. */
export async function choosePictures(page: Page, files: Given[], how: 'click' | 'key' = 'click') {
  const chooser = page.waitForEvent('filechooser')
  const button = press(page, 'Add a picture or a file')
  await (how === 'click' ? button.click() : button.press('Enter'))
  await (await chooser).setFiles(files)
}

/**
 * Pastes these into what has the keyboard, or drops them on what `at` finds. Says whether the page
 * took them. What a browser does with a paste by itself, such as putting the text in, doesn't happen.
 */
export const give = (
  page: Page,
  type: 'paste' | 'drop',
  { files = [], text = '', at }: { files?: Given[]; text?: string; at?: string },
) =>
  page.evaluate(
    ({ type, files, text, at }) => {
      const data = new DataTransfer()
      for (const { name, mimeType, bytes } of files) {
        const whole = Uint8Array.from(atob(bytes), (one) => one.charCodeAt(0))
        data.items.add(new File([whole], name, { type: mimeType }))
      }
      if (text) data.setData('text/plain', text)
      const place = at ? document.querySelector(at) : document.activeElement
      if (!place) throw new Error('There is nothing to give it to')
      const how = { bubbles: true, cancelable: true }
      const event =
        type === 'paste'
          ? new ClipboardEvent('paste', { ...how, clipboardData: data })
          : new DragEvent('drop', { ...how, dataTransfer: data })
      place.dispatchEvent(event)
      return event.defaultPrevented
    },
    {
      type,
      text,
      at,
      files: files.map(({ name, mimeType, buffer }) => ({
        name,
        mimeType,
        bytes: buffer.toString('base64'),
      })),
    },
  )
