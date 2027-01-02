/** Pictures in a message: how they get into the field, what becomes of them, and where they stand. */
import { readFileSync, rmSync } from 'node:fs'
import type { Locator, Page } from '@playwright/test'
import { allowClipboard, command, counts, slot } from '../flab.ts'
import { errorsOf, expect, saved, test } from './base.ts'
import { Bench, type Turns } from './bench.ts'
import { line, uses } from './contexts.ts'
import { answers as saidOf } from './engines-said.ts'
import {
  choosePictures,
  type Given,
  gif,
  give,
  paintedPng,
  photo,
  pixelsOf,
  png,
  vastPng,
} from './making-pictures.ts'
import { withModels } from './setup-states.ts'
import {
  choice,
  choose,
  click,
  ended,
  field,
  menu,
  modeButton,
  openChoice,
  openList,
  openTalk,
  press,
  rowOf,
  silent,
  strip,
  talk,
  write,
} from './talking.ts'

/** With this word in what it does, the engine says that it takes pictures. */
const takes: Turns = [[{ say: 'takes_pictures' }], [{ say: 'two' }], [{ say: 'three' }]]

const along = (page: Page) => strip(page).getByRole('list', { name: 'Pictures that go along' })
const rows = (page: Page) => along(page).getByRole('listitem')
const row = (page: Page, name: string) => rows(page).filter({ hasText: name })
const said = (page: Page) => talk(page).getByRole('article', { name: /^You, / })
const answers = (page: Page) => talk(page).getByRole('article', { name: /^Answer/ })
const isTaken = (page: Page, name: string) => expect(row(page, name)).toContainText(' × ')

/** What the engine got, in all its turns. */
const got = (bench: Bench, engine = 'talk'): { mimeType: string; data: string }[] =>
  JSON.parse(readFileSync(bench.path(`${engine}.json`), 'utf8')).pictures ?? []
const prompts = (bench: Bench): string[] =>
  JSON.parse(readFileSync(bench.path('talk.json'), 'utf8')).prompts ?? []
/** How large a PNG is. */
const sizeOf = (data: string) => {
  const bytes = Buffer.from(data, 'base64')
  return [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
}

async function begin(page: Page, create: (options: object) => Promise<Bench>, talks = takes) {
  const bench = await create({ talk: talks })
  await bench.serve(undefined, [])
  await openTalk(page, bench)
  return bench
}

/** Holds pictures back on their way to Flab. */
async function hold(page: Page) {
  const gate = Promise.withResolvers<void>()
  await page.route(/\/api\/pictures\?/, async (route) => {
    await gate.promise
    await route.fallback()
  })
  return gate.resolve
}

/** The browser has read and drawn it. */
const isDrawn = (image: Locator) =>
  expect
    .poll(() => image.evaluate((one) => (one as HTMLImageElement).naturalWidth))
    .toBeGreaterThan(0)

for (const [width, height] of [
  [320, 640],
  [390, 844],
  [1280, 800],
] as const)
  test(`a picture is chosen, seen and sent with the keyboard alone, at ${width} pixels`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    const errors = errorsOf(page)
    const bench = await begin(page, create)
    const shot = png('till.png', 300, 200)
    await choosePictures(page, [shot], 'key')
    await expect(row(page, 'till.png')).toContainText('300 × 200')
    await isDrawn(row(page, 'till.png').locator('img'))
    for (const part of [row(page, 'till.png'), field(page), press(page, 'Send')])
      await expect(part).toBeInViewport({ ratio: 1 })
    await expect(press(page, 'Send')).toHaveAccessibleDescription('1 picture goes along.')
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth - innerWidth),
    ).toBeLessThanOrEqual(0)

    // No words are needed.
    await counts(press(page, 'Send'))
    await field(page).press('Enter')
    await expect(answers(page)).toContainText('takes_pictures')
    await expect(rows(page)).toHaveCount(0)
    expect(got(bench)).toEqual([
      expect.objectContaining({ mimeType: 'image/png', data: shot.buffer.toString('base64') }),
    ])

    const small = said(page).getByRole('button', { name: /^Picture “till.png”, 300 × 200/ })
    const large = talk(page).getByRole('dialog', { name: 'till.png' })
    const look = async () => {
      await isDrawn(small.locator('img'))
      // Flab lets no tool have the keyboard right after a key.
      await page.waitForTimeout(500)
      await small.click()
      await isDrawn(large.getByRole('img', { name: 'till.png' }))
      await expect(large.getByRole('button', { name: 'Close' })).toBeInViewport({ ratio: 1 })
      await page.keyboard.press('Escape')
      await expect(large).toHaveCount(0)
      await expect(small).toBeFocused()
    }
    await look()
    await small.press('Enter')
    await expect(large).toBeVisible()
    await page.keyboard.press('Enter')
    await expect(large).toHaveCount(0)
    await page.reload()
    await look()
    expect(errors).toEqual([])
  })

test('text that is pasted stays text, also with a picture of it', async ({ page, create }) => {
  await begin(page, create)
  const table = png('image.png', 40, 40)
  expect(await give(page, 'paste', { files: [table], text: 'Total\t5' })).toBe(false)
  expect(await give(page, 'paste', { text: 'Total\t5' })).toBe(false)
  await expect(rows(page)).toHaveCount(0)
  // A copied file has its name as text, and there the picture is what is meant.
  expect(await give(page, 'paste', { files: [table], text: 'file:///home/me/image.png' })).toBe(
    true,
  )
  await isTaken(page, 'image.png')
  expect(await give(page, 'paste', { files: [png('shot.png', 50, 50)] })).toBe(true)
  await isTaken(page, 'shot.png')
  await expect(rows(page)).toHaveCount(2)
  await expect(field(page)).toHaveValue('')
})

