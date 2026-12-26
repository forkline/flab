/** Every state of a real run, in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { type BrowserContext, chromium, type Page } from '@playwright/test'
import { slot, tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'real',
)
mkdirSync(folder, { recursive: true })

const browser = await chromium.launch({ channel: 'chromium' })
const looks = [
  { name: 'paper-1440', theme: 'paper', width: 1440, height: 900 },
  { name: 'night-1440', theme: 'night', width: 1440, height: 900 },
  { name: 'paper-390', theme: 'paper', width: 390, height: 844 },
  { name: 'night-390', theme: 'night', width: 390, height: 844 },
]

const problems: string[] = []
await Promise.all(looks.map(take))
await browser.close()
if (problems.length) throw new Error(problems.join('\n'))

async function take({ name, theme, width, height }: (typeof looks)[number]) {
  const context = await browser.newContext({ viewport: { width, height } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  let count = 0
  const shot = async (page: Page, what: string) => {
    await page.waitForTimeout(350)
    const number = String(++count).padStart(2, '0')
    await page.screenshot({ path: join(folder, `${name}-${number}-${what}.png`) })
  }
  const phone = width < 760
  const show = async (page: Page, title: string) => {
    if (phone) await page.getByRole('button', { name: title, exact: true }).first().click()
  }

  await withoutAnything(context, shot)
  await withRuns(context, shot, show)
  await context.close()
}

type Shot = (page: Page, what: string) => Promise<void>

async function withoutAnything(context: BrowserContext, shot: Shot) {
  const bench = await Bench.create({ products: [] })
  const server = await bench.serve()
  const page = await watched(context)
  await page.goto(server.url)
  await page.getByRole('heading', { name: 'Sign in to Flab' }).waitFor()
  await shot(page, 'sign-in')
  await page.goto(await bench.link())
  await page.getByRole('heading', { name: 'Flab can’t read your products yet' }).waitFor()
  await shot(page, 'no-settings')
  await page.close()
  await bench.close()
}

async function withRuns(
  context: BrowserContext,
  shot: Shot,
  show: (page: Page, title: string) => Promise<void>,
) {
  const report =
    'The answer was wrong, and now it is right.\n\n- Changed `answer`\n- Read [the rule](https://example.com/rounding?case=tie) again'
  const bench = await Bench.create({
    builder: [
      [write('wrong'), { say: 'I wrote an answer.' }, { cost: 0.12 }],
      [Bench.until('go'), write('right'), { say: report }, { cost: 0.31 }],
      [Bench.until('go'), write('right'), { say: report }],
      [Bench.until('end'), write('right')],
    ],
    reviewer: [[{ flab: ['read_run', {}] }, ...(approve(1)[0] ?? [])], ...approve(3)],
  })
  let server = await bench.serve()
  const page = await watched(context)
  await page.goto(await bench.link())
  await tool(page, 'Runs').getByText('No runs yet').waitFor()
  await shot(page, 'no-runs')

  await page.getByRole('button', { name: 'Start a run' }).click()
  await page
    .getByLabel('What to do')
    .fill('Round the total once\nRounding each line first loses a cent.')
  await shot(page, 'start')
  await page.getByRole('button', { name: 'Start the run' }).click()
  const viewer = tool(page, 'Run')
  await viewer.getByRole('button', { name: 'build 2' }).waitFor()
  await shot(page, 'running')
  await show(page, 'Runs')
  await shot(page, 'running-list')
  await show(page, 'Run')

  bench.let('go')
  const accept = viewer.getByRole('button', { name: 'Accept', exact: true })
  await accept.waitFor()
  await shot(page, 'waiting')
  await viewer.locator('body').evaluate(() => scrollTo(0, 420))
  await shot(page, 'waiting-below')
  await viewer.getByRole('button', { name: 'build 2' }).click()
  await viewer
    .getByRole('link', { name: 'the rule' })
    .or(viewer.getByText('the rule'))
    .first()
    .click()
  await shot(page, 'link')
  await page.keyboard.press('Escape')
  await viewer.getByLabel('Message for the next worker').fill('Thanks')
  await accept.click()
  await viewer.getByText('The result is on the branch').waitFor()
  await viewer.locator('body').evaluate(() => scrollTo(0, 0))
  await shot(page, 'accepted')

  const second = await bench.start('Explain the rule in the manual')
  await bench.waitFor(second, 'waiting')
  await show(page, 'Runs')
  await tool(page, 'Runs')
    .getByRole('button', { name: /Explain the rule/ })
    .click()
  await shot(page, 'list-with-question')
  await show(page, 'Run')
  await viewer.getByRole('button', { name: 'Cancel run' }).click()
  await page.getByRole('dialog').waitFor()
  await shot(page, 'cancel')
  await page.getByRole('button', { name: 'Cancel the run' }).click()
  await viewer.getByText('It was cancelled').waitFor()
  await shot(page, 'cancelled')

  bench.cutAfterFirstStage(second)
  await viewer.getByText('This run stopped half way').waitFor()
  await shot(page, 'half-way')

  await server.stop()
  await page.getByText('Flab isn’t answering.').waitFor()
  await shot(page, 'gone')
  server = await bench.serve(server.port)
  await page.getByText('Flab isn’t answering.').waitFor({ state: 'detached' })
  await slot(page, 'Run').waitFor()
  await page.close()
  await bench.close()
}

/** Notes everything that goes wrong in a page. */
async function watched(context: BrowserContext) {
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  page.on('pageerror', (error) => problems.push(String(error)))
  page.on('console', (message) => {
    // A core that is away on purpose, and the first page without a key.
    if (message.type() === 'error' && !/ERR_|status of 4/.test(message.text())) {
      problems.push(message.text())
    }
  })
  return page
}
