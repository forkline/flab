/**
 * Pictures of pictures in a message, with a fake engine: at the field, on their way, refused, in the
 * conversation, lost and opened large. Also says how soon a pasted one is seen. `BROWSER=webkit` takes
 * them as the desktop app shows them.
 */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { type Browser, chromium, expect, type Page, webkit } from '@playwright/test'
import { webkit as app } from '../../playwright.config.ts'
import { Bench } from './bench.ts'
import { line, uses } from './contexts.ts'
import { answers } from './engines-said.ts'
import { choosePictures, type Given, gif, give, photo, vastPng } from './making-pictures.ts'
import { withModels } from './setup-states.ts'
import {
  click,
  field,
  menu,
  openChoice,
  openList,
  openTalk,
  press,
  strip,
  talk,
  write,
} from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'pictures',
)
mkdirSync(folder, { recursive: true })

/** Something like a screenshot of a till, a table of it, and a wide one with a lot of small text. */
async function draw(browser: Browser): Promise<Given[]> {
  const page = await browser.newPage()
  const all = await page.evaluate(() => {
    const make = (width: number, height: number, paint: (on: CanvasRenderingContext2D) => void) => {
      const canvas = document.createElement('canvas')
      canvas.width = width
      canvas.height = height
      const on = canvas.getContext('2d') as CanvasRenderingContext2D
      on.fillStyle = '#f7f5f0'
      on.fillRect(0, 0, width, height)
      paint(on)
      return canvas.toDataURL('image/png').split(',')[1] ?? ''
    }
    const text = (
      on: CanvasRenderingContext2D,
      size: number,
      words: string,
      x: number,
      y: number,
    ) => {
      on.fillStyle = '#23303a'
      on.font = `${size}px sans-serif`
      on.fillText(words, x, y)
    }
    return {
      'till.png': make(900, 600, (on) => {
        on.fillStyle = '#2f6f5e'
        on.fillRect(0, 0, 900, 90)
        text(on, 44, 'Refund', 40, 170)
        for (const [at, line] of ['Tea  3.50', 'Bread  2.25', 'Total  5.74'].entries())
          text(on, 36, line, 40, 260 + at * 80)
        on.fillStyle = '#d3543c'
        on.fillRect(30, 440, 260, 6)
      }),
      'Receipt of the phone.png': make(500, 1080, (on) => {
        for (let line = 0; line < 22; line++)
          text(on, 26, `Line ${line + 1}   1.${10 + line}`, 40, 60 + line * 46)
      }),
      'The whole report of December.png': make(3200, 1800, (on) => {
        for (let row = 0; row < 60; row++)
          for (let column = 0; column < 12; column++)
            text(on, 20, `${row}.${column} rounded`, 30 + column * 262, 40 + row * 29)
      }),
    }
  })
  await page.close()
  return Object.entries(all).map(([name, bytes]) => ({
    name,
    mimeType: 'image/png',
    buffer: Buffer.from(bytes, 'base64'),
  }))
}

const isWebkit = process.env.BROWSER === 'webkit'
const browser = await (isWebkit ? webkit.launch() : chromium.launch({ channel: 'chromium' }))
const [till, receipt, report] = (await draw(browser)) as [Given, Given, Given]
const broken = { name: 'scan.tiff', mimeType: 'image/tiff', buffer: Buffer.from('II*') }

for (const theme of process.env.THEMES?.split(',') ?? ['paper', 'night'])
  for (const [width, height] of [
    [320, 640],
    [390, 844],
    [1280, 800],
  ] as const)
    await take(theme, width, height)
for (const [width, height] of [
  [390, 844],
  [1280, 800],
] as const)
  await takeFailed(width, height)
for (const [width, height] of [
  [320, 640],
  [390, 844],
  [1280, 800],
] as const)
  await takeTogether(width, height)
await takeLow()
await browser.close()

function contextOf(width: number, height: number) {
  return browser.newContext({
    viewport: { width, height },
    ...(isWebkit && { userAgent: app.userAgent }),
    ...(width < 760 && { hasTouch: true, isMobile: true }),
  })
}

