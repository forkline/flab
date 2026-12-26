/**
 * A foreman that works on a fake Forkline on this computer, for the tests and the pictures. It
 * answers in the shapes of the public OpenAPI file. The connector is the one that comes with Flab,
 * but for the address of its server. No test reaches another computer.
 */
import { cpSync, readFileSync, writeFileSync } from 'node:fs'
import { createServer, type IncomingMessage } from 'node:http'
import { join } from 'node:path'
import { expect, type Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import type { Bench, Step } from './bench.ts'

const connector = join(import.meta.dirname, '../../../connectors/forkline')

export const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString()

export interface Run {
  [field: string]: unknown
  id: string
  state: string
}

export const run = (id: string, state: string, more: object = {}): Run => ({
  id,
  title: 'Make the receipts add up',
  state,
  state_since: ago(2),
  created_at: ago(40),
  repository: { id: 'r1', full_name: 'acme/shop', provider: 'github' },
  runner_seconds: 1_260,
  actions: {
    can_answer: state === 'needs_you',
    can_reply: state !== 'cancelled',
    can_wake: state === 'stopped',
    can_cancel: !['cancelled', 'finished'].includes(state),
  },
  open_workers: [],
  open_launches: [],
  ...more,
})

export const worker = (id: string, title: string, status: string, more: object = {}) => ({
  task_id: id,
  first_task_id: id,
  title,
  status,
  started_at: ago(20),
  ...more,
})

export const turn = (id: string, minutes: number, more: object = {}) => ({
  task_id: id,
  n: 1,
  kind: 'reply',
  status: 'completed',
  causes: [],
  answer_truncated: false,
  created_at: ago(minutes),
  ended_at: ago(minutes - 1),
  ...more,
})

/** What an engine's record has of a direct call of Forkline's start tool, and of its answer. */
export function startCall(call: string, task?: string): Step[] {
  const send = (update: object): Step => ({
    send: ['session/update', { sessionId: 's1', update: { toolCallId: call, ...update } }],
  })
  const text = JSON.stringify(task ? { task_id: task } : { status: 'queued' })
  return [
    send({
      sessionUpdate: 'tool_call',
      name: 'forkline_start_task',
      title: 'forkline_start_task',
      status: 'pending',
    }),
    send({
      sessionUpdate: 'tool_call_update',
      status: 'completed',
      content: [{ type: 'content', content: { type: 'text', text } }],
    }),
  ]
}

export class Forkline {
  url = ''
  runs: Run[] = []
  turns: Record<string, object[]> = {}
  workers: Record<string, ReturnType<typeof worker>[]> = {}
  tasks: Record<string, object> = {}
  /** The runners of the list, which is where Forkline says the host of a repository. */
  entries: object[] = []
  runners: Record<string, object> = {}
  scopes = ['runners:read', 'runners:write', 'routines:read']
  /** The routines, with the starts and the tasks of each. */
  routines: { id: string; [field: string]: unknown }[] = []
  starts: Record<string, object[]> = {}
  routineTasks: Record<string, object[]> = {}
  /** It was asked too often, and wants to be left alone. */
  tooMany = false
  /** Every connection is closed without an answer. */
  lost = false
  /** A change arrives, and the answer to it never does. */
  unclear = false
  /** A change is closed without an answer, and does nothing. */
  vanishes = false
  /** A cancel is taken, and the run doesn't say so yet. */
  isSlow = false
  /** What the next change answers instead. */
  instead: { status: number; body: object } | undefined
  /** What was posted. */
  posted: { path: string; body: Record<string, unknown> }[] = []
  #known = new Map<string, string>()

  async start() {
    const server = createServer(async (request, response) => {
      const [status, body] = await this.#answer(request)
      if (status === 0) return void request.socket.destroy()
      const headers = { 'content-type': 'application/json', connection: 'close' }
      response.writeHead(status, status === 429 ? { ...headers, 'retry-after': '600' } : headers)
      response.end(JSON.stringify(body))
    })
    await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve))
    const address = server.address() as { port: number }
    this.url = `http://127.0.0.1:${address.port}`
    return () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections()
        server.close(() => resolve())
      })
  }

  /** The paths of the requests that arrived. */
  asked: string[] = []

  async #answer(request: IncomingMessage): Promise<[number, object]> {
    const { pathname, searchParams } = new URL(request.url ?? '/', 'http://here')
    this.asked.push(pathname)
    const chunks: Buffer[] = []
    for await (const chunk of request) chunks.push(chunk)
    if (this.lost) return [0, {}]
    if (this.tooMany) return [429, {}]
    const [, , first, id, what] = pathname.split('/').map(decodeURIComponent)
    if (request.method === 'POST') {
      const body = JSON.parse(Buffer.concat(chunks).toString() || '{}')
      this.posted.push({ path: pathname, body })
      if (this.vanishes) return [0, {}]
      const said = this.instead
      this.instead = undefined
      const answer: [number, object] = said
        ? [said.status, said.body]
        : this.#change(id ?? '', what ?? '', body)
      return this.unclear ? [0, {}] : answer
    }
    const missing: [number, object] = [404, { error: 'Not found', code: 'NOT_FOUND' }]
    if (first === 'me') return [200, { scopes: this.scopes }]
    if (first === 'events') return [200, { events: [], truncated: false }]
    if (first === 'routines') {
      if (!this.scopes.includes('routines:read')) return [403, { code: 'FORBIDDEN' }]
      if (!id) return [200, { routines: this.routines }]
      if (what === 'runs') return [200, { runs: this.starts[id] ?? [] }]
      return [200, { tasks: this.routineTasks[id] ?? [] }]
    }
    if (first === 'runners' && id !== 'list') {
      const runner = this.runners[id ?? '']
      return runner ? [200, runner] : missing
    }
    if (first === 'runners') return [200, { entries: this.entries, has_more: false }]
    const task = this.tasks[id ?? '']
    if (first === 'tasks') return task ? [200, task] : missing
    if (first !== 'foreman-runs') return missing
    if (!id) {
      const states = searchParams.get('state')?.split(',') ?? []
      // As the OpenAPI file says: only the run itself names its foreman.
      const listed = this.runs.filter(({ state }) => states.includes(state))
      return [200, { runs: listed.map(({ foreman: _, ...run }) => run) }]
    }
    const one = this.runs.find((run) => run.id === id)
    if (!one) return missing
    if (what === 'turns') return [200, { turns: this.turns[id] ?? [] }]
    if (what === 'workers') {
      const workers = this.workers[id] ?? []
      return [200, { workers, total: workers.length }]
    }
    const open = this.openWorkers(id).map(({ task_id, title, status }) => ({
      task_id,
      title,
      status,
    }))
    return [200, { ...one, open_workers: this.workers[id] ? open : one.open_workers }]
  }

  openWorkers(id: string) {
    const open = ['pending', 'claimed', 'running', 'suspended']
    return (this.workers[id] ?? []).filter(({ status }) => open.includes(status))
  }

  /** As the OpenAPI file says: one turn for a question, a key or a stop. */
  #change(id: string, what: string, body: Record<string, unknown>): [number, object] {
    const run = this.runs.find((one) => one.id === id)
    if (!run) return [404, { error: 'Not found', code: 'NOT_FOUND' }]
    const conflict = (code: string, message: string, more: object = {}): [number, object] => [
      409,
      { code, message, open_workers: [], ...more },
    ]
    if (what === 'cancel') {
      const open = this.openWorkers(id)
      if (JSON.stringify(body.expected_open_workers) !== JSON.stringify(open.map((w) => w.task_id)))
        return conflict('workers_changed', 'The open workers changed.', {
          open_workers: open,
          open_launches: run.open_launches,
        })
      if (!this.isSlow) this.set(id, 'cancelled')
      return [200, { cancelled_workers: open.map((one) => one.task_id) }]
    }
    if (run.state === 'cancelled') return conflict('cancelled', 'This run was cancelled.')
    let once: string
    if (what === 'answer') {
      once = `${id} ${body.question_id}`
      const question = run.question as { id?: string } | undefined
      if (question?.id !== body.question_id && !this.#known.has(once))
        return conflict('question_not_open', 'That question isn’t open any more.', { question })
    } else if (what === 'reply') once = `${id} ${body.idempotency_key}`
    else once = `${id} wake`
    let task = this.#known.get(once)
    if (!task) {
      task = `turn-${this.#known.size + 100}`
      this.#known.set(once, task)
      this.turns[id] ??= []
      this.turns[id].push(
        turn(task, 0, { owner_text: body.text, status: 'running', ended_at: null }),
      )
      this.set(id, 'working')
    }
    return [200, { task_id: task, delivered: 'now' }]
  }

  set(id: string, state: string, more: object = {}) {
    const one = this.runs.find((run) => run.id === id)
    if (one) Object.assign(one, run(id, state), { question: undefined, stop: undefined }, more)
    for (const turn of (this.turns[id] ?? []) as { asked_question?: { state: string } }[])
      if (turn.asked_question && state !== 'needs_you') turn.asked_question.state = 'closed'
  }
}

