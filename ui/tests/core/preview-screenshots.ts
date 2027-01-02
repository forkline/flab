/**
 * Previews that open by themselves, in Paper and Night, at both widths: beside a conversation and on a
 * page of their own, with what they would do, also when that is long, the question where a tool can send
 * what it reads, one that stopped answering and one that left the page no time. `BROWSER=firefox` takes only the question, there where it really comes.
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

/** It would run a command with more to read than there is room for. */
const long = {
  'extension.yaml':
    'kind: tool\ntitle: Factory floor\ncommands: { comment: "gh issue comment {number} --body {text}" }\n',
  'main.ts': `import '@forkline/flab-tool/base.css'
import { connect } from '@forkline/flab-tool'

const flab = await connect()
document.body.textContent = 'The comments'
const text = Array.from({ length: 24 }, (_, at) => 'Line ' + (at + 1) + ' of the comment').join('\\n')
void flab.run('comment', { number: 12, text })
`,
}

for (const width of [1360, 390])
  for (const theme of ['paper', 'night']) {
    await take(theme, width, 'asks', floor)
    if (isFirefox) continue
    await take(theme, width, 'opens', floor)
    await take(theme, width, 'long', long)
    await take(theme, width, 'hangs', hangs)
    await take(theme, width, 'busy', floor)
  }
await browser.close()

async function take(
  theme: string,
  width: number,
  what: 'opens' | 'long' | 'asks' | 'hangs' | 'busy',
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
    // The longer question fits beside a workspace, and not on a phone.
    const more = strip(page).getByRole('button', { name: 'Open large', exact: true })
    await more.or(strip(page).getByRole('button', { name: 'Answer it' })).waitFor()
    await shot('would-beside')
    if (await more.isVisible()) {
      // Playwright's own press scrolls first, and a button that has just moved doesn't count yet.
      const box = await more.boundingBox()
      if (!box) throw new Error('It has no place on the screen.')
      await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
    } else await large.click()
    await page.getByRole('heading', { name: 'What the agent made' }).waitFor()
    await page.waitForTimeout(700)
    await crate.waitFor()
    await shot('page')
    await crate.click()
    await page.getByRole('button', { name: 'Answer it' }).waitFor()
    await shot('would')
    await page.getByRole('main').locator('summary:visible').click()
    await shot('may')
  }
  if (what === 'long') {
    await strip(page).getByRole('button', { name: 'Open large', exact: true }).waitFor()
    await shot('beside')
    await large.click()
    await page.getByText('Read to the end first.').waitFor()
    const line = page.getByRole('status').filter({ hasText: 'A preview does nothing by itself.' })
    await line.scrollIntoViewIfNeeded()
    await shot('page')
    await line.evaluate((words) => words.scrollTo(0, words.scrollHeight))
    await page.getByText('That is all of it.').waitFor()
    await shot('end')
  }
  if (what === 'busy') {
    await tool(page, title).getByRole('button').first().waitFor()
    // As if the frame had the process of the page, and worked all the time.
    await page.evaluate(() => {
      const work = () => {
        const places = [...document.querySelectorAll('.framed')]
        if (places.some((one) => one.shadowRoot?.querySelector('iframe[title="Factory floor"]')))
          for (const end = performance.now() + 2_000; performance.now() < end; );
        setTimeout(work, 30)
      }
      setTimeout(work, 30)
    })
    await strip(page).getByRole('button', { name: 'Open it anyway' }).waitFor({ timeout: 60_000 })
    await shot('beside')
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