/** A turn that failed after a picture went along, and its conversation in the list. */
async function takeFailed(width: number, height: number) {
  const fail = 'This model does not support image input'
  const bench = await Bench.create({ talk: [[{ say: 'takes_pictures' }, { fail }]] })
  await bench.serve(undefined, [])
  const context = await contextOf(width, height)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  await openTalk(page, bench)
  await choosePictures(page, [till])
  await expect(press(page, 'Remove “till.png”')).toBeVisible()
  await click(page, 'Send')
  await expect(talk(page).getByRole('article', { name: /^It failed/ })).toBeVisible()
  await page.waitForTimeout(900)
  await page.screenshot({ path: join(folder, `${width}-paper-13-failed-after-a-picture.png`) })
  await openList(page)
  await page.waitForTimeout(900)
  await page.screenshot({ path: join(folder, `${width}-paper-14-in-the-list.png`) })
  await context.close()
  await bench.close()
}

/** With a context that gets full, and with what the engine says of itself. */
async function takeTogether(width: number, height: number) {
  const bench = await Bench.create()
  const turns = [[{ say: 'A total is rounded once. (takes_pictures)' }, uses(82_000)]]
  bench.changeSettings({ engines: { opencode: withModels(bench, 'opencode', turns) } })
  await bench.serve()
  const context = await contextOf(width, height)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  await page.route(/\/api\/engines\/opencode$/, (route) => route.fulfill({ json: answers.other }))
  await openTalk(page, bench)
  await write(page, 'How do we round?')
  await line(page).waitFor()
  await choosePictures(page, [report, broken])
  await expect(strip(page).getByRole('alert')).toBeVisible()
  await expect(strip(page).locator('li.there')).toHaveCount(1)
  await page.waitForTimeout(900)
  await page.screenshot({ path: join(folder, `${width}-paper-15-with-a-full-context.png`) })
  await openChoice(page)
  await expect(menu(page)).toContainText('82% full')
  await page.waitForTimeout(900)
  await page.screenshot({ path: join(folder, `${width}-paper-16-with-the-engine-open.png`) })
  await context.close()
  await bench.close()
}

/** The longest reason, in a new conversation on a small phone. */
async function takeLow() {
  const bench = await Bench.create({ talk: [[{ say: 'takes_pictures' }]] })
  await bench.serve(undefined, [])
  const context = await contextOf(320, 568)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  await openTalk(page, bench)
  await choosePictures(page, [till, gif('wide.gif', 3100, 40, 2)])
  await expect(strip(page).getByRole('alert')).toBeVisible()
  await page.waitForTimeout(900)
  await page.screenshot({ path: join(folder, '320-paper-17-the-longest-reason.png') })
  await context.close()
  await bench.close()
}

