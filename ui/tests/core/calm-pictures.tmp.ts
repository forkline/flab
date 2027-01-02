import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { Bench, type Step } from './bench.ts'
import { edit } from './questions.ts'
import { withModels } from './setup-states.ts'
import {
  asked,
  field,
  menu,
  openChoice,
  openModes,
  openTalk,
  press,
  readAll,
  write,
} from './talking.ts'

const folder = process.env.SCREENSHOTS as string
mkdirSync(folder, { recursive: true })
const only = process.argv.slice(2)
const before = `import { net } from './net.js'

/** What is in the cart. */
export function create() {
  const lines = []
  return {
    lines,
    add(item) {
      lines.push(item)
    },
    total() {
      return lines.reduce((sum, { price, count }) => sum + price * count, 0)
    },
  }
}
`
const after = before
  .replace('sum + price * count, 0)', 'sum + net(price) * count, 0)')
  .replace('add(item) {', 'add(item, count = 1) {')
const what = 'How should half a cent be rounded?'
const oneOf = [
  { const: 'Up', title: 'Up: 0.005 becomes 0.01' },
  { const: 'Even', title: 'Even: 0.005 becomes 0.00' },
  { const: 'Later', title: 'Later: leave it as it is for now' },
]
const two: Step = { run: 'echo a > one.txt; printf "a\\nb\\n" > two.txt' }
const browser = await chromium.launch({ channel: 'chromium' })
for (const [width, theme] of [
  [1440, 'paper'],
  [390, 'paper'],
  [1440, 'night'],
] as const)
  for (const state of ['new', 'question', 'works', 'form'])
    if (!only.length || only.includes(state)) await take(width, theme, state)
await browser.close()

async function take(width: number, theme: string, state: string) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 844 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page: Page = await context.newPage()
  page.setDefaultTimeout(20_000)
  const shot = async (name: string) => {
    await page.waitForTimeout(700)
    await page.screenshot({ path: join(folder, `${width}-${theme}-${name}.png`) })
  }
  const bench = await Bench.create({ products: ['shop'], talk: [] })
  try {
    const turns: Record<string, Step[][]> = {
      new: [[{ say: 'Hello.' }]],
      question: [
        [
          { say: 'I change how the total is made.' },
          edit('/copy/src/cart.js', before, after, {}),
          'answered',
        ],
      ],
      works: [
        [{ say: 'Two files are there now.' }, two],
        [{ say: 'I look at the tests.' }, 'until_cancelled'],
      ],
      form: [
        [
          {
            question: [
              what,
              { q0: { type: 'string', title: 'Rounding', description: what, oneOf } },
            ],
          },
          'answered',
        ],
      ],
    }
    const levels = { 'openai/middle': ['low', 'medium', 'high'] }
    const opencode = withModels(bench, 'opencode', turns[state] as Step[][], levels)
    const other = withModels(bench, 'other', [])
    bench.changeSettings({
      engines: { opencode, other, mine: ['/nowhere/engine'] },
      tool_maker: undefined,
    })
    await bench.serve()
    await openTalk(page, bench)
    if (state === 'new') {
      await shot('new')
      await openChoice(page)
      await menu(page)
        .getByRole('button', { name: /^Ask .* for its models$/ })
        .click()
      await menu(page).getByRole('button', { name: 'Ask again' }).waitFor()
      await shot('models')
      await page.keyboard.press('Escape')
      if (await press(page, /^Mode: /).count()) {
        await openModes(page)
        await shot('modes')
        await page.keyboard.press('Escape')
      }
      await field(page).fill('The total in the cart is wrong')
      await shot('typed')
      return
    }
    await write(page, 'The total in the cart is wrong')
    if (state === 'question' || state === 'form') {
      await asked(bench)
      if (state === 'question') await readAll(page)
      return await shot(state)
    }
    await page.getByText('in no branch').waitFor()
    await shot('copy')
    await write(page, 'Look at the tests too')
    await press(page, 'Stop').waitFor()
    await shot('works')
    await field(page).fill('And at the prices')
    await shot('works-typed')
    await field(page).fill('')
    await page.waitForTimeout(700)
    await press(page, 'Stop').click()
    await press(page, 'Go on').waitFor()
    await shot('stopped')
  } catch (error) {
    await page.screenshot({ path: join(folder, `${width}-${theme}-${state}-failed.png`) })
    console.log(state, width, String(error).slice(0, 400))
  } finally {
    await context.close()
    await bench.close()
  }
}
