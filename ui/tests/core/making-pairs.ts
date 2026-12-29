/**
 * The page that makes a tool, beside the prototype that it follows: for each state two pictures with
 * the same size, theme and content, `<state>-<width>-<theme>-{prototype,real}.png`. Run it after
 * `pnpm build:tests`, with `SCREENSHOTS` for the folder.
 */
import { mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { type Browser, chromium, type Page } from '@playwright/test'
import { approve, Bench, type Step } from './bench.ts'
import { goTo } from './forms.ts'

const prototypes = join(import.meta.dirname, '../../../docs/design/prototypes')
const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'pairs',
)
mkdirSync(folder, { recursive: true })
const only = process.env.ONLY?.split(',')

/** The tool of the prototype, with its numbers, drawn by its own code. */
const page = readFileSync(join(prototypes, 'live-tools.html'), 'utf8')
const drawing = page.slice(page.indexOf('const runs=['), page.indexOf('function choose('))
const skyline = (what: 'plain()' | 'city(false)' | 'city(true)') => ({
  'extension.yaml':
    'kind: tool\ntitle: Cost skyline\nwide: true\nreads: [flab/run]\nrequests: [flab/run.answer]\n',
  'main.ts': `// @ts-nocheck
import { connect } from '@forkline/flab-tool'
await connect()
const css = document.createElement('style')
css.textContent = \`html,body{height:100%;margin:0;padding:0!important;overflow:hidden}p{margin:0}#city,#plain{height:100%}
svg{display:block;width:100%;height:100%}#plain{padding:26px 28px;box-sizing:border-box}
.dim{color:var(--flab-text-quiet);font-size:13px}
.bars{display:grid;grid-template-columns:auto 1fr auto;gap:10px 12px;align-items:center}
.bars i{display:block;height:9px;border-radius:9px;background:var(--flab-quiet);overflow:hidden}
.bars i::before{content:"";display:block;height:100%;width:var(--w);background:var(--flab-measure,#2563eb);border-radius:9px}
.bars span:nth-child(3n){font-variant-numeric:tabular-nums;color:var(--flab-text-quiet)}
#city text{font:600 14px Inter,system-ui,sans-serif;paint-order:stroke;stroke:#1a1433;stroke-width:3px;stroke-opacity:.55;stroke-linejoin:round}\`
document.head.append(css)
document.body.insertAdjacentHTML('beforeend', '<div id="${what.startsWith('plain') ? 'plain' : 'city'}"></div>')
const $ = (q) => document.querySelector(q)
${drawing}
${what}
`,
})
const shows = (what: Parameters<typeof skyline>[0]): Step => ({
  flab: ['show_tool', { name: 'cost-skyline', files: skyline(what) }],
})

interface State {
  name: string
  /** Of the prototype. 0 is its start. */
  step: number
  /** What the person does, until the page shows it. */
  act(page: Page, bench: Bench): Promise<void>
}
const field = (page: Page) => page.locator('#talk--1')
const stage = (page: Page) => page.getByRole('region', { name: 'What it makes' })
async function send(page: Page, text: string) {
  await field(page).fill(text)
  const button = page.getByRole('button', { name: 'Send', exact: true })
  await page.waitForFunction(
    (button) => button?.getAttribute('aria-disabled') !== 'true',
    await button.elementHandle(),
  )
  await button.click()
}
/** Also on a phone, where it is behind the conversation. */
const isMade = (page: Page) =>
  page.locator('section[aria-label="What it makes"] .keep').waitFor({ state: 'attached' })
/** Its turn is over, and so is what the page does then. */
async function quiet(page: Page, bench: Bench, turns: number) {
  for (;;) {
    const [first] = (await bench.flab('conversations')).conversations
    const { state, turn } = first ? await bench.flab('show', first.ref.id) : {}
    if (state === 'ready' && turn === turns) break
    await page.waitForTimeout(100)
  }
}