test('what the computer’s clipboard holds is pasted with its keys', async ({
  page,
  create,
  browserName,
}) => {
  test.skip(browserName === 'webkit', 'WebKit lets no test write a picture to the clipboard')
  await allowClipboard(page.context())
  await begin(page, create)
  const copy = (text: string) =>
    page.evaluate(async (text) => {
      const canvas = document.createElement('canvas')
      canvas.width = 120
      canvas.height = 60
      canvas.getContext('2d')?.fillRect(10, 10, 50, 20)
      const picture = await new Promise<Blob | null>((done) => canvas.toBlob(done))
      const data: Record<string, Blob> = { 'image/png': picture as Blob }
      if (text) data['text/plain'] = new Blob([text], { type: 'text/plain' })
      const item = new ClipboardItem(data)
      await navigator.clipboard.write([item])
    }, text)
  await copy('')
  await field(page).press('ControlOrMeta+V')
  await expect(rows(page)).toContainText(['120 × 60'])
  await copy('Total 5')
  await field(page).press('ControlOrMeta+V')
  await expect(field(page)).toHaveValue('Total 5')
  await expect(rows(page)).toHaveCount(1)
})

test('a picture is dropped on the field, and beside it nothing happens', async ({
  page,
  create,
}) => {
  await begin(page, create)
  const shot = png('dropped.png', 60, 40)
  // Flab takes it, so that the browser doesn't open it in the place of Flab.
  expect(await give(page, 'drop', { files: [shot], at: 'body' })).toBe(true)
  await expect(rows(page)).toHaveCount(0)
  const text = { name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('x') }
  expect(await give(page, 'drop', { files: [shot, text], at: '[data-field] textarea' })).toBe(true)
  await isTaken(page, 'dropped.png')
  await expect(rows(page)).toHaveCount(1)
  await expect(strip(page)).toContainText('File: notes.txt')
})

test('one that is refused says why, and leaves the text and the others alone', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  await field(page).fill('Look at both')
  const broken = { name: 'broken.png', mimeType: 'image/png', buffer: Buffer.from('nothing') }
  await choosePictures(page, [broken, png('good.png', 80, 40)])
  const alert = row(page, 'broken.png').getByRole('alert')
  await expect(alert).toContainText('This browser can’t read it as a picture.')
  await isTaken(page, 'good.png')

  await click(page, 'Send')
  await expect(strip(page)).toContainText(
    'Not sent: “broken.png” can’t go. Above the field it says why.',
  )
  await expect(field(page)).toHaveValue('Look at both')
  expect((await bench.flab('conversations')).conversations).toEqual([])

  await click(page, 'Remove “broken.png”')
  await expect(rows(page)).toHaveCount(1)
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  expect(got(bench)).toHaveLength(1)
  expect(prompts(bench)[0]).toContain('Look at both')
})

test('the words of Flab’s core are shown, and one that can work later is tried again', async ({
  page,
  create,
}) => {
  await begin(page, create)
  const why = 'too much waits \u202e<b>already</b>'
  await page.route(/\/api\/pictures\?/, (route) =>
    route.fulfill({ status: 409, json: { error: why } }),
  )
  await choosePictures(page, [png('later.png', 80, 40)])
  await expect(row(page, 'later.png').getByRole('alert')).toHaveText(
    'Too much waits ⟨202E⟩<b>already</b>.',
  )
  await page.unroute(/\/api\/pictures\?/)
  await click(page, 'Try again: “later.png”')
  await isTaken(page, 'later.png')
})

const changed = 'Not sent yet, because something changed after you pressed “Send”. Press it again.'

test('“Send” waits for a picture on its way, and sends nothing that was changed since', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  const arrive = await hold(page)
  await field(page).fill('First')
  await choosePictures(page, [png('slow.png', 80, 40)])
  await expect(row(page, 'slow.png')).toContainText('On its way…')
  await click(page, 'Send')
  const waits = strip(page).getByText('It goes when the pictures are there.').first()
  await expect(waits).toBeVisible()
  // Another message now, so the press doesn't stand for it.
  await field(page).fill('Second')
  await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')
  await expect(strip(page).getByRole('alert')).toHaveText(changed)
  arrive()
  await isTaken(page, 'slow.png')
  await expect(field(page)).toHaveValue('Second')
  expect((await bench.flab('conversations')).conversations).toEqual([])

  // The next press takes that line away.
  const next = await hold(page)
  await choosePictures(page, [png('slower.png', 90, 40)])
  await expect(row(page, 'slower.png')).toContainText('On its way…')
  await click(page, 'Send')
  await expect(press(page, 'Send')).toHaveAttribute('aria-disabled', 'true')
  next()
  await expect(answers(page)).toContainText('takes_pictures')
  await expect(rows(page)).toHaveCount(0)
  await expect(field(page)).toHaveValue('')
  expect(got(bench)).toHaveLength(2)
  expect(prompts(bench)).toHaveLength(1)
  expect(prompts(bench)[0]).toContain('Second')
})

test('a kept “Send” ends with a line when the model changes', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: { opencode: withModels(bench, 'opencode', takes) },
    tool_maker: undefined,
  })
  await bench.serve(undefined, [])
  await openTalk(page, bench)
  await write(page, 'First')
  await ended(bench, 1)
  const arrive = await hold(page)
  const change = Promise.withResolvers<void>()
  await page.route(/\/api\/conversations\/[^/]+\/change$/, async (route) => {
    await change.promise
    await route.fallback()
  })
  await field(page).fill('Second')
  await choosePictures(page, [png('slow.png', 80, 40)])
  await expect(row(page, 'slow.png')).toContainText('On its way…')
  await click(page, 'Send')
  await openChoice(page)
  await menu(page)
    .getByRole('option', { name: /^Anthropic Large/ })
    .click()
  await expect(strip(page).getByText(changed)).toBeVisible()
  // The picture is there before the model is.
  arrive()
  await isTaken(page, 'slow.png')
  change.resolve()
  await expect(choice(page)).toHaveText('Engine and model: OpenCode · Anthropic Large')
  await expect(modeButton(page)).toHaveText(`Mode: ${silent('build')}`)
  await expect(strip(page).getByText(changed)).toBeVisible()
  await expect(field(page)).toHaveValue('Second')
  await click(page, 'Send')
  await ended(bench, 2)
  await expect(rows(page)).toHaveCount(0)
})

