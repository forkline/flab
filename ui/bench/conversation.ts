/**
 * Is the conversation tool that comes with Flab smooth with a long conversation? With the real core,
 * the built page and tool, and an engine that follows a script. See experiment 77, and experiment 24
 * for what "smooth" means. One run is for one length:
 *
 *     node conversation.ts 1000           opening, scrolling, an answer, keys, memory
 *     node conversation.ts 1000 --slow    the same with a CPU that is 4 times slower
 *     node conversation.ts 1000 --say      how long it takes to say something in it
 *     node conversation.ts 1000 --hour     memory after an hour's worth of news (--hour=10: minutes)
 *     node conversation.ts 1000 --limits   what is lost for searching, selecting and screen readers
 *     node conversation.ts 500 --turns=5   only late frames with the slow CPU, 5 times, beside a
 *                                          page of plain text that is scrolled the same way
 *     node conversation.ts 1000 --code=2000   200 turns, and a block of code of 2,000 lines at the
 *                                          end: opening it, its colours, and scrolling both
 *                                          (with --slow too)
 *
 * It needs the built page, `pnpm build` in `ui/`, and `flab` with its examples. For a release build,
 * which the package script makes, it uses `target/release`.
 */
import { appendFileSync, existsSync, mkdirSync, readFileSync, statSync, symlinkSync } from 'node:fs'
import { readFile } from 'node:fs/promises'
import { cpus, loadavg } from 'node:os'
import { join } from 'node:path'
import { type CDPSession, chromium, type Frame, type Page } from '@playwright/test'
import type { Bench as BenchType } from '../tests/core/bench.ts'
import { command } from '../tests/flab.ts'
import { chunk, conversation, notified, pieces, stamp, stamps, toolCall } from './messages.ts'

const root = join(import.meta.dirname, '../..')
const release = join(root, 'target/release')
if (!process.env.FLAB_TARGET && existsSync(join(release, 'flab'))) {
  const folder = join(root, 'target/measure')
  mkdirSync(folder, { recursive: true })
  if (!existsSync(join(folder, 'debug'))) symlinkSync('../release', join(folder, 'debug'))
  process.env.FLAB_TARGET = folder
}
const { Bench } = await import('../tests/core/bench.ts')
const { askCore } = await import('../tests/core/following.ts')
const { choose } = await import('../tests/core/talking.ts')
const { add } = await import('../tests/core/work.ts')

declare global {
  interface Window {
    measured: {
      /** When the pointer went down, the first message was there, and all of them. */
      down: number
      first: number
      all: number
      /** From when a piece was sent until it was painted. */
      pieces: Map<number, number>
      /** From a key to its letter. */
      typed: number[]
      /** When the tool's frame was made. */
      framed: number
    }
  }
}

const words = process.argv.slice(2)
const count = Number(words.find((word) => /^\d+$/.test(word)) ?? 100)
const flag = (name: string) => words.find((word) => word.split('=')[0] === `--${name}`)
const numberOf = (name: string, otherwise: number) => Number(flag(name)?.split('=')[1] ?? otherwise)
const slower = flag('slow') || flag('turns') ? 4 : 1

const opens = 3
const scrollTime = 2_000
/** Pixels in a millisecond: about fifteen screens a second, as when somebody looks for something. */
const wheelSpeed = 12
const keys = 24
/** Pieces a second of a fast model. */
const fast = 250

// The conversation

const bench: BenchType = await Bench.create()
bench.write('control', '0')
bench.changeSettings({
  engines: {
    opencode: [process.execPath, join(import.meta.dirname, 'engine.ts'), bench.path('control')],
  },
})
for (let n = 1; n <= 20; n++) await add(bench, `Work item ${n}`)
const title = `Measure ${count}`
const id = await bench.talk(title)
await until(async () => (await bench.flab('show', id)).runner === false)
const folder = join(bench.data, 'conversations', id)
const record = join(folder, 'events.jsonl')
const { by } = JSON.parse(readFileSync(join(folder, 'said.jsonl'), 'utf8').split('\n')[0] as string)
const made = conversation(count, by, numberOf('code', 0))
const lines = (all: object[]) => all.map((one) => `${JSON.stringify(one)}\n`).join('')
appendFileSync(join(folder, 'said.jsonl'), lines(made.said))
appendFileSync(record, lines(made.events))
const server = await bench.serve(undefined, [])
const path = `conversations/${id}/entries?limit=50`
const start = performance.now()
const { entries } = await askCore(bench, server.url, path)
console.log(
  `${count} messages, ${megabytes(statSync(record).size)} of record. The first page, with the index: ${ms(performance.now() - start)}. Last entry ${entries.at(-1).n}.`,
)

