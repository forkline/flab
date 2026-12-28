/**
 * Previews that open by themselves, in Paper and Night, at both widths: beside a conversation and on a
 * page of their own, with what they would do, the question where a tool can send what it reads, and one
 * that stopped answering. `BROWSER=firefox` takes only the question, there where it really comes.
 */
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, firefox, type Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { approve, Bench, type Step } from './bench.ts'
import { goTo } from './forms.ts'
import { floor, hangs, noAllowlist } from './previews.ts'
import { choose, ended, field, press, strip, write } from './talking.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'previews',
)
mkdirSync(folder, { recursive: true })
const isFirefox = process.env.BROWSER === 'firefox'
const browser = isFirefox ? await firefox.launch() : await chromium.launch({ channel: 'chromium' })

const workspace = `title: Morning
layout:
  columns:
    - width: 8
      panels:
        - { id: runs, tool: flab/run-list, title: Runs }
    - width: 5
      panels:
        - { id: talk, tool: flab/conversation }
`
const shows = (name: string, files: Record<string, string>): Step => ({
  flab: ['show_tool', { name, files }],
})

for (const width of [1360, 390])
  for (const theme of ['paper', 'night']) {
    await take(theme, width, 'asks', floor)
    if (isFirefox) continue
    await take(theme, width, 'opens', floor)
    await take(theme, width, 'hangs', hangs)
  }
await browser.close()

async function take(
  theme: string,
  width: number,
  what: 'opens' | 'asks' | 'hangs',
  files: Record<string, string>,
) {
  const height = width > 760 ? 900 : 844
  const context = await browser.newContext({ viewport: { width, height } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  if (what === 'asks' && !isFirefox) await context.addInitScript(noAllowlist)
  const page = await context.newPage()
  page.setDefaultTimeout(30_000)
  let count = 0
  const shot = async (of: string) => {
    await page.waitForTimeout(700)
    const name = `${what}-${++count}-${of}-${theme}-${width}${isFirefox ? '-firefox' : ''}.png`
    if (isFirefox) return void (await page.screenshot({ path: join(folder, name) }))
    // Playwright's own screenshot waits for every frame, and a stuck one never answers.
    const session = await context.newCDPSession(page)
    const { data } = await session.send('Page.captureScreenshot')
    writeFileSync(join(folder, name), data, 'base64')
  }

  const bench = await Bench.create({
    reviewer: approve(1),
    talk: [[shows('floor', files), { say: 'Each run is a crate. Press one to answer it.' }]],
  })
  bench.write('flab/workspaces/mine.yaml', workspace)
  bench.commit('flab')
  await bench.waitFor(await bench.start('Round totals once'), 'waiting')
  await bench.serve(undefined, [])
  await bench.open(page)
  // In Firefox there is a line about the browser until it was read.
  const understood = page.getByRole('button', { name: 'I understand' })
  if (await understood.isVisible()) await understood.click()
  await goTo(page, 'mine')
  await showTalk(page, width)
  await write(page, 'Show my runs as a factory floor')
  await ended(bench, 1)
  await field(page).blur()
  // For a few seconds after writing, no press in a tool brings the keyboard there.
  await page.waitForTimeout(5_000)

  const title = 'Factory floor'
  const large = press(page, `Open “${title}” large`)
  if (what === 'opens') {
    const crate = tool(page, title).getByRole('button', { name: /Round totals once/ })
    await crate.waitFor()
    await shot('beside')
    await crate.click()
    await strip(page).getByRole('button', { name: 'Answer it' }).waitFor()
    await shot('would-beside')
    await large.click()
    await crate.waitFor()
    await shot('page')
    await crate.click()
    await page.getByRole('button', { name: 'Answer it' }).waitFor()
    await shot('would')
    await page.getByRole('main').locator('summary:visible').click()
    await shot('may')
  }
  if (what === 'asks') {
    await strip(page).getByRole('button', { name: 'With made-up data' }).waitFor()
    await shot('beside')
    await large.click()
    await page.getByRole('main').getByRole('button', { name: 'With made-up data' }).waitFor()
    await shot('page')
    await page.getByRole('main').getByRole('button', { name: 'With made-up data' }).click()
    await tool(page, title).getByRole('button').first().waitFor()
    await shot('made-up')
  }
  if (what === 'hangs') {
    await large.click()
    await tool(page, title).getByText('One moment').waitFor()
    await page.getByText('This tool isn’t responding.').waitFor()
    await shot('stuck')
    await page.reload()
    await page.getByRole('button', { name: 'Open it anyway' }).waitFor()
    await shot('page')
    await page.getByRole('link', { name: 'Back to “Morning”' }).click()
    await showTalk(page, width)
    // After a reload, the panel begins with no conversation.
    await choose(page, /Show my runs/)
    await strip(page).getByRole('button', { name: 'Open it anyway' }).waitFor()
    await shot('beside')
  }
  await context.close()
  await bench.close()
}

/** A phone shows one panel at a time. */
async function showTalk(page: Page, width: number) {
  if (width > 760) return
  const tabs = page.getByRole('group', { name: 'Panels' })
  await tabs.getByRole('button', { name: 'Conversation' }).click()
}
