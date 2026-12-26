/**
 * How soon Runs and Factories are there with 500 runs and 50 factories, and whether typing into a
 * factory keeps up. See experiment 55, which has the limits. For a `flab` that is built for release,
 * point FLAB_TARGET at a folder with `debug/flab` and `debug/examples/fake-engine`.
 */
import { cpSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Frame, type Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { bigFactory, workers } from './big-factory.ts'

const runs = 500
const times = Number(process.env.TIMES ?? 20)

const bench = await Bench.create({ builder: [[write('right')]], reviewer: approve(1) })
const factory = (name: string, text: string) => {
  bench.write(`flab/factories/${name}/factory.yaml`, text)
  for (const [worker, about] of workers) {
    bench.write(`flab/factories/${name}/workers/${worker}.md`, about)
  }
}
factory('big', bigFactory())
// With `feature`, which every bench has, these are 50. The last one by name is `z47`.
for (let n = 0; n < 48; n++) factory(`z${String(n).padStart(2, '0')}`, bigFactory(`z${n}`, 4))
bench.commit('flab')
const first = await bench.start()
await bench.waitFor(first, 'waiting')
await bench.flab('answer', first, 'accept')
await bench.waitFor(first, 'succeeded')
for (let n = 1; n < runs; n++) copyRun(n)

const server = await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext({ viewport: { width: 1440, height: 900 } })).newPage()
await page.addInitScript(noteWhenThere, {
  Runs: `Finished (${runs})`,
  Factories: 'z47',
  Drawing: 'release',
  File: 'No mistakes',
})

await bench.openToday(page)
await measure('Runs', ['Runs'])
await command(page, 'Go to Factories')
const before = performance.now()
await allThere(page, ['Factories'])
console.log(`Factories: the list the first time, ${Math.round(performance.now() - before)} ms`)
await tool(page, 'Factories').getByRole('button', { name: /^big/ }).click()
await measure('Factories', ['Factories', 'Drawing', 'File'])
await typing(page)

await browser.close()
await server.stop()
// Otherwise the bench asks about each of them.
for (let n = 1; n < runs; n++) rmSync(join(bench.data, 'runs', copyName(n)), { recursive: true })
await bench.close()

async function measure(workspace: string, tools: string[]) {
  if (workspace === 'Runs') await command(page, 'Go to Runs')
  if (workspace === 'Runs') {
    const before = performance.now()
    await allThere(page, tools)
    console.log(`Runs: the first time, ${Math.round(performance.now() - before)} ms`)
  } else await allThere(page, tools)
  const took: number[] = []
  for (let n = 0; n < times; n++) {
    const start = performance.timeOrigin + performance.now()
    await page.reload({ waitUntil: 'commit' })
    took.push(Math.max(...(await allThere(page, tools))) - start)
  }
  console.log(`${workspace}: ${middle(took)}`)
}

/** When each tool had what it shows, by the clock that all processes share. */
function allThere(page: Page, tools: string[]) {
  return Promise.all(
    tools.map(async (name) => {
      const body = tool(page, name).locator('body[data-there]')
      return Number(await body.getAttribute('data-there'))
    }),
  )
}

/** Runs in each frame, and marks the page once it says what is expected there. */
function noteWhenThere(expected: Record<string, string>) {
  const look = () => {
    const wanted = expected[document.title]
    if (document.title && !wanted) return
    // Not `innerText`, which leaves out the rows of a list that are below the fold.
    if (!wanted || !document.body?.textContent.includes(wanted)) return void setTimeout(look, 4)
    document.body.dataset.there = String(performance.timeOrigin + performance.now())
  }
  look()
}

async function typing(page: Page) {
  const file = tool(page, 'File')
  const field = file.getByRole('textbox')
  await field.click()
  await field.press('Control+End')
  const frame = await (await page.locator('iframe[title="File"]').elementHandle())?.contentFrame()
  if (!frame) throw new Error('The file has no frame.')
  await watchKeys(frame)
  // Comments, so that the file is checked again and again while the keys come, and says the same.
  await page.keyboard.type(`# ${'a slow and careful comment '.repeat(12)}`, { delay: 60 })
  const keys = await frame.evaluate(() => (window as never as { keys: number[] }).keys)
  const long = await frame.evaluate(() => (window as never as { long: number[] }).long)
  console.log(`Typing, ${keys.length} keys: ${middle(keys)}`)
  console.log(`Long tasks while typing: ${long.length}, ${long.map(Math.round).join(', ')}`)

  const found: number[] = []
  for (let n = 0; n < times; n++) {
    await page.keyboard.type('\n  wrong: { next: nowhere }', { delay: 10 })
    const start = performance.now()
    await file.getByText('leads to `nowhere`').waitFor()
    found.push(performance.now() - start)
    await file.getByRole('button', { name: 'Throw away draft' }).click()
    await file.getByText('leads to `nowhere`').waitFor({ state: 'detached' })
    await field.click()
    await field.press('Control+End')
  }
  console.log(`A mistake is there after: ${middle(found)}`)
}

/** From each key to the frame that has it, and every task that held the page up. */
function watchKeys(frame: Frame) {
  return frame.evaluate(() => {
    const keys: number[] = []
    const long: number[] = []
    Object.assign(window, { keys, long })
    document.addEventListener(
      'keydown',
      (event) => {
        requestAnimationFrame(() =>
          setTimeout(() => keys.push(performance.now() - event.timeStamp)),
        )
      },
      { capture: true },
    )
    new PerformanceObserver((all) => {
      long.push(...all.getEntries().map(({ duration }) => duration))
    }).observe({ type: 'longtask' })
  })
}

function middle(all: number[]) {
  const sorted = all.toSorted((a, b) => a - b)
  const at = (part: number) => Math.round(sorted[Math.floor((sorted.length - 1) * part)] ?? 0)
  return `${at(0.5)} ms (95 in 100 within ${at(0.95)}, slowest ${at(1)})`
}

function copyName(n: number) {
  return `copy${String(n).padStart(6, '0')}`
}

/** A finished run like the first one, on another day. */
function copyRun(n: number) {
  const folder = join(bench.data, 'runs')
  const id = copyName(n)
  cpSync(join(folder, first), join(folder, id), { recursive: true })
  const read = (name: string) => readFileSync(join(folder, first, name), 'utf8')
  const created = new Date(Date.now() - (n % 60) * 86_400_000 - n * 1_000).toISOString()
  const origin = { ...JSON.parse(read('origin.json')), created }
  origin.work.ref.id = `w${n}`
  delete origin.key
  writeFileSync(join(folder, id, 'origin.json'), JSON.stringify(origin))
}