test('a kept “Send” of another conversation says there why nothing went', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  await write(page, 'First')
  await ended(bench, 1)
  const arrive = await hold(page)
  await field(page).fill('Look')
  await choosePictures(page, [png('slow.png', 80, 40)])
  await expect(row(page, 'slow.png')).toContainText('On its way…')
  await click(page, 'Send')
  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('')
  await expect(strip(page).getByText(changed)).toHaveCount(0)
  arrive()
  await choose(page, 'First')
  await isTaken(page, 'slow.png')
  await expect(strip(page).getByText(changed)).toBeVisible()
  await expect(field(page)).toHaveValue('Look')
  expect(prompts(bench)).toHaveLength(1)
})

for (const what of ['is on its way', 'was refused'] as const)
  test(`after a message without an answer, a picture that ${what} never stays behind`, async ({
    page,
    create,
  }) => {
    const bench = await begin(page, create)
    await write(page, 'First')
    await ended(bench, 1)
    const messages = /\/api\/conversations\/[^/]+\/messages$/
    let tries = 0
    await page.route(messages, (route) => {
      tries += 1
      return route.abort()
    })
    await write(page, 'Second')
    await expect(strip(page)).toContainText('Flab didn’t answer, so your message may have arrived')
    // By itself, the page asks once more.
    await expect.poll(() => tries).toBe(2)
    await expect(press(page, 'Send')).not.toHaveAttribute('aria-disabled', 'true')

    const arrive = await hold(page)
    const broken = { name: 'late.png', mimeType: 'image/png', buffer: Buffer.from('nothing') }
    await choosePictures(page, [what === 'was refused' ? broken : png('late.png', 80, 40)])
    await expect(row(page, 'late.png')).toContainText(
      what === 'was refused' ? 'can’t read it' : 'On its way…',
    )
    await expect(strip(page)).toContainText('Look above before you send this one.')
    await page.unroute(messages)
    let sent = 0
    page.on('request', (request) => {
      if (messages.test(new URL(request.url()).pathname)) sent += 1
    })
    await click(page, 'Send')
    if (what === 'was refused') {
      await expect(strip(page)).toContainText('Not sent: “late.png” can’t go.')
      expect(sent).toBe(0)
      await expect(field(page)).toHaveValue('Second')
      await click(page, 'Remove “late.png”')
      await choosePictures(page, [png('late.png', 80, 40)])
    } else {
      await expect(
        strip(page).getByText('It goes when the pictures are there.').first(),
      ).toBeVisible()
      expect(sent).toBe(0)
    }
    arrive()
    if (what === 'was refused') {
      await isTaken(page, 'late.png')
      await click(page, 'Send')
    }
    await ended(bench, 2)
    expect(sent).toBe(1)
    expect(prompts(bench)).toHaveLength(2)
    expect(got(bench)).toHaveLength(1)
    await expect(rows(page)).toHaveCount(0)
  })

test('a picture that is added after a first message that may have arrived makes it another one, and the page says so', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  const conversations = async () => (await bench.flab('conversations')).conversations
  const answer = Promise.withResolvers<void>()
  let tries = 0
  await page.route(/\/api\/conversations$/, async (route) => {
    if (route.request().method() !== 'POST') return route.fallback()
    tries += 1
    if (tries > 1) return route.continue()
    await route.fetch()
    await answer.promise
    await route.abort()
  })
  await write(page, 'Look')
  await expect.poll(conversations).toHaveLength(1)
  const arrive = await hold(page)
  await choosePictures(page, [png('late.png', 80, 40)])
  await expect(row(page, 'late.png')).toContainText('On its way…')
  answer.resolve()
  const alert = strip(page).getByRole('alert')
  await expect(alert).toContainText('Look above before you send this one.')
  arrive()
  await isTaken(page, 'late.png')
  await expect(alert).toContainText('Look above before you send this one.')
  await expect(field(page)).toHaveValue('Look')
  expect(tries).toBe(1)
  await click(page, 'Send')
  await expect.poll(() => got(bench)).toHaveLength(1)
  await expect(rows(page)).toHaveCount(0)
  await expect(alert).toHaveCount(0)
  expect(tries).toBe(2)
  expect(await conversations()).toHaveLength(2)
})

test('a large one is made smaller and says so, and one that moves never is', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  const moving = gif('moves.gif', 60, 40, 2)
  await choosePictures(page, [
    png('large.png', 2600, 1300),
    moving,
    gif('wide.gif', 3100, 40, 2),
    gif('still.gif', 3100, 40, 1),
  ])
  await expect(row(page, 'large.png')).toContainText('2,000 × 1,000')
  await expect(row(page, 'large.png')).toContainText('Made smaller, from 2,600 × 1,300.')
  await expect(row(page, 'moves.gif')).toContainText('60 × 40')
  await expect(row(page, 'moves.gif')).not.toContainText('Made smaller')
  await expect(row(page, 'wide.gif').getByRole('alert')).toContainText(
    'It moves, and a smaller copy would stand still.',
  )
  await expect(row(page, 'still.gif')).toContainText('Made smaller, from 3,100 × 40.')
  await click(page, 'Remove “wide.gif”')
  await expect(rows(page)).toHaveCount(3)
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  const [large, same] = got(bench)
  expect(sizeOf(large?.data ?? '')).toEqual([2000, 1000])
  expect(same?.data).toBe(moving.buffer.toString('base64'))
})

