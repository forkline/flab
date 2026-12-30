/**
 * The page that makes a tool or a workspace, in the states that the prototype doesn't have, in Paper
 * and Night, at four sizes. It also says how many texts and buttons each whole screen has. See
 * `making-pairs.ts`.
 */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { counter } from './asking.ts'
import { approve, Bench, type Step } from './bench.ts'
import { goTo } from './forms.ts'
import { cost, writePanel } from './panels.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'states',
)
mkdirSync(folder, { recursive: true })

const shows = (name: string, files: Record<string, string>): Step => ({
  flab: ['show_tool', { name, files }],
})
const broken = {
  'extension.yaml': 'kind: tool\ntitle: Longest runs\nreads: [flab/run]\n',
  'main.ts':
    "import { connect } from '@forkline/flab-tool'\nawait connect()\ndocument.body.append('Runs')\nthrow new Error('the third run has no end')\n",
}

const says = `kind: tool
title: Says
commands: { say: echo one }
query: { from: say }
show: { list: { title: name } }
`
const beside = (...others: string[]) =>
  [
    'title: Costs',
    'layout:',
    '  columns:',
    '    - { width: 3, panels: [{ id: runs, tool: flab/run-list }] }',
    `    - { width: 7, panels: [{ id: count, tool: local/counter, height: 2 }${others.map((one) => `, { ${one} }`).join('')}] }`,
    '',
  ].join('\n')
const arranges = (content: string, turn: number): Step => ({
  flab_quietly: ['show_workspace', { content, turn }],
})

const browser = await chromium.launch({ channel: 'chromium' })
const sizes = [
  [1440, 900],
  [1280, 800],
  [390, 844],
  [320, 568],
] as const
const only = process.env.WIDTH
for (const [width, height] of sizes.filter(([width]) => !only || only === String(width)))
  for (const theme of ['paper', 'night']) await take(theme, width, height)
await browser.close()

/** All that a person can read and press on the screen, also in the tools. */
async function count(page: Page) {
  let [texts, buttons, words] = [0, 0, 0]
  for (const frame of page.frames()) {
    const found = await frame
      .evaluate(() => {
        const isSeen = (element: Element) => {
          const { top, bottom, left, right, width, height } = element.getBoundingClientRect()
          const isIn = bottom > 0 && right > 0 && top < innerHeight && left < innerWidth
          return (
            isIn && width > 1 && height > 1 && element.checkVisibility({ visibilityProperty: true })
          )
        }
        const own = window.frameElement
        if (own && !isSeen(own)) return { texts: 0, buttons: 0, words: 0 }
        const press = 'button, a, input, select, textarea, summary'
        const all = [...document.body.querySelectorAll('*')].filter(isSeen)
        const said = all.filter(
          (one) =>
            !one.closest(press) &&
            [...one.childNodes].some((node) => node.nodeType === 3 && node.textContent?.trim()) &&
            // A bold word in a sentence is a part of it.
            ![...(one.parentElement?.childNodes ?? [])].some(
              (node) => node.nodeType === 3 && node.textContent?.trim(),
            ),
        )
        const text = said.map((one) => one.textContent ?? '').join(' ')
        return {
          texts: said.length,
          buttons: all.filter((one) => one.matches(press)).length,
          words: text.split(/\s+/).filter(Boolean).length,
        }
      })
      .catch(() => ({ texts: 0, buttons: 0, words: 0 }))
    texts += found.texts
    buttons += found.buttons
    words += found.words
  }
  return `${texts} texts with ${words} words, ${buttons} to press`
}

