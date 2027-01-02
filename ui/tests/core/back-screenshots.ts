/** Going back to a message, going on from it, and asking on the side, at three widths. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { type Browser, chromium, type Page } from '@playwright/test'
import { slot } from '../flab.ts'
import { Bench } from './bench.ts'
import { messageOf, type Reply, three, withOpenCode, withTurns } from './going-back.ts'
import { field, press, talk, write } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'back',
)
mkdirSync(folder, { recursive: true })

const slow: Reply = { text: 'The long work is done.', after_ms: 12_000 }

async function shoot(browser: Browser, width: number, colorScheme: 'light' | 'dark') {
  const height = width > 760 ? 900 : 844
  const isPhone = width < 760
  const context = await browser.newContext({
    viewport: { width, height },
    locale: 'en-GB',
    colorScheme,
    hasTouch: isPhone,
    isMobile: isPhone,
  })
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  const bench = await Bench.create()
  const end = await withOpenCode(bench, [...three, slow, { text: 'It says what is in it.' }])
  await bench.serve()
  const picture = async (state: string, of: Page = page) => {
    await of.waitForTimeout(700)
    const night = colorScheme === 'dark' ? '-night' : ''
    await of.screenshot({ path: join(folder, `${width}${night}-${state}.png`) })
  }
  await withTurns(page, bench)
  const second = messageOf(page, 'Make two')
  await second.hover()
  await picture('message')
  await second.getByRole('button', { name: 'Go back to here' }).click()
  await talk(page).getByRole('button', { name: 'Undo' }).waitFor()
  await page.mouse.move(2, 2)
  await picture('went-back')
  await talk(page).getByRole('button', { name: '2 turns left behind' }).click()
  await picture('left-behind-open')
  await talk(page).getByRole('button', { name: 'Undo' }).click()
  await second.waitFor()
  await picture('undone')
  await second.hover()
  await second.getByRole('button', { name: 'Go on from here in a new conversation' }).click()
  await talk(page).getByText('The agent knows').waitFor()
  await picture('goes-on')
  await talk(page).locator('#from').getByRole('button').click()
  await messageOf(page, 'Make three').waitFor()
  await write(page, 'Work for long')
  // The script gives its answers in the order in which it is asked.
  await messageOf(page, 'Work for long').waitFor({ timeout: 40_000 })
  await page.waitForTimeout(1_500)
  await field(page).fill('What does that file say?')
  await press(page, 'Ask on the side').waitFor()
  await picture('can-ask')
  await press(page, 'Ask on the side').click()
  await picture('opened-aside')
  // On a phone, one panel is there at a time.
  const beside = slot(page, 'Conversation').nth(isPhone ? 0 : 1)
  await beside.getByRole('button', { name: 'Send' }).click()
  await beside
    .frameLocator('iframe')
    .getByText('It says what is in it.')
    .waitFor({ timeout: 40_000 })
  await picture('aside')
  await context.close()
  await bench.close()
  await end()
}

// One of them alone: `ONLY=390`.
const only = Number(process.env.ONLY) || undefined
const browser = await chromium.launch({ channel: 'chromium' })
const all: [number, 'light' | 'dark'][] = [
  [1440, 'light'],
  [1440, 'dark'],
  [1024, 'light'],
  [390, 'light'],
]
await Promise.all(
  all
    .filter(([width]) => only === undefined || width === only)
    .map(([width, scheme]) => shoot(browser, width, scheme)),
).finally(() => browser.close())