test('a photo that lies on its side stands upright, as it is and made smaller', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  // Red at the left as it is stored, and at the top as it is meant.
  const small = await photo(page, 'small.jpg', 300, 200)
  await choosePictures(page, [small, await photo(page, 'large.jpg', 2600, 1300)])
  await expect(row(page, 'large.jpg')).toContainText('1,000 × 2,000')
  await expect(row(page, 'large.jpg')).toContainText('Made smaller, from 1,300 × 2,600.')
  await isTaken(page, 'small.jpg')
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  const isUpright = ([top, bottom]: number[][]) => {
    expect(top?.[0]).toBeGreaterThan(200)
    expect(top?.[2]).toBeLessThan(60)
    expect(bottom?.[0]).toBeLessThan(60)
    expect(bottom?.[2]).toBeGreaterThan(200)
  }
  for (const [index, width, height] of [
    [0, 200, 300],
    [1, 1000, 2000],
  ] as const) {
    const given = got(bench)[index]
    const seen = await pixelsOf(page, given, [
      [0.5, 0.1],
      [0.5, 0.9],
    ])
    expect([seen.width, seen.height]).toEqual([width, height])
    isUpright(seen.pixels)
    const image = said(page).locator('img').nth(index)
    await isDrawn(image)
    const box = await image.boundingBox()
    expect((box?.width ?? 0) / (box?.height ?? 1)).toBeCloseTo(width / height, 1)
  }
})

/** As in Safari, which gives a PNG when a page asks for WebP. */
function writeNoWebp() {
  const { toBlob, toDataURL } = HTMLCanvasElement.prototype
  const instead = (type?: string) => (type === 'image/webp' ? 'image/png' : type)
  HTMLCanvasElement.prototype.toBlob = function (done, type, quality) {
    toBlob.call(this, done, instead(type), quality)
  }
  HTMLCanvasElement.prototype.toDataURL = function (type, quality) {
    return toDataURL.call(this, instead(type), quality)
  }
}

for (const writesWebp of [true, false])
  test(`what is see-through ${writesWebp ? 'stays so, also when a picture loses some detail' : 'stands on white where the browser writes no WebP'}`, async ({
    page,
    create,
  }) => {
    if (!writesWebp) await page.addInitScript(writeNoWebp)
    const bench = await begin(page, create)
    // The left quarter is see-through. The rest is flat, or has more detail than fits without loss.
    const isThere = (x: number) => (x < 600 ? 0 : 255)
    let last = 1
    const any = () => {
      last = (last * 48_271) % 2_147_483_647
      return 90 + (last % 60)
    }
    const flat = paintedPng('flat.png', 2400, 1200, (x) => [40, 90, 200, isThere(x)])
    const rich = paintedPng('rich.png', 2400, 1200, (x) => [any(), any(), any(), isThere(x)])
    expect(rich.buffer.length).toBeGreaterThan(3_750_000)
    await choosePictures(page, [flat, rich])
    await expect(row(page, 'flat.png')).toContainText('Made smaller, from 2,400 × 1,200.')
    await expect(row(page, 'rich.png')).toContainText('Made smaller, from 2,400 × 1,200.')
    await click(page, 'Send')
    await expect(answers(page)).toContainText('takes_pictures')
    // JPEG has nothing for what is see-through, so there it stands on white.
    const [plain, detailed] = got(bench)
    expect(plain?.mimeType).toBe('image/png')
    expect(detailed?.mimeType).toBe(writesWebp ? 'image/webp' : 'image/jpeg')
    expect(Buffer.from(detailed?.data ?? '', 'base64').length).toBeLessThanOrEqual(1_000_000)
    for (const [given, behind] of [
      [plain, 0],
      [detailed, writesWebp ? 0 : 255],
    ] as const) {
      const { pixels } = await pixelsOf(page, given, [
        [0.1, 0.5],
        [0.9, 0.5],
      ])
      const [left, right] = pixels
      expect(left?.[3]).toBe(behind)
      if (behind) expect(Math.min(...(left ?? []))).toBeGreaterThan(245)
      expect(right?.[3]).toBe(255)
    }
  })

test('one that would fill the memory is refused before it is opened', async ({ page, create }) => {
  await page.addInitScript(() => {
    const opened: number[] = []
    const open = window.createImageBitmap.bind(window) as (what: Blob) => Promise<ImageBitmap>
    const counted = (what: Blob) => {
      opened.push(what.size)
      return open(what)
    }
    Object.assign(window, { opened, createImageBitmap: counted })
  })
  await begin(page, create)
  const vast = vastPng('vast.png', 12_000, 12_000)
  await choosePictures(page, [vast, png('good.png', 80, 40)])
  await expect(row(page, 'vast.png').getByRole('alert')).toHaveText(
    'It has 12,000 × 12,000 pixels, and this page opens up to 64 million. Make it smaller, and add it again.',
  )
  await isTaken(page, 'good.png')
  const opened = await page.evaluate(() => (window as unknown as { opened: number[] }).opened)
  expect(opened).toHaveLength(1)
  expect(opened).not.toContain(vast.buffer.length)
})

test('ten go with a message, and the others are counted', async ({ page, create }) => {
  await page.setViewportSize({ width: 320, height: 640 })
  await begin(page, create)
  const many = Array.from({ length: 12 }, (_, number) => png(`${number + 1}.png`, 20, 20))
  await choosePictures(page, many)
  await expect(rows(page)).toHaveCount(10)
  await expect(strip(page)).toContainText(
    'At most 10 pictures go with a message, so 2 aren’t added.',
  )
  await expect(rows(page).last()).toContainText('20 × 20')
  // They never take the room of the field.
  for (const part of [field(page), press(page, 'Send'), press(page, 'Add a picture or a file')])
    await expect(part).toBeInViewport({ ratio: 1 })
})

