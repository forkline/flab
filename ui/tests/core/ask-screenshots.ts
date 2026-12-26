/** Asking an agent for a tool, and three tools that work together, in Paper and Night, at both widths. */
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { chromium } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { addExamples, counter, kubectlWithLogs, makes } from './asking.ts'
import { Bench, write } from './bench.ts'
import { askFor, dialog, form, goTo, keep } from './forms.ts'
import { cost, pod, setPods, writePanel } from './panels.ts'

const folder = join(
  process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots'),
  'asks',
)
mkdirSync(folder, { recursive: true })

const browser = await chromium.launch({ channel: 'chromium' })
// One after the other, because each has a core of its own.
for (const width of [1440, 390]) {
  for (const theme of ['paper', 'night']) await take(theme, width)
}
await browser.close()

async function take(theme: string, width: number) {
  const context = await browser.newContext({ viewport: { width, height: width > 760 ? 900 : 844 } })
  await context.addInitScript((theme) => {
    if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
  }, theme)
  const page = await context.newPage()
  page.setDefaultTimeout(20_000)
  let count = 0
  const shot = async (what: string) => {
    await page.waitForTimeout(400)
    const name = `${theme}-${width}-${String(++count).padStart(2, '0')}-${what}.png`
    await page.screenshot({ path: join(folder, name) })
  }
  /** The whole page, in a window as high as it needs. */
  const whole = async (what: string) => {
    const main = page.locator('main:visible')
    const height = await main.evaluate(
      (main) => main.scrollHeight + main.getBoundingClientRect().top,
    )
    await page.setViewportSize({ width, height: Math.ceil(height) + 80 })
    await shot(what)
    await page.setViewportSize({ width, height: width > 760 ? 900 : 844 })
  }

  /** A phone shows one tool at a time. */
  const show = async (title: string) => {
    if (width > 760) return
    await page.getByRole('group', { name: 'Panels' }).getByRole('button', { name: title }).click()
  }

  const pods = 'commands: { pods: kubectl get pods -o json }\n'
  const bench = await Bench.create({
    maker: [
      [
        ...makes('new-tool', {
          ...counter,
          'extension.yaml': `${counter['extension.yaml']}requests: [flab/run.cancel]\n${pods}`,
        }),
        { say: 'It counts how often you press the button, and shows two numbers below it.' },
      ],
      [Bench.until('ready'), { say: 'The table is sorted now.' }],
      [
        ...makes('cost', {
          'extension.yaml': cost.replace('Cost by factory', 'Cost, by the agent'),
        }),
        { say: 'It has another title now.' },
      ],
    ],
    builder: [[{ cost: 0.25 }, write('right')]],
  })
  kubectlWithLogs(bench)
  setPods(bench, pod('web-1', 'Running'), pod('web-2', 'Pending'), pod('worker-1', 'Failed'))
  addExamples(bench)
  writePanel(bench, 'cost', cost)
  bench.commit('flab')
  await bench.serve(undefined, [])
  await bench.waitFor(await bench.start('Round the total once'), 'waiting')
  await page.goto(await bench.link())
  await page.getByRole('heading', { level: 1 }).waitFor()

  await goTo(page, 'tools/ask')
  await page.getByText('This starts').waitFor()
  await shot('ask')
  await askFor(page, 'A counter with a table below it')
  await page.getByRole('button', { name: 'Show the preview' }).waitFor()
  await whole('rights')
  await page.getByRole('button', { name: 'Show the preview' }).click()
  await tool(page, 'Counter').getByRole('button', { name: 'Pressed' }).waitFor()
  await whole('preview')
  await form(page).getByLabel('What else should change?').fill('Sort this by its value')
  await form(page).getByRole('button', { name: 'Choose a part of the tool' }).click()
  await tool(page, 'Counter').getByText('two').hover()
  await shot('point')
  await tool(page, 'Counter').getByText('two').click()
  await whole('chosen')
  await form(page).getByRole('button', { name: 'Ask for this' }).click()
  await page.getByText('The agent is working on it again.').waitFor()
  await whole('working')
  await goTo(page, 'tools')
  await page.getByRole('link', { name: 'A counter with a table below it' }).waitFor()
  await shot('list')
  bench.let('ready')
  await page.getByRole('link', { name: 'A counter with a table below it' }).click()
  await page.getByText('It’s your turn.').waitFor()
  await page.getByRole('button', { name: 'Show the preview' }).click()
  await page.getByRole('button', { name: 'Keep it…' }).click()
  await dialog(page).waitFor()
  await shot('keep')
  await page.keyboard.press('Escape')
  await keep(page)

  await goTo(page, 'tools/change/cost')
  await tool(page, 'Cost by factory').getByRole('listitem').first().waitFor()
  await whole('change')
  await askFor(page, 'Another title', 'cost')
  await page.getByText('It’s your turn.').waitFor()
  writePanel(bench, 'cost', cost.replace('Cost by factory', 'Costs, by hand'))
  await page.getByRole('button', { name: 'Keep it…' }).click()
  await page.getByRole('alert', { name: 'The file has changed' }).waitFor()
  await whole('conflict')

  await goTo(page, 'runs')
  await command(page, 'Open Incident timeline')
  await command(page, 'Open Logs')
  await command(page, 'Open Pods')
  await slot(page, 'Pods').getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  await tool(page, 'Pods')
    .getByRole('button', { name: /^web-1/ })
    .click()
  await show('Logs')
  await slot(page, 'Logs').getByRole('button', { name: 'Look at it' }).click()
  await shot('follow')
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
  bench.write('home/web-1.more', 'GET /cart 200\nerror: the database is gone\n')
  await tool(page, 'Logs').getByText('the database is gone').waitFor()
  await tool(page, 'Logs').getByLabel('What do you see?').fill('The database is gone')
  await tool(page, 'Logs').getByRole('button', { name: 'Tell the others' }).click()
  await shot('logs')
  await show('Incident timeline')
  await tool(page, 'Incident timeline').getByRole('listitem').first().waitFor()
  await shot('timeline')
  await tool(page, 'Incident timeline').getByRole('button', { name: 'Make a work item' }).click()
  await dialog(page).waitFor()
  await shot('work-item')
  await context.close()
  await bench.close()
}
