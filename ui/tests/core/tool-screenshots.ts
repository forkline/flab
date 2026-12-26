/** Every state of a tool that a person writes, in Paper and Night, on a wide screen and on a phone. */
import { mkdirSync } from 'node:fs'
import { rename } from 'node:fs/promises'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { Bench } from './bench.ts'
import { firstTool } from './docs.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'tools',
)
mkdirSync(folder, { recursive: true })

const browser = await chromium.launch({ channel: 'chromium' })
await Promise.all(
  [1440, 390].flatMap((width) => ['paper', 'night'].map((theme) => take(theme, width))),
)
await browser.close()

async function take(theme: string, width: number) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 844 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  let count = 0
  const shot = async (what: string, on: Page = page) => {
    await on.waitForTimeout(350)
    const number = String(++count).padStart(2, '0')
    await on.screenshot({ path: join(folder, `${theme}-${width}-${number}-${what}.png`) })
  }

  const bench = await Bench.create({ builder: [[{ run: 'echo right > answer' }]] })
  const [description, main] = Object.keys(firstTool()) as [string, string]
  const files = firstTool()
  const write = (path: string, change: (text: string) => string = (text) => text) =>
    bench.write(`flab/${path}`, change(files[path] as string))
  // Without the tools of the tests, which are in a folder of this computer.
  await bench.serve(undefined, [])
  const run = await bench.start('Round the total once')
  await bench.waitFor(run, 'waiting')
  await page.goto(await bench.link())
  await page.getByRole('heading', { level: 1 }).waitFor()

  await command(page, 'Go to Tools')
  await page.getByText('Make a tool').waitFor()
  await shot('no-tools-yet')

  const mine = slot(page, 'Run title')
  write(description)
  await page.getByText('doesn’t work yet').waitFor()
  await shot('one-file')
  write(main)
  await page.getByRole('button', { name: 'Open Run title' }).waitFor()
  await page.getByText('doesn’t work yet').waitFor({ state: 'detached' })
  await shot('listed')
  await page.getByRole('button', { name: 'Open Run title' }).click()
  await tool(page, 'Run title').getByText('Round the total once').waitFor()
  await shot('open')

  write(main, (text) => text.replace('const run = await', 'const run == await'))
  await mine.getByText(`${main}:`).waitFor()
  await shot('mistake-in-the-code')
  write(main)
  write(description, (text) => text.replace('inputs:', 'input:'))
  await mine.getByText(`${description}:`).first().waitFor()
  await shot('mistake-in-the-description')
  await command(page, 'Go to Tools')
  await shot('mistake-in-the-list')
  await command(page, 'Go to Runs')

  write(description)
  write(main, (text) =>
    text.replace('const run = await', "await view.list('flab/work')\n  const run = await"),
  )
  await mine.getByRole('alert').waitFor()
  await shot('forgot-reads')
  write(main, (text) => text.replace('run.title}', 'run.title.words.length}'))
  await mine.getByText('main.ts:').waitFor()
  await shot('error-while-running')
  write(main, () => "document.body.append('Hello')\n")
  await mine.getByText('hasn’t started').waitFor()
  await shot('without-connect')

  write(description, (text) => `${text}requests: [flab/run.answer]\n`)
  write(
    main,
    () => `import { connect } from '@forkline/flab-tool'
import '@forkline/flab-tool/base.css'
const flab = await connect<{ inputs: { run: 'flab/run' } }>()
const button = document.createElement('button')
button.textContent = 'Accept'
document.body.append(button)
flab.watch('run', async (ref, view) => {
  if (!ref) return
  const { question } = await view.read(ref)
  button.onclick = () =>
    question && flab.request('flab/run.answer', ref, { question: question.id, answer: 'accept', message: 'Well done.' })
})
`,
  )
  await tool(page, 'Run title').getByRole('button', { name: 'Accept' }).click()
  await page.getByRole('dialog').waitFor()
  await shot('answer')
  await page.keyboard.press('Escape')

  await rename(bench.path('flab/tools/run-title'), bench.path('elsewhere'))
  await mine.getByText('The folder of this tool is gone').waitFor()
  await shot('gone')
  await context.close()
  await bench.close()
}