test('on a narrow screen all of a reason is in sight', async ({ page, create }) => {
  await page.setViewportSize({ width: 320, height: 568 })
  await begin(page, create)
  const before = Array.from({ length: 3 }, (_, number) => png(`${number + 1}.png`, 20, 20))
  // The longest reason of the page itself.
  await choosePictures(page, [...before, gif('wide.gif', 3100, 40, 2)])
  const reason = row(page, 'wide.gif').getByRole('alert')
  await expect(reason).toContainText('Add a picture of the moment that counts.')
  await expect(reason).toBeInViewport({ ratio: 1 })
  for (const part of [field(page), press(page, 'Send'), press(page, 'Add a picture or a file')])
    await expect(part).toBeInViewport({ ratio: 1 })
})

for (const [width, height] of [
  [320, 640],
  [390, 844],
  [1280, 800],
] as const)
  test(`pictures, a full context and what the engine says fit together at ${width} px`, async ({
    page,
    create,
  }) => {
    await page.setViewportSize({ width, height })
    await page.route(/\/api\/engines\/opencode$/, (route) => route.fulfill({ json: saidOf.other }))
    const bench = await create()
    const turns: Turns = [[{ say: 'takes_pictures' }, uses(82_000)], [{ say: 'two' }]]
    bench.changeSettings({ engines: { opencode: withModels(bench, 'opencode', turns) } })
    await bench.serve()
    await openTalk(page, bench)
    await write(page, 'How do we round?')
    await ended(bench, 1)
    await expect(line(page)).toBeVisible()

    const bad = { name: 'scan.tiff', mimeType: 'image/tiff', buffer: Buffer.from('II*') }
    await choosePictures(page, [png('good.png', 80, 40), bad])
    await isTaken(page, 'good.png')
    const reason = row(page, 'scan.tiff').getByRole('alert')
    await expect(reason).toContainText('can’t read it')
    for (const part of [reason, field(page), press(page, 'Send'), line(page)])
      await expect(part).toBeInViewport({ ratio: 1 })
    await openChoice(page)
    await expect(menu(page)).toContainText('Context: 82% full')
    // The version and the rest are one press away, behind the engine's line.
    await menu(page)
      .getByRole('button', { name: /(More about|What) OpenCode( can’t do)?$/ })
      .click()
    await expect(menu(page)).toContainText('Version 2.0.0-nightly.20261231')
    await page.keyboard.press('Escape')
    await expect(rows(page)).toHaveCount(2)
    const wider = () => document.documentElement.scrollWidth - innerWidth
    expect(await page.evaluate(wider)).toBeLessThanOrEqual(0)

    await click(page, 'Remove “scan.tiff”')
    await write(page, 'And here?')
    await ended(bench, 2)
    expect(got(bench, 'opencode')).toHaveLength(1)
  })

test('a name is a stranger’s text, at the field and in the message', async ({ page, create }) => {
  await begin(page, create)
  const name = '<img src=x>\u202egnp.png'
  const arrive = await hold(page)
  await choosePictures(page, [png(name, 80, 40)])
  await expect(row(page, '<img src=x>⟨202E⟩gnp.png')).toContainText('On its way…')
  arrive()
  // Flab keeps only what can be seen, and from then on it has the same name everywhere.
  const seen = '<img src=x>gnp.png'
  await isTaken(page, seen)
  await expect(press(page, `Remove “${seen}”`)).toBeVisible()
  await click(page, 'Send')
  await expect(said(page).getByRole('button', { name: `Picture “${seen}”` })).toBeVisible()
  await expect(said(page).locator('img[src="x"]')).toHaveCount(0)
})

test('the name of a Mac’s screenshot reads the same at the field and in the message', async ({
  page,
  create,
}) => {
  await begin(page, create)
  // A narrow space stands before “PM” there.
  const name = 'Screenshot 2026-12-31 at 3.04.05\u202fPM.png'
  await choosePictures(page, [png(name, 80, 40)])
  await isTaken(page, 'Screenshot 2026-12-31')
  expect(await rows(page).locator('.name').textContent()).toBe(name)
  await click(page, 'Send')
  const inMessage = said(page).getByRole('button', { name: /^Picture “Screenshot/ })
  await expect(inMessage).toHaveAttribute('title', name)
  await isDrawn(inMessage.locator('img'))
})

test('one without a name has words instead, wherever it stands', async ({ page, create }) => {
  const bench = await begin(page, create, [
    [{ say: 'takes_pictures' }, Bench.until('go')],
    [{ say: 'two' }],
  ])
  await write(page, 'First')
  await expect(answers(page)).toContainText('takes_pictures')
  // Flab takes this for no name at all.
  await choosePictures(page, [png('...', 80, 40)])
  await isTaken(page, 'Picture without a name')
  await click(page, 'Send')
  await expect(rows(page)).toHaveCount(0)
  await expect(press(page, 'Open “Picture without a name” large')).toBeVisible()
  await click(page, 'Take back “Picture without a name”')
  await isTaken(page, 'Picture without a name')
  await saved(page)
  await page.reload()
  await isTaken(page, 'Picture without a name')
  await click(page, 'Send')
  await expect(rows(page)).toHaveCount(0)
  bench.let('go')
  await ended(bench, 2)
  const inMessage = said(page).getByRole('button', { name: /^Picture without a name, 80 × 40/ })
  await isDrawn(inMessage.locator('img'))
  await page.waitForTimeout(500)
  await inMessage.click()
  await expect(talk(page).getByRole('dialog', { name: 'Picture without a name' })).toBeVisible()
})

