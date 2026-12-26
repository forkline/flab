/** Measures the blocks that have to handle a lot, inside an isolated tool. */
import { readFile } from 'node:fs/promises'
import { cpus } from 'node:os'
import { chromium, type Page } from '@playwright/test'
import { preview } from 'vite'
import type {} from '../tests/blocks.spec.ts'
import { command } from '../tests/flab.ts'

declare global {
  interface Window {
    rows: (count: number, from?: number) => object[]
    /** Runs `step`, and gives the time until its result was on screen. */
    timed: (step: () => void) => Promise<number>
    /** The time between frames until `stop` is called. */
    watchFrames: () => { stop(): number[] }
  }
}

const rounds = 10
process.env.FLAB_TOOLS = `${import.meta.dirname}/../tests/tools`
const server = await preview({
  root: `${import.meta.dirname}/../shell`,
  // Its data is made up, so it needs no `flab serve`.
  mode: 'sample',
  preview: { port: 5196, strictPort: false },
})
const url = server.resolvedUrls?.local[0] as string
const browser = await chromium.launch({ channel: 'chromium' })

async function openTry() {
  const page = await browser.newPage({ viewport: { width: 1360, height: 820 } })
  await page.goto(`${url}#runs`)
  await command(page, 'Open Try')
  const element = await page.waitForSelector('iframe[title="Try"]:not(.starting)')
  const frame = await element.contentFrame()
  if (!frame) throw new Error('Try has no frame')
  await frame.waitForFunction(() => window.blocks)
  await frame.evaluate(() => {
    document.body.textContent = ''
    const states = ['succeeded', 'running', 'waiting', 'failed']
    window.rows = (count, from = 0) =>
      Array.from({ length: count }, (_, n) => ({
        id: n + from,
        title: `Fix receipt rounding ${(n * 7919) % count}`,
        state: states[n % 4],
        cost: n % 9 === 0 ? null : (n * 37) % 1_000,
        started: 1.79e12 - n * 60_000,
      }))
    window.timed = async (step) => {
      await new Promise(requestAnimationFrame)
      const start = performance.now()
      step()
      await new Promise(requestAnimationFrame)
      // A message sent in a frame arrives right after that frame was painted.
      const { port1, port2 } = new MessageChannel()
      await new Promise((resolve) => {
        port1.onmessage = resolve
        port2.postMessage(0)
      })
      return performance.now() - start
    }
    window.watchFrames = () => {
      const times: number[] = []
      let last = performance.now()
      let going = true
      requestAnimationFrame(function next(now) {
        times.push(now - last)
        last = now
        if (going) requestAnimationFrame(next)
      })
      return {
        stop() {
          going = false
          return times.slice(1)
        },
      }
    }
  })
  return { page, frame }
}

const sorted = (values: number[]) => values.toSorted((a, b) => a - b)
const quantile = (values: number[], q: number) =>
  sorted(values)[Math.min(values.length - 1, Math.floor(values.length * q))] as number
const ms = (value: number) => `${value.toFixed(0)} ms`
const spread = (values: number[]) => `${ms(quantile(values, 0.5))} (max ${ms(Math.max(...values))})`
const frames = (values: number[]) =>
  `${[0.5, 0.95, 0.99].map((q) => quantile(values, q).toFixed(1)).join(' / ')} ms, ${values.filter((time) => time > 25).length} of ${values.length} late, longest ${ms(Math.max(...values))}`

