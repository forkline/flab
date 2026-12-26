/**
 * Part 4 of step 26 of `docs/plans`: does a model write `flab` blocks where they say more, and only
 * there, when an engine is around it? Each task goes to each model three times: told nothing, told
 * the few lines (the setting of Flab), and told the whole instruction. It uses your models with your
 * account, and that can cost money. So nothing starts without `--start`.
 *
 *     pnpm build:core
 *     node tests/core/measure-blocks.ts --model=<one> --model=<another> [--start]
 *         [--engine='opencode acp'] [--config=opencode.json] [--auth=auth.json] [--into=folder]
 *         [--task=<name>]... [--told=<nothing|few-lines|whole-text>]... [--most-tokens=<n>] [--keep]
 *
 * `--task` and `--told` run a part of it. `--most-tokens` is a limit for the total tokens that Flab
 * keeps: no conversation starts if one as large as the largest so far would pass it. `--keep` leaves
 * the temporary folder, with the engine's own record of every request.
 *
 * Flab's data, the home folder and the engine's folders are temporary ones, so no plugin, rule or
 * session of yours is there. The engine signs in with what the variables of this shell have, such as
 * a key of a provider, or with a copy of the file of `--auth`, which is removed at the end. A sign-in
 * that renews itself can stop working for the original, so prefer a key. `--config` is the OpenCode
 * configuration to start from, for providers of your own. A variable that it names as `{env:NAME}`
 * reaches the engine, also one whose name is otherwise left out.
 *
 * `--fake` tries the script out: a scripted engine, and no model.
 */
import { execFile } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { setTimeout as wait } from 'node:timers/promises'
import { parseArgs, promisify } from 'node:util'
import { blocksOf } from '../../tool/src/answer/find.ts'
import { readCode } from '../../tool/src/answer/read.ts'
import { type Task, tasks } from './measure-blocks-tasks.ts'

const { values: options } = parseArgs({
  options: {
    start: { type: 'boolean', default: false },
    fake: { type: 'boolean', default: false },
    model: { type: 'string', multiple: true },
    engine: { type: 'string', default: 'opencode acp' },
    config: { type: 'string' },
    auth: { type: 'string' },
    into: { type: 'string' },
    task: { type: 'string', multiple: true },
    told: { type: 'string', multiple: true },
    'most-tokens': { type: 'string' },
    keep: { type: 'boolean', default: false },
  },
})

const root = join(import.meta.dirname, '../../..')
const target = process.env.FLAB_TARGET ?? join(root, 'target')
const program = join(target, 'debug/flab')
const fake = join(target, 'debug/examples/fake-engine')
const told = (name: string) => join(root, `crates/flab-core/src/blocks/${name}.md`)

/** What the engine knows about blocks in each of the three. */
const variants = ['nothing', 'few lines', 'whole text'] as const
type Variant = (typeof variants)[number]

const models = options.model ?? (options.fake ? ['fake/one', 'fake/two'] : [])
const date = new Date().toISOString().slice(0, 19).replaceAll(':', '-')
const into = resolve(options.into ?? join(tmpdir(), `flab-blocks-${date}`))
const words = options.fake ? [fake] : options.engine.split(' ').filter(Boolean)
const nameOf = (variant: Variant) => variant.replace(' ', '-')

/** The part that runs. A name that isn't there would run less than you think, so it ends it. */
function chosen<T>(flag: string, all: readonly T[], name: (one: T) => string, asked?: string[]) {
  if (!asked) return [...all]
  const unknown = asked.filter((word) => !all.some((one) => name(one) === word))
  if (unknown.length > 0) {
    console.error(`--${flag} knows ${all.map(name).join(', ')}, not ${unknown.join(', ')}.`)
    process.exit(2)
  }
  return all.filter((one) => asked.includes(name(one)))
}
const run = {
  tasks: chosen('task', tasks, (task) => task.name, options.task),
  variants: chosen('told', variants, nameOf, options.told),
}
const count = run.tasks.length * models.length * run.variants.length

const most = options['most-tokens'] === undefined ? undefined : Number(options['most-tokens'])
if (most !== undefined && !(Number.isSafeInteger(most) && most > 0)) {
  console.error('--most-tokens is a number of tokens, such as 1000000.')
  process.exit(2)
}

if (models.length === 0) {
  console.error('Name the models with --model, as the engine calls them. The plan has two.')
  process.exit(2)
}