// The page

const browser = await chromium.launch({ channel: 'chromium' })
console.log(`Chromium ${browser.version()}, headless, ${cpus()[0]?.model}, load ${load()}`)

interface Flab {
  page: Page
  frame: () => Promise<Frame>
  slowed: () => Promise<void>
}

async function open(slower: number): Promise<Flab> {
  const context = await browser.newContext({ viewport: { width: 1360, height: 820 } })
  const page = await context.newPage()
  page.on('pageerror', (error) => console.log(`The page: ${error.message}`))
  await page.addInitScript(watch, stamps.source)
  let pending = Promise.resolve()
  const slow = async (of: Page | Frame) => {
    if (slower === 1) return
    // A frame is a process of its own, so it needs the setting too.
    const session = await context.newCDPSession(of).catch(() => undefined)
    // The page can be gone by now, between two rounds.
    await session?.send('Emulation.setCPUThrottlingRate', { rate: slower }).catch(() => {})
  }
  page.on('framenavigated', (frame) => {
    if (frame !== page.mainFrame()) pending = slow(frame)
  })
  await bench.open(page)
  await command(page, 'New conversation')
  await slow(page)
  const frame = async () => {
    const element = await page.locator('iframe[title="Conversation"]').elementHandle()
    return (await element?.contentFrame()) as Frame
  }
  return { page, frame, slowed: () => pending }
}

/** Runs in every frame before anything else. */
function watch(pattern: string) {
  const now = () => performance.timeOrigin + performance.now()
  const painted = (then: (at: number) => void) => {
    const { port1, port2 } = new MessageChannel()
    port1.onmessage = () => then(now())
    port2.postMessage(0)
  }
  window.measured = { down: 0, first: 0, all: 0, pieces: new Map(), typed: [], framed: 0 }
  const { measured } = window
  addEventListener(
    'pointerdown',
    () => Object.assign(measured, { down: now(), first: 0, all: 0 }),
    true,
  )
  if (window === window.top) {
    addEventListener(
      'keydown',
      () => {
        const down = now()
        requestAnimationFrame(() => painted((at) => measured.typed.push(at - down)))
      },
      true,
    )
    new MutationObserver((_, observer) => {
      if (!document.querySelector('iframe[title="Conversation"]')) return
      measured.framed = now()
      observer.disconnect()
    }).observe(document, { childList: true, subtree: true })
    return
  }
  let waits = false
  new MutationObserver(() => {
    if (waits) return
    waits = true
    painted((at) => {
      waits = false
      const main = document.querySelector('main')
      if (!main?.querySelector('article')) return
      measured.first ||= at
      if (main.getAttribute('aria-busy') === 'false') measured.all ||= at
      // Only what arrives is at the end, which can be in two of the boxes.
      const boxes = main.lastElementChild
      const end = [boxes?.lastElementChild?.previousElementSibling, boxes?.lastElementChild]
      const last = end.flatMap((box) => [...(box?.children ?? [])]).slice(-6)
      for (const entry of last) {
        if (!entry.classList.contains('answer')) continue
        for (const [, sent] of entry.textContent?.matchAll(new RegExp(pattern, 'g')) ?? []) {
          if (!measured.pieces.has(Number(sent))) {
            measured.pieces.set(Number(sent), at - Number(sent))
          }
        }
      }
    })
  }).observe(document, { childList: true, characterData: true, attributes: true, subtree: true })
}

/** Waits until all messages are there. */
const whole = (frame: Frame) =>
  frame.waitForFunction(() => window.measured.all > 0, undefined, { timeout: 120_000 })

/** Opens it as a person does, from the list. Gives when that was pressed. */
async function pressing(flab: Flab) {
  await (await flab.frame())?.evaluate(() => Object.assign(window.measured, { first: 0, all: 0 }))
  await choose(flab.page, title)
  // The list isn't in the frame of the messages.
  const downs = flab.page.frames().map((frame) => frame.evaluate(() => window.measured.down))
  return Math.max(...(await Promise.all(downs)))
}

