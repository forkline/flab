import type {
  ActionResult,
  Asker,
  Day,
  EvidenceRef,
  Factory,
  FactorySummary,
  PlanStage,
  Product,
  Ref,
  Run,
  RunStage,
  Usage,
  Visit,
  Work,
  WorkChange,
} from '@forkline/flab-tool'
import { answer } from '@forkline/flab-tool/query'
import { dateOf, startOfDay } from '@forkline/flab-tool/when'
import { type Listener, type Made, Refusal, type Source, type Started } from './api.ts'
import { noTalks } from './talk/source.ts'

const ref = <K extends string>(kind: K, id: string): Ref<K> => ({ connection: 'local', kind, id })

type Body = { about: DistributiveOmit<EvidenceRef, keyof Ref>; text: string | (() => string) }
type DistributiveOmit<T, K extends PropertyKey> = T extends unknown ? Omit<T, K> : never

const evidence: Record<string, Body> = {
  'receipt-1': diff(receiptPatch('Math.round(cents)')),
  'receipt-2': diff(receiptPatch('roundHalfEven(cents)')),
  'large-diff': diff(() => largePatch(50_000)),
  'test-failed': check(
    'test',
    'failed',
    8.4,
    `running 214 tests
...
receipt::total_rounds_half_to_even ... FAILED

expected 1234 cents, got 1235
  at src/receipt.test.ts:41:18

213 passed, 1 failed`,
  ),
  'test-passed': check('test', 'passed', 8.1, '214 passed'),
  'lint-passed': check('lint', 'passed', 1.9, 'No problems found'),
  'e2e-unknown': check('e2e', 'unknown', undefined, 'The check never reported a result.'),
}

function diff(text: Body['text']): Body {
  return { about: { type: 'diff' }, text }
}

function check(
  name: string,
  status: 'passed' | 'failed' | 'unknown',
  seconds: number | undefined,
  text: string,
): Body {
  return { about: { type: 'check', name, status, seconds }, text }
}

const usage = (seconds: number, input?: number, output?: number, usd?: number): Usage => ({
  tokens: input === undefined || output === undefined ? null : { input, output },
  cost: usd === undefined ? null : { amount: usd, currency: 'USD' },
  incomplete: false,
  seconds,
})

const visit = (
  stage: string,
  outcome: string | undefined,
  used: Usage | undefined,
  ids: string[] = [],
  more: Partial<Visit> = {},
): Visit => ({
  stage,
  state: outcome ? 'finished' : 'waiting',
  outcome,
  seconds: used?.seconds,
  usage: used,
  evidence: ids.map((id) => ({
    ...ref('flab/evidence', id),
    ...(evidence[id] as Body).about,
  })) as EvidenceRef[],
  ...more,
})

const worker = (
  name: string,
  worker: string,
  checks: string[],
  next: Record<string, string>,
): RunStage => ({
  name,
  type: 'worker',
  worker,
  engine: 'opencode',
  model: 'example/large',
  checks,
  next: routes(next),
})
const routes = (next: Record<string, string>) =>
  Object.entries(next).map(([outcome, to]) => ({ outcome, to }))

const feature: Pick<Run, 'factory' | 'start' | 'stages'> = {
  factory: `feature@4f1c2ab${'0'.repeat(33)}`,
  start: 'build',
  stages: [
    worker('build', 'builder', ['test', 'lint'], { passed: 'review', failed: 'build' }),
    worker('review', 'reviewer', [], { approved: 'ship', changes: 'build' }),
    {
      name: 'ship',
      type: 'ask',
      question: 'Accept this change?',
      next: routes({ accept: 'done', reject: 'build' }),
    },
  ],
}

const sampleText = `name: feature
start: build
stages:
  build: { worker: builder, checks: [test, lint], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
`

const planned = (
  name: string,
  line: number,
  does: 'work' | 'ask',
  more: Partial<PlanStage>,
  next: Record<string, string>,
): PlanStage => ({
  name,
  from: line,
  to: line,
  does,
  roles: [],
  gates: [],
  visits: 3,
  next: Object.entries(next).map(([on, to]) => ({ on, to, line })),
  ...more,
})