async function take(theme: string, width: number, height: number) {
  const bench = await Bench.create({
    talk: [
      [{ say: 'The total is one cent off, because each line is rounded. (takes_pictures)' }],
      [{ say: 'The second one has the same total.' }, Bench.until('go')],
    ],
  })
  await bench.serve(undefined, [])
  const context = await contextOf(width, height)
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  const shot = async (what: string) => {
    // Lets the last animation end, and the buttons get their colour.
    await page.waitForTimeout(900)
    await page.screenshot({ path: join(folder, `${width}-${theme}-${what}.png`) })
  }
  const along = strip(page).getByRole('list', { name: 'Pictures that go along' })
  const rows = along.getByRole('listitem')
  const arrived = (count: number) => expect(along.locator('li.there')).toHaveCount(count)

  await openTalk(page, bench)
  await field(page).fill('Why is the total of this refund one cent off?')
  await field(page).focus()
  console.log(theme, width, await soon(page, till))
  await arrived(1)
  await shot('1-one-at-the-field')
  const gate = Promise.withResolvers<void>()
  await page.route(/\/api\/pictures\?/, async (route) => {
    await gate.promise
    await route.fallback()
  })
  await choosePictures(page, [receipt])
  await expect(rows.last()).toContainText('On its way…')
  await click(page, 'Send')
  await shot('2-one-on-its-way')
  gate.resolve()
  await expect(talk(page).getByRole('article', { name: /^Answer/ })).toContainText('one cent off')
  const small = talk(page).getByRole('button', { name: /^Picture “till.png”/ })
  await expect(small.locator('img')).toBeVisible()
  await shot('3-two-in-a-message')

  await choosePictures(page, [report, broken])
  await expect(rows.last().getByRole('alert')).toBeVisible()
  await arrived(1)
  await field(page).fill('And here?')
  await shot('4-made-smaller-and-refused')
  await click(page, 'Open “The whole report of December.png” large')
  await expect(page.getByRole('dialog').getByRole('img')).toBeVisible()
  await shot('5-large-at-the-field')
  await page.keyboard.press('Escape')
  await click(page, 'Remove “scan.tiff”')
  await click(page, 'Send')
  await expect(talk(page).getByText('has the same total')).toBeVisible()
  await expect(
    talk(page)
      .getByRole('article', { name: /^You, / })
      .last()
      .locator('img'),
  ).toBeVisible()
  await shot('6-one-in-a-message')

  await choosePictures(page, [till, receipt])
  await arrived(2)
  await click(page, 'Send')
  await expect(strip(page).getByRole('list', { name: 'Its pictures' })).toBeVisible()
  await shot('7-in-a-message-that-waits')
  await small.click()
  await expect(talk(page).getByRole('dialog').getByRole('img')).toBeVisible()
  await shot('8-large-in-the-conversation')
  await page.keyboard.press('Escape')

  const upright = await photo(page, 'photo.jpg', 2600, 1300)
  await choosePictures(page, [upright, vastPng('vast.png', 12_000, 12_000)])
  await expect(rows.last().getByRole('alert')).toBeVisible()
  await arrived(1)
  await shot('9-a-photo-and-one-that-is-too-large')
  await click(page, 'Remove “vast.png”')
  const next = Promise.withResolvers<void>()
  await page.route(/\/api\/pictures\?/, async (route) => {
    await next.promise
    await route.fallback()
  })
  await choosePictures(page, [till])
  await click(page, 'Send')
  await field(page).fill('Something else')
  await shot('10-a-kept-message-that-changed')
  next.resolve()
  await arrived(2)
  const given = /\/api\/conversations\/[^/]+\/pictures\//
  await page.route(given, (route) => route.abort())
  await click(page, 'Send')
  await expect(strip(page).getByTitle('It couldn’t be read. Press to try again.')).toHaveCount(2)
  await shot('11-lost-in-a-message-that-waits')
  await page.reload()
  await expect(
    talk(page)
      .getByRole('button', { name: /^Try again: / })
      .last(),
  ).toBeVisible()
  await shot('12-lost-in-the-conversation')
  await page.unroute(given)
  bench.let('go')
  await context.close()
  await bench.close()
}

/** From the paste to the small picture, and until Flab has it, in milliseconds. */
async function soon(page: Page, shot: Given) {
  await page.evaluate(() => {
    const times: Record<string, number> = {}
    Object.assign(window, { times })
    document.addEventListener('paste', () => (times.pasted = performance.now()), { capture: true })
    new MutationObserver(() => {
      const row = document.querySelector('[aria-label="Pictures that go along"] li')
      const image = row?.querySelector('img')
      if (image) times.seen ??= performance.now()
      if (row?.classList.contains('there')) times.there ??= performance.now()
    }).observe(document.body, { subtree: true, childList: true, attributes: true })
  })
  await give(page, 'paste', { files: [shot] })
  await expect(press(page, `Remove “${shot.name}”`)).toBeVisible()
  await page.waitForTimeout(1_500)
  return page.evaluate(() => {
    const { times } = window as unknown as { times: Record<string, number> }
    const since = (what: string) => Math.round((times[what] ?? Number.NaN) - (times.pasted ?? 0))
    return `seen after ${since('seen')} ms, at Flab after ${since('there')} ms`
  })
}
