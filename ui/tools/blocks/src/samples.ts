import type { Block } from '@forkline/flab-tool'
import * as flab from '@forkline/flab-tool'
import { everything, four, overnight, thirty, twelve } from './agent-samples.ts'

type Sample = [caption: string, make: (place: HTMLElement) => Block<never, never>]
const usd = { format: 'money', currency: 'USD' } as const
const day = (n: number) => `2026-12-${String(n).padStart(2, '0')}`

/** Keeps the types of each block apart, and lets a list hold all of them. */
function sample<Data, Options>(
  caption: string,
  make: (place: HTMLElement) => Block<Data, Options>,
  data: Data,
): Sample {
  return [
    caption,
    (place) => {
      const block = make(place)
      block.show(data)
      return block as unknown as Block<never, never>
    },
  ]
}

const outcomes = ['succeeded', 'running', 'waiting', 'failed', 'cancelled'] as const
const factories = ['feature', 'solo', 'update', 'triage', 'migrate', 'release']
const costs = Array.from({ length: 14 }, (_, n) =>
  factories.map((factory, at) => ({
    time: day(n + 9),
    factory,
    value: at === 1 && n > 4 && n < 8 ? null : 9 - at * 1.4 + Math.sin(n * 0.9 + at * 2) * 0.8,
  })),
).flat()

const ten: flab.StagesData = {
  start: 'triage',
  stages: {
    triage: { worker: 'triager', next: { bug: 'reproduce', feature: 'design', unclear: 'ask' } },
    ask: { ask: 'What is meant here?', next: 'triage' },
    reproduce: { worker: 'builder', next: { reproduced: 'build', 'not found': 'ask' } },
    design: { worker: 'architect', next: 'build' },
    build: {
      worker: 'builder',
      checks: ['test', 'lint'],
      next: { passed: 'review', failed: 'build' },
    },
    review: { worker: 'reviewer', next: { approved: 'security', changes: 'build' } },
    security: { worker: 'security reviewer', next: { approved: 'staging', changes: 'build' } },
    staging: { run: 'just deploy staging', next: { passed: 'accept', failed: 'build' } },
    accept: { ask: 'Release this?', next: { accept: 'release', reject: 'design' } },
    release: { run: 'just release', next: { passed: 'done', failed: 'stopped' } },
  },
}