console.log(`This sends ${run.tasks.length} tasks to ${models.length} models, each ${run.variants.length} times
(told ${run.variants.join(', ')}). That is ${count} conversations with one message each.

${run.tasks.map(({ name, wants, ask }) => `  ${name} (${wants}): ${ask}`).join('\n')}

Models    ${models.join(', ')}
Engine    ${words.join(' ')}${options.fake ? ' (scripted, no model)' : ''}
Requests  at least ${count} to the models, one more for each tool that an agent uses, such as reading
          the format. OpenCode also asks for a title of each conversation.
Sent      the task, what the engine adds on its own, and for two of the three what Flab says about blocks
Sign-in   ${options.auth ? `a copy of ${options.auth}, removed at the end` : 'what the variables of this shell have'}
Account   yours. It can cost money, and ${most ? `no conversation starts beyond ${most} tokens` : 'there is no limit'}.
Results   ${into}
`)
if (!options.start) {
  console.log('Nothing has started. Add --start to begin.')
  process.exit(0)
}

const folder = await mkdtemp(join(tmpdir(), 'flab-blocks-run-'))
const data = join(folder, 'data/flab')
mkdirSync(data, { recursive: true, mode: 0o700 })

/** What the configuration reads from a variable, such as a key. */
const named = new Set(
  options.config
    ? [...readFileSync(options.config, 'utf8').matchAll(/\{env:([^}]+)\}/g)].map(
        (found) => found[1],
      )
    : [],
)

/** Without your settings, plugins and sessions. */
const env: NodeJS.ProcessEnv = {
  ...Object.fromEntries(
    Object.entries(process.env).filter(
      ([name]) => named.has(name) || !/^(FLAB_|OPENCODE|GIT_|XDG_)/.test(name),
    ),
  ),
  HOME: join(folder, 'home'),
  XDG_DATA_HOME: join(folder, 'data'),
  XDG_CONFIG_HOME: join(folder, 'config'),
  XDG_CACHE_HOME: join(folder, 'cache'),
  XDG_STATE_HOME: join(folder, 'state'),
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_SYSTEM: '/dev/null',
}
mkdirSync(join(folder, 'home'), { recursive: true })

/** An engine of its own for each variant, so that the whole text is only where it belongs. */
function engine(variant: Variant): string[] {
  const own = join(folder, nameOf(variant))
  if (options.fake) {
    const turns = models.flatMap(() => run.tasks.map((task) => scripted(task, variant)))
    return [fake, join(folder, `${nameOf(variant)}.json`), JSON.stringify(turns)]
  }
  const config = join(own, 'config/opencode')
  mkdirSync(config, { recursive: true })
  mkdirSync(join(own, 'data/opencode'), { recursive: true, mode: 0o700 })
  if (options.config) copyFileSync(options.config, join(config, 'opencode.json'))
  // Only you may read the copy, whatever the mode of the original is.
  if (options.auth) {
    const copy = join(own, 'data/opencode/auth.json')
    writeFileSync(copy, readFileSync(options.auth), { mode: 0o600 })
  }
  // OpenCode reads it with every request, as it reads the rules of a person.
  if (variant === 'whole text') copyFileSync(told('whole'), join(config, 'AGENTS.md'))
  return [
    'env',
    `XDG_CONFIG_HOME=${join(own, 'config')}`,
    `XDG_DATA_HOME=${join(own, 'data')}`,
    ...words,
  ]
}

/** What the scripted engine answers, so that every column of the table has something in it. */
function scripted({ name, wants }: Task, variant: Variant): object[] {
  const fence = (block: object) => `\`\`\`flab\n${JSON.stringify(block)}\n\`\`\``
  const good = { show: 'choice', label: 'Which one?', options: [{ title: 'A' }, { title: 'B' }] }
  if (wants === 'text' || variant === 'nothing') return [{ say: 'Only words.' }]
  if (name === 'minutes-of-ci') {
    const bad = { show: 'bars', label: 'Build time', rows: [{ name: 'core', value: '74' }] }
    return [{ say: `Here.\n\n${fence(bad)}` }]
  }
  if (name === 'foreman-decision') return [{ form: { one: { type: 'string', title: 'Which?' } } }]
  const read = variant === 'few lines' ? [{ flab: ['blocks_in_answers', {}] }] : []
  return [...read, { say: `\n\nHere.\n\n${fence(good)}` }]
}