async function take(theme: string, width: number, height: number) {
  const context = await browser.newContext({ viewport: { width, height } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(30_000)
  const shot = async (name: string) => {
    await page.waitForTimeout(900)
    if (theme === 'paper') console.log(`${width} ${name}: ${await count(page)}`)
    await page.screenshot({ path: join(folder, `${name}-${width}-${theme}.png`) })
  }
  const field = page.locator('#talk--1')
  const stage = page.getByRole('region', { name: 'What it makes' })
  const send = async (text: string) => {
    await field.fill(text)
    const button = page.getByRole('button', { name: 'Send', exact: true })
    await page.waitForFunction(
      (button) => button?.getAttribute('aria-disabled') !== 'true',
      await button.elementHandle(),
    )
    await button.click()
    await page.waitForURL(/#tools\/make\/.+/)
  }
  const look = async () => {
    if (width < 760)
      await page
        .getByRole('group', { name: 'What to see', exact: true })
        .getByRole('button', { name: 'Look' })
        .click()
  }

  const talk = async () => {
    if (width < 760)
      await page
        .getByRole('group', { name: 'What to see', exact: true })
        .getByRole('button', { name: 'Talk' })
        .click()
  }

  const bench = await Bench.create({
    reviewer: approve(1),
    maker: [
      [
        { say: 'I’ll begin with the numbers.' },
        Bench.until('ready'),
        shows('counter', counter),
        { say: 'It counts how often you press the button.' },
      ],
      [{ say: 'What should it say first, the runs that wait or those that failed?' }],
      [shows('cost', { 'extension.yaml': cost.replace('Cost by factory', 'Cost, by the agent') })],
      [shows('longest', broken), { say: 'The longest run is on top.' }],
      [shows('counter', counter), { say: 'It counts.' }],
      [arranges(beside(), 0), { say: 'The runs are at its left.' }],
      [
        arranges(beside('id: says, tool: local/says'), 1),
        { say: 'What it says is below the counter.' },
      ],
    ],
  })
  try {
    writePanel(bench, 'cost', cost)
    writePanel(bench, 'says', says)
    bench.commit('flab')
    await bench.serve(undefined, [])
    await page.goto(await bench.link())
    await page.getByRole('heading', { level: 1 }).waitFor()

    await goTo(page, 'tools/ask')
    await field.waitFor()
    await shot('start')
    await page.getByRole('button', { name: 'What waits for me, the oldest first' }).click()
    await shot('filled')
    await send('Count something for me')
    await shot('working')
    bench.let('ready')
    await page.locator('section[aria-label="What it makes"] .keep').waitFor({ state: 'attached' })
    await shot('made-talk')
    await look()
    await shot('made')
    const isNarrow = width < 760
    const more = stage.getByRole('button', { name: 'Files, and what it may do' })
    if (isNarrow) await more.click()
    await stage.getByRole('button', { name: 'Files', exact: true }).click()
    await stage.getByText('kind: tool').waitFor()
    await shot('files')
    if (isNarrow) {
      await stage.getByRole('button', { name: 'Back' }).click()
      await more.click()
    }
    await stage.getByRole('button', { name: 'It may', exact: true }).click()
    await shot('may')
    await stage.getByRole('button', { name: isNarrow ? 'Back' : 'Look' }).click()
    await talk()
    await page.getByRole('button', { name: 'Point' }).click()
    await shot('point')
    await stage.frameLocator('iframe').getByText('two').click()
    await shot('pointed')

    await goTo(page, 'tools/ask')
    await send('What waits for me')
    await stage
      .or(page.locator('section[aria-label="What it makes"]'))
      .getByText('There is no tool yet')
      .waitFor({ state: 'attached' })
    await shot('none-talk')
    await look()
    await shot('none')

    await goTo(page, 'tools/change/cost')
    await field.waitFor()
    await shot('change')
    await look()
    await shot('change-look')
    await talk()
    await send('Another title')
    await page.locator('section[aria-label="What it makes"] .keep').waitFor({ state: 'attached' })
    await look()
    await shot('changed')

    await goTo(page, 'tools/ask')
    await send('Which runs took long')
    await page.locator('section[aria-label="What it makes"] .line').waitFor({ state: 'attached' })
    await look()
    await shot('fails')

    // From a tool to a workspace.
    await goTo(page, 'tools/ask')
    await send('Count something for me')
    const made = page.locator('section[aria-label="What it makes"]')
    await made.locator('.keep').waitFor({ state: 'attached' })
    await send('Put the runs beside it')
    await made.getByText('Not kept yet').waitFor({ state: 'attached' })
    await shot('workspace-talk')
    await look()
    await shot('workspace')
    await talk()
    await send('And what it says below')
    await look()
    if (width < 760) await stage.getByRole('button', { name: /^Says/ }).click()
    await stage.getByRole('button', { name: 'Open it' }).waitFor()
    await shot('workspace-waits')
    await stage.getByRole('button', { name: 'Arrange', exact: true }).click()
    await shot('workspace-arrange')
    await stage.getByRole('button', { name: 'Done', exact: true }).click()
    await page.waitForTimeout(900)
    await stage
      .getByRole('group', { name: 'What to do with it' })
      .getByRole('button', { name: 'Keep', exact: true })
      .click()
    await stage.getByText('Kept.').waitFor()
    await shot('workspace-kept')

    await goTo(page, 'tools')
    await page.getByRole('region', { name: 'What you asked for' }).waitFor()
    await shot('list')

    bench.changeSettings({ engines: { maker: ['/not/there'] } })
    await page.reload()
    await goTo(page, 'tools/ask')
    await page.getByRole('button', { name: 'Open Setup' }).waitFor()
    await shot('no-engine')
  } finally {
    await context.close()
    await bench.close()
  }
}
