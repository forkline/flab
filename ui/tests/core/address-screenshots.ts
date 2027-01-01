/** What an address shows that leads nowhere, in Paper and Night, from a phone to a wide screen. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { Bench } from './bench.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'address',
)
mkdirSync(folder, { recursive: true })

const bench = await Bench.create({ talk: [[{ say: 'They are fed.' }]] })
const browser = await chromium.launch({ channel: 'chromium' })
try {
  await bench.serve()
  const id = await bench.talk('Feed the lions')
  for (const theme of ['paper', 'night'])
    for (const width of [320, 390, 1024, 1440]) await take(theme, width, id)
} finally {
  await browser.close()
  await bench.close()
}

async function take(theme: string, width: number, id: string) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 700 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  await bench.open(page)
  const shot = async (place: string, words: string, what: string) => {
    await page.goto(new URL(`/#${place}`, page.url()).href)
    await page.getByText(words).filter({ visible: true }).first().waitFor()
    await page.waitForTimeout(500)
    await page.screenshot({ path: join(folder, `${theme}-${width}-${what}.png`) })
  }
  await shot(`work/conversation/${id}`, 'Feed the lions', '1-there')
  await shot('work/conversation/zzzzzzzz', 'This conversation isn’t there any more.', '2-gone')
  await shot('today', 'Today', '3-today')
  await shot('work/nonsense', 'This address leads to nothing in “Work”.', '4-nothing')
  await context.close()
}