const sampleFactory: Factory = {
  ref: ref('flab/factory', 'feature'),
  name: 'feature',
  commit: `4f1c2ab${'0'.repeat(33)}`,
  file: 'factories/feature/factory.yaml',
  text: sampleText,
  base: 'sample',
  changed: false,
  plan: {
    start: 'build',
    complete: true,
    limits: { visits: 3 },
    stages: [
      planned(
        'build',
        4,
        'work',
        { roles: ['builder'], gates: ['test', 'lint'] },
        { passed: 'review', failed: 'build' },
      ),
      planned('review', 5, 'work', { roles: ['reviewer'] }, { approved: 'ship', changes: 'build' }),
      planned(
        'ship',
        6,
        'ask',
        { question: 'Accept this change?' },
        { accept: 'done', reject: 'build' },
      ),
    ],
  },
  problems: [],
  workers: {
    builder: { engine: 'opencode', model: 'example/large' },
    reviewer: { engine: 'opencode', model: 'example/large' },
  },
  revision: 0,
  draft: null,
}

const sampleFactorySummary: FactorySummary = {
  ref: sampleFactory.ref,
  name: sampleFactory.name,
  commit: sampleFactory.commit as string,
  stages: 3,
  problems: 0,
  changed: false,
  draft: false,
}

const you: Asker = { who: 'person', through: 'page' }
const command: Asker = { who: 'account', through: 'command' }
const nothing = {
  problems: [],
  answers: [],
  resumed: [],
  branch: null,
  unknown: [],
  warning: [],
  context: [],
}

function sampleRuns(): Record<string, Run> {
  return {
    receipt: {
      ...nothing,
      ...feature,
      ref: ref('flab/run', 'receipt'),
      title: 'Receipt total is one cent off',
      state: 'waiting',
      question: {
        id: 1,
        about: 'stage',
        stage: 'ship',
        text: 'Accept this change?',
        options: ['accept', 'reject'],
      },
      product: 'billing',
      commit: `91be07d${'0'.repeat(33)}`,
      created: '2026-12-23T09:12:00Z',
      started_by: you,
      usage: usage(534, 412_300, 18_240, 1.87),
      visits: [
        visit('build', 'failed', usage(312, 182_100, 9_020, 0.84), [
          'receipt-1',
          'test-failed',
          'lint-passed',
        ]),
        visit(
          'build',
          'passed',
          usage(148, 141_800, 6_110, 0.63),
          ['receipt-2', 'test-passed', 'lint-passed'],
          { said: ['Ties now round to the **even** cent, once, on the final amount.'] },
        ),
        visit('review', 'approved', usage(74, 88_400, 3_110, 0.4), ['receipt-2'], {
          said: ['The rounding rule is in one place now, and a test covers a tie.'],
          operations: [
            { at: '2026-12-23T09:20:30Z', operation: 'read_run' },
            { at: '2026-12-23T09:20:41Z', operation: 'read_evidence', target: 'receipt-2' },
          ],
        }),
        visit('ship', undefined, undefined, ['receipt-2']),
      ],
    },
    currency: {
      ...nothing,
      ...feature,
      ref: ref('flab/run', 'currency'),
      title: 'Split the currency module by region',
      state: 'finished',
      result: 'succeeded',
      product: 'billing',
      commit: `c03d5e8${'0'.repeat(33)}`,
      created: '2026-12-22T14:03:00Z',
      started_by: command,
      ended: '2026-12-22T15:20:00Z',
      usage: usage(4_250, 2_904_000, 311_500),
      visits: [
        visit('build', 'passed', usage(3_840, 2_610_000, 302_100), [
          'large-diff',
          'test-passed',
          'lint-passed',
          'e2e-unknown',
        ]),
        visit('review', 'approved', usage(410, 294_000, 9_400), ['large-diff']),
        visit('ship', 'accept', undefined, ['large-diff'], {
          answer: { answer: 'accept', by: you },
        }),
      ],
      answers: [
        {
          question: {
            id: 1,
            about: 'stage',
            stage: 'ship',
            text: 'Accept this change?',
            options: ['accept', 'reject'],
          },
          answer: 'accept',
          by: you,
          at: '2026-12-22T15:20:00Z',
        },
      ],
      branch: {
        name: 'flab/split-the-currency-module-by-region',
        commit: `7aa10f3${'0'.repeat(33)}`,
      },
    },
    dependencies: {
      ...nothing,
      ref: ref('flab/run', 'dependencies'),
      title: 'Update dependencies',
      state: 'finished',
      result: 'failed',
      product: 'billing',
      factory: `update-dependencies@c03d5e8${'0'.repeat(33)}`,
      start: 'update',
      stages: [worker('update', 'updater', ['test'], { passed: 'done', failed: 'stopped' })],
      commit: `7aa10f3${'0'.repeat(33)}`,
      created: '2026-12-21T06:00:00Z',
      ended: '2026-12-21T06:02:00Z',
      usage: usage(95),
      visits: [visit('update', 'failed', usage(95), ['test-failed', 'lint-passed'])],
    },
  }
}