/** Memory of the whole browser in MB, with shared pages counted once. */
async function memory() {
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

/** Turns the mouse wheel for three seconds. */
async function scroll({ page, frame }: Awaited<ReturnType<typeof openTry>>, by: number) {
  const box = await page.locator('iframe[title="Try"]').boundingBox()
  await page.mouse.move((box?.x ?? 0) + 200, (box?.y ?? 0) + 300)
  const recording = frame.evaluate(async () => {
    const scroller = document.querySelector('.flab-scroller') as HTMLElement
    const start = scroller.scrollTop
    const watch = window.watchFrames()
    await new Promise((resolve) => setTimeout(resolve, 3_000))
    return { times: watch.stop(), moved: scroller.scrollTop - start }
  })
  await turnWheel(page, by)
  const { times, moved } = await recording
  if (moved < 20_000) throw new Error(`It only scrolled ${moved} pixels`)
  return times
}

async function turnWheel(page: Page, by: number) {
  const end = Date.now() + 2_900
  while (Date.now() < end) {
    await page.mouse.wheel(0, by)
    await page.waitForTimeout(8)
  }
}

const results: [string, string][] = []

{
  const tool = await openTry()
  const { frame, page } = tool
  const show = await frame.evaluate(async (rounds) => {
    const { table } = window.blocks
    const rows = window.rows(10_000)
    const more = [...window.rows(100, 10_000), ...rows]
    const opening = []
    const sorting = []
    const updating = []
    for (let n = 0; n < rounds; n++) {
      window.block?.remove()
      opening.push(
        await window.timed(() => {
          window.block = table(document.body, {
            label: 'Runs',
            columns: [
              'title',
              { field: 'state', state: true },
              { field: 'cost', format: 'money', currency: 'USD' },
              { field: 'started', format: 'time' },
            ],
            onSelect() {},
          })
          window.block.show(rows)
        }),
      )
      const title = document.querySelector<HTMLElement>('.flab-head button')
      sorting.push(await window.timed(() => title?.click()))
      updating.push(await window.timed(() => window.block.show(n % 2 ? rows : more)))
    }
    return { opening, sorting, updating, elements: document.querySelectorAll('.flab-row').length }
  }, rounds)
  results.push(['Table, 10,000 rows: show', spread(show.opening)])
  results.push(['Sort by a text', spread(show.sorting)])
  results.push(['Update while sorted', spread(show.updating)])
  results.push(['Rows in the page', String(show.elements)])
  results.push(['Frame time while scrolling (p50 / p95 / p99)', frames(await scroll(tool, 600))])
  await page.close()
}

for (const [name, pieces, size] of [
  ['1,000 pieces of 1,000 lines', 1_000, 1_000],
  ['20,000 pieces of 50 lines', 20_000, 50],
] as const) {
  const tool = await openTry()
  const { frame, page } = tool
  await page.waitForTimeout(500)
  const before = await memory()
  const arrived = await frame.evaluate(
    async ([pieces, size]) => {
      window.block = window.blocks.log(document.body, { label: 'Output' })
      const watch = window.watchFrames()
      const { port1, port2 } = new MessageChannel()
      let line = 0
      let working = 0
      let longest = 0
      const start = performance.now()
      await new Promise<void>((resolve) => {
        port1.onmessage = () => {
          let text = ''
          for (let n = 0; n < size; n++) {
            text += `\x1b[32m${line++}\x1b[0m receipt::rounds_half_to_even::case ... ok, 0.${line % 1_000} s\n`
          }
          const begin = performance.now()
          window.block.add(text)
          const took = performance.now() - begin
          working += took
          longest = Math.max(longest, took)
          if (line < pieces * size) port2.postMessage(0)
          else resolve()
        }
        port2.postMessage(0)
      })
      const total = performance.now() - start
      return { total, working, longest, times: watch.stop() }
    },
    [pieces, size] as const,
  )
  await frame.getByText('999999 receipt').waitFor()
  results.push([`Log, 1,000,000 lines in ${name}: all of them`, ms(arrived.total)])
  results.push([
    'Of that in the log, and the longest piece',
    `${ms(arrived.working)}, ${ms(arrived.longest)}`,
  ])
  results.push(['Frame time while they arrive (p50 / p95 / p99)', frames(arrived.times)])
  results.push(['Rows in the page', String(await frame.locator('.flab-line').count())])
  await frame.evaluate(() => document.querySelector('.flab-scroller')?.scrollTo(0, 1_000_000))
  results.push(['Frame time while scrolling (p50 / p95 / p99)', frames(await scroll(tool, 600))])
  await page.waitForTimeout(1_000)
  results.push(['Memory it added', `${((await memory()) - before).toFixed(0)} MB`])
  await page.close()
}

for (const count of [500, 5_000]) {
  const { frame, page } = await openTry()
  await page.setViewportSize({ width: 2_400, height: 820 })
  const board = await frame.evaluate(
    async ([count, rounds]) => {
      const states = ['succeeded', 'running', 'waiting', 'failed', 'queued']
      const rows = (moved: number) =>
        window.rows(count).map((row, n) => ({ ...row, state: states[(n + +(n < moved)) % 5] }))
      const times = { open: [], move: [], same: [], key: [] } as Record<string, number[]>
      for (let n = 0; n < rounds; n++) {
        window.block?.remove()
        const [first, moved, again] = [rows(0), rows(20), rows(20)]
        const show = () => {
          window.block = window.blocks.board(document.body, { label: 'Runs', onSelect() {} })
          window.block.show(first)
        }
        times.open?.push(await window.timed(show))
        times.move?.push(await window.timed(() => window.block.show(moved)))
        times.same?.push(await window.timed(() => window.block.show(again)))
        document.querySelector<HTMLElement>('.flab-item')?.focus()
        const down = new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true })
        const press = () => void document.activeElement?.dispatchEvent(down)
        times.key?.push(await window.timed(press))
      }
      return { times, cards: document.querySelectorAll('.flab-board li').length }
    },
    [count, rounds] as const,
  )
  const { open = [], move = [], same = [], key = [] } = board.times
  results.push([`Board, ${count} cards: show`, spread(open)])
  results.push(['20 cards move to another column', spread(move)])
  results.push(['New data without a change', spread(same)])
  results.push(['An arrow key', spread(key)])
  results.push(['Cards in the page', String(board.cards)])
  await page.close()
}

console.log(`\nChromium ${browser.version()}, headless, ${cpus()[0]?.model}\n`)
console.log('| | |\n| --- | --- |')
for (const row of results) console.log(`| ${row.join(' | ')} |`)

await browser.close()
await server.close()