const states: State[] = [
  { name: 'start', step: 0, act: async (page) => field(page).waitFor() },
  {
    name: 'plain',
    step: 3,
    async act(page) {
      await send(page, 'Show what my runs cost as a skyline')
      await isMade(page)
    },
  },
  {
    name: 'made',
    step: 5,
    async act(page, bench) {
      bench.let('houses')
      await quiet(page, bench, 1)
    },
  },
  {
    name: 'changed',
    step: 8,
    async act(page, bench) {
      await send(page, 'Light up the ones that wait for me, like this one. And make it dusk')
      await quiet(page, bench, 2)
    },
  },
  {
    name: 'kept',
    step: 10,
    async act(page) {
      await stage(page).getByRole('button', { name: 'Keep', exact: true }).click()
      const dialog = page.getByRole('dialog')
      await dialog.getByRole('button', { name: 'Keep it' }).click()
      await stage(page).getByText('In your tools', { exact: true }).waitFor()
    },
  },
]

const sizes = { 1360: 820, 1440: 900, 390: 844 }
const browser = await chromium.launch({ channel: 'chromium' })
for (const width of [1360, 390] as const) {
  for (const theme of ['paper', 'night']) {
    await real(browser, theme, width)
    if (width > 760) await prototype(browser, theme, width)
  }
}
await browser.close()

async function prototype(browser: Browser, theme: string, width: keyof typeof sizes) {
  const page = await browser.newPage({ viewport: { width, height: sizes[width] } })
  const address = pathToFileURL(join(prototypes, 'live-tools.html')).href
  for (const { name, step } of states) {
    if (only && !only.includes(name)) continue
    await page.goto(`${address}?theme=${theme}&bare&step=${step}`)
    await page.locator(`body[data-ready="${step - 1}"]`).waitFor()
    // Without the player and the hand, which aren't parts of it.
    await page.addStyleTag({ content: ':root{--bar:0px!important}#hand{display:none}' })
    await page.waitForTimeout(500)
    await page.screenshot({ path: join(folder, `${name}-${width}-${theme}-prototype.png`) })
  }
  await page.close()
}

async function real(browser: Browser, theme: string, width: keyof typeof sizes) {
  const context = await browser.newContext({ viewport: { width, height: sizes[width] } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(30_000)
  const bench = await Bench.create({
    reviewer: approve(1),
    maker: [
      [
        {
          say: 'A skyline: one house for each run, as high as what it cost. I’ll start with a plain version, so you see your numbers right away.',
        },
        shows('plain()'),
        Bench.until('houses'),
        { say: 'Now the houses.' },
        shows('city(false)'),
        { cost: 0.38 },
        {
          say: 'Each house is a run. Press one to see it, and answer it there if it waits for you.',
        },
      ],
      [
        shows('city(true)'),
        { cost: 0.61 },
        { say: 'The two that wait are lit from top to bottom, and it’s dusk.' },
      ],
    ],
  })
  try {
    await bench.serve(undefined, [])
    await page.goto(await bench.link())
    await page.getByRole('heading', { level: 1 }).waitFor()
    await goTo(page, 'tools')
    await page.getByRole('link', { name: 'Ask an agent', exact: true }).click()
    for (const { name, act } of states) {
      await act(page, bench)
      const shot = async (more = '') => {
        await page.waitForTimeout(900)
        await page.screenshot({ path: join(folder, `${name}${more}-${width}-${theme}-real.png`) })
      }
      const [look, talk] = ['Look', 'Talk'].map((name) =>
        page.getByRole('group', { name: 'What to see', exact: true }).getByRole('button', { name }),
      )
      // Until the newest one can be kept. A press counts only after a moment.
      await page.waitForFunction(() => {
        const button = document.querySelector('.stage .keep button:last-of-type')
        return button?.getAttribute('aria-disabled') !== 'true'
      })
      if (width < 760 && name !== 'start') {
        await talk?.click()
        await shot('-talk')
        await look?.click()
      }
      await shot()
    }
  } finally {
    await context.close()
    await bench.close()
  }
}