/** The time to the last message, and to all. */
async function choosing(flab: Flab) {
  const down = await pressing(flab)
  const frame = await flab.frame()
  await whole(frame)
  const { first, all } = await frame.evaluate(() => window.measured)
  return [first - down, all - down] as const
}

/** Loads the page again with the conversation in it, and counts from when the tool's frame is made. */
async function reloading(flab: Flab) {
  await flab.page.reload()
  await flab.page.locator('iframe[title="Conversation"]').waitFor()
  await flab.slowed()
  const frame = await flab.frame()
  await whole(frame)
  const { framed } = await flab.page.evaluate(() => window.measured)
  const { first, all } = await frame.evaluate(() => window.measured)
  return [first - framed, all - framed] as const
}

const control = (value: string | number) => bench.write('control', String(value))
/** The turn of the answer stays until the measurement ends. */
async function begin(flab: Flab) {
  await bench.flab('talk', id, 'stream-now', '--no-wait')
  await control(fast)
  await (await flab.frame())
    .waitForFunction(() => window.measured.pieces.size > 0, undefined, { timeout: 30_000 })
    .catch(async (error: Error) => {
      console.log(await bench.flab('show', id))
      throw error
    })
  control(0)
}

/** The pieces that arrived since the last look. */
const arrived = async (flab: Flab) =>
  (await flab.frame()).evaluate(() => {
    const took = [...window.measured.pieces.values()]
    for (const key of window.measured.pieces.keys()) window.measured.pieces.set(key, Number.NaN)
    return took.filter((time) => !Number.isNaN(time))
  })

/** Turns the mouse wheel upwards, from the end or from another part of the way, and watches each frame. */
async function scroll(flab: Flab, speed: number, from = 1) {
  const { page } = flab
  const frame = await flab.frame()
  const height = await frame.evaluate((from) => {
    const scroller = document.querySelector('main') as HTMLElement
    scroller.scrollTop = scroller.scrollHeight * from
    return scroller.scrollTop
  }, from)
  // A short one is soon at its top.
  const time = Math.min(scrollTime, Math.round(height / wheelSpeed))
  control(speed)
  await page.waitForTimeout(300)
  await arrived(flab)
  const box = await page.locator('iframe[title="Conversation"]').boundingBox()
  if (!box) throw new Error('There is no tool')
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 3)
  const recording = frame.evaluate(async (time) => {
    const scroller = document.querySelector('main') as HTMLElement
    const times: number[] = []
    const before = scroller.scrollTop
    let last = await new Promise<number>(requestAnimationFrame)
    const end = last + time
    while (last < end) {
      const now = await new Promise<number>(requestAnimationFrame)
      times.push(now - last)
      last = now
    }
    return { times, moved: before - scroller.scrollTop }
  }, time)
  let done = false
  void recording.finally(() => {
    done = true
  })
  // The same way every time: a step waits until the page took it, which can take longer.
  const began = performance.now()
  let turned = 0
  while (!done) {
    const due = Math.round((performance.now() - began) * wheelSpeed)
    await page.mouse.wheel(0, turned - due)
    turned = due
    await page.waitForTimeout(8)
  }
  const { times, moved } = await recording
  const took = await arrived(flab)
  control(0)
  // What was laid out changes the height, so this is only about how far it went.
  if (Math.abs(moved) < height / 4 && moved < 5_000) console.log(`Only moved ${moved} pixels`)
  return { times, took }
}

/** Writes in Flab's field while the end of the answer is on the screen. */
async function type(flab: Flab, speed: number) {
  const { page } = flab
  await (await flab.frame()).evaluate(() => {
    const scroller = document.querySelector('main') as HTMLElement
    scroller.scrollTop = scroller.scrollHeight
  })
  const field = page.getByRole('textbox', { name: /^(First m|M)essage$/ })
  await field.click()
  await page.waitForTimeout(500)
  control(speed)
  await page.waitForTimeout(200)
  await arrived(flab)
  await page.evaluate(() => {
    window.measured.typed = []
  })
  for (let n = 0; n < keys; n++) {
    await page.keyboard.press('abcdefgh'[n % 8] as string)
    await page.waitForTimeout(40)
  }
  await page.waitForTimeout(200)
  const took = await arrived(flab)
  control(0)
  const typed = await page.evaluate(() => window.measured.typed)
  await field.fill('')
  return { typed, took }
}

