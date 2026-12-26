/**
 * How soon Today is there with 1,000 work items and 500 runs. See experiment 45, which has the
 * limits. For a `flab` that is built for release, point FLAB_TARGET at a folder with `debug/flab` and
 * `debug/examples/fake-engine`.
 */
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Page } from '@playwright/test'
import { tool } from '../flab.ts'
import { approve, Bench, write } from './bench.ts'
import { parts, writeDay, writeItem } from './today.ts'
import { dayIn } from './work.ts'

const day = 86_400_000
const times = Number(process.env.TIMES ?? 20)

const bench = await Bench.create({ builder: [[write('right')]], reviewer: approve(1) })
const first = await bench.start()
await bench.waitFor(first, 'waiting')
await bench.flab('answer', first, 'accept')
await bench.waitFor(first, 'succeeded')
const browser = await chromium.launch({ channel: 'chromium' })

await measure('nothing but one run', 1, 0)
await measure('1,000 work items and 500 runs', 500, 1_000)

await browser.close()
// Otherwise the bench asks about each of them.
for (let n = 1; n < 500; n++) rmSync(join(bench.data, 'runs', copyName(n)), { recursive: true })
await bench.close()

async function measure(what: string, runs: number, items: number) {
  for (let n = 1; n < runs; n++) copyRun(n)
  for (let n = 0; n < items; n++) {
    // Of ten, one is due, one is for today, one waits, and one is old. Six are open or closed.
    const kind = n % 10
    const fields = [
      { look_again: dayIn(-1) },
      { look_again: dayIn(0) },
      { waiting_for: { type: 'person', name: 'Kim' } },
    ][kind]
    writeItem(bench, `w${n}`, `Item ${n}`, Date.now() - (kind === 3 ? 60 : 2) * day, fields)
  }
  const tasks = Array.from({ length: 30 }, (_, n) => `- [ ] Task ${n}`).join('\n')
  writeDay(bench, `# Agenda\n10:00 Standup\n\n# Tasks\n${tasks}\n`)
  const server = await bench.serve(undefined, [])
  const page = await (await browser.newContext()).newPage()
  await page.addInitScript(noteWhenThere)
  // The first look reads all new folders. It happens once after Flab started.
  const start = performance.now()
  await bench.openToday(page)
  await allThere(page)
  console.log(`${what}: the first time, ${Math.round(performance.now() - start)} ms`)
  const needs: number[] = []
  const all: number[] = []
  for (let n = 0; n < times; n++) {
    const took = await open(page)
    needs.push(took.needs)
    all.push(took.all)
  }
  console.log(`${what}: “Needs you” after ${middle(needs)}, all seven after ${middle(all)}`)
  await page.context().close()
  await server.stop()
}

/** Loads the page again, and gives back when a person could read the parts. */
async function open(page: Page) {
  const start = performance.timeOrigin + performance.now()
  await page.reload({ waitUntil: 'commit' })
  const there = await allThere(page)
  const took = (names: string[]) => Math.max(...names.map((name) => there[name] ?? 0)) - start
  return { needs: took([parts.needs]), all: took(Object.values(parts)) }
}

/** When each part had its text, by the clock that all processes share. */
async function allThere(page: Page): Promise<Record<string, number>> {
  const found = Object.values(parts).map(async (name) => {
    const body = tool(page, name).locator('body[data-there]')
    return [name, Number(await body.getAttribute('data-there'))] as const
  })
  return Object.fromEntries(await Promise.all(found))
}

/** Runs in each frame, and marks the page once it says more than that it's loading. */
function noteWhenThere() {
  const look = () => {
    // biome-ignore lint/performance/useDomNodeTextContent: a list that is hidden can still say that it's loading
    const text = document.body?.innerText.trim()
    if (!text || text.includes('Loading…')) return void setTimeout(look, 4)
    document.body.dataset.there = String(performance.timeOrigin + performance.now())
  }
  look()
}

function middle(all: number[]) {
  const sorted = all.toSorted((a, b) => a - b)
  const at = (part: number) => Math.round(sorted[Math.floor((sorted.length - 1) * part)] ?? 0)
  return `${at(0.5)} ms (slowest ${at(1)})`
}

function copyName(n: number) {
  return `copy${String(n).padStart(6, '0')}`
}

/** A finished run like the first one, on another day, for one of the work items. */
function copyRun(n: number) {
  const runs = join(bench.data, 'runs')
  const id = copyName(n)
  mkdirSync(join(runs, id))
  const read = (name: string) => readFileSync(join(runs, first, name), 'utf8')
  writeFileSync(join(runs, id, 'run.json'), read('run.json'))
  const created = new Date(Date.now() - (n % 60) * day - n * 1_000).toISOString()
  const origin = { ...JSON.parse(read('origin.json')), created }
  origin.work.ref.id = `w${n}`
  delete origin.key
  writeFileSync(join(runs, id, 'origin.json'), JSON.stringify(origin))
  writeFileSync(join(runs, id, 'events.jsonl'), read('events.jsonl'))
}
