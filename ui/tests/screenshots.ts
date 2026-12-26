/**
 * Takes pictures of the shell with sample data and of all blocks, in every theme and at both widths:
 * `pnpm screenshots`. `pnpm screenshots blocks` takes only those of the blocks.
 */
import { mkdir, writeFile } from 'node:fs/promises'
import { chromium, type Page } from '@playwright/test'
import { preview } from 'vite'
import { command, tool } from './flab.ts'

const folder = process.env.SCREENSHOTS ?? `${import.meta.dirname}/../screenshots`
const themes = ['paper', 'night', 'ink', 'blueprint']
const widths = { desktop: { width: 1440, height: 900 }, phone: { width: 390, height: 844 } }

process.env.FLAB_TOOLS = `${import.meta.dirname}/tools`
const server = await preview({
  root: `${import.meta.dirname}/../shell`,
  mode: 'sample',
  preview: { port: 5195, strictPort: false },
})
const url = server.resolvedUrls?.local[0] as string
const browser = await chromium.launch({ channel: 'chromium' })
await mkdir(folder, { recursive: true })

async function save(page: Page, name: string) {
  await page.waitForTimeout(200)
  // Playwright's own screenshot waits for every frame, and a stuck one never answers.
  const session = await page.context().newCDPSession(page)
  const { data } = await session.send('Page.captureScreenshot')
  await writeFile(`${folder}/${name}.png`, data, 'base64')
}

async function open(theme: string, size: keyof typeof widths, navigation = 'side') {
  const page = await browser.newPage({ viewport: widths[size], hasTouch: size === 'phone' })
  await page.addInitScript(
    ([theme, navigation]) => {
      localStorage.setItem('theme', theme)
      localStorage.setItem('navigation', navigation)
    },
    [theme, navigation] as const,
  )
  await page.goto(`${url}#runs`)
  await tool(page, 'Runs').getByRole('button').first().waitFor()
  return page
}

async function pictures(theme: string) {
  const desktop = await open(theme, 'desktop')
  const viewer = tool(desktop, 'Run')
  await viewer.getByText('$1.87').waitFor()
  await save(desktop, `${theme}-runs`)
  await viewer.getByRole('button', { name: 'build', exact: true }).click()
  await save(desktop, `${theme}-runs-failed-check`)
  await tool(desktop, 'Runs').getByRole('button', { name: /Split/ }).click()
  await viewer.getByText('200 files').waitFor()
  await viewer.getByRole('region', { name: 'Diff' }).focus()
  for (let n = 0; n < 12; n++) await desktop.keyboard.press('n')
  await save(desktop, `${theme}-runs-large-diff`)
  await desktop.keyboard.press('Control+k')
  await desktop.getByRole('dialog').waitFor()
  await save(desktop, `${theme}-commands`)
  await desktop.keyboard.press('Escape')
  for (const name of ['Today', 'Work', 'Factories', 'Tools']) {
    await command(desktop, `Go to ${name}`)
    await save(desktop, `${theme}-${name.toLowerCase()}`)
  }
  await command(desktop, 'Settings')
  await save(desktop, `${theme}-settings`)
  await desktop.close()

  const phone = await open(theme, 'phone')
  await save(phone, `${theme}-phone-runs`)
  await tool(phone, 'Runs').getByRole('button').first().click()
  await tool(phone, 'Run').getByText('$1.87').waitFor()
  await save(phone, `${theme}-phone-run`)
  for (const name of ['Today', 'Work', 'Factories', 'Tools']) {
    await command(phone, `Go to ${name}`)
    await save(phone, `${theme}-phone-${name.toLowerCase()}`)
  }
  await phone.getByRole('button', { name: 'Commands' }).click()
  await save(phone, `${theme}-phone-commands`)
  await phone.close()
}

/** All blocks on one page, in a window that is high enough for them. */
async function blocks(theme: string, size: keyof typeof widths) {
  const page = await open(theme, size)
  await command(page, 'Open Blocks')
  for (const title of size === 'desktop' ? ['Runs', 'Run'] : []) {
    await page.getByRole('button', { name: `Close ${title}`, exact: true }).click()
  }
  const frame = await (
    await page.waitForSelector('iframe[title="Blocks"]:not(.starting)')
  ).contentFrame()
  await frame?.waitForSelector('.stages .flab-stage')
  // A picture can't be higher than 16,384 pixels.
  await page.setViewportSize({ ...widths[size], height: 8_000 })
  await page.waitForTimeout(300)
  const height = (await frame?.evaluate(() => innerHeight)) ?? 1
  const all = (await frame?.evaluate(() => document.documentElement.scrollHeight)) ?? 1
  for (let part = 0; part * height < all; part++) {
    await frame?.evaluate((top) => scrollTo(0, top), part * height)
    await save(page, `${theme}-blocks-${size}-${part + 1}`)
  }
  await page.close()
}

await Promise.all(themes.map((theme) => blocks(theme, 'desktop')))
await Promise.all(themes.map((theme) => blocks(theme, 'phone')))
if (process.argv.includes('blocks')) {
  await browser.close()
  await server.close()
  process.exit()
}

await Promise.all(themes.map(pictures))

for (const [theme, navigation] of [
  ['night', 'top'],
  ['ink', 'narrow'],
  ['blueprint', 'dock'],
  ['paper', 'top'],
  ['paper', 'narrow'],
  ['paper', 'dock'],
] as const) {
  const page = await open(theme, 'desktop', navigation)
  await tool(page, 'Run').getByText('$1.87').waitFor()
  await save(page, `${theme}-navigation-${navigation}`)
  await page.close()
}

const page = await open('paper', 'desktop')
await command(page, 'Open Raw')
const frame = await (
  await page.waitForSelector('iframe[title="Raw"]:not(.starting)')
).contentFrame()
void frame
  ?.evaluate(() => {
    for (;;);
  })
  .catch(() => {})
await page.getByRole('alert').waitFor()
await save(page, 'paper-stuck')

await browser.close()
await server.close()