/** Memory of the whole browser in MB, with shared pages counted once, and of the tool's scripts. */
async function memory(flab: Flab) {
  const heaps: number[] = []
  for (const part of [flab.page, await flab.frame()]) {
    const session: CDPSession = await flab.page.context().newCDPSession(part)
    await session.send('HeapProfiler.collectGarbage')
    heaps.push((await session.send('Runtime.getHeapUsage')).usedSize)
    await session.detach()
  }
  const session = await browser.newBrowserCDPSession()
  const { processInfo } = await session.send('SystemInfo.getProcessInfo')
  await session.detach()
  let total = 0
  for (const { id } of processInfo) {
    const rollup = await readFile(`/proc/${id}/smaps_rollup`, 'utf8').catch(() => '')
    total += Number(/^Pss:\s+(\d+)/m.exec(rollup)?.[1] ?? 0)
  }
  return { browser: total / 1024, page: heaps[0] ?? 0, tool: heaps[1] ?? 0 }
}
const memoryWords = ({ browser, page, tool }: Awaited<ReturnType<typeof memory>>, before: number) =>
  `browser ${(browser - before).toFixed(0)} MB more, heaps: page ${megabytes(page)}, tool ${megabytes(tool)}`

async function scrolling(flab: Flab) {
  for (const [name, speed, from] of [
    ['no answer', 0, 1],
    ['an answer', fast, 1],
    ['ten times as fast', fast * 10, 1],
    ['from the middle, an answer', fast, 0.6],
  ] as const) {
    const { times, took } = await scroll(flab, speed, from)
    console.log(`Frames while scrolling, ${name}: ${frames(times)}, load ${load()}`)
    if (speed) console.log(`  Piece to screen meanwhile: ${often(took)}`)
  }
}

async function writing(flab: Flab) {
  for (const [name, speed] of [
    ['no answer', 0],
    ['an answer', fast],
    ['ten times as fast', fast * 10],
  ] as const) {
    const { typed, took } = await type(flab, speed)
    console.log(`Key to letter, ${name}: ${often(typed)}, load ${load()}`)
    if (speed) console.log(`  Piece to screen at the end: ${often(took)}`)
  }
}

async function speeds() {
  const flab = await open(slower)
  // The list has to be there before the memory counts as before.
  await flab.page.waitForTimeout(1_000)
  const before = await memory(flab)
  const chosen: (readonly [number, number])[] = [await choosing(flab)]
  await flab.page.waitForTimeout(1_000)
  console.log(`Memory it adds: ${memoryWords(await memory(flab), before.browser)}`)
  for (let n = 1; n < opens; n++) {
    await command(flab.page, 'New conversation')
    chosen.push(await choosing(flab))
  }
  const reloaded: (readonly [number, number])[] = []
  for (let n = 0; n < opens; n++) reloaded.push(await reloading(flab))
  for (const [name, all] of [
    ['From a press in the list', chosen],
    ['From when the tool’s frame is made', reloaded],
  ] as const) {
    console.log(
      `${name}, to the last message: ${middle(all.map(([first]) => first))}, to all: ${middle(all.map(([, all]) => all))}, load ${load()}`,
    )
  }
  await begin(flab)
  await scrolling(flab)
  await writing(flab)
  control('end')
}