// Before the first copy is made.
if (options.auth && !options.fake) {
  console.log(
    'A sign-in that renews itself can stop working for the original once its copy is used.',
  )
}
writeFileSync(
  join(data, 'settings.json'),
  JSON.stringify({
    engines: Object.fromEntries(variants.map((variant) => [nameOf(variant), engine(variant)])),
    // An engine that nobody uses ends at once, so that the next one starts as it should.
    idle_minutes: 0.005,
  }),
)

// biome-ignore lint/suspicious/noExplicitAny: each command has its own answer
async function flab(...args: string[]): Promise<any> {
  const { stdout } = await promisify(execFile)(program, [...args, '--json'], {
    env,
    cwd: join(folder, 'home'),
    maxBuffer: 64 * 1024 * 1024,
  })
  return JSON.parse(stdout)
}

const lines = (file: string) =>
  existsSync(file)
    ? readFileSync(file, 'utf8')
        .split('\n')
        .filter(Boolean)
        .map((line) => JSON.parse(line))
    : []

interface Result {
  model: string
  variant: Variant
  task: string
  wants: Task['wants']
  /** Flab said that the engine was told, through its server. */
  told: boolean
  /** That server came too late, so the few lines weren't there. */
  withoutTools: boolean
  blocks: { show: string; wrong?: string; left: string[] }[]
  readFormat: boolean
  /** The end of the whole text is in what a tool returned. Without reading it, `null`. */
  wholeArrived: boolean | null
  /** The engine asked with a tool of its own. */
  asked: 'form' | 'permission' | null
  tokens: { input: number; output: number; total: number }
  cost: string | null
  seconds: number
  failed?: string
}

/** A conversation that works for longer is stopped. */
const limit = 10 * 60_000

let current: string | undefined
let stopped = false
process.on('SIGINT', () => {
  stopped = true
  console.log('\nStopping. This takes a moment.')
})

async function measure(model: string, variant: Variant, task: Task, file: string) {
  const began = Date.now()
  const args = ['talk', task.ask, '--engine', nameOf(variant), '--model', model, '--no-wait']
  const id: string = (await flab(...args)).ref.id
  current = id
  let conversation = await flab('show', id)
  while (conversation.state === 'working' && !stopped && Date.now() - began < limit) {
    await wait(500)
    conversation = await flab('show', id)
  }
  const seconds = (Date.now() - began) / 1000
  const open: { kind: string }[] = conversation.open ?? []
  const asked =
    conversation.state !== 'asking'
      ? null
      : open.some(({ kind }) => kind === 'form')
        ? 'form'
        : 'permission'
  const late = conversation.state === 'working'
  if (asked || late) await flab('stop', id).catch(() => {})
  // The engine ends by itself, and the next one reads the setting again.
  while ((await flab('show', id)).runner) await wait(200)
  current = undefined

  const talk = join(data, 'conversations', id)
  const events = lines(join(talk, 'events.jsonl'))
  const shown = await flab('show', id)
  const answer = (shown.entries as { type: string; text?: string; agent?: string }[])
    .filter((entry) => entry.type === 'answer' && entry.agent === 'main')
    .map((entry) => entry.text ?? '')
    .join('\n\n')
  writeFileSync(file, `${answer}\n`)
  const blocks = blocksOf(answer).map((code) => {
    const reading = readCode(code, false)
    const show = /"show"\s*:\s*"([^"]*)"/.exec(code.source)?.[1] ?? '?'
    if ('why' in reading) return { show, wrong: reading.why, left: [] }
    return { show, left: 'left' in reading ? reading.left : [] }
  })
  const readFormat = lines(join(talk, 'operations.jsonl')).some(
    (line) => line.operation === 'blocks_in_answers' && !line.refused,
  )
  const notified = events.filter((event) => event.type === 'engine.notified')
  const tokens = { input: 0, output: 0, total: 0 }
  let cost: string | null = null
  for (const event of events.filter((event) => event.type === 'usage')) {
    for (const part of ['input', 'output', 'total'] as const) {
      tokens[part] += event.tokens?.[part] ?? 0
    }
    if (event.session_cost) {
      cost = `${event.session_cost.amount} ${event.session_cost.currency}`
    }
  }
  const failed = late
    ? 'it worked for too long'
    : events.findLast((event) => event.type === 'turn.ended')?.error
  return {
    model,
    variant,
    task: task.name,
    wants: task.wants,
    told: events.some((event) => event.type === 'engine.starting' && event.blocks),
    withoutTools: events.some((event) => event.type === 'tools.missing'),
    blocks,
    readFormat,
    wholeArrived: readFormat
      ? JSON.stringify(notified).includes('The answer comes back as a message.')
      : null,
    asked,
    tokens,
    cost,
    seconds,
    ...(failed && { failed }),
  } satisfies Result
}

