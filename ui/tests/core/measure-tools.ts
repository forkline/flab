/**
 * How long it takes from saving a file of a tool until the page shows it, and what it costs to look
 * at the files all the time. For a `flab` that is built for release, point FLAB_TARGET at a folder
 * with `debug/flab` and `debug/examples/fake-engine`.
 */
import { readFileSync } from 'node:fs'
import { chromium } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { Bench } from './bench.ts'

const count = 40
const bench = await Bench.create()
const code = (word: string, block = '') =>
  `import { connect${block && `, ${block}`} } from '@forkline/flab-tool'\nawait connect()\n` +
  `${block && `console.log(typeof ${block})\n`}document.title = '${word}'\ndocument.body.append('${word}')\n`
const write = (name: string, word: string, block = '') => {
  bench.write(`flab/tools/${name}/extension.yaml`, `kind: tool\ntitle: ${name}\n`)
  bench.write(`flab/tools/${name}/main.ts`, code(word, block))
}
write('Small', 'word0')
write('Large', 'word0', 'diff')
const server = await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext()).newPage()
await page.goto(await bench.link())

for (const [name, block] of [
  ['Small', ''],
  ['Large', 'diff'],
] as const) {
  await command(page, `Open ${name}`)
  const body = tool(page, name).locator('body')
  await body.getByText('word0').waitFor()
  const seen: number[] = []
  const said: number[] = []
  for (let n = 1; n <= count; n++) {
    // Not always at the same moment of its look.
    await page.waitForTimeout(100 + ((n * 37) % 100))
    const saved = Date.now()
    write(name, `word${n}`, block)
    await body.getByText(`word${n}`, { exact: true }).waitFor()
    seen.push(Date.now() - saved)
  }
  for (let n = 0; n < count / 4; n++) {
    const saved = Date.now()
    write(name, "'")
    await page.getByRole('region', { name }).getByText('main.ts:').waitFor()
    said.push(Date.now() - saved)
    write(name, `again${n}`, block)
    await body.getByText(`again${n}`, { exact: true }).waitFor()
  }
  report(`${name}: from saving to seeing it`, seen)
  report(`${name}: from saving a mistake to reading about it`, said)
}

// Twenty tools of 50 files each, and nobody changes anything.
for (let t = 0; t < 20; t++) {
  for (let f = 0; f < 50; f++) bench.write(`flab/tools/many${t}/part${f}.ts`, 'export {}\n')
  write(`many${t}`, 'x')
}
await page.waitForTimeout(8_000)
const busy = async () => {
  const before = ticks()
  await page.waitForTimeout(10_000)
  return (ticks() - before) / 10
}
console.log(`Looking at 22 tools with 1,044 files: ${(await busy()).toFixed(1)} % of one processor`)
await page.close()
await page.context().close()
await new Promise((resolve) => setTimeout(resolve, 7_000))
const idle = ticks()
await new Promise((resolve) => setTimeout(resolve, 10_000))
console.log(`Without a page: ${((ticks() - idle) / 10).toFixed(1)} % of one processor`)
await browser.close()
await bench.close()

/** Processor time of the core, in hundredths of a second. */
function ticks() {
  const stat = readFileSync(`/proc/${server.pid}/stat`, 'utf8')
  const [user, system] = stat
    .slice(stat.lastIndexOf(')') + 2)
    .split(' ')
    .slice(11, 13)
  return Number(user) + Number(system)
}

function report(what: string, times: number[]) {
  const sorted = times.toSorted((a, b) => a - b)
  const at = (part: number) => sorted[Math.floor((sorted.length - 1) * part)]
  console.log(`${what}: ${at(0.5)} ms (from ${at(0)} to ${at(1)} ms)`)
}