/** A long block of code in the last answer: when it is there, has all its colours, and how it scrolls. */
async function code() {
  const flab = await open(slower)
  const shown: number[] = []
  const all: number[] = []
  const coloured: number[] = []
  for (let n = 0; n < opens; n++) {
    await command(flab.page, 'New conversation')
    const down = await pressing(flab)
    const frame = await flab.frame()
    const end = await frame.waitForFunction(() => {
      const last = [...document.querySelectorAll('pre.code')].at(-1)?.querySelectorAll('.lines')
      // The last part is done when a word in it has its colour.
      return last && last.length > 10 && last[last.length - 1]?.firstElementChild
        ? performance.timeOrigin + performance.now()
        : undefined
    })
    await whole(frame)
    const { first, all: there } = await frame.evaluate(() => window.measured)
    shown.push(first - down)
    all.push(there - down)
    coloured.push(Number(await end.jsonValue()) - down)
  }
  console.log(
    `From a press in the list, to the last message: ${middle(shown)}, to all: ${middle(all)}, to all colours: ${middle(coloured)}, load ${load()}`,
  )
  const frame = await flab.frame()
  const box = await flab.page.locator('iframe[title="Conversation"]').boundingBox()
  if (!box) throw new Error('There is no tool')
  for (const name of ['the conversation', 'the code'] as const) {
    const times: number[] = []
    for (let n = 0; n < 5; n++) {
      const at = await frame.evaluate((isCode) => {
        const main = document.querySelector('main') as HTMLElement
        const code = [...document.querySelectorAll('pre.code')].at(-1) as HTMLElement
        main.scrollTop = main.scrollHeight
        code.scrollTop = code.scrollHeight
        const { left, top, height } = code.getBoundingClientRect()
        return isCode ? { x: left + 40, y: top + height / 2 } : { x: 4, y: 200 }
      }, name === 'the code')
      await flab.page.waitForTimeout(300)
      await flab.page.mouse.move(box.x + at.x, box.y + at.y)
      times.push(...(await wheel(flab, name === 'the code')))
    }
    console.log(`Frames while scrolling ${name}: ${frames(times)}, load ${load()}`)
  }
}

/** Turns the wheel upwards where the pointer is, for a second, and gives the time of each frame. */
async function wheel(flab: Flab, isCode: boolean) {
  const frame = await flab.frame()
  const recording = frame.evaluate(async (isCode) => {
    const all = document.querySelectorAll(isCode ? 'pre.code' : 'main')
    const scroller = all[all.length - 1] as HTMLElement
    const before = scroller.scrollTop
    const times: number[] = []
    let last = await new Promise<number>(requestAnimationFrame)
    const end = last + 1_000
    while (last < end) {
      const now = await new Promise<number>(requestAnimationFrame)
      times.push(now - last)
      last = now
    }
    return { times, moved: before - scroller.scrollTop }
  }, isCode)
  let done = false
  void recording.finally(() => {
    done = true
  })
  const began = performance.now()
  let turned = 0
  while (!done) {
    const due = Math.round((performance.now() - began) * wheelSpeed)
    await flab.page.mouse.wheel(0, turned - due)
    turned = due
    await flab.page.waitForTimeout(8)
  }
  const { times, moved } = await recording
  // What was laid out changes the height, so this is only about how far it went.
  if (Math.abs(moved) < 3_000) console.log(`Only moved ${moved} pixels`)
  return times
}

/** How long it takes until what somebody says is kept, and until it is among the messages. */
async function saying() {
  const flab = await open(1)
  await choosing(flab)
  const sent: number[] = []
  const shown: number[] = []
  const typed: number[] = []
  for (let n = 0; n < 5; n++) {
    await until(async () => (await bench.flab('show', id)).runner === false)
    const field = flab.page.getByRole('textbox', { name: /^(First m|M)essage$/ })
    await field.fill(`Again ${n}`)
    const answered = flab.page.waitForResponse((response) => response.request().method() === 'POST')
    const there = (await flab.frame())
      .getByRole('article', { name: /^You, / })
      .filter({ hasText: new RegExp(`^Again ${n}$`) })
    const send = flab.page.getByRole('button', { name: 'Send', exact: true })
    // It can't be pressed for a moment after the words came, which isn't what is measured here.
    await flab.page.locator('button:not([aria-disabled="true"])', { hasText: /^Send$/ }).waitFor()
    const began = performance.now()
    await send.click()
    await answered
    sent.push(performance.now() - began)
    await there.waitFor({ timeout: 60_000 })
    shown.push(performance.now() - began)
  }
  for (let n = 0; n < 5; n++) {
    await until(async () => (await bench.flab('show', id)).runner === false)
    const began = performance.now()
    await bench.flab('talk', id, `Once more ${n}`, '--no-wait')
    typed.push(performance.now() - began)
  }
  console.log(`In the page, until Flab has it: ${middle(sent)}`)
  console.log(`  until it is among the messages, with an engine to start: ${middle(shown)}`)
  console.log(`With \`flab talk\`: ${middle(typed)}, load ${load()}`)
}