test('a draft keeps its pictures over another conversation and a reload', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  await write(page, 'First')
  await ended(bench, 1)
  await field(page).fill('Look')
  await choosePictures(page, [png('kept.png', 80, 40)])
  await isTaken(page, 'kept.png')
  await command(page, 'New conversation')
  await expect(field(page)).toHaveValue('')
  await expect(rows(page)).toHaveCount(0)
  await choose(page, 'First')
  await isTaken(page, 'kept.png')
  await saved(page)
  await page.reload()
  await isTaken(page, 'kept.png')
  await isDrawn(row(page, 'kept.png').locator('img'))
  await expect(field(page)).toHaveValue('Look')
  await click(page, 'Send')
  await expect(answers(page).last()).toContainText('two')
  expect(got(bench)).toHaveLength(1)
})

test('one that lay there for more than a day says so, and the text stays', async ({
  page,
  create,
}) => {
  await begin(page, create)
  await field(page).fill('Look')
  await choosePictures(page, [png('old.png', 80, 40)])
  await isTaken(page, 'old.png')
  await saved(page)
  await page.evaluate(() => {
    for (const [name, value] of Object.entries(localStorage)) {
      if (!name.startsWith('draft ')) continue
      const draft = JSON.parse(value)
      for (const one of draft.pictures ?? []) one.at -= 25 * 60 * 60 * 1_000
      localStorage.setItem(name, JSON.stringify(draft))
    }
  })
  await page.reload()
  await command(page, 'New conversation')
  await expect(row(page, 'old.png').getByRole('alert')).toContainText(
    'It lay here for more than a day, so Flab doesn’t have it any more.',
  )
  await expect(field(page)).toHaveValue('Look')
  await click(page, 'Send')
  await expect(strip(page)).toContainText('Not sent: “old.png” can’t go.')
  await expect(field(page)).toHaveValue('Look')
})

test('one that Flab lost is marked when the message is refused, and goes when it is tried again', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  await field(page).fill('Look')
  await choosePictures(page, [png('lost.png', 80, 40)])
  await isTaken(page, 'lost.png')
  rmSync(`${bench.data}/pictures`, { recursive: true })
  await choosePictures(page, [png('new.png', 90, 40)])
  await isTaken(page, 'new.png')
  await click(page, 'Send')
  await expect(row(page, 'lost.png').getByRole('alert')).toContainText('Flab doesn’t have it')
  await expect(row(page, 'new.png').getByRole('alert')).toHaveCount(0)
  await expect(field(page)).toHaveValue('Look')
  await click(page, 'Try again: “lost.png”')
  await isTaken(page, 'lost.png')
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  expect(got(bench)).toHaveLength(2)
})

test('a message that waits shows its picture, and it comes back with it', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [
    [{ say: 'takes_pictures' }, Bench.until('go')],
    [{ say: 'two' }],
  ])
  await write(page, 'First')
  await expect(answers(page)).toContainText('takes_pictures')
  await choosePictures(page, [png('waits.png', 80, 40)])
  await isTaken(page, 'waits.png')
  await click(page, 'Send')
  await expect(rows(page)).toHaveCount(0)
  const waiting = strip(page).getByRole('list', { name: 'Its pictures' })
  const open = waiting.getByRole('button', { name: 'Open “waits.png” large' })
  const large = page.getByRole('dialog', { name: 'waits.png' })
  await isDrawn(open.locator('img'))
  // It fills its place, although the other buttons there have room at their sides.
  const [place, image] = [await open.boundingBox(), await open.locator('img').boundingBox()]
  expect(image?.width).toBeCloseTo((place?.width ?? 0) - 2, 0)
  await page.reload()
  await isDrawn(open.locator('img'))
  await open.click()
  await isDrawn(large.getByRole('img', { name: 'waits.png' }))
  await page.keyboard.press('Escape')
  await expect(large).toHaveCount(0)

  await click(page, 'Take back “waits.png”')
  await isTaken(page, 'waits.png')
  await field(page).fill('With words now')
  await click(page, 'Send')
  await expect(rows(page)).toHaveCount(0)
  await expect(waiting).toBeVisible()
  bench.let('go')
  await ended(bench, 2)
  await expect(said(page)).toHaveCount(2)
  await isDrawn(said(page).last().locator('img'))
  expect(got(bench)).toHaveLength(1)
})

test('the picture of a message that waits is read once, also when another one joins it', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [
    [{ say: 'takes_pictures' }, Bench.until('go')],
    [{ say: 'two' }],
  ])
  const asked: string[] = []
  page.on('request', (request) => {
    const id = /\/api\/conversations\/[^/]+\/pictures\/([^/?]+)/.exec(request.url())?.[1]
    if (id) asked.push(id)
  })
  await write(page, 'First')
  await expect(answers(page)).toContainText('takes_pictures')
  const lists = strip(page).getByRole('list', { name: 'Its pictures' })
  for (const [at, name] of ['one.png', 'two.png'].entries()) {
    await choosePictures(page, [png(name, 80, 40)])
    await isTaken(page, name)
    await click(page, 'Send')
    await expect(lists).toHaveCount(at + 1)
    await isDrawn(lists.last().locator('img'))
  }
  await click(page, 'Open “one.png” large')
  const large = page.getByRole('dialog', { name: 'one.png' })
  await isDrawn(large.getByRole('img', { name: 'one.png' }))
  // What comes later changes the conversation too.
  await page.waitForTimeout(1_000)
  const times = (id: string | undefined) => asked.filter((one) => one === id).length
  expect(new Set(asked).size).toBe(2)
  // Once for the small one and once for the large one.
  expect(times(asked[0])).toBe(2)
  expect(times(asked.find((id) => id !== asked[0]))).toBe(1)
  await page.keyboard.press('Escape')
  bench.let('go')
})

