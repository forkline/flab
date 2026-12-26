/** Compares the run viewer in an isolated frame with the same viewer mounted in the page. */
import { readFile } from 'node:fs/promises'
import { cpus } from 'node:os'
import { type Browser, chromium, type Frame, type Page } from '@playwright/test'
import { preview } from 'vite'
import type {} from '../tests/flab.ts'
import type {} from './page.ts'

declare global {
  interface Window {
    /** Path of the first changed file on screen, and when it got there. */
    shown: { path: string; at: number }[]
  }
}

const rounds = 10
const small = 'src/receipt.ts'
const large = 'src/currency/europe/rates-0.ts'
type Way = 'framed' | 'direct'

const server = await preview({ root: import.meta.dirname, preview: { port: 5195, open: false } })
const url = server.resolvedUrls?.local[0] as string
const browser = await chromium.launch({ channel: 'chromium' })

async function newPage() {
  const page = await browser.newPage({ viewport: { width: 1360, height: 820 } })
  // Runs in every frame. Notes the time right after the frame that first shows another diff.
  await page.addInitScript(() => {
    window.shown = []
    let last: string | undefined
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = ({ data }) =>
      window.shown.push({ path: data, at: performance.timeOrigin + performance.now() })
    requestAnimationFrame(function check() {
      const path = document.querySelector('.row.file .text')?.textContent ?? undefined
      if (path && path !== last) port2.postMessage(path)
      last = path
      requestAnimationFrame(check)
    })
  })
  await page.goto(url)
  await page.waitForFunction(() => window.bench)
  return page
}

/** The frame that holds the viewer. */
const viewerFrame = async (page: Page, way: Way) =>
  way === 'direct'
    ? page.mainFrame()
    : ((await (await page.waitForSelector('iframe')).contentFrame()) as Frame)

async function shownAt(frame: Frame, path: string) {
  const found = await frame.waitForFunction(
    (path) => window.shown.findLast((entry) => entry.path === path),
    path,
  )
  return ((await found.jsonValue()) as { at: number }).at
}

async function openAndSwitch(way: Way) {
  const opening: number[] = []
  const switching: number[] = []
  const page = await newPage()
  for (let round = 0; round < rounds; round++) {
    const start = await page.evaluate((way) => {
      window.shown = []
      const now = performance.timeOrigin + performance.now()
      window.opened = [window.bench[way]('receipt')]
      return now
    }, way)
    const frame = await viewerFrame(page, way)
    opening.push((await shownAt(frame, small)) - start)
    const switched = await page.evaluate(() => {
      const now = performance.timeOrigin + performance.now()
      window.opened[0]?.show('currency')
      return now
    })
    switching.push((await shownAt(frame, large)) - switched)
    await page.evaluate(() => window.opened[0]?.close())
    await page.waitForTimeout(100)
  }
  await page.close()
  return { opening, switching }
}

/** Turns the mouse wheel for three seconds and records the time between frames. */
async function scroll(way: Way) {
  const page = await newPage()
  await page.evaluate((way) => void window.bench[way]('currency'), way)
  const frame = await viewerFrame(page, way)
  await shownAt(frame, large)
  await page.mouse.move(700, 450)
  const recording = frame.evaluate(async () => {
    const times: number[] = []
    let last = await new Promise(requestAnimationFrame)
    const end = last + 3_000
    while (last < end) {
      const now = await new Promise(requestAnimationFrame)
      times.push(now - last)
      last = now
    }
    return { times, top: document.querySelector('.scroller')?.scrollTop ?? 0 }
  })
  let done = false
  void recording.then(() => {
    done = true
  })
  while (!done) {
    await page.mouse.wheel(0, 600)
    await page.waitForTimeout(8)
  }
  const { times, top } = await recording
  await page.close()
  if (top < 20_000) throw new Error(`The ${way} viewer only scrolled ${top} pixels`)
  return times
}

/** Reads evidence through the real message path: checked by the shell, answered by the fixtures. */
async function readFramed(id: string, times: number) {
  const page = await newPage()
  await page.evaluate(() => void window.bench.framed('receipt', 'raw'))
  const frame = await viewerFrame(page, 'framed')
  await frame.waitForFunction(() => window.port)
  const took = await frame.evaluate(
    async ([id, times]) => {
      const { port, start } = window
      const binding = start.inputs.run?.binding
      const ref = { connection: 'local', kind: 'flab/run', id }
      const took: number[] = []
      for (let n = 0; n < times; n++) {
        const begin = performance.now()
        await new Promise((resolve) => {
          port.onmessage = ({ data }) => {
            void data
            resolve(data)
          }
          port.postMessage({ type: 'read', id: n, binding, ref })
        })
        took.push(performance.now() - begin)
      }
      return took
    },
    [id, times] as const,
  )
  await page.close()
  return took
}

