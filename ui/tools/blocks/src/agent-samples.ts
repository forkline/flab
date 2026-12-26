import type { AgentRow, AgentRowState, AgentSpan } from '@forkline/flab-tool'

const start = Date.now()
/** So many minutes ago. */
const ago = (minutes: number) => start - minutes * 60_000

type More = Partial<Omit<AgentRow, 'spans'>> & {
  /** What was recorded, in minutes ago: from, and to unless it goes on. */
  worked?: [number, number?][]
  waited?: [number, number?][]
  asked?: [number, number?][]
}

const spans = (state: AgentSpan['state'], found: [number, number?][] = []): AgentSpan[] =>
  found.map(([from, to]) => ({
    state,
    from: ago(from),
    ...(to !== undefined && { to: ago(to) }),
  }))

/** An agent that began so many minutes ago, and, if it's over, ended so many minutes ago. */
function agent(
  id: string,
  parent: string | null,
  title: string,
  state: AgentRowState,
  began: number,
  ended: number | null = null,
  { worked, waited, asked, ...more }: More = {},
): AgentRow {
  const all = [...spans('working', worked), ...spans('waiting', waited), ...spans('asking', asked)]
  return {
    id,
    parent,
    title,
    state,
    started: ago(began),
    ...(ended !== null && { ended: ago(ended) }),
    ...(all.length && { spans: all }),
    ...more,
  }
}

const run = { kind: 'run' } as const
const stage = { kind: 'stage' } as const
const step = { kind: 'step' } as const

/** Three of its own, a run that works and a run that asks. */
export const four: AgentRow[] = [
  agent('f', null, 'Main agent', 'waiting', 34, null, {
    waits_for: 1,
    worked: [[34, 29]],
    waited: [[29]],
  }),
  agent('find', 'f', 'Find all callers of the old API', 'done', 32, 27),
  agent('shop', 'f', 'Move the shop', 'working', 28, null, { doing: 'Edit totals.ts' }),
  agent('tests', 'shop', 'Run the shop’s tests', 'done', 16, 12),

  agent('r1', 'f', 'Move billing to the new API', 'working', 26, null, run),
  agent('r1a', 'r1', 'design', 'done', 26, 19, { ...stage, role: 'Architect' }),
  agent('r1b', 'r1', 'build', 'working', 19, null, { ...stage, doing: 'pnpm test billing' }),
  agent('r2', 'f', 'Update the price rules', 'asking', 24, null, {
    ...run,
    asks: 'Release this?',
    worked: [[24, 9]],
    asked: [[9]],
  }),
  agent('r2a', 'r2', 'build', 'done', 24, 15, stage),
  agent('r2b', 'r2', 'review', 'done', 15, 9, stage),
]

export const twelve: AgentRow[] = [
  agent('f', null, 'Main agent', 'waiting', 52, null, {
    waits_for: 3,
    worked: [[52, 44]],
    waited: [[44]],
  }),
  agent('find', 'f', 'Find all callers of the old API', 'done', 50, 46, {
    cost: { amount: 0.06, currency: 'USD' },
  }),
  agent('shop', 'f', 'Move the shop', 'working', 43, null, {
    doing: 'Edit src/checkout/totals.ts',
  }),
  agent('tests', 'shop', 'Run the shop’s tests', 'working', 6, null, {
    doing: 'pnpm test --filter shop',
  }),
  agent('types', 'shop', 'Update the types', 'done', 36, 31),
  agent('billing', 'f', 'Move billing', 'waiting', 41, null, { waits_for: 1 }),
  agent('invoice', 'billing', 'Change the invoice export', 'asking', 30, null, {
    asks: 'May I run pnpm db:migrate on the local database?',
    worked: [[30, 21]],
    asked: [[21]],
  }),
  agent('refunds', 'billing', 'Change refunds', 'failed', 38, 27, {
    why: '3 tests still fail in refunds.spec.ts',
  }),
  agent('round', 'refunds', 'Check the rounding rules', 'unknown', 33),
  agent('mobile', 'f', 'Move the mobile app', 'starting', 1),
  {
    ...agent('docs', 'f', 'Write the migration notes', 'queued', 20),
    doing: 'Starts after the others',
    spans: [],
  },
  agent('bench', 'f', 'Measure the new API', 'stopped', 40, 34, { why: 'You stopped it' }),
  agent('smoke', 'f', 'Smoke test on the build server', 'working', 25, null, {
    doing: 'Run the end-to-end tests',
    place: 'build-server',
    seen: ago(4),
  }),

  agent('r1', 'f', 'Move the search service', 'working', 35, null, run),
  agent('r1a', 'r1', 'design', 'done', 35, 26, stage),
  agent('r1b', 'r1', 'build', 'done', 26, 11, stage),
  agent('r1c', 'r1b', 'Fix the index tests', 'done', 22, 14),
  agent('r1d', 'r1', 'review', 'working', 11, null, { ...stage, doing: 'Read index.rs' }),
  agent('r2', 'f', 'Release the price rules', 'asking', 29, null, {
    ...run,
    asks: 'Release this?',
    worked: [[29, 17]],
    asked: [[17]],
  }),
  agent('r2a', 'r2', 'build', 'done', 29, 20, stage),
  agent('r2b', 'r2', 'deploy staging', 'done', 20, 17, step),
]

const night = 14 * 60

