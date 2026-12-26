/** How far the page is behind a real core. See experiment 16. Run it with `node`. */
import { chromium } from '@playwright/test'
import { frameOf } from '../look.ts'
import { approve, Bench, write } from './bench.ts'

const count = 20
const bench = await Bench.create({
  builder: Array.from({ length: count }, () => [write('right')]),
  reviewer: approve(count),
})
await bench.serve()
const browser = await chromium.launch({ channel: 'chromium' })
const context = await browser.newContext()
const requests = new Map<string, number>()
context.on('request', (request) => {
  const [, what] = /\/api\/(\w+)/.exec(request.url()) ?? []
  if (what) requests.set(what, (requests.get(what) ?? 0) + 1)
})
const page = await context.newPage()
await page.goto(await bench.link())
const viewer = await frameOf(page, 'Run')

/** When the viewer first shows this run and this text, on the clock that Flab's records use too. */
const shown = (title: string, text = '') =>
  viewer.evaluate(
    async ([title, text]) => {
      const there = () => {
        const heading = document.querySelector('h1')?.textContent
        return heading === title && document.body.textContent.includes(text)
      }
      while (!there()) await new Promise(requestAnimationFrame)
      return Date.now()
    },
    [title, text] as const,
  )

const started: number[] = []
const asked: number[] = []
const accepted: number[] = []
for (let n = 1; n <= count; n++) {
  // More tabs, from the middle on.
  if (n === count / 2 + 1) {
    console.log('Requests with one tab:', Object.fromEntries(requests))
    requests.clear()
    for (let tab = 0; tab < 2; tab++) await (await context.newPage()).goto(page.url())
    await page.bringToFront()
    await page.waitForTimeout(1_000)
    requests.clear()
  }
  const title = `Run ${n}`
  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill(title)
  const [first, question] = [shown(title), shown(title, 'Ship waits for you')]
  const clicked = Date.now()
  await page.getByRole('button', { name: 'Start the run' }).click()
  started.push((await first) - clicked)
  const at = await question
  const [{ ref }] = (await bench.flab('list')).runs
  const { visits } = await bench.flab('show', ref.id)
  asked.push(at - Date.parse(visits.at(-1).started))
  const done = shown(title, 'The result is on the branch')
  const pressed = Date.now()
  await viewer.getByRole('button', { name: 'Accept', exact: true }).click()
  accepted.push((await done) - pressed)
}
console.log('Requests with three tabs:', Object.fromEntries(requests))
await browser.close()
await bench.close()

const report = (what: string, times: number[]) => {
  const sorted = times.sort((a, b) => a - b)
  console.log(`${what}: ${sorted[Math.floor(count / 2)]} ms (max ${sorted.at(-1)} ms)`)
}
report('From "Start the run" to the run on the page', started)
report('From the question in the record to the question on the page', asked)
report('From "Accept" to the branch on the page', accepted)