/** Around today, so that something is always due. */
function sampleWork(): Work[] {
  const day = (days: number) => {
    const at = new Date(Date.now() + days * 86_400_000)
    return new Intl.DateTimeFormat('sv').format(at)
  }
  const item = (id: string, text: string, more: Partial<Work>): Work => ({
    ref: ref('flab/work', id),
    title: text.split('\n')[0] as string,
    text,
    state: 'open',
    created: '2026-12-22T09:00:00Z',
    created_by: you,
    revision: 1,
    problems: [],
    ...more,
  })
  return [
    item(
      'receipt',
      'Receipt total is one cent off\n\nA customer in Lisbon paid 12.34 and got 12.35.',
      {
        product: 'billing',
        next_step: 'Look at the change',
        source: {
          kind: 'tickets/ticket',
          id: 'acme/shop#318',
          url: 'https://github.com/acme/shop/issues/318',
        },
      },
    ),
    item('certificate', 'Renew the certificate of the shop', {
      look_again: day(0),
      created: '2026-12-21T09:00:00Z',
    }),
    item('currency', 'Split the currency module by region', {
      product: 'billing',
      closing_suggested_by: ref('flab/run', 'currency'),
      created: '2026-12-20T09:00:00Z',
    }),
    item('contract', 'Agree on the new price of the payment provider', {
      waiting_for: { type: 'person', name: 'Kim' },
      look_again: day(5),
      created: '2026-12-19T09:00:00Z',
    }),
    item('dependencies', 'Update dependencies', {
      product: 'billing',
      state: 'closed',
      created: '2026-12-18T09:00:00Z',
    }),
  ]
}

/** The daily file, as if it were for today. */
function sampleDay(): Day {
  const date = dateOf(Date.now())
  const at = (hours: number, minutes = 0) =>
    new Date(startOfDay(Date.now()) + (hours * 60 + minutes) * 60_000).toISOString()
  const task = (title: string, done = false) => ({
    ref: ref('flab/day', `${date}/${title}`),
    title,
    done,
  })
  return {
    ref: ref('flab/day', date),
    date,
    state: 'ready',
    agenda: [
      { title: 'Standup', start: at(10), end: at(10, 15) },
      { title: 'Prices with Kim', start: at(15, 30) },
    ],
    tasks: [task('Ask Kim about the invoice'), task('Order new receipts paper', true)],
    has_agenda: true,
    has_tasks: true,
    left_out: 0,
  }
}

/** What a query can ask about a run, as `run_fields` in the core has it. */
function fieldsOf(run: Run): Record<string, unknown> {
  const [factory, version = ''] = run.factory?.split('@') ?? []
  const { tokens, cost, seconds, incomplete } = run.usage
  const total = tokens ? tokens.input + tokens.output : undefined
  const known = <T>(value: T) => (incomplete ? undefined : value)
  return {
    id: run.ref.id,
    title: run.title,
    state: run.result ?? run.state,
    product: run.product,
    factory,
    factory_version: factory && `${factory}@${version.slice(0, 7)}`,
    started: run.created,
    ended: run.ended,
    cost: known(cost ?? (total === 0 ? 0 : undefined)),
    currency: cost?.currency,
    tokens: known(total),
    seconds: known(seconds),
  }
}