/** Begun in the evening, asked at night, answered in the morning. */
export const overnight: AgentRow[] = [
  agent('f', null, 'Main agent', 'waiting', night + 75, null, {
    waits_for: 1,
    worked: [
      [night + 75, night + 66],
      [24, 21],
    ],
    waited: [[night + 66, 24], [21]],
  }),
  agent('find', 'f', 'Find all callers', 'done', night + 72, night + 67),
  agent('shop', 'f', 'Move the shop', 'done', night + 65, night + 31),
  agent('billing', 'f', 'Move billing', 'done', night + 64, 6, {
    worked: [
      [night + 64, night + 48],
      [22, 6],
    ],
    asked: [[night + 48, 22]],
  }),
  agent('round', 'billing', 'Check the rounding rules', 'done', 18, 9),
  agent('docs', 'f', 'Write the migration notes', 'working', 19, null, { doing: 'Edit notes.md' }),
  agent('r1', 'f', 'Move the search service', 'done', night + 60, night + 12, run),
  agent('r1a', 'r1', 'design', 'done', night + 60, night + 47, stage),
  agent('r1b', 'r1', 'build', 'done', night + 47, night + 20, stage),
  agent('r1c', 'r1', 'review', 'done', night + 20, night + 12, stage),
  agent('r2', 'f', 'Release the price rules', 'working', night + 58, null, {
    ...run,
    worked: [[night + 58, night + 39], [12]],
    asked: [[night + 39, 12]],
  }),
  agent('r2a', 'r2', 'build', 'done', night + 58, night + 39, stage),
  agent('r2b', 'r2', 'release', 'working', 12, null, { ...step, doing: 'just release' }),
]

/**
 * A foreman that delegates in all ways at once: its own subagents, a run of Flab, and tasks on
 * Forkline, each below the agent that started it. What Forkline says can be a while old.
 */
export const everything: AgentRow[] = [
  agent('f', null, 'Foreman', 'waiting', 41, null, {
    waits_for: 3,
    worked: [[41, 33]],
    waited: [[33]],
  }),
  agent('map', 'f', 'Map the old endpoints', 'done', 39, 31),
  agent('shop', 'f', 'Move the shop', 'working', 30, null, { doing: 'Edit totals.ts' }),
  agent('hooks', 'shop', 'Move the partner webhooks', 'asking', 24, null, {
    place: 'Forkline',
    asks: 'May I open a pull request against the release branch?',
    worked: [[24, 11]],
    asked: [[11]],
    seen: ago(3),
  }),
  agent('r1', 'f', 'Move billing', 'working', 29, null, run),
  agent('r1a', 'r1', 'design', 'done', 29, 20, stage),
  agent('r1b', 'r1', 'build', 'working', 20, null, { ...stage, doing: 'pnpm test billing' }),
  agent('docs', 'f', 'Update the public docs', 'working', 22, null, {
    place: 'Forkline',
    doing: 'Writes the migration guide',
    seen: ago(1 / 3),
  }),
]

const areas = [
  'cart',
  'search',
  'login',
  'profile',
  'orders',
  'stock',
  'mail',
  'reports',
  'admin',
  'help',
  'gifts',
  'taxes',
]

export const thirty: AgentRow[] = [
  agent('f', null, 'Main agent', 'waiting', 64, null, {
    waits_for: 3,
    worked: [[64, 58]],
    waited: [[58]],
  }),
  agent('survey', 'f', 'Find what has to change', 'done', 62, 55),
  ...['the services', 'the web pages', 'the jobs', 'the scripts'].map((what, at) =>
    agent(`survey${at}`, 'survey', `Look through ${what}`, 'done', 61, 59 - at),
  ),
  agent('web', 'f', 'Move the web pages', 'working', 54, null, { doing: 'Reads what came back' }),
  ...areas.map((area, at) =>
    agent(`web${at}`, 'web', `Change ${area}`, 'done', 52 - at * 3, 46 - at * 3),
  ),
  agent('webx', 'web', 'Change checkout', 'working', 9, null, { doing: 'Edit pay.svelte' }),
  agent('api', 'f', 'Move the services', 'waiting', 50),
  agent('api1', 'api', 'Change the price service', 'working', 31, null, {
    doing: 'cargo test price',
  }),
  agent('api2', 'api1', 'Fix the price tests', 'working', 7, null, { doing: 'Edit rounding.rs' }),
  agent('api3', 'api', 'Change the mail service', 'failed', 44, 28, {
    why: 'The model gave no answer',
  }),
  agent('api4', 'api', 'Change the stock service', 'asking', 40, null, {
    asks: 'May I delete the folder legacy/stock?',
    worked: [[40, 23]],
    asked: [[23]],
  }),
  agent('jobs', 'f', 'Move the nightly jobs', 'done', 53, 33),
  ...['backup', 'cleanup', 'export', 'sync'].map((job, at) =>
    agent(`job${at}`, 'jobs', `Change the ${job} job`, 'done', 51 - at * 2, 40 - at * 2),
  ),
  { ...agent('rel', 'f', 'Write the release notes', 'queued', 30), spans: [] },
  agent('r1', 'f', 'Move the mobile app', 'working', 48, null, run),
  agent('r1a', 'r1', 'design', 'done', 48, 37, stage),
  agent('r1b', 'r1', 'build', 'working', 37, null, { ...stage, doing: 'gradle test' }),
  agent('r2', 'f', 'Update the docs site', 'done', 46, 14, run),
  agent('r2a', 'r2', 'build', 'done', 46, 24, stage),
  agent('r2b', 'r2', 'review', 'done', 24, 14, stage),
]
