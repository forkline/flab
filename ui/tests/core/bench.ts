/**
 * Someone with a product, a Flab repository and a home folder of their own, and a real core. The
 * engines follow a script, so no model is involved. See also `crates/flab/tests/runs/bench.rs`.
 */
import { type ChildProcess, execFile, execFileSync, spawn } from 'node:child_process'
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { mkdtemp, realpath, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { createInterface } from 'node:readline'
import { DatabaseSync } from 'node:sqlite'
import { promisify } from 'node:util'
import { expect, type Page } from '@playwright/test'
import { goToRuns } from '../flab.ts'

const ui = join(import.meta.dirname, '../..')
const target = process.env.FLAB_TARGET ?? join(ui, '../target')
const program = join(target, 'debug/flab')
const engine = join(target, 'debug/examples/fake-engine')

/** What an engine does in one turn. See `crates/flab-runner/tests/fake_agent/agent.rs`. */
export type Step =
  | { say: string }
  | { run: string }
  | { cost: number }
  | { flab: [string, object] }
  /** The same, without saying what came back. */
  | { flab_quietly: [string, object] }
  /** The same as a step of the conversation, with its words and pictures. */
  | { flab_shown: [string, object] }
  | { send: [method: string, params: object] }
  | { busy: boolean }
  /** Asks for permission to do this, and doesn't wait. */
  | { request: object }
  /** The same with other options than ACP's three kinds, or fewer. */
  | { request_with: [call: object, options: string[]] }
  | { form: Record<string, object> }
  /** The same, with its question. */
  | { question: [question: string, fields: Record<string, object>] }
  /** Waits for the answer to one of them, and says what it was. */
  | 'answered'
  | { take_back: number }
  | { think: number }
  /** Ends the turn, and goes on with the next steps in the background. */
  | 'end_turn'
  | 'until_cancelled'
  /** Says that it is OpenCode, which can be asked to close a subagent, and stops one that is closed. */
  | { closes: object }
  /** Until so many of them were closed. */
  | { until_closed: number }
  /** Until so many messages were added to the turn. It needs `busy` before. */
  | { until_added: number }
  /** Works without a sign until this file is there. */
  | { until_exists: string }
  | { fail: string | object }
  /** Ends in the middle of the turn. */
  | { exit: number }
  /** Neither ends the turn nor hears a “Stop”. */
  | 'hang'
export type Turns = Step[][]

export const write = (text: string): Step => ({ run: `echo ${text} > answer` })
export const approve = (times: number): Turns =>
  Array.from({ length: times }, () => [{ say: 'Looks good.\n\nOutcome: approved' }])

const factory = `name: feature
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
`

export interface Options {
  builder?: Turns
  reviewer?: Turns
  /** Makes tools when somebody asks for one. Without it, that would be a real engine. */
  maker?: Turns
  /** The engine for conversations. Without it, that would be a real one. */
  talk?: Turns
  /** Without them, there is a data folder and nothing else. */
  products?: string[]
  factory?: string
}

export interface Server {
  url: string
  port: string
  pid: number | undefined
  /** Ends it the normal way: it exits by itself when its stdin closes. */
  stop(): Promise<void>
}

export class Bench {
  readonly folder: string
  /** More variables for everything that the bench starts. */
  variables: NodeJS.ProcessEnv = {}
  #servers = new Set<Server>()
  #more: (() => Promise<void>)[] = []
  /** How each `flab serve` of this bench is doing, and what it complained. */
  #served: (() => string)[] = []

  private constructor(folder: string) {
    this.folder = folder
  }

  static async create(options: Options = {}): Promise<Bench> {
    for (const file of [program, engine]) {
      if (!existsSync(file)) throw new Error(`${file} is missing. Run: pnpm build:core`)
    }
    const bench = new Bench(await realpath(await mkdtemp(join(tmpdir(), 'flab-ui-'))))
    bench.#fill(options)
    return bench
  }

  #fill({
    builder = [[write('right')]],
    reviewer = approve(1),
    maker = [],
    talk = [],
    ...options
  }: Options) {
    const products = options.products ?? ['shop']
    mkdirSync(this.path('home'), { recursive: true })
    mkdirSync(this.data, { recursive: true, mode: 0o700 })
    if (products.length === 0) return
    this.write('flab/factories/feature/factory.yaml', options.factory ?? factory)
    for (const worker of ['builder', 'reviewer']) {
      this.write(
        `flab/factories/feature/workers/${worker}.md`,
        `---\nengine: ${worker}\nmodel: fake/m\n---\nYou are the ${worker}.\n`,
      )
    }
    const commit = this.#init('flab')
    for (const product of products) {
      this.write(`${product}/greeting.txt`, 'hello\n')
      this.#init(product)
      this.write(
        `flab/products/${product}/product.yaml`,
        `name: ${product}\nrepositories: [example.com/${product}]\nfactory: feature@${commit}\n` +
          `checks: { test: 'cat answer; grep -q right answer' }\n`,
      )
    }
    this.settings({
      flab_repository: this.path('flab'),
      repositories: Object.fromEntries(
        products.map((product) => [`example.com/${product}`, this.path(product)]),
      ),
      engines: {
        builder: this.engine('builder', builder),
        reviewer: this.engine('reviewer', reviewer),
        maker: this.engine('maker', maker),
        opencode: this.engine('talk', talk),
      },
      // It ends soon, so that no test waits for it.
      idle_minutes: 0.005,
      tool_maker: { engine: 'maker' },
    })
  }

  /** The command of an engine that follows this script. */
  engine(name: string, turns: Turns) {
    return [engine, this.path(`${name}.json`), JSON.stringify(turns)]
  }

  /**
   * A step that waits until the file `name` is there, for a run that has to stay where it is. It
   * ends by itself, so nothing is left behind if a test fails.
   */
  static until = (name: string): Step => ({
    run: `for i in $(seq 1500); do test -e "$HOME/../${name}" && break; sleep 0.02; done`,
  })

  /** Lets such a step go on. */
  let(name: string) {
    this.write(name, '')
  }

  /** Whether there is something at this path. */
  exists(path: string) {
    return existsSync(path)
  }

  path(name: string) {
    return join(this.folder, name)
  }

  get data() {
    return this.path('home/data/flab')
  }

  write(name: string, text: string) {
    mkdirSync(dirname(this.path(name)), { recursive: true })
    writeFileSync(this.path(name), text)
  }

  /** Only its owner may read it, as a file with a token has to be. */
  private(name: string) {
    chmodSync(this.path(name), 0o600)
  }

  executable(name: string) {
    chmodSync(this.path(name), 0o755)
  }

  /** A program that Flab and its tools find before the one of this computer with the same name. */
  program(name: string, script: string) {
    this.write(`programs/${name}`, `#!/bin/bash\n${script}`)
    chmodSync(this.path(`programs/${name}`), 0o755)
  }

  /**
   * Makes a test see the same engines on every computer: an OpenCode that only stands in, and no
   * Claude Code, see `FLAB_CLAUDE` in `env`. Without it, settings that name no `opencode` would find
   * the one of this computer, or none. A test of a computer without it removes `programs/opencode`.
   */
  standIn() {
    this.program('opencode', `exec '${engine}' '${this.path('opencode.json')}' '[]'\n`)
  }

  settings(settings: object) {
    writeFileSync(join(this.data, 'settings.json'), JSON.stringify(settings))
  }

  /** Changes some of the settings, and leaves the others. */
  changeSettings(changes: object) {
    const settings = JSON.parse(readFileSync(join(this.data, 'settings.json'), 'utf8'))
    this.settings({ ...settings, ...changes })
  }

  #init(name: string) {
    this.git(name, 'init', '--quiet', '--initial-branch=main')
    return this.commit(name)
  }

  commit(name: string) {
    this.git(name, 'add', '.')
    this.git(name, 'commit', '--quiet', '--message=Work')
    return this.git(name, 'rev-parse', 'HEAD')
  }

  git(name: string, ...args: string[]) {
    return execFileSync('git', args, {
      cwd: this.path(name),
      env: this.env,
      encoding: 'utf8',
    }).trim()
  }

  /** Without the settings of whoever runs the tests, and with a home folder of its own. */
  get env(): NodeJS.ProcessEnv {
    const kept = Object.entries(process.env).filter(
      ([name]) => !/^(FLAB_|OPENCODE|GIT_)/.test(name),
    )
    const folders = ['DATA', 'CONFIG', 'CACHE', 'STATE'].map((kind) => [
      `XDG_${kind}_HOME`,
      this.path(`home/${kind.toLowerCase()}`),
    ])
    const people = ['AUTHOR', 'COMMITTER'].flatMap((role) => [
      [`GIT_${role}_NAME`, 'Someone'],
      [`GIT_${role}_EMAIL`, 'someone@example.com'],
    ])
    return {
      ...Object.fromEntries([...kept, ...folders, ...people]),
      HOME: this.path('home'),
      PATH: `${this.path('programs')}:${process.env.PATH}`,
      GIT_CONFIG_GLOBAL: '/dev/null',
      GIT_CONFIG_SYSTEM: '/dev/null',
      // No test ever opens a real browser. There is no program with this name.
      FLAB_BROWSER: this.path('no-browser'),
      FLAB_LOOK_BROWSER: '',
      // Nor a window of the desktop app, or a folder dialog, on somebody's screen.
      FLAB_APP: '',
      DISPLAY: undefined,
      WAYLAND_DISPLAY: undefined,
      // Nor a notification.
      DBUS_SESSION_BUS_ADDRESS: 'unix:path=/nonexistent',
      // Nor a real Claude Code.
      FLAB_CLAUDE: '',
      ...this.variables,
    }
  }

  /** Runs a command of `flab` and gives back its JSON. */
  // biome-ignore lint/suspicious/noExplicitAny: each command has its own answer
  async flab(...args: string[]): Promise<any> {
    const options = { env: this.env, cwd: this.path('home') }
    const { stdout } = await promisify(execFile)(program, [...args, '--json'], options)
    return JSON.parse(stdout)
  }

  /** Runs a command that only prints for a person, so it has no `--json`. */
  async flabPrints(...args: string[]): Promise<void> {
    await promisify(execFile)(program, args, { env: this.env, cwd: this.path('home') })
  }

  /** Starts a run with a command, and gives back its id. */
  async start(text = 'Answer right', product = 'shop'): Promise<string> {
    return (await this.flab('run', product, text)).ref.id
  }

  /** Starts a conversation with a command, and gives back its id. One about a product has a private copy. */
  async talk(text = 'Why is it wrong?', product?: string): Promise<string> {
    const about = product ? ['--product', product] : []
    return (await this.flab('talk', text, '--no-wait', ...about)).ref.id
  }

  async waitFor(run: string, state: string) {
    const now = async () => {
      const { state, result } = await this.flab('show', run)
      return result ?? state
    }
    await expect.poll(now, { timeout: 20_000 }).toBe(state)
  }

  /** `flab serve` with the built page, on a free port or on the same one as before. */
  async serve(port = '0', tools = [join(ui, 'tests/tools')], more: string[] = []): Promise<Server> {
    const args = ['serve', `--port=${port}`, '--until-stdin-closes', '--json', ...more]
    args.push(`--ui=${ui}`, ...tools.map((folder) => `--tools=${folder}`))
    const process = spawn(program, args, {
      env: this.env,
      cwd: this.path('home'),
      stdio: ['pipe', 'pipe', 'pipe'],
    })
    let complaints = ''
    process.stderr.on('data', (data: Buffer) => {
      complaints = (complaints + data).slice(-20_000)
    })
    this.#served.push(() => {
      const { pid, exitCode, signalCode } = process
      const runs = exitCode === null && signalCode === null
      const state = runs ? 'still runs' : `ended with code ${exitCode}, signal ${signalCode}`
      return `flab serve, process ${pid}, ${state}.\n${complaints || 'It wrote nothing to stderr.'}`
    })
    const line = await firstLine(process, 'flab serve')
    const url = JSON.parse(line).url.replace('127.0.0.1', 'localhost')
    const ended = new Promise<void>((resolve) => process.once('exit', () => resolve()))
    const server: Server = {
      url,
      port: new URL(url).port,
      pid: process.pid,
      stop: () => {
        this.#servers.delete(server)
        process.stdin?.end()
        return ended
      },
    }
    this.#servers.add(server)
    return server
  }

  /** For a test that failed. */
  report() {
    return this.#served.map((served) => served()).join('\n\n')
  }

  /** `flab serve --safe`, with the built page. */
  serveSafe(): Promise<Server> {
    return this.serve('0', [], ['--safe'])
  }

  /** A new link from `flab open`, which signs in one page. */
  async link(): Promise<string> {
    return (await this.flab('open', '--no-browser')).url
  }

  /** Opens Flab the way a person does. It begins with Today. */
  async openToday(page: Page) {
    await page.goto(await this.link())
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  }

  /** Opens Flab where the runs are, in a page that never showed anything else. */
  async open(page: Page) {
    await this.openToday(page)
    await goToRuns(page)
    await page.reload()
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  }

  /** The ids of all runs, however they were started. */
  #runs() {
    const folder = join(this.data, 'runs')
    return existsSync(folder) ? readdirSync(folder).filter((name) => !name.startsWith('.')) : []
  }

  /** Lets everything end by itself before the folder goes away. */
  async close() {
    for (const name of ['go', 'end', 'one', 'two']) this.let(name)
    for (const run of this.#runs()) {
      const active = async () =>
        ['running', 'queued'].includes((await this.flab('show', run)).state)
      await expect.poll(active, { timeout: 20_000 }).toBe(false)
    }
    // First, so that no page that is still open sends something after the look at it.
    await Promise.all([...this.#servers].map((server) => server.stop()))
    const { conversations } = await this.flab('conversations')
    for (const { ref } of conversations) {
      // A message that was just sent waits before its runner is there, and that one would find its
      // folder gone.
      const active = async () => {
        const { runner, waiting = [], held, closing } = await this.flab('show', ref.id)
        return runner || (waiting.length > 0 && !held && !closing)
      }
      const hasEnded = (timeout: number) => expect.poll(active, { timeout }).toBe(false)
      // A test that failed can leave one that waits for a person, and it would wait forever.
      const { state } = await this.flab('show', ref.id)
      if (state === 'asking') await this.flab('stop', ref.id)
      // It can finish between the look and the "Stop", which then has nothing to stop.
      await hasEnded(5_000).catch(() =>
        this.flab('stop', ref.id).catch((error: Error) => {
          if (!error.message.includes('nothing works')) throw error
        }),
      )
      // A message whose runner never came was taken back by that "Stop", or has nobody to send it.
      const runs = async () => (await this.flab('show', ref.id)).runner
      await expect.poll(runs, { timeout: 20_000 }).toBe(false)
    }
    await Promise.all(this.#more.map((end) => end()))
    // A run can be said to wait or to have ended while its runner still writes into its folder. The
    // runner holds a lock until it is gone. Listed again, for those that began meanwhile.
    for (const run of this.#runs()) {
      const lock = join(this.data, 'runs', run, 'lock')
      await expect.poll(() => isHeld(lock), { timeout: 20_000 }).toBe(false)
    }
    await rm(this.folder, { recursive: true, force: true })
  }

  /** A fake model for the real OpenCode. Gives back whether OpenCode is installed. */
  async openCode(script: ({ text: string } | { tool: [string, object] })[]): Promise<boolean> {
    // This test wants the real one.
    rmSync(this.path('programs/opencode'), { force: true })
    try {
      execFileSync('opencode', ['--version'], { env: this.env, stdio: 'ignore' })
    } catch {
      return false
    }
    const model = spawn(join(target, 'debug/examples/fake-model'), [JSON.stringify(script)], {
      env: this.env,
      stdio: ['pipe', 'pipe', 'inherit'],
    })
    this.write('home/config/opencode/opencode.json', await firstLine(model, 'The fake model'))
    const ended = new Promise<void>((resolve) => model.once('exit', () => resolve()))
    this.#more.push(() => {
      model.stdin?.end()
      return ended
    })
    return true
  }

  /** The database that has the links, the keys and the events. */
  database(change: string) {
    const db = new DatabaseSync(join(this.data, 'flab.db'))
    db.exec('PRAGMA busy_timeout = 5000')
    db.exec(change)
    db.close()
  }

  /** Makes a conversation look as if its runner had gone in the middle of the last turn. */
  cutLastTurn(id: string) {
    const file = join(this.data, 'conversations', id, 'events.jsonl')
    const lines = readFileSync(file, 'utf8').split('\n')
    const end = lines.findLastIndex((line) => line.includes('"type":"turn.ended"'))
    writeFileSync(file, `${lines.slice(0, end).join('\n')}\n`)
  }

  /** Makes a waiting run look as if its runner had ended after the first stage. */
  cutAfterFirstStage(run: string) {
    const folder = join(this.data, 'runs', run)
    const file = join(folder, 'events.jsonl')
    const lines = readFileSync(file, 'utf8').split('\n')
    const end = lines.findIndex((line) => line.includes('"stage.finished"'))
    writeFileSync(file, `${lines.slice(0, end + 1).join('\n')}\n`)
    // The new runner makes this evidence itself.
    rmSync(join(folder, 'evidence/2'), { recursive: true })
  }
}

/** Whether a program holds the lock on this file. Looking takes it for a moment, as Flab does. */
async function isHeld(file: string): Promise<boolean> {
  if (!existsSync(file)) return false
  try {
    await promisify(execFile)('flock', ['--shared', '--nonblock', file, 'true'])
    return false
  } catch (error) {
    // What it ends with when the lock is taken. Anything else is a fault.
    if ((error as { code?: unknown }).code === 1) return true
    throw error
  }
}

/** The first line that a program writes. If it ends before one, the error says what it complained. */
function firstLine(child: ChildProcess, name: string): Promise<string> {
  let complaints = ''
  // Shown as before, and the end of it is kept for the error.
  child.stderr?.on('data', (data: Buffer) => {
    process.stderr.write(data)
    complaints = (complaints + data).slice(-4_000)
  })
  return new Promise((resolve, reject) => {
    createInterface({ input: child.stdout as NodeJS.ReadableStream }).once('line', resolve)
    // "close" comes after all that it wrote, "exit" can come before.
    child.once('close', (code) => reject(new Error(`${name} ended with ${code}: ${complaints}`)))
  })
}
