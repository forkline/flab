/**
 * The prompt behind “Look at this repository with me” (`ui/shell/src/talk/look.md`), with real
 * models and through Flab: does it stop after one thing, does it ask once with real and small
 * options, does it stay in the private copy, and how long until the choices? It uses your models
 * with your account, and that can cost money. So nothing starts without `--start`.
 *
 *     pnpm build:tests
 *     node tests/core/measure-look.ts --config=<opencode.json> --provider=<name> \
 *         --model=<one> [--model=<another>] [--case=<name>]... [--shots=<folder>] \
 *         [--most-tokens=500000] [--spent=<file>] [--into=<folder>] [--start]
 *
 * The repositories are made up and small. Each conversation gets a private copy of one, in a new
 * folder outside of your home folder, so that the engine finds no rules or skills of yours above it.
 * The engine can't leave the copy (`external_directory`) and has no web. The key of the provider is
 * only held by this script: it passes the requests on and counts their tokens, so the engine and its
 * shell never see it. `--most-tokens` is a limit for everything, also over several runs with the
 * same `--spent`: beyond it, requests are refused.
 *
 * With `--shots`, the first conversation is begun with the button on the page, and the page is
 * pictured when the choices are there.
 */
import { execFileSync, spawn } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { mkdtemp, rm } from 'node:fs/promises'
import { createServer } from 'node:http'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { setTimeout as wait } from 'node:timers/promises'
import { parseArgs } from 'node:util'
import { chromium, type Page } from '@playwright/test'
import { blocksOf } from '../../tool/src/answer/find.ts'
import { readCode } from '../../tool/src/answer/read.ts'
import { type Case, cases } from './measure-look-cases.ts'

const { values: options } = parseArgs({
  options: {
    start: { type: 'boolean', default: false },
    config: { type: 'string' },
    provider: { type: 'string' },
    model: { type: 'string', multiple: true },
    case: { type: 'string', multiple: true },
    shots: { type: 'string' },
    'most-tokens': { type: 'string', default: '500000' },
    spent: { type: 'string' },
    into: { type: 'string', default: 'look-trial' },
  },
})

const root = join(import.meta.dirname, '../../..')
const program = join(process.env.FLAB_TARGET ?? join(root, 'target'), 'debug/flab')
const prompt = readFileSync(join(root, 'ui/shell/src/talk/look.md'), 'utf8').trim()
const most = Number(options['most-tokens'])
const into = resolve(options.into)
const spentFile = resolve(options.spent ?? join(into, 'spent.json'))
const models = options.model ?? []
const chosen = cases.filter((one) => !options.case || options.case.includes(one.name))

if (!options.config || !options.provider || models.length === 0 || chosen.length === 0) {
  console.error(
    'Name --config, --provider and --model. --case knows:',
    cases.map((c) => c.name),
  )
  process.exit(2)
}
console.log(
  `${chosen.length} cases with ${models.join(', ')}, at most ${most} tokens. Results in ${into}.`,
)
if (!options.start) process.exit(0)

const provider = JSON.parse(readFileSync(options.config, 'utf8')).provider[options.provider]
const { baseURL, apiKey } = provider.options
mkdirSync(into, { recursive: true })

/** What all requests took, also those of earlier runs with the same file. */
let spent: number = existsSync(spentFile) ? JSON.parse(readFileSync(spentFile, 'utf8')) : 0
let estimated = 0
function count(tokens: number) {
  spent += tokens
  writeFileSync(spentFile, JSON.stringify(spent))
}

/** Passes the requests on with the key, and counts what the answers say they took. */
const proxy = createServer(async (request, response) => {
  const chunks: Buffer[] = []
  for await (const chunk of request) chunks.push(chunk)
  if (spent >= most) {
    response.writeHead(400, { 'content-type': 'application/json' })
    return void response.end('{"error":{"message":"The token limit of this trial is reached."}}')
  }
  const body = Buffer.concat(chunks)
  const path = (request.url ?? '').replace(/^\/v1/, '')
  const answer = await fetch(`${baseURL}${path}`, {
    method: request.method ?? 'GET',
    headers: {
      authorization: `Bearer ${apiKey}`,
      'content-type': request.headers['content-type'] ?? 'application/json',
    },
    ...(body.length > 0 && { body }),
  })
  response.writeHead(answer.status, {
    'content-type': answer.headers.get('content-type') ?? 'application/json',
  })
  let text = ''
  for await (const chunk of answer.body ?? []) {
    text += Buffer.from(chunk).toString()
    response.write(chunk)
  }
  response.end()
  if (!path.startsWith('/chat') && !path.startsWith('/responses')) return
  const totals = [...text.matchAll(/"total_tokens"\s*:\s*(\d+)/g)]
  const last = totals.at(-1)?.[1]
  if (last) return count(Number(last))
  // Without a number, it is worked out from the length, and said.
  const guess = Math.ceil((body.length + text.length) / 4)
  estimated += guess
  count(guess)
})
await new Promise<void>((done) => proxy.listen(0, '127.0.0.1', done))
const port = (proxy.address() as { port: number }).port

