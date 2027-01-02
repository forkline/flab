/**
 * Pictures of a change beside its conversation, small and large. SIZES, THEMES and SCENES choose
 * some, with commas between them.
 */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, expect, type Page } from '@playwright/test'
import { command } from '../flab.ts'
import { Bench } from './bench.ts'
import { change, fill, large, talk } from './changing.ts'
import { open as openCommit } from './outward.ts'
import { ended, field, talk as messages, openTalk, strip, write } from './talking.ts'

const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/change')
mkdirSync(folder, { recursive: true })
const choice = (name: string, all: string[]) => process.env[name]?.split(',') ?? all
const sizes: Record<string, [number, number]> = {
  1440: [1440, 900],
  1024: [1024, 768],
  390: [390, 844],
}

const open = async (page: Page) => {
  await strip(page)
    .getByRole('button', { name: /^\d+ files? changed$/ })
    .click()
  await expect(change(page).locator('.row').first()).toBeVisible()
}
const press = (page: Page, name: string) =>
  change(page).getByRole('button', { name, exact: true }).click()

async function comment(page: Page, where: string, line: string, words: string) {
  const file = change(page).getByRole('region', { name: where, exact: true })
  await file.getByRole('button', { name: `Comment on ${line}`, exact: true }).click()
  await page.keyboard.type(words)
}
async function comments(page: Page) {
  await open(page)
  await press(page, 'All')
  await change(page).getByRole('checkbox', { name: 'Seen: README.md' }).check()
  await comment(page, 'src/cart.js', 'added line 27', 'Say “cents” here, not “once”.')
  await page.keyboard.press('Enter')
  await comment(page, 'src/cart.test.js', 'added line 5', 'Name the cent that was lost.')
  await page.keyboard.press('Enter')
}

const scenes: Record<string, { talk: typeof talk; show(page: Page): Promise<void> }> = {
  turn: { talk, show: open },
  all: {
    talk,
    async show(page) {
      await open(page)
      await press(page, 'All')
      await expect(change(page).getByRole('region')).toHaveCount(4)
    },
  },
  columns: {
    talk,
    async show(page) {
      await open(page)
      await press(page, 'All')
      await press(page, 'Two columns')
    },
  },
  comments: {
    talk,
    async show(page) {
      await comments(page)
      await comment(page, 'src/cart.js', 'added line 29', 'Is this needed?')
    },
  },
  field: {
    talk,
    async show(page) {
      await comments(page)
      await field(page).focus()
      await field(page).fill('Two small things, and then it can go.')
    },
  },
  sent: {
    talk: [...talk, [{ say: 'Both are done.' }]],
    async show(page) {
      await comments(page)
      await field(page).focus()
      await field(page).fill('Two small things, and then it can go.')
      await strip(page).getByRole('button', { name: 'Send', exact: true }).click()
      await expect(page.getByRole('dialog')).toHaveCount(0)
      await page.waitForTimeout(1_500)
    },
  },
  lost: {
    talk: [
      ...talk,
      [{ run: "sed -i 's/Rounded once/Rounded twice/' src/cart.js" }, { say: 'It says twice.' }],
    ],
    async show(page) {
      await open(page)
      await press(page, 'All')
      await comment(page, 'src/cart.js', 'added line 27', 'Say “cents” here, not “once”.')
      const address = page.url()
      await command(page, 'New conversation')
      const other = await page.context().newPage()
      await other.goto(address)
      await write(other, 'Say twice.')
      await expect(messages(other).getByText('It says twice.')).toBeVisible()
      await other.close()
      await page.goto(address)
      // On a phone, the change isn't beside the conversation.
      if ((page.viewportSize()?.width ?? 0) < 500) await open(page)
      await expect(change(page).getByText(/^You didn’t add/)).toBeVisible()
    },
  },
  keep: {
    talk,
    async show(page) {
      await openCommit(page)
      await expect(page.getByRole('dialog').getByRole('region', { name: 'Files' })).toBeVisible()
    },
  },
  large: {
    talk: [[large(10_000), { say: 'The rates are in ten files now.' }]],
    show: open,
  },
}

const browser = await chromium.launch({ channel: 'chromium' })
for (const name of choice('SCENES', Object.keys(scenes))) {
  const scene = scenes[name]
  if (!scene) throw new Error(`There is no scene ${name}`)
  for (const theme of choice('THEMES', ['paper', 'night'])) {
    for (const size of choice('SIZES', Object.keys(sizes))) {
      const [width, height] = sizes[size] as [number, number]
      const bench = await Bench.create({ talk: scene.talk })
      const context = await browser.newContext({
        viewport: { width, height },
        hasTouch: width < 500,
        isMobile: width < 500,
      })
      const page = await context.newPage()
      try {
        fill(bench)
        await page.addInitScript((theme) => {
          if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
        }, theme)
        await bench.serve()
        await openTalk(page, bench)
        await write(page, 'The total on a receipt is off by a cent. Find out why, and fix it.')
        await ended(bench, 1)
        if (scene.talk.length > 1) {
          await write(page, 'Say so in the README, and remove what nobody uses.')
          await ended(bench, 2)
        }
        await scene.show(page)
        await page.waitForTimeout(600)
      } catch (error) {
        console.error(name, size, theme, String(error))
      }
      await page.screenshot({ path: join(folder, `${name}-${size}-${theme}.png`) })
      console.log(name, size, theme)
      await context.close()
      await bench.close()
    }
  }
}
await browser.close()
