/** Pictures of the page of a server beside its conversation. SIZES and THEMES choose some. */
import { mkdirSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { Bench } from './bench.ts'
import { talk as changes, fill } from './changing.ts'
import { ended, openTalk, ran, strip, talk, write } from './talking.ts'

const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/local-page')
mkdirSync(folder, { recursive: true })
const choice = (name: string, all: string[]) => process.env[name]?.split(',') ?? all
const sizes: Record<string, [number, number]> = {
  1440: [1440, 900],
  1024: [1024, 768],
  390: [390, 844],
}

const shop = `<!doctype html><meta name=viewport content="width=device-width"><title>Shop</title><style>
body{margin:0;font:16px/1.5 system-ui;color:#1c2b22;background:#fbfaf5}header{display:flex;gap:24px;align-items:center;padding:16px 24px;background:#1f4d3a;color:#fff}
header b{font-size:20px;margin-right:auto}main{padding:24px;display:grid;gap:16px;grid-template-columns:repeat(auto-fill,minmax(200px,1fr))}
article{background:#fff;border:1px solid #e3e0d3;border-radius:10px;padding:14px}article div{height:96px;border-radius:6px;margin-bottom:10px}
h1{grid-column:1/-1;margin:0;font-size:26px}button{font:inherit;border:0;border-radius:6px;padding:6px 14px;background:#1f4d3a;color:#fff}</style>
<header><b>Green Corner</b><span>Seeds</span><span>Pots</span><span>Cart (3)</span></header><main><h1>New this week</h1>
${[
  ['Basil', '#7fae6b', '2.40'],
  ['Clay pot', '#c97f57', '9.90'],
  ['Tomato', '#d65a4a', '3.10'],
  ['Lavender', '#9a86c4', '4.20'],
  ['Watering can', '#6f9fb5', '18.00'],
  ['Mint', '#8cc2a0', '2.40'],
]
  .map(
    ([name, colour, price]) =>
      `<article><div style="background:${colour}"></div><strong>${name}</strong><p style="margin:2px 0 10px">€${price}</p><button>Add</button></article>`,
  )
  .join('')}</main>`
const server = createServer((request, response) => {
  const isClosed = request.url === '/closed'
  response.writeHead(200, {
    'Content-Type': 'text/html; charset=utf-8',
    ...(isClosed ? { 'X-Frame-Options': 'DENY' } : {}),
  })
  response.end(shop)
})
await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
const address = `http://localhost:${(server.address() as AddressInfo).port}/`

const button = (page: Page, name: string) =>
  page.locator('.local-page').getByRole('button', { name, exact: true })
const openLink = async (page: Page, one: string) => {
  const steps = talk(page).getByRole('button', { name: /^\d+ steps/ })
  if ((await steps.getAttribute('aria-expanded')) === 'false') await steps.click()
  const line = talk(page).locator('article.tool summary', { hasText: 'npm run dev' })
  await line.click()
  await talk(page).getByRole('link', { name: one, exact: true }).click()
  await expect(page.locator('.local-page')).toBeVisible()
}
const scenes: Record<string, (page: Page) => Promise<void>> = {
  page: (page) => openLink(page, address),
  phone: async (page) => {
    await openLink(page, address)
    await button(page, 'As wide as a phone').click()
  },
  desktop: async (page) => {
    await openLink(page, address)
    await button(page, 'As wide as a desktop').click()
  },
  both: async (page) => {
    await strip(page)
      .getByRole('button', { name: /^\d+ files? changed$/ })
      .click()
    await openLink(page, address)
  },
  closed: (page) => openLink(page, `${address}closed`),
  silent: (page) => openLink(page, 'http://localhost:1/'),
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const name of choice('SCENES', Object.keys(scenes))) {
  for (const theme of choice('THEMES', ['paper', 'night'])) {
    for (const size of choice('SIZES', Object.keys(sizes))) {
      const [width, height] = sizes[size] as [number, number]
      // A phone is that wide already, and shows one thing at a time.
      if (width < 500 && ['phone', 'both'].includes(name)) continue
      const [first = [], ...rest] = changes
      const printed = `> shop@1.0.0 dev\n> node server.js\n\n  Shop:   ${address}\n  Admin:  ${address}closed\n  Images: http://localhost:1/\n`
      const bench = await Bench.create({
        talk: [
          [...first.slice(0, 2), ran('1', 'npm run dev', printed), ...first.slice(2)],
          ...rest,
        ],
      })
      const page = await browser.newPage({
        viewport: { width, height },
        hasTouch: width < 500,
        isMobile: width < 500,
      })
      try {
        fill(bench)
        await page.addInitScript((theme) => {
          if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
        }, theme)
        await bench.serve()
        await openTalk(page, bench)
        await write(
          page,
          'The total on a receipt is off by a cent. Fix it, and start the shop so that I can look.',
        )
        await ended(bench, 1)
        await scenes[name]?.(page)
        await page.waitForTimeout(1_000)
      } catch (error) {
        console.error(name, size, theme, String(error))
      }
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
      console.log(name, size, theme)
      await page.close()
      await bench.close()
    }
  }
}
await browser.close()
server.close()