/** A foreman that asks, with what it did before. */
type Asking = { question?: { id: string; text: string }; [field: string]: unknown }

export function asking(fake: Forkline, more: Asking = {}) {
  const asked = more.question ?? { id: 'q1', text: 'Which database should the test use?' }
  fake.turns = {}
  fake.runs = [
    run('r1', 'needs_you', {
      question: {
        id: 'q1',
        text: 'Which database should the test use?',
        options: ['Staging', 'A copy of production'],
        about: { title: 'Change shop', answer_excerpt: 'Both work. Staging has less data.' },
      },
      open_workers: [{ task_id: 'w2', title: 'Change shop', status: 'suspended', role: 'coder' }],
      ...more,
    }),
  ]
  fake.workers.r1 = [
    worker('w1', 'Find the callers', 'completed', {
      ended_at: ago(15),
      answer_excerpt: 'Three places round each line.',
    }),
    worker('w2', 'Change shop', 'suspended', {
      pull_request: { url: 'https://github.example/acme/shop/pull/7', state: 'open', number: 7 },
    }),
  ]
  fake.tasks.w1 = {
    task_id: 'w1',
    status: 'completed',
    origin: 'foreman',
    created_at: ago(20),
    completed_at: ago(15),
    result: {
      body: '## Callers\n\n`receipt.ts`, `invoice.ts` and `export.ts` round **each line** before they add up.',
    },
  }
  fake.turns.r1 = [
    turn('t1', 38, {
      kind: 'start',
      prompt: 'The totals are one cent off. Find out why and fix it.',
      answer: 'I sent one worker to find the callers, and will change the rounding after it.',
    }),
    turn('t2', 14, {
      owner_text: 'Keep the amounts as whole cents.',
      answer: 'Done in two of three places. Before the test, I have to ask you something.',
      asked_question: { id: asked.id, text: asked.text, state: 'open' },
    }),
  ]
}