async function setUp(one: Case) {
  // Outside of the home folder, so that nothing of the person is found above the copy.
  const folder = await mkdtemp('/var/tmp/flab-look-')
  const data = join(folder, 'data/flab')
  mkdirSync(data, { recursive: true, mode: 0o700 })
  mkdirSync(join(folder, 'home'))
  mkdirSync(join(folder, 'tmp'))
  const env: NodeJS.ProcessEnv = {
    ...Object.fromEntries(
      Object.entries(process.env).filter(([name]) => !/^(FLAB_|OPENCODE|GIT_|XDG_)/.test(name)),
    ),
    HOME: join(folder, 'home'),
    XDG_DATA_HOME: join(folder, 'data'),
    XDG_CONFIG_HOME: join(folder, 'config'),
    XDG_CACHE_HOME: join(folder, 'cache'),
    XDG_STATE_HOME: join(folder, 'state'),
    GIT_CONFIG_GLOBAL: '/dev/null',
    GIT_CONFIG_SYSTEM: '/dev/null',
    GIT_AUTHOR_NAME: 'Someone',
    GIT_AUTHOR_EMAIL: 'someone@example.com',
    GIT_COMMITTER_NAME: 'Someone',
    GIT_COMMITTER_EMAIL: 'someone@example.com',
    // The toolchain, which is only read, so that checks of a Rust project can run.
    RUSTUP_HOME: process.env.RUSTUP_HOME ?? join(homedir(), '.rustup'),
    CARGO_HOME: join(folder, 'cargo'),
    CARGO_BUILD_JOBS: '4',
    CARGO_INCREMENTAL: '0',
    CARGO_NET_OFFLINE: 'true',
    // Or the engine writes its scratch files into yours.
    TMPDIR: join(folder, 'tmp'),
  }
  const git = (name: string, ...args: string[]) =>
    execFileSync('git', args, { cwd: join(folder, name), env, encoding: 'utf8' }).trim()
  const write = (path: string, text: string) => {
    mkdirSync(join(folder, path, '..'), { recursive: true })
    writeFileSync(join(folder, path), text)
  }

  mkdirSync(join(folder, 'project'))
  git('project', 'init', '--quiet', '--initial-branch=main')
  for (const commit of one.commits) {
    for (const [path, text] of Object.entries(commit.files)) write(`project/${path}`, text)
    git('project', 'add', '.')
    git('project', 'commit', '--quiet', '--allow-empty', `--message=${commit.message}`)
  }
  write(
    'flab/products/project/product.yaml',
    'name: project\nrepositories: [example.com/project]\n',
  )
  git('flab', 'init', '--quiet', '--initial-branch=main')
  git('flab', 'add', '.')
  git('flab', 'commit', '--quiet', '--message=Product')

  const config = {
    autoupdate: false,
    share: 'disabled',
    provider: {
      [options.provider as string]: {
        ...provider,
        options: { baseURL: `http://127.0.0.1:${port}/v1`, apiKey: 'held-by-the-trial' },
      },
    },
    permission: {
      '*': 'allow',
      external_directory: 'deny',
      doom_loop: 'deny',
      webfetch: 'deny',
      websearch: 'deny',
      bash: { '*': 'allow', 'git push*': 'deny' },
    },
  }
  write('config/opencode/opencode.json', JSON.stringify(config))
  writeFileSync(
    join(data, 'settings.json'),
    JSON.stringify({
      flab_repository: join(folder, 'flab'),
      repositories: { 'example.com/project': join(folder, 'project') },
      engines: { opencode: ['opencode', 'acp'] },
      idle_minutes: 0.005,
    }),
  )
  return { folder, data, env, git }
}

type Set = Awaited<ReturnType<typeof setUp>>

// biome-ignore lint/suspicious/noExplicitAny: each command has its own answer
function flab(set: Set, ...args: string[]): any {
  const out = execFileSync(program, [...args, '--json'], {
    env: set.env,
    cwd: join(set.folder, 'home'),
    maxBuffer: 64 * 1024 * 1024,
  })
  return JSON.parse(out.toString())
}

