/**
 * Whether the map of agents stays calm when 30 agents report at once, with two runs made from the
 * conversation: how long a click and a key take until they show, and how long the page stops for,
 * as a tree and over time. The reports of the 30 are written by this script and not by an engine.
 */
import { appendFileSync } from 'node:fs'
import { join } from 'node:path'
import { chromium, type Frame, type Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { Bench, write as writes } from './bench.ts'
import { click, openTalk, write } from './talking.ts'

const wait = { run: 'for i in $(seq 20000); do test -e "$HOME/../go" && break; sleep 0.02; done' }
const helper = (id: string, state: string) => ({
  send: [
    'opencode/session/child_update',
    {
      rootSessionId: 's1',
      childSessionId: id,
      parentSessionId: 's1',
      title: `Look through ${id}`,
      type: 'status',
      status: state,
    },
  ] as [string, object],
})
// Each run gets to its question.
const helpers = [helper('h1', 'running'), helper('h1', 'completed'), helper('h2', 'running')]
const bench = await Bench.create({
  talk: [[{ say: 'x' }, wait]],
  builder: [
    [{ busy: true }, ...helpers, writes('right'), helper('h2', 'completed'), { busy: false }],
  ],
})
const server = await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext({ viewport: { width: 1600, height: 900 } })).newPage()
await openTalk(page, bench)
await write(page, 'Move all callers')
const listed = async () => (await bench.flab('conversations')).conversations[0]
while (!(await listed())) await new Promise((resolve) => setTimeout(resolve, 50))
const id: string = (await listed()).ref.id
const record = join(bench.data, 'conversations', id, 'events.jsonl')

// Two runs of a work item that came from the conversation.
await click(page, 'Next step')
const make = page
  .getByRole('dialog', { name: 'Next step' })
  .getByRole('button', { name: 'Make the work item', exact: true })
while ((await make.getAttribute('aria-disabled')) === 'true') await page.waitForTimeout(100)
await make.click()
const works = async () => (await bench.flab('work')).work ?? []
while ((await works()).length === 0) await new Promise((resolve) => setTimeout(resolve, 50))
const [item] = await works()
const first = (await bench.flab('run', 'shop', '--work', item.ref.id)).ref.id
await bench.waitFor(first, 'waiting')
await bench.flab('run', 'shop', '--work', item.ref.id)

let events = 1_000_000
const child = (agent: number, more: object) =>
  `${JSON.stringify({
    id: ++events,
    at: new Date().toISOString(),
    type: 'engine.notified',
    method: 'opencode/session/child_update',
    params: {
      rootSessionId: 's1',
      childSessionId: `a${agent}`,
      // Six below the main one, with four below each of them.
      parentSessionId: agent < 6 ? 's1' : `a${agent % 6}`,
      title: `Agent ${agent}`,
      ...more,
    },
  })}\n`
const all = 30
const running = { type: 'status', status: 'running' }
appendFileSync(record, Array.from({ length: all }, (_, n) => child(n, running)).join(''))

await command(page, 'Open Agents')
const map = tool(page, 'Agents')
await map.getByRole('treeitem', { name: /^Agent 29/ }).waitFor()
const frame = (await (
  await page.locator('iframe[title="Agents"]').elementHandle()
)?.contentFrame()) as Frame

/** Every stop of more than 50 ms, and the longest time between two frames. */
const listen = (where: Page | Frame) =>
  where.evaluate(() => {
    const mine = { stops: [] as number[], gap: 0, frames: 0 }
    Object.assign(window, { mine })
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) mine.stops.push(entry.duration)
    }).observe({ type: 'longtask' })
    let last = performance.now()
    const tick = (now: number) => {
      mine.gap = Math.max(mine.gap, now - last)
      mine.frames++
      last = now
      requestAnimationFrame(tick)
    }
    requestAnimationFrame(tick)
  })
const heard = (where: Page | Frame) =>
  where.evaluate(() => {
    type Mine = { stops: number[]; gap: number; frames: number }
    const { stops, gap, frames } = (window as unknown as { mine: Mine }).mine
    return { stops: stops.length, longest: Math.max(0, ...stops), gap, frames }
  })

/** From the event to the frame that shows it, as the page sees it. */
const shows = (event: 'click' | 'keydown') =>
  frame.evaluate(
    (event) =>
      new Promise<number>((resolve) => {
        addEventListener(
          event,
          ({ timeStamp }) =>
            requestAnimationFrame(() => setTimeout(() => resolve(performance.now() - timeStamp))),
          { once: true, capture: true },
        )
      }),
    event,
  )

await map
  .getByRole('treeitem', { name: /, a run/ })
  .nth(1)
  .waitFor()
let calls = 0
for (const [look, speed] of [
  ['Tree', 30],
  ['Tree', 300],
  ['Time', 30],
  ['Time', 300],
] as const) {
  await map.getByRole('button', { name: look, exact: true }).click()
  await listen(page)
  await listen(frame)
  const clicks: number[] = []
  const keys: number[] = []
  const start = performance.now()
  let written = 0
  let over = false
  const report = (async () => {
    while (!over) {
      const due = Math.floor(((performance.now() - start) / 1_000) * speed)
      let batch = ''
      for (; written < due; written++) {
        const update = {
          sessionUpdate: 'tool_call',
          toolCallId: `t${++calls}`,
          title: `cargo test ${calls}`,
          kind: 'execute',
        }
        batch += child(written % all, { type: 'update', update })
      }
      if (batch) appendFileSync(record, batch)
      await new Promise((resolve) => setTimeout(resolve, 5))
    }
  })()
  for (let n = 0; n < 40; n++) {
    const row = map.getByRole('treeitem', { name: new RegExp(`^Agent ${(n * 7) % all}\\b`) })
    const clicked = shows('click')
    await row.click()
    clicks.push(await clicked)
    const pressed = shows('keydown')
    await row.press(n % 2 ? 'ArrowUp' : 'ArrowDown')
    keys.push(await pressed)
    await page.waitForTimeout(250)
  }
  over = true
  await report
  // Without this, a map that heard nothing would be calm too.
  await map.getByText(`cargo test ${calls}`).first().waitFor({ state: 'attached' })
  const rows = await map.getByRole('treeitem').count()
  console.log(
    `${look}, ${rows} lines: ${speed} reports a second from ${all} agents, ${written} in all`,
  )
  show('  a click shows', clicks)
  show('  a key shows', keys)
  for (const [name, where] of [
    ['page', page],
    ['tool', frame],
  ] as const) {
    const { stops, longest, gap, frames } = await heard(where)
    console.log(
      `  ${name}: ${stops} stops over 50 ms, longest ${longest} ms, ` +
        `longest gap between frames ${gap.toFixed(0)} ms, ${frames} frames`,
    )
  }
}

await browser.close()
bench.let('go')
await bench.close()
await server.stop()

function show(what: string, times: number[]) {
  const sorted = times.toSorted((a, b) => a - b)
  const at = (part: number) => (sorted[Math.floor((sorted.length - 1) * part)] ?? 0).toFixed(1)
  console.log(`${what}: ${at(0.5)} ms, p95 ${at(0.95)} ms, longest ${at(1)} ms`)
}
