/**
 * How long Flab itself needs when an agent makes a tool, and how soon the lines of a command that
 * follows arrive. See experiment 23. For a `flab` that is built for release, point FLAB_TARGET at a
 * folder with `debug/flab`, `debug/examples/fake-engine` and `debug/examples/fake-model`.
 */
import { existsSync, readFileSync, rmSync } from 'node:fs'
import { chromium, type Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { counter, makes } from './asking.ts'
import { Bench } from './bench.ts'
import { askFor, dialog, goTo } from './forms.ts'

const rounds = 10
const manyLines = 200_000
/** The commands that are allowed already. */
const pressed = new Set<string>()

const files = { ...counter, 'main.ts': `${counter['main.ts']}\ndocument.title = 'x'\n` }
const bench = await Bench.create({
  maker: Array.from({ length: rounds }, () => [
    { run: 'date +%s%N > "$HOME/began"' },
    ...makes('new-tool', files),
    { run: 'date +%s%N > "$HOME/wrote"' },
  ]),
})
const now = () => performance.timeOrigin + performance.now()
const written = (name: string) => Number(readFileSync(bench.path(`home/${name}`), 'utf8')) / 1e6

bench.write(
  'flab/tools/lines/extension.yaml',
  `kind: tool
title: Lines
commands:
  slow: { run: bash slow.sh, follows: true }
  many: { run: bash many.sh, follows: true }
  quiet: { run: bash quiet.sh, follows: true }
`,
)
bench.write('flab/tools/lines/slow.sh', 'for i in $(seq 200); do date +%s%N; sleep 0.02; done\n')
bench.write(
  'flab/tools/lines/many.sh',
  `seq -f 'line %.0f of a log that is as long as usual' ${manyLines}\n`,
)
bench.write(
  'flab/tools/lines/quiet.sh',
  'for i in $(seq 1000); do date +%s%N > "$HOME/last"; sleep 0.01; done\n',
)
bench.write(
  'flab/tools/lines/main.ts',
  `import { connect, log } from '@forkline/flab-tool'
const flab = await connect()
const lines = log(document.body, { label: 'Lines' })
const said = document.body.appendChild(document.createElement('p'))
const late: number[] = []
let end = new AbortController()
for (const name of ['slow', 'many', 'quiet', 'stop']) {
  const button = document.body.appendChild(document.createElement('button'))
  button.textContent = name
  button.onclick = async () => {
    if (name === 'stop') return end.abort()
    end = new AbortController()
    lines.show([])
    said.textContent = 'runs'
    let count = 0
    const start = performance.now()
    const onText = (text: string) => {
      const now = performance.timeOrigin + performance.now()
      if (name === 'slow') for (const at of text.trim().split('\\n')) late.push(now - Number(at) / 1e6)
      count += text.split('\\n').length - 1
      lines.add(text)
    }
    const { result } = await flab.run(name, {}, { onText, signal: end.signal })
    late.sort((a, b) => a - b)
    const at = (part: number) => late[Math.floor((late.length - 1) * part)]?.toFixed(1)
    said.textContent = name === 'slow'
      ? \`\${result}: \${late.length} lines, \${at(0.5)} ms late (from \${at(0)} to \${at(1)} ms)\`
      : \`\${result}: \${count} lines in \${(performance.now() - start).toFixed(0)} ms\`
  }
}
`,
)
bench.commit('flab')
await bench.serve(undefined, [])
const browser = await chromium.launch({ channel: 'chromium' })
const page = await (await browser.newContext()).newPage()
page.setDefaultTimeout(60_000)
await bench.open(page)

const took: Record<string, number[]> = {}
const add = (what: string, time: number) => {
  took[what] ??= []
  took[what].push(time)
}
for (let round = 0; round < rounds; round++) {
  await goTo(page, 'tools/ask')
  const start = now()
  await askFor(page, 'A counter')
  await page.getByRole('button', { name: 'Show the preview' }).waitFor()
  const seen = now()
  add('from the request to the first step of the agent', written('began') - start)
  add('from its last step to what it may do on the screen', seen - written('wrote'))
  await page.getByRole('button', { name: 'Show the preview' }).click()
  await tool(page, 'Counter').getByRole('button', { name: 'Pressed' }).waitFor()
  add('from the yes to the preview', now() - seen)
  rmSync(bench.path('home/began'))
  rmSync(bench.path('home/wrote'))
}
for (const [what, times] of Object.entries(took)) say(what, times)

await goTo(page, 'runs')
await command(page, 'Open Lines')
for (const name of ['slow', 'many']) {
  await press(page, name)
  await tool(page, 'Lines')
    .getByText(/^done: /)
    .waitFor()
  console.log(
    `${name}: ${await tool(page, 'Lines')
      .getByText(/^done: /)
      .innerText()}`,
  )
}
const ends: number[] = []
for (let round = 0; round < rounds; round++) {
  await press(page, 'quiet')
  while (!existsSync(bench.path('home/last'))) await page.waitForTimeout(5)
  const start = now()
  await press(page, 'stop')
  await tool(page, 'Lines')
    .getByText(/^stopped: /)
    .waitFor()
  await page.waitForTimeout(300)
  ends.push(written('last') - start)
  rmSync(bench.path('home/last'))
}
say('from pressing “stop” to the last thing that a silent command did', ends)
await browser.close()
await bench.close()

async function press(page: Page, name: string) {
  await tool(page, 'Lines').getByRole('button', { name, exact: true }).click()
  if (name === 'stop' || pressed.has(name)) return
  pressed.add(name)
  await slot(page, 'Lines').getByRole('button', { name: 'Look at it' }).click()
  await dialog(page).getByRole('button', { name: 'Allow', exact: true }).click()
}

function say(what: string, times: number[]) {
  times.sort((a, b) => a - b)
  const at = (part: number) => (times[Math.floor((times.length - 1) * part)] ?? 0).toFixed(0)
  console.log(`${what}: ${at(0.5)} ms (from ${at(0)} to ${at(1)} ms)`)
}