test('an engine that takes none says so at the button, and not before anybody knows', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [[{ say: 'done' }]])
  await expect(press(page, 'Add a picture or a file')).toBeVisible()
  await write(page, 'First')
  await ended(bench, 1)
  const why = /This engine takes no pictures: this engine doesn['’]t say that it takes pictures\./
  // A file with text goes to every engine.
  await expect(press(page, 'Add a file')).toHaveAccessibleDescription(why)
  await field(page).focus()
  expect(await give(page, 'paste', { files: [png('a.png', 9, 9)] })).toBe(true)
  await expect(rows(page)).toHaveCount(0)
  await expect(strip(page).getByRole('alert').filter({ hasText: why })).toBeInViewport()
})

/** Counts the `blob:` addresses that are still kept, in Flab's page and in every tool. */
const countAddresses = () => {
  const kept = new Set<string>()
  const { createObjectURL, revokeObjectURL } = URL
  URL.createObjectURL = (what: Blob) => {
    const address = createObjectURL.call(URL, what)
    if (what.type.startsWith('image/')) kept.add(address)
    return address
  }
  URL.revokeObjectURL = (address) => {
    kept.delete(address)
    revokeObjectURL.call(URL, address)
  }
  Object.assign(window, { addresses: kept })
}
const addresses = async (page: Page) => {
  const count = () => (window as unknown as { addresses?: Set<string> }).addresses?.size ?? 0
  const all = await Promise.all(page.frames().map((frame) => frame.evaluate(count)))
  return all.reduce((sum, one) => sum + one, 0)
}

test('several stand in their message, and no address of one is kept', async ({ page, create }) => {
  await page.addInitScript(countAddresses)
  await begin(page, create)
  const shots: Given[] = [png('one.png', 300, 200), png('two.png', 100, 900, 200)]
  await choosePictures(page, shots)
  await isTaken(page, 'two.png')
  await click(page, 'Open “one.png” large')
  const large = page.getByRole('dialog', { name: 'one.png' })
  await isDrawn(large.getByRole('img', { name: 'one.png' }))
  await large.getByRole('button', { name: 'Close' }).click()
  await expect(large).toHaveCount(0)
  await click(page, 'Send')
  // Until Flab has the message, it is there pale, with pictures that give way to those of its entry.
  await expect(answers(page)).toContainText('takes_pictures')
  const images = said(page).locator('img')
  await expect(images).toHaveCount(2)
  for (const image of await images.all()) await isDrawn(image)
  // All of the wide one is seen, although the one beside it is higher, and large enough to tell what
  // it is, although no words make the message wide.
  const wide = await images.first().boundingBox()
  expect(wide?.width).toBeGreaterThan(200)
  expect((wide?.width ?? 0) / (wide?.height ?? 1)).toBeCloseTo(300 / 200, 1)
  await said(page)
    .getByRole('button', { name: /^Picture “two.png”/ })
    .click()
  const second = talk(page).getByRole('dialog', { name: 'two.png' })
  await isDrawn(second.getByRole('img', { name: 'two.png' }))
  // All of the ring around "Close" is seen.
  const clips = (header: HTMLElement) => getComputedStyle(header).overflow
  expect(await second.locator('header').evaluate(clips)).toBe('visible')
  await second.getByRole('button', { name: 'Close' }).click()
  await expect(second).toHaveCount(0)
  await expect.poll(() => addresses(page)).toBe(0)
})

/** The next pictures that Flab gives to its page get lost, until this is called. */
async function lose(page: Page) {
  const given = /\/api\/conversations\/[^/]+\/pictures\//
  let lost = 0
  await page.route(given, (route) => {
    lost += 1
    return route.abort()
  })
  return { lost: () => lost, end: () => page.unroute(given) }
}

test('a conversation that begins with only a picture has a name in the list', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create)
  await choosePictures(page, [png('till.png', 80, 40)])
  await isTaken(page, 'till.png')
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  await openList(page)
  await expect(rowOf(page, /^Without a title/)).toBeVisible()
  await expect(
    slot(page, 'Conversations').getByRole('button', { name: 'More about “Without a title”' }),
  ).toBeAttached()
  // The first words that somebody writes in it become its title.
  await choose(page, /^Without a title/)
  await write(page, 'Why is the total one cent off?')
  await ended(bench, 2)
  await openList(page)
  await expect(rowOf(page, /^Why is the total one cent off/)).toBeVisible()
  // What is added later without a word doesn't take it away.
  await choose(page, /^Why is the total one cent off/)
  await choosePictures(page, [png('receipt.png', 80, 40)])
  await isTaken(page, 'receipt.png')
  await click(page, 'Send')
  await ended(bench, 3)
  await openList(page)
  await expect(rowOf(page, /^Why is the total one cent off/)).toBeVisible()
})

test('a turn that fails after a picture says what one can do', async ({ page, create }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await begin(page, create, [
    [{ say: 'takes_pictures' }, { fail: 'this model does not support image input' }],
  ])
  await choosePictures(page, [png('till.png', 80, 40)])
  await isTaken(page, 'till.png')
  await click(page, 'Send')
  const why = talk(page).getByRole('article', { name: /^It failed: this model does not/ })
  await expect(why).toContainText('A picture in this conversation may be the reason')
  await expect(why).toContainText('a new conversation goes on without it.')
  const isWide = (body: HTMLElement) => body.scrollWidth > innerWidth
  expect(await talk(page).locator('body').evaluate(isWide)).toBe(false)
})

