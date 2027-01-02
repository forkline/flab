/**
 * For each state of the conversation, a picture of the prototype and one of the real page: the same
 * size, theme and content, so that somebody can lay one over the other. The real page has a real core
 * and an engine that follows a script.
 *
 * STATES, WIDTHS and THEMES choose some, with commas between them. ONLY is `real` or `prototype`, and
 * HEIGHT what is left of a real page in the end, such as with the keyboard of a phone open.
 */
import { appendFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { type BrowserContext, chromium, expect, type Locator, type Page } from '@playwright/test'
import { toDos } from '../../shell/src/setup/todos.ts'
import { command, slot } from '../flab.ts'
import { Bench, type Step, type Turns } from './bench.ts'
import { goTo } from './forms.ts'
import { choose, field, press, strip, talk } from './talking.ts'
import { add } from './work.ts'

const list = (name: string) => process.env[name]?.split(',')
const folder = process.env.SCREENSHOTS ?? join(import.meta.dirname, '../../screenshots/window')
mkdirSync(folder, { recursive: true })
const prototype = `file://${join(import.meta.dirname, '../../../docs/design/prototypes/conversation.html')}`
const heights: Record<string, number> = { 320: 640, 390: 844, 1360: 820 }

// What the engine does

const update = (update: object): Step => ({ send: ['session/update', { sessionId: 's1', update }] })
let calls = 0
interface Call {
  title: string
  kind: string
  status?: string
  path?: string
  command?: string
  diff?: [string, string]
  text?: string
  exit?: number
}
const step = ({ title, kind, status = 'completed', ...more }: Call): Step =>
  update({
    sessionUpdate: 'tool_call',
    toolCallId: `t${++calls}`,
    title,
    kind,
    status,
    ...(more.path && { locations: [{ path: more.path }] }),
    ...(more.command && { rawInput: { command: more.command } }),
    ...(more.diff && {
      content: [
        { type: 'diff', path: more.path, oldText: more.diff[0] || null, newText: more.diff[1] },
      ],
    }),
    ...(more.text && {
      rawOutput: { output: more.text, metadata: { exit: more.exit ?? 0 } },
    }),
  })
const read = (path: string) => step({ title: `Read ${path}`, kind: 'read', path })
const lines = (...all: string[]) => all.map((line) => `${line}\n`).join('')

const wish = 'The total on a receipt is off by a cent. Find out why, and fix it.'
const plan =
  'Each line is rounded before the lines are added up. I’ll round once, at the end, and add a test for it.'
const before = lines(
  'fn total(lines: &[Line]) -> Cents {',
  '  lines',
  '    .iter()',
  '    .map(|line| round(line.price * line.count))',
  '    .sum()',
  '}',
)
const after = lines(
  'fn total(lines: &[Line]) -> Cents {',
  '  let sum = lines',
  '    .iter()',
  '    .map(|line| line.price * line.count)',
  '    .sum();',
  '  round(sum)',
  '}',
)
const test = lines(...Array.from({ length: 24 }, (_, at) => `line ${at}`))
const changed = step({
  title: 'src/money.rs',
  kind: 'edit',
  path: 'src/money.rs',
  diff: [before, after],
})
const wrote = step({
  title: 'tests/receipt_total.rs',
  kind: 'edit',
  path: 'tests/receipt_total.rs',
  diff: ['', test],
})
const begin: Step[] = [
  { say: plan },
  read('src/money.rs'),
  read('src/receipt.rs'),
  read('tests/receipt.rs'),
  changed,
  wrote,
]
const tests = 'cargo test --workspace receipt -- --nocapture'
const testing = (status: string, text?: string, exit?: number) =>
  step({
    title: 'Run the receipt tests',
    kind: 'execute',
    status,
    command: tests,
    ...(text && { text, exit }),
  })
const passed = lines(
  'running 3 tests',
  'test total_is_rounded_once ... ok',
  'test refund_matches_its_receipt ... ok',
  'test empty_receipt_is_zero ... ok',
)
const result =
  'A receipt is now rounded once, after its lines are added up. The one from the ticket gives **24.99**, as the bank does.\n\nOld receipts keep the total that they were printed with.'
const done: Step[] = [...begin, testing('completed', passed), { say: result }]
/** Files that are really there, so that Flab counts them. */
const inCopy: Step[] = [
  { run: 'mkdir -p src tests && echo round > src/money.rs && echo test > tests/receipt_total.rs' },
]
const asksFor = (command: string, title = 'Run the receipt tests'): Step => ({
  request: {
    toolCallId: `r${++calls}`,
    name: 'bash',
    kind: 'execute',
    title,
    locations: [],
    rawInput: { command, description: title },
  },
})
const long = `for file in $(git ls-files 'receipts/*.json'); do
  total=$(jq '[.lines[] | .price * .count] | add' "$file")
  printed=$(jq .total "$file")
  if [ "$total" != "$printed" ]; then
    echo "$file: $printed, and $total when it is added up"
  fi
done | sort > differences.txt
wc -l differences.txt
head -n 40 differences.txt
git status --short
cargo run --bin reprint -- --from differences.txt --dry-run
cargo run --bin reprint -- --from differences.txt --apply
git add receipts
git commit --message 'Print the receipts again'
for file in $(git ls-files 'receipts/*.html'); do
  grep --quiet 'total' "$file" || echo "$file has no total"
done >> differences.txt
if [ -s differences.txt ]; then
  cargo run --bin report -- --from differences.txt --to report.html
fi
rm -r target/reprint`
const child = (id: string, title: string, state: string): Step => ({
  send: [
    'opencode/session/child_update',
    {
      rootSessionId: 's1',
      childSessionId: id,
      parentSessionId: 's1',
      title,
      type: 'status',
      status: state,
    },
  ],
})
const asksAs = (id: string, title: string, path: string): Step => ({
  request: {
    toolCallId: `a${id}`,
    name: 'read',
    kind: 'read',
    title: path,
    locations: [{ path }],
    rawInput: { filePath: path },
    _meta: { 'opencode/child-session': { id, parentID: 's1', title } },
  },
})

// The states

interface State {
  turns: Turns
  /** Seconds since the turn began, as the clock says. */
  clock?: number
  /** Nothing is said, and the form for a new one is shown. */
  isNew?: boolean
  prepare?(bench: Bench): Promise<void> | void
  show?(page: Page, bench: Bench): Promise<void>
  /** Once, after the first turn began. */
  talks?(bench: Bench, id: string): Promise<void>
  /** Before the page is there, to say something that no engine says here. */
  routes?(page: Page, id: string): Promise<void>
  /** The first conversation of all. */
  alone?: boolean
  message?: string
  /** One's own, in place of Work. */
  workspace?: string
}

const more = 'And add it to the changelog, please'
/** A workspace of one's own, with a narrow conversation at its side. */
const morning = `title: Morning
layout:
  columns:
    - width: 8
      panels:
        - { id: runs, tool: flab/run-list, title: Runs }
    - width: 4
      panels:
        - { id: talk, tool: flab/conversation }
`

const states: Record<string, State> = {
  start: { turns: [], isNew: true, alone: true },
  new: {
    turns: [],
    isNew: true,
    prepare(bench) {
      bench.write('shop/src/money.rs', 'x'.repeat(2_000))
      bench.write('shop/notes.md', 'x'.repeat(1_000))
      bench.write('shop/greeting.txt', 'hello there\n')
    },
  },
  newown: {
    turns: [],
    isNew: true,
    async show(page) {
      await press(page, /^Where it works/).click()
      await strip(page)
        .getByRole('radio', { name: /^In my own folder/ })
        .check()
      await page.keyboard.press('Escape')
      await field(page).fill('Rename the module money to amounts')
    },
  },
  work: {
    turns: [[...begin, testing('in_progress'), 'until_cancelled']],
    clock: 42,
    async show(page) {
      await expect(talk(page).getByText('Run the receipt tests')).toBeVisible()
    },
  },
  steps: {
    turns: [
      [
        update({
          sessionUpdate: 'agent_thought_chunk',
          content: { type: 'text', text: 'Is it one line, or the sum?' },
        }),
        ...begin,
        testing(
          'failed',
          lines('test total_is_rounded_once ... FAILED', '  left: 24.98', ' right: 24.99'),
          101,
        ),
        { say: 'The test shows it: one line is still rounded on its own.' },
        'until_cancelled',
      ],
    ],
    clock: 56,
    async show(page) {
      await talk(page).locator('summary:visible', { hasText: 'Changed money.rs' }).click()
      await talk(page).locator('summary:visible', { hasText: 'Run the receipt tests' }).click()
    },
  },
  waits: {
    turns: [[...begin, testing('in_progress'), 'until_cancelled']],
    clock: 51,
    async talks(bench, id) {
      await bench.flab('talk', id, more, '--no-wait')
    },
    async show(page) {
      await expect(press(page, 'Stop and send')).toBeVisible()
    },
  },
  ask: { turns: [[...begin, asksFor(tests), 'answered']] },
  instead: {
    turns: [[...begin, asksFor(tests), 'answered']],
    async show(page) {
      await expect(press(page, 'Allow once')).toBeVisible()
      await field(page).fill('Only the tests of refunds, please')
    },
  },
  asklong: { turns: [[...begin, asksFor(long, long), 'answered']] },
  choices: {
    turns: [
      [
        ...begin,
        {
          question: [
            'How should half a cent be rounded?',
            {
              way: {
                type: 'string',
                title: 'Rounding',
                description: 'How should half a cent be rounded?',
                oneOf: [
                  {
                    const: 'Away from zero',
                    title: 'Away from zero: 0.005 becomes 0.01, as the bank does it',
                  },
                  {
                    const: 'To the even cent',
                    title: 'To the even cent: 0.005 becomes 0.00, and 0.015 becomes 0.02',
                  },
                ],
              },
              way_own: {
                type: 'string',
                title: 'Rounding, in your own words',
                _meta: { 'flab/own_words': 'way' },
              },
            },
          ],
        },
        'answered',
      ],
    ],
    async show(page) {
      await strip(page)
        .getByRole('radio', { name: /Away from zero/ })
        .check()
    },
  },
  several: {
    turns: [
      [
        ...begin,
        child('a', 'Find every rounding', 'running'),
        child('b', 'Check the refunds', 'running'),
        asksAs('a', 'Find every rounding', '/home/someone/code/tax-tables/rates.toml'),
        asksFor(tests),
        asksFor('git log --oneline -5', 'Look at the last commits'),
        'answered',
      ],
    ],
  },
  stopped: {
    turns: [[...begin, testing('in_progress'), 'until_cancelled']],
    async show(page) {
      // On the next page it has stopped already.
      const ended = talk(page).getByText('You stopped it.')
      await oneOf(press(page, 'Stop'), ended)
      if (!(await ended.isVisible())) await press(page, 'Stop').click()
      await expect(ended).toBeVisible()
    },
  },
  failed: { turns: [[...begin, { fail: 'The model’s provider didn’t answer for 5 minutes.' }]] },
  done: {
    turns: [[...inCopy, ...done]],
  },
  agents: {
    turns: [
      [
        ...begin,
        { say: 'Three agents look for other places at the same time.' },
        child('a', 'Find every rounding', 'running'),
        child('b', 'Check the refunds', 'running'),
        child('c', 'Read the tax rules', 'running'),
        child('c', 'Read the tax rules', 'completed'),
        'until_cancelled',
      ],
    ],
    clock: 50,
  },
  own: {
    turns: [[...begin, testing('in_progress'), 'until_cancelled']],
    clock: 42,
  },
  long: {
    turns: [done, done, [...begin, testing('in_progress'), 'until_cancelled']],
    clock: 42,
    async talks(bench, id) {
      for (const [at, text] of [more, 'And in the other currency?'].entries()) {
        await expect.poll(async () => (await bench.flab('show', id)).answered).toBeTruthy()
        await settled(bench, id, 'ready')
        await bench.flab('talk', id, text, '--no-wait')
        await expect.poll(async () => (await bench.flab('show', id)).turn).toBe(at + 2)
      }
    },
    async show(page) {
      await talk(page)
        .getByText('In the other currency?')
        .or(talk(page).getByRole('main'))
        .first()
        .hover()
      await page.mouse.wheel(0, -700)
      await page.waitForTimeout(300)
    },
  },
  model: {
    turns: [done],
    async routes(page, id) {
      await page.route(new RegExp(`/conversations/${id}(\\?|$)`), async (route) => {
        const heard = await route.fetch()
        const gone = 'claude-old-model'
        const held = `the engine doesn't take the model “${gone}”`
        const waiting = [{ id: 'm9', text: more, at: new Date().toISOString() }]
        const json = { ...(await heard.json()), held, waiting, chosen_model: gone }
        await route.fulfill({ response: heard, json })
      })
    },
    async show(page) {
      await expect(press(page, 'Choose a model')).toBeVisible()
    },
  },
  signin: {
    turns: [],
    isNew: true,
    async routes(page) {
      // Of an engine that only plays it, Flab doesn't know what it is.
      await page.route(/\/api\/engines$/, async (route) => {
        const heard = await route.fetch()
        const all = await heard.json()
        all.about = { ...all.about, claude: { ...all.about?.claude, kind: 'claude' } }
        await route.fulfill({ response: heard, json: all })
      })
      await page.route(/\/engines\/claude$/, (route) =>
        route.fulfill({
          json: {
            name: 'Claude Code',
            sign_in_with: 'claude',
            version: '2.0.0',
            tried: { state: 'tried', versions: ['2.0.0'] },
            signed_in: false,
          },
        }),
      )
    },
    async show(page) {
      await field(page).fill(wish)
      await expect(press(page, 'Check again')).toBeVisible()
    },
  },
  kept: {
    turns: [[...inCopy, ...done]],
    async show(page) {
      const keep = press(page, 'Commit…')
      await expect(field(page)).toBeVisible()
      await page.waitForTimeout(1_500)
      if (!(await keep.isVisible())) return
      await expect(keep).not.toHaveAttribute('aria-disabled', 'true')
      await keep.click()
      const form = page.getByRole('dialog', { name: 'Commit and push' })
      const commit = form.getByRole('button', { name: 'Commit', exact: true })
      await expect(commit).not.toHaveAttribute('aria-disabled', 'true')
      await commit.click()
      await expect(keep).toHaveCount(0)
      await form.getByRole('button', { name: 'Close' }).click()
    },
  },
  side: {
    turns: [[...begin, testing('in_progress'), 'until_cancelled']],
    clock: 42,
    async prepare(bench) {
      bench.write('flab/workspaces/morning.yaml', morning)
      bench.commit('flab')
    },
    workspace: 'morning',
  },
  item: {
    turns: [done],
    async prepare(bench) {
      await add(bench, 'Gift cards', '--product', 'shop')
      await add(bench, 'Move the images', '--product', 'shop')
      const id = await add(bench, 'Round totals once', '--product', 'shop')
      await bench.flab('change', id, '--next', 'Ship it, and tell the shop in Graz')
    },
    async show(page) {
      // On a phone they are behind the conversation.
      const all = page.getByRole('button', { name: 'All conversations' })
      if (await all.isVisible()) {
        await all.click()
        const tabs = page.getByRole('group', { name: 'Panels' })
        await tabs.getByRole('button', { name: 'Work items' }).click()
      }
      await slot(page, 'Work items')
        .locator('iframe')
        .contentFrame()
        .getByRole('button', { name: /Round totals once/ })
        .click()
      await expect(slot(page, 'Work item')).toBeVisible()
    },
  },
  list: {
    turns: [done],
    async prepare(bench) {
      await add(bench, 'Round totals once', '--product', 'shop')
      await add(bench, 'Gift cards', '--product', 'shop')
    },
    async show(page) {
      // Where there is room, it stands beside the conversation.
      const all = page.getByRole('button', { name: 'All conversations' })
      if (await all.isVisible()) await all.click()
    },
  },
}

/** One is in the page, and the other one in a frame. */
const oneOf = (...all: Locator[]) =>
  expect
    .poll(async () => (await Promise.all(all.map((one) => one.isVisible()))).includes(true))
    .toBe(true)

/** The title that a person gave it, as Flab writes that down. */
function name(bench: Bench, id: string, title: string) {
  const file = join(bench.data, 'conversations', id, 'said.jsonl')
  const count = readFileSync(file, 'utf8').trimEnd().split('\n').length
  const said = { id: `t${count}`, at: new Date().toISOString(), type: 'title', title }
  appendFileSync(file, `${JSON.stringify(said)}\n`)
}

/** Makes it look as if all of it had been this much earlier. */
function age(bench: Bench, id: string, minutes: number) {
  for (const name of ['conversation.json', 'said.jsonl', 'events.jsonl']) {
    const file = join(bench.data, 'conversations', id, name)
    const text = readFileSync(file, 'utf8').replace(
      /"(at|created)": ?"([^"]+)"/g,
      (_, name, at) => {
        return `"${name}":"${new Date(Date.parse(at) - minutes * 60_000).toISOString()}"`
      },
    )
    writeFileSync(file, text)
  }
}