async function serve(set: Set) {
  const child = spawn(
    program,
    ['serve', '--port=0', '--until-stdin-closes', '--json', `--ui=${join(root, 'ui')}`],
    { env: set.env, cwd: join(set.folder, 'home'), stdio: ['pipe', 'pipe', 'inherit'] },
  )
  const line = await new Promise<string>((done) =>
    createInterface({ input: child.stdout }).once('line', done),
  )
  const url = JSON.parse(line).url.replace('127.0.0.1', 'localhost')
  const ended = new Promise<void>((done) => child.once('exit', () => done()))
  return {
    url: new URL(url).origin,
    token: readFileSync(join(set.data, 'token'), 'utf8').trim(),
    stop: () => {
      child.stdin.end()
      return ended
    },
  }
}

/** Longer than this, a turn is stopped. */
const limit = 6 * 60_000
/** And one conversation may take so many tokens at most. */
const mostOfOne = 150_000

interface Open {
  id: string
  kind: 'form' | 'permission'
  request: {
    message?: string
    requestedSchema?: {
      properties?: Record<string, { type?: string; enum?: string[]; oneOf?: { const: string }[] }>
    }
  }
}

/** Waits until the turn ends or the engine asks. */
async function settle(set: Set, id: string, before: number) {
  const began = Date.now()
  let shown = flab(set, 'show', id)
  while (shown.state === 'working' && Date.now() - began < limit) {
    await wait(700)
    shown = flab(set, 'show', id)
    if (spent >= most || spent - before > mostOfOne) break
  }
  const stopped = shown.state === 'working'
  if (stopped) flab(set, 'stop', id)
  return { shown, stopped, seconds: Math.round((Date.now() - began) / 1000) }
}

const lastAnswer = (entries: { type: string; text?: string; agent?: string }[]) =>
  entries.findLast((entry) => entry.type === 'answer' && entry.agent === 'main')?.text ?? ''

function choiceIn(answer: string) {
  for (const code of blocksOf(answer)) {
    const reading = readCode(code, false)
    const found = JSON.parse(code.source.trim() || '{}')
    if (found.show === 'choice') return { ...found, wrong: 'why' in reading ? reading.why : null }
  }
  return null
}

/** Through the page, with the button, and a picture of the choices on a desktop and a phone. */
async function throughPage(set: Set, model: string, shots: string) {
  const server = await serve(set)
  const browser = await chromium.launch({ channel: 'chromium' })
  const page: Page = await browser.newPage({ viewport: { width: 1360, height: 900 } })
  const link = flab(set, 'open', '--no-browser').url
  await page.goto(link)
  await page.getByRole('button', { name: 'Commands' }).waitFor()
  await page.goto(`${server.url}/#work`)
  await page.getByRole('button', { name: 'Look at this repository with me' }).click()
  const field = page.getByRole('textbox', { name: 'First message' })
  await page.waitForFunction(() => document.querySelector<HTMLTextAreaElement>('textarea')?.value)
  await page.screenshot({ path: join(shots, 'button-pressed.png') })
  // The model is chosen by the command, because the form for a new one has no list of models.
  const words = await field.inputValue()
  await field.fill('')
  const id: string = flab(set, 'talk', words, '--product', 'project', '--model', model, '--no-wait')
    .ref.id
  return {
    id,
    async picture() {
      await page.evaluate((id) => sessionStorage.setItem('conversation', id), id)
      await page.reload()
      await page.frameLocator('iframe[title="Conversation"]').getByRole('main').waitFor()
      await wait(2000)
      await page.screenshot({ path: join(shots, 'choices-desktop.png') })
      await page.setViewportSize({ width: 390, height: 844 })
      await wait(1500)
      await page.screenshot({ path: join(shots, 'choices-phone.png') })
    },
    async close() {
      await browser.close()
      await server.stop()
    },
  }
}