test('a picture that got lost is tried again, by a press or when it is seen again', async ({
  page,
  create,
}) => {
  const long = Array.from({ length: 120 }, (_, line) => `Line ${line}`).join('\n\n')
  const bench = await begin(page, create, [[{ say: `takes_pictures\n\n${long}` }]])
  await choosePictures(page, [png('lost.png', 80, 40)])
  await isTaken(page, 'lost.png')
  const way = await lose(page)
  await click(page, 'Send')
  const words = said(page).getByText('Picture “lost.png”, 80 × 40. It can’t be shown here.')
  // What the conversation still adds can keep it at the end for a moment.
  const top = () =>
    expect
      .poll(() =>
        said(page).evaluate(async (one) => {
          one.scrollIntoView()
          for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame)
          return Math.abs(one.getBoundingClientRect().top) < 100
        }),
      )
      .toBe(true)
  const bottom = () =>
    talk(page)
      .getByText('Line 119', { exact: true })
      .evaluate((one) => one.scrollIntoView())
  await ended(bench, 1)
  await bottom()
  await top()
  await expect(words).toBeVisible()
  // It isn't asked for all the time while it is in sight.
  await page.waitForTimeout(1_000)
  const before = way.lost()
  await page.waitForTimeout(1_000)
  expect(way.lost()).toBe(before)

  // By itself this has an end, and a press works after it too.
  for (let round = 0; round < 6; round++) {
    await bottom()
    await page.waitForTimeout(200)
    await top()
    await page.waitForTimeout(200)
  }
  const after = way.lost()
  expect(after).toBeGreaterThan(before)
  expect(after).toBeLessThanOrEqual(4)
  const again = said(page).getByRole('button', { name: 'Try again: lost.png' })
  // Somebody goes there. Otherwise Flab takes the keyboard back to its own part.
  await words.click({ position: { x: 4, y: 6 } })
  await again.focus()
  await again.press('Enter')
  await expect.poll(way.lost).toBe(after + 1)
  // While it is still being read, a press does nothing.
  await expect(again).toHaveText('Try again')
  await expect(again).toBeFocused()
  await way.end()
  await again.press('Enter')
  const picture = said(page).getByRole('button', { name: /^Picture “lost.png”/ })
  await isDrawn(picture.locator('img'))
  await expect(picture).toBeFocused()
  await expect(words).toHaveCount(0)

  const second = await lose(page)
  await page.reload()
  await expect(talk(page).getByText('Line 119', { exact: true })).toBeVisible()
  await top()
  await expect(words).toBeVisible()
  await second.end()
  await bottom()
  await page.waitForTimeout(200)
  await top()
  await isDrawn(picture.locator('img'))
})

test('a small picture that got lost still opens large, and is there from then on', async ({
  page,
  create,
}) => {
  const bench = await begin(page, create, [
    [{ say: 'takes_pictures' }, Bench.until('go')],
    [{ say: 'two' }],
  ])
  await write(page, 'First')
  await expect(answers(page)).toContainText('takes_pictures')
  await choosePictures(page, [png('waits.png', 80, 40)])
  await isTaken(page, 'waits.png')
  const way = await lose(page)
  await click(page, 'Send')
  const open = press(page, 'Open “waits.png” large')
  await expect(open).toHaveAttribute('title', 'It couldn’t be read. Press to try again.')
  await expect(open.locator('img')).toHaveCount(0)
  await way.end()
  await open.click()
  await isDrawn(page.getByRole('dialog', { name: 'waits.png' }).getByRole('img'))
  await page.keyboard.press('Escape')
  await isDrawn(open.locator('img'))
  bench.let('go')
  await ended(bench, 2)
})

test('a tool’s own field for files gets what is dropped on it', async ({ page, create }) => {
  await begin(page, create)
  await write(page, 'First')
  await expect(answers(page)).toContainText('takes_pictures')
  const isStopped = (on: 'the page' | 'a field' | 'a field that is off') =>
    talk(page)
      .locator('body')
      .evaluate((body, on) => {
        const input = document.createElement('input')
        input.type = 'file'
        input.disabled = on === 'a field that is off'
        body.append(input)
        const data = new DataTransfer()
        data.items.add(new File(['x'], 'x.txt'))
        const stopped = ['dragover', 'drop'].map((type) => {
          const event = new DragEvent(type, {
            bubbles: true,
            cancelable: true,
            composed: true,
            dataTransfer: data,
          })
          ;(on === 'the page' ? body : input).dispatchEvent(event)
          return event.defaultPrevented
        })
        input.remove()
        return stopped
      }, on)
  expect(await isStopped('the page')).toEqual([true, true])
  expect(await isStopped('a field')).toEqual([false, false])
  // The browser would open the file there.
  expect(await isStopped('a field that is off')).toEqual([true, true])
})

test('a tool that isn’t Flab’s own gets the name and not the picture', async ({ page, create }) => {
  test.setTimeout(120_000)
  await begin(page, create)
  await choosePictures(page, [png('secret.png', 80, 40)])
  await isTaken(page, 'secret.png')
  await click(page, 'Send')
  await expect(answers(page)).toContainText('takes_pictures')
  await isDrawn(said(page).locator('img'))
  await page.evaluate(() => {
    location.hash = 'tools'
  })
  await page
    .getByRole('button', { name: 'Make your own copy of Conversation', exact: true })
    .click()
  await page.getByRole('dialog').getByRole('button', { name: 'Make the copy' }).click()
  await expect(
    page.getByRole('button', { name: 'Back to the original of Conversation', exact: true }),
  ).toBeVisible()
  await page.goBack()
  await expect(said(page)).toContainText('Picture “secret.png”, 80 × 40. It can’t be shown here.', {
    timeout: 30_000,
  })
  await expect(said(page).locator('img')).toHaveCount(0)
  // Another try gets the same answer.
  await expect(said(page).getByRole('button', { name: /^Try again/ })).toHaveCount(0)
})