/** Sample data. `delay` in milliseconds makes every read slower. */
export function sampleSource(delay = 0): Source {
  const runs = sampleRuns()
  const listeners = new Set<Listener>()
  const keys = new Map<string, Ref>()
  const works = new Map(sampleWork().map((work) => [work.ref.id, work]))
  for (const [id, work] of works) {
    const run = runs[id]
    if (run) runs[id] = { ...run, work: work.ref }
  }

  const newest = () =>
    Object.values(runs).toSorted((a, b) => (b.created ?? '').localeCompare(a.created ?? ''))
  const products = (): Product[] => [
    {
      ref: ref('flab/product', 'billing'),
      name: 'billing',
      factory: 'feature@4f1c2ab',
      repository_known: true,
      problems: [],
      runs: newest().map((run) => run.ref),
    },
  ]
  const wait = () => (delay ? new Promise((resolve) => setTimeout(resolve, delay)) : undefined)

  function change(run: Run) {
    const event = run.ref.id in runs ? 'run.changed' : 'run.created'
    runs[run.ref.id] = run
    for (const listener of listeners) listener.changed(event, run.ref)
  }

  function changeWork(work: Work) {
    const event = works.has(work.ref.id) ? 'work.changed' : 'work.created'
    works.set(work.ref.id, work)
    for (const listener of listeners) listener.changed(event, work.ref)
  }

  function finish(run: Run, result: 'succeeded' | 'cancelled', more: Partial<Run> = {}) {
    const { question: _, ...rest } = run
    change({ ...rest, state: 'finished', result, ended: new Date().toISOString(), ...more })
  }

  return {
    async read(target) {
      await wait()
      const { kind, id } = target
      if (kind === 'flab/day') return sampleDay()
      const record =
        kind === 'flab/product'
          ? products().find(({ name }) => name === id)
          : kind === 'flab/run'
            ? runs[id]
            : kind === 'flab/work'
              ? works.get(id)
              : kind === 'flab/evidence'
                ? contentOf(id)
                : kind === 'flab/factory' && id === sampleFactory.name
                  ? sampleFactory
                  : undefined
      if (!record) throw new Error(`${kind} ${id} does not exist`)
      return record
    },

    async list(kind, of) {
      await wait()
      if (kind === 'flab/product') return products()
      if (kind === 'flab/run' && of?.kind === 'flab/work')
        return newest().filter(({ work }) => work?.id === of.id)
      if (kind === 'flab/run') return newest().filter((run) => !of || run.product === of.id)
      if (kind === 'flab/work')
        return [...works.values()]
          .filter((work) => of?.kind !== 'flab/work' || work.part_of === of.id)
          .toSorted((a, b) => (b.created ?? '').localeCompare(a.created ?? ''))
      if (kind === 'flab/factory') return [sampleFactorySummary]
      return []
    },

    async query(query) {
      await wait()
      if (query.from !== 'flab/run') return { rows: [], more: 0, missing: [] }
      const rows = newest().map((run) => ({ ref: run.ref, data: fieldsOf(run) }))
      const { timeZone } = Intl.DateTimeFormat().resolvedOptions()
      const moment = { now: Date.now(), timeZone }
      return answer(query, rows, moment, { sinceField: 'started', fixed: true })
    },

    dayFile: async () => ({
      date: dateOf(Date.now()),
      state: 'ready',
      settings: '/home/you/.local/share/flab/settings.json',
      path: '/home/you/notes/today.md',
    }),

    async act(by, action, target, values): Promise<ActionResult> {
      const work = works.get(target.id)
      if (target.kind === 'flab/work' && work && /close|reopen/.test(action)) {
        const { closing_suggested_by: _, ...rest } = work
        const state = action === 'flab/work.close' ? 'closed' : 'open'
        changeWork({ ...rest, state, revision: work.revision + 1 })
        return { result: 'done' }
      }
      if (action.startsWith('flab/work.'))
        return { result: 'refused', reason: 'The sample data can only be closed and opened again.' }
      const run = runs[target.id]
      const asker: Asker = by ? { who: 'tool', claimed_name: by, through: 'page' } : you
      if (!run) return { result: 'refused', reason: 'There is no such run.' }
      if (run.state === 'finished') return { result: 'refused', reason: 'It has already ended.' }
      if (action === 'flab/run.cancel') {
        finish(run, 'cancelled', { cancelled_by: asker })
        return { result: 'done' }
      }
      const { question } = run
      if (action !== 'flab/run.answer' || question?.id !== values?.question || !question)
        return { result: 'refused', reason: 'The run doesn’t wait for this answer.' }
      const answer = { answer: String(values?.answer), by: asker }
      finish(run, 'succeeded', {
        answers: [{ ...answer, question, at: new Date().toISOString() }],
        visits: run.visits.map((visit) =>
          visit.state === 'waiting'
            ? { ...visit, state: 'finished', outcome: answer.answer, answer }
            : visit,
        ),
        branch: { name: 'flab/receipt-total-is-one-cent-off', commit: `b20e7d1${'0'.repeat(33)}` },
      })
      return { result: 'done' }
    },

    runNotes: () => Promise.resolve({ notes: [], listed: 0, is_stranger: false, seen: '' }),
    async look() {
      throw new Refusal(400, 'The sample data has no repository to fetch from.')
    },

    async start({ product, text = '', work, key }): Promise<Started> {
      const known = keys.get(key)
      if (known) return { result: 'done', run: known }
      const id = `run-${keys.size + 1}`
      keys.set(key, ref('flab/run', id))
      change({
        ...nothing,
        ...feature,
        ref: ref('flab/run', id),
        title: works.get(work ?? '')?.title ?? (text.trim().split('\n')[0] as string),
        state: 'queued',
        ...(work && { work: ref('flab/work', work) }),
        product,
        commit: `91be07d${'0'.repeat(33)}`,
        created: new Date().toISOString(),
        started_by: you,
        usage: usage(0),
        visits: [],
      })
      return { result: 'done', run: ref('flab/run', id) }
    },

    // Only Flab itself reads dates, so here every line stays as it is.
    readLine: async (line) => ({ text: line }),
    async makeWork({ text, ...more }): Promise<Made> {
      const id = `work-${works.size + 1}`
      const work: Work = {
        ref: ref('flab/work', id),
        title: text.trim().split('\n')[0] as string,
        text,
        state: 'open',
        created: new Date().toISOString(),
        created_by: you,
        revision: 1,
        problems: [],
        ...more,
      }
      changeWork(work)
      return { result: 'done', work }
    },

    setProductNotes: async () => ({
      result: 'refused',
      reason: 'The sample data can’t be changed.',
    }),
    setLinks: async () => ({ result: 'refused', reason: 'The sample data can’t be changed.' }),
    notes: async () => ({ text: '', revision: 0, versions: [], problems: [] }),
    changeNotes: async () => ({ result: 'refused', reason: 'The sample data can’t be changed.' }),
    allowNotes: async () => ({ result: 'refused', reason: 'The sample data can’t be changed.' }),

    // Nothing here is kept, so tools can only read. What they store for themselves is in the browser.
    write: async () => ({ result: 'refused', reason: 'The sample data can’t be changed.' }),
    async publish() {
      throw new Error('Nobody hears events in the sample data.')
    },
    entries: async () => {
      throw new Refusal(404, 'The sample data has no conversations.')
    },
    picture: async () => {
      throw new Refusal(404, 'The sample data has no conversations.')
    },
    changes: async () => {
      throw new Refusal(404, 'The sample data has no conversations.')
    },
    news: async () => {
      throw new Refusal(404, 'The sample data has no conversations.')
    },
    published: async () => ({ events: [], last: null }),
    events: async () => [],
    load: async (tool, key) => localStorage.getItem(`sample ${tool} ${key}`),
    save: async (tool, key, json) => localStorage.setItem(`sample ${tool} ${key}`, json),

    tools: async () => ({ folder: null, tools: [], kinds: [], actions: [], problems: [] }),
    workspaces: async () => ({ workspaces: [], refused: [], problems: [] }),
    commands: {
      run: async () => ({ result: 'refused', reason: 'The sample data runs no commands.' }),
      allow: async () => ({ result: 'done' }),
      withdraw: async () => ({ result: 'done' }),
    },
    talks: noTalks,
    where: async () => null,
    async history({ id }): Promise<WorkChange[]> {
      const { created, created_by, text } = works.get(id) ?? {}
      if (!created) return []
      const fields = { text: { after: text } }
      return [{ revision: 1, at: created, type: 'work.created', by: created_by ?? you, fields }]
    },

    follow(listener) {
      listeners.add(listener)
      listener.connection('live')
      return () => void listeners.delete(listener)
    },
  }
}