const settled = async (bench: Bench, id: string, state: string) =>
  await expect
    .poll(async () => (await bench.flab('show', id)).state, { timeout: 30_000 })
    .toBe(state)

/** Five others, as somebody has them after some days. */
async function others(bench: Bench) {
  const quiet = [
    ['Why is the build slow?', 10],
    ['Pages without a title', 6],
    ['Export as CSV', 5],
  ] as const
  for (const [title, days] of quiet) {
    const { ref } = await bench.flab(
      'talk',
      title,
      '--engine',
      'quiet',
      '--product',
      'shop',
      '--no-wait',
    )
    await settled(bench, ref.id, 'ready')
    await expect.poll(async () => (await bench.flab('show', ref.id)).runner).toBe(false)
    age(bench, ref.id, days * 24 * 60)
  }
  for (const [engine, title, state] of [
    ['busy', 'Invoices in two languages', 'working'],
    ['asks', 'Rate limits for the API', 'asking'],
  ] as const) {
    const { ref } = await bench.flab(
      'talk',
      title,
      '--engine',
      engine,
      '--product',
      'shop',
      '--no-wait',
    )
    await settled(bench, ref.id, state)
  }
}

const browser = await chromium.launch({ channel: 'chromium' })
const context = (theme: string, width: number): Promise<BrowserContext> =>
  browser.newContext({
    viewport: { width, height: heights[width] ?? 820 },
    locale: 'en-GB',
    colorScheme: theme === 'night' ? 'dark' : 'light',
    ...(width < 760 && { hasTouch: true, isMobile: true }),
  })