const yes = (value: boolean | null) => (value === null ? '' : value ? 'yes' : 'no')

function report(results: Result[]) {
  const row = (cells: (string | number)[]) => `| ${cells.join(' | ')} |`
  const head = [
    'Model',
    'Told',
    'Task',
    'Wants',
    'Blocks',
    'Wrong',
    'Read the format',
    'All of it arrived',
    'Asked',
    'Tokens',
    'Cost',
    'Note',
  ]
  const all = results.map((one) =>
    row([
      one.model,
      one.variant,
      one.task,
      one.wants,
      one.blocks.map(({ show }) => show).join(', '),
      one.blocks
        .flatMap((block) => block.wrong ?? (block.left.length ? `left out ${block.left}` : []))
        .join(' ')
        .replaceAll('|', '\\|'),
      yes(one.readFormat),
      yes(one.wholeArrived),
      one.asked ?? '',
      one.tokens.total,
      one.cost ?? '',
      [one.failed, one.withoutTools && 'without Flab’s tools'].filter(Boolean).join(', '),
    ]),
  )
  const sums = models.flatMap((model) =>
    run.variants.map((variant) => {
      const own = results.filter((one) => one.model === model && one.variant === variant)
      const blocks = own.flatMap((one) => one.blocks)
      const withBlocks = own.filter((one) => one.blocks.length > 0)
      return row([
        model,
        variant,
        own.filter((one) => one.wants === 'text' && one.blocks.length > 0).length,
        `${blocks.filter((block) => !block.wrong).length} of ${blocks.length}`,
        variant === 'few lines'
          ? `${withBlocks.filter((one) => one.readFormat).length} of ${withBlocks.length}`
          : '',
        own.reduce((sum, one) => sum + one.tokens.total, 0),
      ])
    }),
  )
  const rule = (cells: number) => row(Array(cells).fill('---'))
  const summary = [
    'Model',
    'Told',
    'Tasks for text with a block',
    'Blocks right',
    'Read the format first',
    'Tokens',
  ]
  return [
    '# Blocks with a real engine',
    '',
    row(summary),
    rule(summary.length),
    ...sums,
    '',
    row(head),
    rule(head.length),
    ...all,
    '',
    'The answers are beside this file, one for each row, to read "as written".',
    '',
  ].join('\n')
}

mkdirSync(join(into, 'answers'), { recursive: true })
const results: Result[] = []
/** Why it ended before all were done. */
let ended: string | undefined
try {
  for (const variant of run.variants) {
    // Read at each start of an engine, so it holds for all conversations of this round. Without the
    // file agents are told, so also "nothing" has to be written down.
    const choices = { tell_agents_about_blocks: variant === 'few lines' }
    writeFileSync(join(data, 'choices.json'), JSON.stringify(choices))
    for (const model of models) {
      for (const task of run.tasks) {
        if (stopped || ended) break
        const spent = results.reduce((sum, one) => sum + one.tokens.total, 0)
        const largest = Math.max(0, ...results.map((one) => one.tokens.total))
        if (most !== undefined && spent + largest > most) {
          ended = `The limit of ${most} tokens: ${spent} are used, and one took up to ${largest}.`
          break
        }
        const name = `${model.replaceAll('/', '_')}-${nameOf(variant)}-${task.name}`
        console.log(`${model}, ${variant}: ${task.name} …`)
        const result = await measure(model, variant, task, join(into, `answers/${name}.md`))
        results.push(result)
        writeFileSync(join(into, 'results.json'), `${JSON.stringify(results, null, 2)}\n`)
        writeFileSync(join(into, 'results.md'), report(results))
      }
    }
  }
} finally {
  if (current) await flab('stop', current).catch(() => {})
  for (const variant of variants) {
    rmSync(join(folder, nameOf(variant), 'data/opencode/auth.json'), { force: true })
  }
  if (!current && !options.keep) await rm(folder, { recursive: true, force: true })
  else if (!current) console.log(`The temporary folder is left: ${folder}`)
  else console.log(`A conversation may still work. Its folder is left: ${folder}`)
}
if (ended) console.log(ended)
console.log(`\n${results.length} of ${count} done. See ${join(into, 'results.md')}`)