/** An hour of an answer at the speed of a fast model, written into the record as a runner does. */
async function hour() {
  const minutes = numberOf('hour', 60)
  const flab = await open(1)
  await flab.page.waitForTimeout(1_000)
  const before = await memory(flab)
  await choosing(flab)
  await begin(flab)
  await flab.page.waitForTimeout(1_000)
  console.log(`Opened: ${memoryWords(await memory(flab), before.browser)}`)
  const source = pieces()
  let event = 50_000_000
  const line = (more: object) =>
    `${JSON.stringify({ id: ++event, at: new Date().toISOString(), ...more })}\n`
  const output = 'a line of the output\n'.repeat(100)
  /** Pieces in one write, with a tool call after them. */
  const each = 2_000
  const rounds = Math.ceil((minutes * 60 * fast) / each)
  const began = performance.now()
  for (let round = 1; round <= rounds; round++) {
    let batch = ''
    let message = ''
    for (let n = 0; n < each; n++) {
      const next = source.next().value as { text: string; message: string }
      message = `h${next.message}`
      batch += line(notified(chunk(next.text, message)))
    }
    const at = Date.now()
    // A message of its own, so that no Markdown around it takes it in.
    batch += line(notified(chunk(stamp(at), `mark${round}`)))
    batch += toolCall(`h${round}`, `cargo test ${round}`, output).map(line).join('')
    appendFileSync(record, batch)
    // As fast as the tool can follow, but never far ahead.
    await (await flab.frame()).waitForFunction((at) => window.measured.pieces.has(at), at, {
      timeout: 120_000,
    })
    if (round === Math.ceil(rounds / 10) || round === Math.ceil(rounds / 2) || round === rounds) {
      await flab.page.waitForTimeout(1_000)
      const now = await memory(flab)
      console.log(
        `After ${((round * each) / fast / 60).toFixed(1)} minutes of news: ${memoryWords(now, before.browser)}, record ${megabytes(statSync(record).size)}, load ${load()}`,
      )
    }
  }
  console.log(`Written in ${((performance.now() - began) / 1_000).toFixed(0)} s`)
  await scrolling(flab)
  await writing(flab)
  control('end')
}

/** The same scrolling of a page of plain text, to tell what the computer does from what Flab does. */
async function empty(slower: number) {
  const context = await browser.newContext({ viewport: { width: 1360, height: 820 } })
  const page = await context.newPage()
  await page.setContent('<p>A line of text.</p>'.repeat(2_000))
  const session = await context.newCDPSession(page)
  await session.send('Emulation.setCPUThrottlingRate', { rate: slower })
  await page.mouse.move(600, 300)
  const recording = page.evaluate(async (time) => {
    const times: number[] = []
    let last = await new Promise<number>(requestAnimationFrame)
    const end = last + time
    while (last < end) {
      const now = await new Promise<number>(requestAnimationFrame)
      times.push(now - last)
      last = now
    }
    return times
  }, scrollTime)
  let done = false
  void recording.finally(() => {
    done = true
  })
  while (!done) {
    await page.mouse.wheel(0, 100)
    await page.waitForTimeout(8)
  }
  const times = await recording
  await context.close()
  return times
}

/** Only late frames, because other work on the computer changes them more than anything else. */
async function turns() {
  const kinds = [
    ['Scrolling, no answer', 0, 1],
    ['An answer', fast, 1],
    ['Ten times as fast', fast * 10, 1],
    ['From the middle, an answer', fast, 0.6],
  ] as const
  const all = kinds.map((): number[][] => [])
  const nothing: number[][] = []
  let flab: Flab | undefined
  for (let round = 0; round < numberOf('turns', 5); round++) {
    await flab?.page.context().close()
    flab = await open(4)
    await choosing(flab)
    if (round === 0) await begin(flab)
    else await control(0)
    for (const [kind, [, speed, from]] of kinds.entries()) {
      all[kind]?.push((await scroll(flab, speed, from)).times)
    }
    nothing.push(await empty(4))
    console.log(`Round ${round + 1}, load ${load()}`)
  }
  for (const [kind, rounds] of [...all, nothing].entries()) {
    const shares = rounds.map(late).toSorted((a, b) => a - b)
    console.log(
      `${kinds[kind]?.[0] ?? 'A page of plain text'}: ${late(rounds.flat()).toFixed(1)}% late of all, middle round ${shares[Math.floor(shares.length / 2)]?.toFixed(1)}%, worst ${shares.at(-1)?.toFixed(1)}%, p99 ${ms(quantile(rounds.flat(), 0.99))}`,
    )
  }
  control('end')
}

