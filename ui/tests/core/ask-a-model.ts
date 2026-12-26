/**
 * Asks a real model for the tools in `tests/requests`, and says how good the answers are. It uses the
 * engine and the model that Flab would use for you, with your account, and that can cost money. So
 * nothing starts without `--start`.
 *
 *     node tests/core/ask-a-model.ts [--start] [--engine=…] [--model=…] [--into=…] [request…]
 *
 * Everything but the engine is in a folder of its own: Flab's data, the Flab repository, the runs to
 * look at and programs that only pretend, such as `kubectl`. The engine gets your home folder,
 * because your sign-in is there.
 */
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { homedir, tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { parseArgs } from 'node:util'
import { chromium } from '@playwright/test'
import type { Bench } from './bench.ts'
import { askFor, keep } from './forms.ts'
import { judge, prepare, type Request, requests } from './judge.ts'
import { createWithSamples } from './samples.ts'

const { values: options, positionals: names } = parseArgs({
  allowPositionals: true,
  options: {
    start: { type: 'boolean', default: false },
    engine: { type: 'string' },
    model: { type: 'string' },
    into: { type: 'string' },
  },
})

interface Settings {
  engines?: Record<string, string[]>
  tool_maker?: { engine?: string; model?: string }
}

const { FLAB_DATA_DIR, XDG_DATA_HOME } = process.env
const data = FLAB_DATA_DIR || join(XDG_DATA_HOME || join(homedir(), '.local/share'), 'flab')
const file = join(data, 'settings.json')
const settings: Settings = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : {}

// The same as in `Settings::load` and `Tools::maker`.
const engine = options.engine ?? settings.tool_maker?.engine ?? 'opencode'
const words =
  settings.engines?.[engine] ?? (engine === 'opencode' ? ['opencode', 'acp'] : undefined)
// The model of the settings belongs to the engine of the settings.
const model = options.model ?? (options.engine ? undefined : settings.tool_maker?.model)

const all = requests()
const unknown = names.filter((name) => !all.some((request) => request.name === name))
const chosen = names.length > 0 ? all.filter(({ name }) => names.includes(name)) : all
const date = new Date().toISOString().slice(0, 19).replaceAll(':', '-')
const into = resolve(options.into ?? join(tmpdir(), `flab-tool-requests-${date}`))

if (unknown.length > 0 || !words) {
  if (!words) console.error(`${file} has no command for the engine ${engine}.`)
  for (const name of unknown) console.error(`There is no request called ${name}.`)
  console.error(`The requests: ${all.map(({ name }) => name).join(', ')}`)
  process.exit(2)
}

console.log(`This asks a real model for ${chosen.length} tools, one after the other:

${chosen.map(({ name, ask }) => `  ${name}: ${ask.trim().split('\n')[0]}`).join('\n')}

Engine   ${engine}, started with: ${words.join(' ')}
Model    ${model ?? 'the one that the engine uses anyway'}
Account  yours. It can cost money, and there is no limit.
Results  ${into}
`)
if (!options.start) {
  console.log('Nothing has started. Add --start to begin.')
  process.exit(0)
}

/** The engine finds what it finds when you start it yourself. Nothing else gets your home folder. */
const homes = ['HOME', 'XDG_DATA_HOME', 'XDG_CONFIG_HOME', 'XDG_CACHE_HOME', 'XDG_STATE_HOME']
const command = [
  'env',
  ...homes.filter((name) => !process.env[name]).flatMap((name) => ['-u', name]),
  ...homes.flatMap((name) => (process.env[name] ? [`${name}=${process.env[name]}`] : [])),
  ...words,
]
const variables = Object.fromEntries(
  Object.entries(process.env).filter(([name]) => name.startsWith('OPENCODE')),
)

interface Result {
  request: string
  wrong: string[]
  /** How often the agent worked until Flab's own check passed. */
  rounds?: number
  seconds?: number
  cost?: { amount: number; currency: string } | null
}

/** What the agent works on now, so that Ctrl+C ends it too. */
let current: { bench: Bench; run: string } | undefined
let stopped = false
process.on('SIGINT', () => {
  if (stopped) return
  stopped = true
  console.log('\nStopping. This takes a moment.')
  current?.bench.flab('cancel', current.run).catch((error) => console.error(String(error)))
})

mkdirSync(into, { recursive: true })
// Otherwise it would end this program at Ctrl+C, before the agent is stopped.
const browser = await chromium.launch({ channel: 'chromium', handleSIGINT: false })
const results: Result[] = []
for (const request of chosen) {
  if (stopped) break
  console.log(`${request.name} …`)
  const result = await ask(request)
  results.push(result)
  writeFileSync(join(into, 'results.json'), `${JSON.stringify(results, null, 2)}\n`)
  const { wrong, rounds, seconds, cost } = result
  const used = [
    rounds && `${rounds} ${rounds === 1 ? 'round' : 'rounds'}`,
    seconds !== undefined && `${Math.round(seconds)} s`,
    cost && `${cost.amount.toFixed(3)} ${cost.currency}`,
  ]
  console.log(`  ${wrong.length === 0 ? 'good' : 'not good'} (${used.filter(Boolean).join(', ')})`)
  for (const why of wrong) console.log(`  - ${why}`)
}
await browser.close()
const good = results.filter(({ wrong }) => wrong.length === 0).length
console.log(`\n${good} of ${results.length} are good. What the agent wrote is in ${into}`)

async function ask(request: Request): Promise<Result> {
  const bench = await createWithSamples()
  const context = await browser.newContext({ viewport: { width: 1360, height: 900 } })
  const result: Result = { request: request.name, wrong: [] }
  try {
    // All of them each time. Otherwise a curious agent would find the real `kubectl` of this computer.
    for (const { programs = {} } of all) {
      for (const [program, script] of Object.entries(programs)) bench.program(program, script)
    }
    prepare(bench, request)
    bench.variables = variables
    bench.changeSettings({
      engines: { [engine]: command },
      tool_maker: { engine, ...(model && { model }) },
    })
    await bench.serve(undefined, [])
    const page = await context.newPage()
    await bench.open(page)
    const run = await askFor(page, request.ask.trim(), request.tool)
    current = { bench, run }
    if (stopped) await bench.flab('cancel', run)
    const why = await finished(bench, run, result)
    if (why) {
      result.wrong.push(why)
      return result
    }
    await keep(page)
    const tool = request.tool ?? newTool(bench)
    cpSync(bench.path(`flab/tools/${tool}`), join(into, request.name), { recursive: true })
    result.wrong.push(...(await judge(page, bench, request, tool)))
    await page.screenshot({ path: join(into, `${request.name}.png`), fullPage: true })
  } catch (error) {
    result.wrong.push(`This program couldn’t go on: ${String(error)}`)
  } finally {
    current = undefined
    await context.close()
    await bench.close()
  }
  return result
}

/** Waits as long as the agent needs. Says why there is nothing to keep, if that is so. */
async function finished(bench: Bench, run: string, result: Result): Promise<string | undefined> {
  while (true) {
    const now = await bench.flab('show', run)
    result.rounds = now.visits.filter(({ stage }: { stage: string }) => stage === 'write').length
    result.seconds = now.usage.seconds
    result.cost = now.usage.cost
    if (now.state === 'finished') return `The run ended: ${now.reason ?? now.result}`
    if (now.state === 'unknown') return 'The runner is gone.'
    if (now.state === 'waiting') {
      const { about, stage, text } = now.question
      if (about === 'stage' && stage === 'look') return undefined
      await bench.flab('cancel', run)
      return `Flab asked something else: ${text}`
    }
    await new Promise((resolve) => setTimeout(resolve, 2_000))
  }
}

/** Each bench begins without tools, unless one should change. */
function newTool(bench: Bench) {
  return readdirSync(bench.path('flab/tools'))[0] as string
}