async function readDirect(id: string, times: number) {
  const page = await newPage()
  const took = await page.evaluate(([id, times]) => window.bench.readDirect(id, times), [
    id,
    times,
  ] as const)
  await page.close()
  return took
}

/** Memory of the whole browser in MB, with shared pages counted once. */
async function memory(browser: Browser) {
  const session = await browser.newBrowserCDPSession()
  const { processInfo } = await session.send('SystemInfo.getProcessInfo')
  await session.detach()
  let total = 0
  for (const { id } of processInfo) {
    const rollup = await readFile(`/proc/${id}/smaps_rollup`, 'utf8').catch(() => '')
    total += Number(/^Pss:\s+(\d+)/m.exec(rollup)?.[1] ?? 0)
  }
  return total / 1024
}

/** What eight open viewers add, each showing `run`. */
async function eightOpen(way: Way, run: string, path: string, host?: string) {
  const page = await newPage()
  // Room for all of them, because the browser pauses frames that are out of view.
  await page.setViewportSize({ width: 2_040, height: 2_620 })
  await page.waitForTimeout(1_000)
  const before = await memory(browser)
  await page.evaluate(
    ([way, run, host]) => {
      for (let n = 0; n < 8; n++) {
        if (way === 'direct') window.bench.direct(run)
        else window.bench.framed(run, 'run-viewer', host)
      }
    },
    [way, run, host] as const,
  )
  for (const frame of page.frames()) {
    if (way === 'direct' || frame !== page.mainFrame()) await shownAt(frame, path)
  }
  await page.waitForTimeout(2_000)
  const added = (await memory(browser)) - before
  await page.close()
  return added
}

const sorted = (values: number[]) => values.toSorted((a, b) => a - b)
const quantile = (values: number[], q: number) =>
  sorted(values)[Math.min(values.length - 1, Math.floor(values.length * q))] as number
const ms = (value: number) => `${value.toFixed(value < 10 ? 2 : 0)} ms`
const spread = (values: number[]) => `${ms(quantile(values, 0.5))} (max ${ms(Math.max(...values))})`
const frames = (values: number[]) =>
  `${[0.5, 0.95, 0.99].map((q) => quantile(values, q).toFixed(1)).join(' / ')} ms, ${values.filter((time) => time > 25).length} of ${values.length} late`
const mb = (value: number) => `${value.toFixed(0)} MB`

const started = Date.now()
const rows: [string, string, string][] = []
const framed = await openAndSwitch('framed')
const direct = await openAndSwitch('direct')
rows.push(['Open the viewer', spread(framed.opening), spread(direct.opening)])
rows.push(['Show a 50,000-line diff', spread(framed.switching), spread(direct.switching)])
rows.push([
  'Frame time while scrolling it (p50 / p95 / p99)',
  frames(await scroll('framed')),
  frames(await scroll('direct')),
])
rows.push([
  'Read a small record',
  spread(await readFramed('receipt', 1_000)),
  spread(await readDirect('test-passed', 1_000)),
])
rows.push([
  'Memory added by 8 viewers, small diff',
  mb(await eightOpen('framed', 'receipt', small)),
  mb(await eightOpen('direct', 'receipt', small)),
])
rows.push([
  'Memory added by 8 viewers, 50,000-line diff',
  mb(await eightOpen('framed', 'currency', large)),
  mb(await eightOpen('direct', 'currency', large)),
])
const shared = await eightOpen('framed', 'receipt', small, 'shared')

console.log(`\nChromium ${browser.version()}, headless, ${cpus()[0]?.model}\n`)
console.log('| | Isolated frame | Mounted directly |\n| --- | --- | --- |')
for (const row of rows) console.log(`| ${row.join(' | ')} |`)
console.log(`\nIf the 8 frames shared one host and process: ${mb(shared)} (small diff)`)
console.log(`Took ${Math.round((Date.now() - started) / 1000)} s`)

await browser.close()
await server.close()