/** What each block can do beyond its shortest example. */
export const samples: Record<string, Sample[]> = {
  agents: [
    sample(
      'A foreman with all three: its own agents, a run and Forkline',
      (place) => flab.agents(place, { label: 'Agents', onSelect() {} }),
      everything,
    ),
    sample(
      'A foreman with all three, over time',
      (place) =>
        flab.agents(place, { label: 'Agents', onSelect() {}, look: 'time', selected: 'hooks' }),
      everything,
    ),
    sample(
      'Four agents and two runs',
      (place) => flab.agents(place, { label: 'Agents', onSelect() {} }),
      four,
    ),
    sample(
      'Twelve agents and two runs',
      (place) => flab.agents(place, { label: 'Agents', onSelect() {} }),
      twelve,
    ),
    sample(
      'Thirty agents and two runs, with what is over folded',
      (place) => flab.agents(place, { label: 'Agents', onSelect() {} }),
      thirty,
    ),
    sample(
      'Four agents and two runs, over time',
      (place) =>
        flab.agents(place, { label: 'Agents', onSelect() {}, look: 'time', selected: 'f' }),
      four,
    ),
    sample(
      'Twelve agents and two runs, over time',
      (place) =>
        flab.agents(place, { label: 'Agents', onSelect() {}, look: 'time', selected: 'invoice' }),
      twelve,
    ),
    sample(
      'Thirty agents and two runs, with what is over folded, over time',
      (place) =>
        flab.agents(place, { label: 'Agents', onSelect() {}, look: 'time', selected: 'api4' }),
      thirty,
    ),
    sample(
      'The same work over a night, over time',
      (place) =>
        flab.agents(place, { label: 'Agents', onSelect() {}, look: 'time', selected: 'billing' }),
      overnight,
    ),
    sample('One agent', (place) => flab.agents(place), [
      { id: '1', title: 'Fix receipt rounding', state: 'working', doing: 'Run the tests' },
    ]),
  ],
  table: [
    sample(
      '10,000 rows, with a selection',
      (place) =>
        flab.table<object>(place, {
          label: 'All runs',
          columns: [
            'title',
            { field: 'state', state: true },
            { field: 'cost', ...usd },
            { field: 'seconds', title: 'Time', format: 'duration' },
            { field: 'started', format: 'time' },
          ],
          selected: '2',
          onSelect() {},
        }),
      Array.from({ length: 10_000 }, (_, n) => ({
        id: n,
        title: `${['Fix receipt rounding', 'Retry failed webhooks', 'Export invoices as CSV'][n % 3]} ${n}`,
        state: outcomes[n % 5],
        cost: n % 7 === 3 ? null : ((n * 37) % 400) / 100,
        seconds: (n * 97) % 9_000,
        started: Date.parse('2026-12-23T10:00') - n * 700_000,
      })),
    ),
  ],
  list: [
    sample(
      'With a selection and actions',
      (place) =>
        flab.list<object>(place, {
          label: 'Needs you',
          selected: '1',
          actions: [
            { name: 'accept', title: 'Accept', when: 'ready', main: true },
            { name: 'look', title: 'Look' },
          ],
          onSelect() {},
          onAction: () => new Promise((resolve) => setTimeout(resolve, 1_000)),
        }),
      [
        { id: 1, title: 'Fix receipt rounding', note: 'All checks pass', ready: true },
        { id: 2, title: 'Promote feature v4?', note: 'Better on 2 cases, worse on 1' },
        { id: 3, title: 'Split the invoice module', note: 'Reached its limit', state: 'waiting' },
      ],
    ),
  ],
  board: [
    sample(
      'With a selection, actions and an empty column',
      (place) =>
        flab.board<object>(place, {
          label: 'Tickets',
          columns: 'progress',
          order: ['to do', 'in progress', 'needs you', 'in review', 'done'],
          tones: { 'needs you': 'attention', 'Checks failed': 'bad' },
          selected: '297',
          actions: [{ name: 'open', title: 'Open', when: 'open' }],
          onSelect() {},
          onAction: () => new Promise((resolve) => setTimeout(resolve, 1_000)),
        }),
      [
        { id: 318, title: 'The list of orders is slow', note: 'acme/shop', progress: 'to do' },
        { id: 311, title: 'Export invoices as CSV', note: 'acme/billing', progress: 'to do' },
        { id: 301, title: 'Receipts are off by a cent', progress: 'in progress', open: true },
        {
          id: 297,
          title: 'The old way to sign in still works',
          note: 'acme/shop',
          progress: 'needs you',
          state: 'Checks failed',
          open: true,
        },
        { id: 280, title: 'Update the icons', note: 'acme/shop', progress: 'done' },
        { id: 279, title: 'A card without a place', note: 'acme/shop' },
      ],
    ),
    sample(
      'More than a column can show',
      (place) => flab.board<object>(place, { label: 'All runs', onSelect() {} }),
      Array.from({ length: 1_200 }, (_, n) => ({
        id: n,
        title: `${['Fix receipt rounding', 'Retry failed webhooks', 'Export invoices as CSV'][n % 3]} ${n}`,
        note: `${factories[n % 6]}, ${(n * 7) % 50} min`,
        state: outcomes[n % 13 ? 0 : n % 5],
      })),
    ),
  ],
  number: [
    sample(
      'Compared with yesterday',
      (place) =>
        flab.number(place, { label: 'Cost today', ...usd, before: 'yesterday', better: 'lower' }),
      { value: 3.05, before: 3.6, note: 'and 2 runs with unknown cost' },
    ),
    sample(
      'Worse than yesterday',
      (place) =>
        flab.number(place, {
          label: 'Time per run',
          format: 'duration',
          before: 'yesterday',
          better: 'lower',
        }),
      { value: 960, before: 840 },
    ),
    sample('Unknown', (place) => flab.number(place, { label: 'Cost today', ...usd }), null),
  ],
  bars: [
    sample(
      'Shares of a limit',
      (place) => flab.bars(place, { label: 'Limits', limit: 'limit', ...usd }),
      [
        { name: 'Build', value: 6.1, limit: 10 },
        { name: 'Review', value: 5.4, limit: 5 },
        { name: 'Ship', value: null, limit: 5 },
      ],
    ),
    sample(
      'Groups, with a selection',
      (place) =>
        flab.bars<object>(place, {
          label: 'Cost by worker',
          group: 'factory',
          selected: 'builder',
          onSelect() {},
          ...usd,
        }),
      ['builder', 'reviewer', 'fixer', 'updater', 'triager', 'migrator', 'releaser', 'helper'].map(
        (name, n) => ({ name, value: 8 - n, factory: [...factories, 'docs', 'docs'][n] }),
      ),
    ),
  ],
  line: [
    sample(
      'Groups and a limit',
      (place) => flab.line(place, { label: 'Cost per day', group: 'factory', limit: 9, ...usd }),
      costs.filter(({ factory }) => factories.indexOf(factory) < 3),
    ),
    sample(
      'Six groups',
      (place) => flab.line(place, { label: 'Cost per day', group: 'factory', height: 260, ...usd }),
      costs,
    ),
  ],
  timeline: [
    sample(
      'Every state, a moment and a selection',
      (place) =>
        flab.timeline<object>(place, {
          label: 'Incident',
          now: '2026-12-23T12:00',
          selected: '2',
          onSelect() {},
        }),
      [
        { id: 1, title: 'Alert', start: '2026-12-23T09:12', state: 'failed' },
        {
          id: 2,
          title: 'Roll back',
          start: '2026-12-23T09:20',
          end: '2026-12-23T09:31',
          state: 'done',
        },
        {
          id: 3,
          title: 'Find the cause',
          start: '2026-12-23T09:31',
          end: '2026-12-23T11:05',
          state: 'done',
        },
        {
          id: 4,
          title: 'Try a fix',
          start: '2026-12-23T10:20',
          end: '2026-12-23T10:50',
          state: 'cancelled',
        },
        { id: 5, title: 'Fix', start: '2026-12-23T11:05', state: 'running' },
        { id: 6, title: 'Tell support', start: '2026-12-23T11:20', state: 'waiting' },
      ],
    ),
  ],
  status: [
    ...['succeeded', 'running', 'waiting', 'failed', 'cancelled'].map((word) =>
      sample(word, (place) => flab.status(place), word),
    ),
    sample(
      'Words of your own',
      (place) => flab.status(place, { tones: { Restarting: 'attention' } }),
      'Restarting',
    ),
  ],
  text: [
    sample(
      'A long answer',
      (place) => flab.text(place, { answer: true, onLink() {} }),
      `## What happened

The reviewer sent this back. Refunds still round **each line**, so a refund can differ from its receipt by one cent.

1. Round once, in \`total()\`
2. Use the same function for refunds
   - [x] receipts
   - [ ] refunds

> Ties go to the nearest even number.

| Case | Before | After |
| --- | ---: | ---: |
| 3 lines at $0.335 | $1.02 | $1.00 |
| 2 lines at $0.125 | $0.26 | $0.25 |

\`\`\`ts
const cents = lines.reduce((sum, line) => sum + line.price, 0)
\`\`\`

Read [https://example.com/rounding](https://example.com/rounding) or [the bank's page](https://example.net/a-very-different-address).
<b onclick="alert(1)">HTML stays text.</b> ![A chart](https://example.org/chart.png)`,
    ),
  ],
  log: [
    sample(
      '20,000 lines, following the end',
      (place) => flab.log(place, { label: 'A long log' }),
      Array.from(
        { length: 20_000 },
        (_, n) => `\x1b[32m${String(n).padStart(6)}\x1b[0m  receipt::case_${n} ... ok`,
      ),
    ),
  ],
  diff: [
    sample(
      'Several files',
      (place) => flab.diff(place, { label: 'Changes' }),
      Array.from(
        { length: 12 },
        (_, n) => `diff --git a/src/currency/region-${n}.ts b/src/currency/region-${n}.ts
@@ -1,4 +1,5 @@ export const rates = {
 // checked against the published table
-export function convert(amount: number, scale = 100): number {
+/** Rounds once, on the final amount. */
+export function convert(amount: number, scale = 100): number {
   return Math.round(amount * ${n}.5 * scale) / scale
 }`,
      ).join('\n'),
    ),
  ],
  form: [
    sample(
      'Every kind of field',
      (place) =>
        flab.form(place, {
          label: 'A panel',
          submit: 'Add panel',
          fields: [
            { name: 'title', required: true, hint: 'The words above the panel' },
            { name: 'show', type: 'choice', options: ['bars', 'table', 'number'] },
            { name: 'limit', label: 'Rows at most', type: 'number', min: 1, max: 100 },
            { name: 'why', label: 'What is it for?', type: 'long text' },
            { name: 'follow', label: 'Follow the selected product', type: 'yes or no' },
          ],
        }),
      { title: 'Cost by factory', show: 'bars', limit: 10, follow: true },
    ),
  ],
  stages: [
    sample('With a run on it', (place) => flab.stages(place, { label: 'feature', onSelect() {} }), {
      start: 'build',
      stages: {
        build: { worker: 'builder', checks: ['test'], next: { passed: 'review', failed: 'build' } },
        review: { worker: 'reviewer', next: { approved: 'ship', changes: 'build' } },
        ship: { ask: 'Accept this change?', next: { accept: 'done', reject: 'build' } },
      },
      visits: [
        { stage: 'build', outcome: 'failed' },
        { stage: 'build', outcome: 'passed' },
        { stage: 'review', outcome: 'approved' },
        { stage: 'ship', state: 'waiting' },
      ],
    }),
    sample('Ten stages', (place) => flab.stages(place, { label: 'everything' }), ten),
    sample(
      'Only the way that a run took',
      (place) => flab.stages(place, { label: 'Stages', selected: 1, onSelect() {} }),
      {
        visits: [
          { stage: 'build', outcome: 'failed' },
          { stage: 'build', outcome: 'passed' },
          { stage: 'review', outcome: 'approved' },
          { stage: 'ship', state: 'waiting' },
        ],
      },
    ),
  ],
}