/** What a person can still do with messages that the browser skips. */
async function limits() {
  const flab = await open(1)
  await choosing(flab)
  const frame = await flab.frame()
  const session = await flab.page.context().newCDPSession(frame)
  const texts = async () => {
    const { nodes } = await session.send('Accessibility.getFullAXTree')
    return new Set(
      nodes.flatMap(({ name, ignored }) =>
        ignored ? [] : (/^Message \d+\./.exec(String(name?.value)) ?? []),
      ),
    ).size
  }
  const marked = () =>
    frame.evaluate(
      () =>
        [...document.querySelectorAll('main article')].filter((article) =>
          /^Message \d+\./.test(article.textContent ?? ''),
        ).length,
    )
  console.log(`Text for a screen reader: ${await texts()} of ${await marked()} messages`)
  // It is the first that the keyboard reaches, and under the head for a pointer.
  await frame.getByRole('button', { name: 'Keep the text of all messages' }).press('Enter')
  await flab.page.waitForTimeout(2_000)
  console.log(`  with “Keep the text of all messages”: ${await texts()}`)
  console.log(
    await frame.evaluate(async () => {
      const find = (words: string) => {
        getSelection()?.removeAllRanges()
        return (window as unknown as { find(words: string): boolean }).find(words)
      }
      const articles = [...document.querySelectorAll('main article')]
      const first = articles.find((one) => one.textContent?.startsWith('Message 0.'))
      const folded = document.querySelectorAll('details:not([open]) > pre:not([hidden])')[3]
      const inFold = folded?.textContent?.split('\n').at(-1) ?? ''
      const range = document.createRange()
      range.setStartBefore(articles[10] as Node)
      range.setEndAfter(articles.at(-20) as Node)
      const found = {
        'finds the first message': find((first?.textContent ?? '').slice(0, 40)),
        'finds text in a folded tool call': find(inFold),
      }
      const selection = getSelection()
      selection?.removeAllRanges()
      selection?.addRange(range)
      const selected = selection?.toString().match(/Message \d+\./g)?.length ?? 0
      const wanted = articles
        .slice(10, -19)
        .filter((one) => /^Message \d+\./.test(one.textContent ?? '')).length
      return { ...found, 'messages in a selection': `${selected} of ${wanted}` }
    }),
  )
}

const began = Date.now()
try {
  if (flag('code')) await code()
  else if (flag('say')) await saying()
  else if (flag('hour')) await hour()
  else if (flag('turns')) await turns()
  else if (flag('limits')) await limits()
  else await speeds()
  console.log(`Took ${Math.round((Date.now() - began) / 1_000)} s, load ${load()}`)
} finally {
  control('end')
  await browser.close()
  await bench.close()
}

function load() {
  return loadavg()[0]?.toFixed(1)
}

async function until(done: () => Promise<boolean>) {
  const end = Date.now() + 60_000
  while (!(await done())) {
    if (Date.now() > end) throw new Error('It takes too long')
    await new Promise((resolve) => setTimeout(resolve, 100))
  }
}

function quantile(values: number[], q: number) {
  return values.toSorted((a, b) => a - b)[
    Math.min(values.length - 1, Math.floor(values.length * q))
  ] as number
}
function ms(value: number) {
  return `${value.toFixed(0)} ms`
}
function middle(values: number[]) {
  return `${ms(quantile(values, 0.5))} (${ms(Math.min(...values))} to ${ms(Math.max(...values))})`
}
function often(values: number[]) {
  if (values.length === 0) return 'none'
  return `p50 ${ms(quantile(values, 0.5))}, p99 ${ms(quantile(values, 0.99))} (${values.length})`
}
function late(values: number[]) {
  return (100 * values.filter((time) => time > 25).length) / values.length
}
function frames(values: number[]) {
  return `p50 ${quantile(values, 0.5).toFixed(1)}, p99 ${quantile(values, 0.99).toFixed(1)}, longest ${ms(Math.max(...values))}, ${values.filter((time) => time > 25).length} of ${values.length} late (${late(values).toFixed(1)}%)`
}
function megabytes(bytes: number) {
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}