/** Writes the connector, the token and the connection into the bench. */
export function connect(bench: Bench, fake: Forkline, readToken = false) {
  const folder = 'flab/connectors/forkline'
  bench.write(`${folder}/extension.yaml`, '')
  cpSync(connector, bench.path(folder), { recursive: true })
  const change = (file: string, from: string, to: string) => {
    const path = bench.path(`${folder}/${file}`)
    const text = readFileSync(path, 'utf8')
    if (!text.includes(from)) throw new Error(`${file} has no ${from}`)
    writeFileSync(path, text.replaceAll(from, to))
  }
  change('main.ts', "'https://api.forkline.dev/v1'", `'${fake.url}/v1'`)
  change('extension.yaml', '"https://api.forkline.dev"', '"{server}"')
  change('extension.yaml', 'settings:\n', 'settings:\n  server: { title: Server }\n')
  const token = (name: string) => {
    bench.write(name, 'made-up-0123456789\n')
    bench.private(name)
    return bench.path(name)
  }
  const settings = {
    server: fake.url,
    token: token('token'),
    ...(readToken && { read_token: token('read-token') }),
  }
  bench.write(
    'flab/connections/fl.yaml',
    JSON.stringify({ uses: 'forkline', title: 'Forkline', settings }),
  )
}

/** A person who was asked, and said yes. */
export async function allow(page: Page) {
  await page.evaluate(async () => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const question = await (await fetch('/api/connections/fl/question', { headers })).json()
    const body = JSON.stringify({ content: question.content })
    await fetch('/api/connections/fl/allow', { method: 'POST', headers, body })
  })
}

/** Shows one in Flab's conversation tool, as a reload shows the one that was open. */
export async function show(page: Page, id = 'r1') {
  await page.goto(new URL('/#work', page.url()).href)
  // Written as the page goes. Before that it writes what it shows itself, and would take it back.
  await page.evaluate((id) => {
    addEventListener('pagehide', () => sessionStorage.setItem('conversation', `there fl ${id}`))
  }, id)
  await page.reload()
}

export async function openThere(page: Page, bench: Bench, id = 'r1') {
  await bench.open(page)
  await allow(page)
  await show(page, id)
  await expect(there(page)).toBeVisible()
  await expect(there(page).locator('.status')).not.toHaveText('Loading…')
}

export const there = (page: Page) =>
  slot(page, 'Conversation').getByRole('region', { name: 'Write to Forkline' })
export const box = (page: Page) => there(page).getByRole('textbox')
export const button = (page: Page, name: string | RegExp) =>
  there(page).getByRole('button', { name, exact: typeof name === 'string' })

/** Only after the first moment, in which nothing can be pressed. */
export async function press(page: Page, name: string | RegExp) {
  const one = button(page, name)
  await expect(one).not.toHaveAttribute('aria-disabled', 'true')
  await one.click()
}

export { command }