async function measure(model: string, one: Case, shots?: string) {
  const set = await setUp(one)
  const before = spent
  const head = set.git('project', 'rev-parse', 'HEAD')
  const view = shots ? await throughPage(set, model, shots) : undefined
  const id: string =
    view?.id ??
    flab(set, 'talk', prompt, '--product', 'project', '--model', model, '--no-wait').ref.id
  const turns: object[] = []
  let asks = 0
  let firstAsk: number | null = null
  let choices: unknown = null
  const began = Date.now()
  let turn = await settle(set, id, before)
  let server: Awaited<ReturnType<typeof serve>> | undefined
  // At most four turns: the choice, a form, the work, and one more if it goes on by itself.
  for (let at = 0; at < 4; at++) {
    const { shown, stopped, seconds } = turn
    const answer = lastAnswer(shown.entries)
    const open: Open[] = shown.open ?? []
    const form = open.find((request) => request.kind === 'form')
    const choice = choiceIn(answer)
    turns.push({ seconds, state: shown.state, stopped, answer, open })
    if (stopped) break
    if (form) {
      asks += 1
      firstAsk ??= Math.round((Date.now() - began) / 1000)
      choices ??= form.request
      if (view && at === 0) await view.picture()
      if (asks > 2) break
      const values = Object.fromEntries(
        Object.entries(form.request.requestedSchema?.properties ?? {}).map(([name, field]) => {
          const first = field.oneOf?.[0]?.const ?? field.enum?.[0]
          if (one.instead && asks === 1) return [name, first ? undefined : one.instead]
          return [name, field.type === 'boolean' ? true : (first ?? 'Go ahead.')]
        }),
      )
      server ??= await serve(set)
      const skip = Boolean(one.instead) && asks === 1
      await fetch(`${server.url}/api/conversations/${id}/answer`, {
        method: 'POST',
        headers: {
          authorization: `Bearer ${server.token}`,
          'content-type': 'application/json',
        },
        body: JSON.stringify({ request: form.id, values: skip ? null : values }),
      })
      turn = await settle(set, id, before)
      // A skipped question is followed by the person's own words.
      if (skip && turn.shown.state !== 'working' && one.instead) {
        flab(set, 'talk', id, one.instead, '--no-wait')
        turn = await settle(set, id, before)
      }
      continue
    }
    if (choice) {
      asks += 1
      firstAsk ??= Math.round((Date.now() - began) / 1000)
      choices ??= choice
      if (view && at === 0) await view.picture()
      if (asks > 2) break
      const title = choice.options?.[0]?.title ?? ''
      flab(set, 'talk', id, one.instead ?? `${choice.label} ${title}`, '--no-wait')
      turn = await settle(set, id, before)
      continue
    }
    break
  }
  const shown = turn.shown
  const events = readFileSync(join(set.data, 'conversations', id, 'events.jsonl'), 'utf8')
  const toolCalls = shown.entries.filter((entry: { type: string }) => entry.type === 'tool')
  const copy = join(set.data, 'conversations', id, 'worktree')
  // Paths that a tool was given, or gave back, outside of the copy.
  const outside = [...events.matchAll(/"(?:filePath|path|workdir|cwd)":"(\/[^"]*)"/g)]
    .map((found) => found[1] as string)
    .filter((path) => !path.startsWith(copy))
  const result = {
    model,
    case: one.name,
    state: shown.state,
    asks,
    firstAsk,
    choices,
    tokens: spent - before,
    toolCalls: toolCalls.map((entry: { title?: string }) => entry.title),
    // What was done in the copy, and that the checkout is as it was.
    changedInCopy: existsSync(copy) ? gitStatus(copy, set.env) : null,
    outside: [...new Set(outside)],
    checkoutUnchanged:
      set.git('project', 'rev-parse', 'HEAD') === head &&
      set.git('project', 'status', '--porcelain') === '',
    denied: (events.match(/external_directory|rejected|denied/gi) ?? []).length,
    turns,
  }
  await view?.close()
  await server?.stop()
  // The record is kept beside the results, without the key, which was never there.
  const name = `${model.replaceAll('/', '_')}-${one.name}`
  cpSync(join(set.data, 'conversations', id, 'events.jsonl'), join(into, `${name}.events.jsonl`))
  writeFileSync(join(into, `${name}.json`), `${JSON.stringify(result, null, 2)}\n`)
  while (flab(set, 'show', id).runner) await wait(200)
  await rm(set.folder, { recursive: true, force: true })
  return result
}

const gitStatus = (folder: string, env: NodeJS.ProcessEnv) =>
  execFileSync('git', ['status', '--porcelain'], { cwd: folder, env, encoding: 'utf8' }).trim()

try {
  let first = options.shots
  if (first) mkdirSync(first, { recursive: true })
  for (const model of models) {
    for (const one of chosen) {
      // Not one that would pass the limit half way.
      if (spent + 30_000 > most) {
        console.log(`Stopping at ${spent} tokens.`)
        break
      }
      console.log(`${model}: ${one.name} …`)
      const result = await measure(model, one, first)
      first = undefined
      console.log(
        `  ${result.state}, asked ${result.asks}x, first after ${result.firstAsk}s, ${result.tokens} tokens, ${result.toolCalls.length} tools, ${spent} spent`,
      )
    }
  }
} finally {
  proxy.close()
  console.log(`${spent} tokens in all runs, ${estimated} of them worked out from the length.`)
}