const path = (state: string, width: number, theme: string, which: string) =>
  join(folder, `${state}-${width}-${theme}-${which}.png`)

const which = process.env.ONLY
const widths = (list('WIDTHS') ?? ['1360', '390']).map(Number)
const themes = list('THEMES') ?? ['paper', 'night']
const chosen = list('STATES') ?? Object.keys(states)

if (which !== 'real') {
  for (const theme of themes) {
    for (const width of widths) {
      const page = await (await context(theme, width)).newPage()
      for (const state of chosen) {
        await page.goto(`${prototype}?bare&state=${state}&theme=${theme}`)
        await page.evaluate(() => document.fonts.ready)
        await page.waitForTimeout(100)
        await page.screenshot({ path: path(state, width, theme, 'prototype') })
      }
      await page.context().close()
    }
  }
}

for (const state of which === 'prototype' ? [] : chosen) {
  const scene = states[state]
  if (!scene) continue
  try {
    await real(state, scene)
  } catch (error) {
    console.log(state, 'failed:', (error as Error).message.split('\n').slice(0, 6).join('\n'))
    process.exitCode = 1
  }
}
await browser.close()

/** One bench for all themes and widths of a state, so that they show the same. */
async function real(state: string, scene: State) {
  const bench = await Bench.create()
  bench.changeSettings({
    engines: {
      claude: bench.engine('talk', scene.turns),
      quiet: bench.engine('quiet', [[{ say: 'Done.' }], [{ say: 'Done.' }], [{ say: 'Done.' }]]),
      busy: bench.engine('busy', [
        [
          step({ title: 'Read invoice.de.html', kind: 'read', status: 'in_progress' }),
          'until_cancelled',
        ],
      ]),
      asks: bench.engine('asks', [[asksFor('pnpm add limiter', 'Add a package'), 'answered']]),
    },
    conversation: { engine: 'claude', model: 'sonnet' },
    idle_minutes: 0.005,
  })
  try {
    if (!scene.alone) {
      await others(bench)
      // Flab reads those that look as before no second time.
      rmSync(join(bench.data, 'flab.db'), { force: true })
    }
    await scene.prepare?.(bench)
    await bench.serve(undefined, [])
    let began = 0
    let id = ''
    if (!scene.isNew) {
      const where = state === 'own' ? ['--in-my-folder'] : []
      const made = await bench.flab(
        'talk',
        scene.message ?? wish,
        '--product',
        'shop',
        ...where,
        '--no-wait',
      )
      id = made.ref.id
      name(bench, id, 'Round totals once')
      began = Date.now()
      await expect
        .poll(async () => (await bench.flab('show', id)).turn, { timeout: 30_000 })
        .toBeGreaterThan(0)
      await scene.talks?.(bench, id)
    }
    for (const theme of themes) {
      for (const width of widths) {
        const page = await (await context(theme, width)).newPage()
        await page.addInitScript((theme) => {
          if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
        }, theme)
        if (scene.clock) await page.clock.setFixedTime(began + scene.clock * 1_000 + 600)
        // What an installed Claude Code says of itself.
        await page.route(/\/api\/engine-models$/, async (route) => {
          const heard = await route.fetch()
          const all = await heard.json()
          const models = [
            { value: 'default', name: 'Default' },
            { value: 'sonnet', name: 'Sonnet' },
            { value: 'opus', name: 'Opus' },
            { value: 'haiku', name: 'Haiku' },
          ]
          const about = { at: new Date().toISOString(), own: 'default', models }
          all.engines.claude = { usual: 'sonnet', ...all.engines.claude, ...about }
          await route.fulfill({ response: heard, json: all })
        })
        // Nothing is left to set up.
        await page.route(/\/api\/ready(\?|$)/, async (route) => {
          const heard = await route.fetch()
          const now = await heard.json()
          Object.assign(now, { flab: now.flab ?? '/home/someone/flab', missing_engines: [] })
          Object.assign(now.git, { ok: true })
          Object.assign(now.steps, { talked: true })
          for (const one of now.products) one.folder ??= '/home/someone/code/shop'
          for (const one of now.engines) one.default = one.name === 'claude'
          for (const one of ['conversation', 'tool_maker'])
            for (const its of ['engine', 'model']) now.settings.values[`${one}.${its}`].set = false
          for (const todo of toDos(now)) console.log('Left to set up:', todo.title)
          await route.fulfill({ response: heard, json: now })
        })
        await scene.routes?.(page, id)
        await page.goto(await bench.link())
        if (scene.workspace) await goTo(page, scene.workspace)
        else await command(page, 'Go to Work')
        try {
          if (id) await choose(page, /Round totals once/)
          // A phone begins at the list if there is one.
          else if (!scene.alone) await command(page, 'New conversation')
          await scene.show?.(page, bench)
        } catch (error) {
          await page.screenshot({ path: path(state, width, theme, 'failed') })
          throw error
        }
        if (process.env.HEIGHT) await page.setViewportSize({ width, height: +process.env.HEIGHT })
        await page.mouse.move(1, 1)
        // The last animation ends, and buttons that appeared count.
        await page.waitForTimeout(1_300)
        await page.screenshot({ path: path(state, width, theme, 'real') })
        console.log(state, width, theme)
        await page.context().close()
      }
    }
  } finally {
    await bench.close().catch((error) => console.log('close:', error.message))
  }
}