function contentOf(id: string) {
  const found = evidence[id]
  if (!found) return
  const text = typeof found.text === 'string' ? found.text : found.text()
  const { about } = found
  const field = { diff: 'patch', check: 'log', log: 'text' }[about.type]
  return { ...ref('flab/evidence', id), ...about, [field]: text, size: text.length, offset: 0 }
}

function receiptPatch(rounding: string) {
  return `diff --git a/src/receipt.ts b/src/receipt.ts
index 3f1c9aa..b20e7d1 100644
--- a/src/receipt.ts
+++ b/src/receipt.ts
@@ -1,6 +1,7 @@
 import type { Line } from './line'
+import { roundHalfEven } from './rounding'
 
 export interface Receipt {
   lines: Line[]
   currency: string
 }
@@ -18,9 +19,11 @@ export function subtotal(lines: Line[]) {
   return lines.reduce((sum, line) => sum + line.price * line.quantity, 0)
 }
 
-export function total(receipt: Receipt, taxRate: number) {
-  return Math.round(subtotal(receipt.lines) * (1 + taxRate))
+/** Rounds once, on the final amount. Rounding each line first is what lost the cent. */
+export function total(receipt: Receipt, taxRate: number) {
+  const cents = subtotal(receipt.lines) * (1 + taxRate)
+  return ${rounding}
 }
 
 export function format(cents: number, currency: string) {
   return new Intl.NumberFormat('en', { style: 'currency', currency }).format(cents / 100)
diff --git a/src/rounding.ts b/src/rounding.ts
new file mode 100644
index 0000000..5a1b7c4
--- /dev/null
+++ b/src/rounding.ts
@@ -0,0 +1,6 @@
+/** Rounds a tie to the nearest even number, so ties don't always round up. */
+export function roundHalfEven(value: number) {
+  const floor = Math.floor(value)
+  if (value - floor !== 0.5) return Math.round(value)
+  return floor % 2 === 0 ? floor : floor + 1
+}
`
}

/** A believable refactoring with `count` diff lines, spread over files of 250 lines. */
export function largePatch(count: number) {
  const regions = ['europe', 'americas', 'africa', 'asia', 'oceania']
  const out: string[] = []
  for (let file = 0; file * 250 < count; file++) {
    const path = `src/currency/${regions[file % 5]}/rates-${file}.ts`
    out.push(`diff --git a/${path} b/${path}`, `--- a/${path}`, `+++ b/${path}`)
    // Every group of 5 lines is 3 unchanged, 1 removed and 1 added.
    out.push(`@@ -1,200 +1,200 @@ export const rates${file} = {`)
    for (let n = 0; n < 50; n++) {
      const rate = (((file + 1) * (n + 7)) % 997) / 100
      out.push(
        ` // ${regions[file % 5]} rate ${n}, checked against the published table`,
        ` export function convert${n}(amount: number, scale = 100): number {`,
        `-  return Math.round(amount * ${rate} * scale) / scale`,
        `+  return roundHalfEven(amount * ${rate} * scale) / scale`,
        ' }',
      )
    }
  }
  return `${out.join('\n')}\n`
}
