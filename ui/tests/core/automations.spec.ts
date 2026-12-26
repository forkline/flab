/**
 * Everything that starts without the person, in one list: their own end of the day, the routines of
 * a fake Forkline and a declared line. No row says more than its source. See
 * `docs/decisions/0021-triggers-in-products.md`.
 */
import type { Page } from '@playwright/test'
import { command, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { ago, asking, connect as connectForkline, Forkline } from './there.ts'
import { addTracker, printing } from './tickets.ts'

type Box = { x: number; y: number; width: number; height: number }
const shop = 'https://github.com/acme/shop'
const pull = (number: number, state: 'open' | 'merged' | 'closed', more: object = {}) => ({
  id: `acme/shop#${number}`,
  title: `Pull request ${number}`,
  url: `${shop}/pull/${number}`,
  state: state === 'open' ? 'open' : 'closed',
  container: 'acme/shop',
  type: 'change',
  changes: [{ id: `acme/shop#${number}`, url: `${shop}/pull/${number}`, state }],
  ...more,
})

const routine = (id: string, name: string, more: object = {}) => ({
  id,
  name,
  status: 'published',
  spec: { on: { events: ['pr.opened'] }, repositories: { include: 'all' } },
  last_run: { created_at: ago(30), outcome: 'task_created' },
  ...more,
})

/** One routine for each way that a start can end. */
function routines(fake: Forkline) {
  const posted = (number: number) => ({
    posted: true,
    posted_kind: 'pull_request',
    posted_url: `${shop}/pull/${number}`,
  })
  const add = (
    id: string,
    name: string,
    run: object,
    task: object | undefined,
    more: object = {},
  ) => {
    fake.routines.push(routine(id, name, more))
    fake.starts[id] = [
      {
        created_at: ago(30),
        outcome: 'task_created',
        reason: 'Started.',
        task: { id: `t-${id}`, status: 'completed' },
        ...run,
      },
    ]
    fake.routineTasks[id] = task
      ? [{ id: `t-${id}`, status: 'completed', repository_url: shop, ...task }]
      : []
  }
  add('merged', 'Fix failing checks', {}, posted(1))
  add('closed', 'Update the changelog', {}, posted(2))
  add('open', 'Answer review comments', {}, posted(3))
  add('unseen', 'Bump the images', {}, posted(9))
  add('nothing', 'Look for dead links', {}, { posted: false })
  add(
    'failed',
    'Nightly tidy',
    {},
    { status: 'failed', posted: false, error_message: 'The runner ran out of time.' },
    { spec: { on: { schedule: { cron: '0 6 * * *' } }, repositories: { include: 'all' } } },
  )
  add(
    'skipped',
    'Triage new issues',
    { outcome: 'skipped_active', task: null, reason: 'A run for #4 is still active.' },
    undefined,
  )
  add('missing', 'Label pull requests', {}, {})
}

/** Says yes to what these connections ask, as the person does in Connections. */
async function allow(page: Page, ...names: string[]) {
  await page.evaluate(async (names) => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    for (const name of names) {
      const question = await (await fetch(`/api/connections/${name}/question`, { headers })).json()
      const body = JSON.stringify({ content: question.content })
      await fetch(`/api/connections/${name}/allow`, { method: 'POST', headers, body })
    }
  }, names)
}

async function setOwn(page: Page) {
  await page.evaluate(async () => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const time = { at: '17:30', days: ['mon', 'tue', 'wed', 'thu', 'fri'], timezone: 'UTC' }
    const body = JSON.stringify({
      message: 'a private note',
      engine: 'opencode',
      place: 'empty',
      time,
    })
    await fetch('/api/end-of-day', { method: 'POST', headers, body })
  })
}

/** The panels on the screen whose document isn't as wide as its frame. */
async function narrower(page: Page) {
  const wrong: string[] = []
  for (const frame of await page.locator('.workspace:visible iframe').all()) {
    const inside = await (await frame.elementHandle())?.contentFrame()
    const [width, document_] = await Promise.all([
      frame.evaluate((it) => it.clientWidth),
      inside?.evaluate(() => document.body.getBoundingClientRect().width),
    ])
    if (Math.abs(width - (document_ ?? 0)) > 1) {
      wrong.push(`${await frame.getAttribute('title')}: ${document_} in ${width}`)
    }
  }
  return wrong
}

/** The pictures, if somebody wants them: `PICTURES=<folder>`. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const [width, height, colorScheme] of [
    [1440, 900, 'light'],
    [390, 844, 'dark'],
  ] as const) {
    await page.setViewportSize({ width, height })
    await page.emulateMedia({ colorScheme })
    // The frames are processes of their own, and paint their new size a moment later.
    await page.waitForTimeout(1_000)
    await page.screenshot({ path: `${folder}/${name}-${width}-${colorScheme}.png` })
  }
  await page.setViewportSize({ width: 1360, height: 820 })
  await page.emulateMedia({ colorScheme: 'light' })
}

const list = (page: Page) => page.frameLocator('.workspace:visible iframe[title="Automations"]')
const row = (page: Page, title: string) =>
  list(page)
    .getByRole('list', { name: 'What starts by itself' })
    .locator('> li')
    .filter({ has: page.getByRole('heading', { name: title }) })

test.describe('with a fake Forkline, a declared one and one of your own', () => {
  test.use({ timezoneId: 'Europe/Madrid' })
  let stop: () => unknown = () => {}
  test.afterEach(async () => void (await stop()))

  async function bring(page: Page, bench: Bench, fake: Forkline) {
    stop = await fake.start()
    asking(fake)
    bench.write(
      'flab/products/shop/product.yaml',
      [
        'name: shop',
        'repositories: [github.com/acme/shop]',
        'automations:',
        '  - elsewhere: https://ci.example.com/schedules/deps',
        '    title: Update dependencies',
        '    starts: Mondays at 6',
        '    branches: deps/',
        '',
      ].join('\n'),
    )
    addTracker(
      bench,
      'host',
      'Our host',
      printing([
        pull(1, 'merged'),
        pull(2, 'closed'),
        pull(3, 'open'),
        pull(20, 'merged', { branch: 'deps/serde' }),
        pull(21, 'open', { branch: 'deps/jiff' }),
        pull(22, 'merged', { branch: 'deps/from-a-stranger', fork: true }),
      ]),
    )
    connectForkline(bench, fake)
    bench.write(
      'home/data/flab/automations/eod.jsonl',
      `${JSON.stringify({
        at: ago(60 * 24),
        type: 'start.skipped',
        day: ago(60 * 24).slice(0, 10),
        why: 'Flab wasn’t running at 17:30',
      })}\n`,
    )
    await bench.serve()
    await bench.openToday(page)
    await allow(page, 'host', 'fl')
    await setOwn(page)
  }

  test('each row says what its source says, and no more', async ({ page, create }) => {
    test.setTimeout(180_000)
    const fake = new Forkline()
    routines(fake)
    const bench = await create()
    await bring(page, bench, fake)
    await page.goto(new URL('/#runs', page.url()).href)

    await expect(list(page).getByText('10 automations.')).toBeVisible({ timeout: 45_000 })
    const says = async (title: string, ...texts: string[]) => {
      for (const text of texts) await expect(row(page, title)).toContainText(text)
    }
    await says('Fix failing checks', 'On Forkline', 'On pr.opened', 'Last 7 days')
    await says('Fix failing checks', 'All repositories of the account')
    await says('Fix failing checks', ': Left a pull request: merged')
    await says('Update the changelog', ': Left a pull request: closed without merging')
    await says('Answer review comments', ': Left a pull request: still open')
    await says('Bump the images', ': Left a pull request. Flab doesn’t know what became of it')
    await says('Look for dead links', ': Posted nothing')
    await says('Nightly tidy', 'Schedule 0 6 * * * (UTC)', ': Failed: The runner ran out of time.')
    await says('Triage new issues', ': Didn’t start: A run for #4 is still active.')
    await says('Label pull requests', ': Ended. Nothing says what it left')
    await says(
      'Update dependencies',
      'Declared in shop · Mondays at 6',
      'Starts: Not seen',
      'Pull requests from deps/: 1 merged, 1 still open. They may include other work.',
    )
    await says(
      'End of the day',
      'Yours, on this computer',
      'Monday to Friday at 17:30 (UTC) · On · Next: ',
      ' here',
      ': Didn’t start: Flab wasn’t running at 17:30',
    )
    await expect(list(page).locator('body')).not.toContainText('a private note')
    await picture(page, 'runs')
    // The list of runs keeps at least 60% of the column, and the list is below it.
    const [runs, below] = (await Promise.all(
      ['Runs', 'Automations'].map((name) => slot(page, name).boundingBox()),
    )) as [Box, Box]
    expect(below.x).toBe(runs.x)
    expect(runs.height / (runs.height + below.height)).toBeGreaterThan(0.595)

    // A link leads to where it can be changed, and Flab only asked with GET.
    await expect(
      row(page, 'Update dependencies').getByRole('button', { name: 'Open its page' }),
    ).toBeVisible()
    const first = row(page, 'Fix failing checks').getByRole('button', { name: 'Open Forkline' })
    await first.focus()
    await expect(first).toBeFocused()
    await page.keyboard.press('Tab')
    await expect(row(page, 'Fix failing checks').getByRole('button').nth(1)).toBeFocused()
    expect(fake.posted).toEqual([])

    // On the page of a repository, only what a source puts there, and what names none is said.
    await page.goto(new URL('/#repository/github.com%2Facme%2Fshop', page.url()).href)
    await expect(row(page, 'Fix failing checks')).toBeVisible({ timeout: 45_000 })
    await expect(row(page, 'Update dependencies')).toBeVisible()
    await expect(row(page, 'End of the day')).toHaveCount(0)
    await expect(list(page).locator('#gaps')).toContainText(
      '2 automations don’t say which repository they are of, so they aren’t here.',
    )
    await picture(page, 'repository')
    await page.setViewportSize({ width: 390, height: 844 })
    // Each frame's document is as wide as its panel, also after the window changed.
    await expect.poll(() => narrower(page)).toEqual([])
    const body = list(page).locator('body')
    expect(await body.evaluate((it) => it.scrollWidth <= it.clientWidth)).toBe(true)
    await expect(slot(page, 'Automations')).toBeVisible()
  })

  test('a token without routines:read says it once, and the map works as before', async ({
    page,
    create,
  }) => {
    test.setTimeout(180_000)
    const fake = new Forkline()
    fake.scopes = ['runners:read', 'runners:write']
    routines(fake)
    const bench = await create()
    await bring(page, bench, fake)
    await page.goto(new URL('/#runs', page.url()).href)
    await expect(list(page).locator('#gaps')).toContainText(
      '“Forkline”: The token lacks the scope routines:read',
      { timeout: 45_000 },
    )
    await expect(row(page, 'Update dependencies')).toBeVisible()
    await expect(row(page, 'Fix failing checks')).toHaveCount(0)
    expect(fake.asked.filter((path) => path.startsWith('/v1/routines'))).toHaveLength(1)
  })
})

test('the list doesn’t come while a pointer is over the column that it takes room in', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await setOwn(page)
  let answer = () => {}
  const held = new Promise<void>((resolve) => {
    answer = resolve
  })
  await page.route('**/api/automations/look', async (route) => {
    await held
    await route.continue()
  })
  await page.goto(new URL('/#runs', page.url()).href)
  const runs = slot(page, 'Runs')
  // On the panel's own header, not on the tool. A tool's frame is a process of its own, and the
  // test's pointer, which goes straight there, leaves the page's `:hover` where it was. So whether
  // the page saw it depended on how far the frame had come.
  await runs.getByRole('heading', { name: 'Runs' }).hover()
  // Right after the page came, nobody is about to press anything yet.
  await page.waitForTimeout(1_500)
  const before = await runs.boundingBox()
  const answered = page.waitForResponse((it) => it.url().endsWith('/api/automations/look'))
  answer()
  await answered
  await page.waitForTimeout(1_000)
  await expect(slot(page, 'Automations')).toHaveCount(0)
  expect(await runs.boundingBox()).toEqual(before)
  await page.mouse.move(2, 2)
  await expect(slot(page, 'Automations')).toBeVisible()
})

test.describe('in the zone of your own', () => {
  test.use({ timezoneId: 'UTC' })
  test('it isn’t said', async ({ page, create }) => {
    const bench = await create()
    await bench.serve()
    await bench.openToday(page)
    await setOwn(page)
    await page.goto(new URL('/#runs', page.url()).href)
    await expect(row(page, 'End of the day')).toContainText(
      'Monday to Friday at 17:30 · On · Next: ',
    )
    await expect(row(page, 'End of the day')).not.toContainText(/UTC| here/)
  })
})

test('with nothing that starts by itself, Runs has no list, and Commands opens it', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const asked = page.waitForResponse((answer) => answer.url().endsWith('/api/automations/look'))
  await page.goto(new URL('/#runs', page.url()).href)
  await asked
  await expect(slot(page, 'Runs')).toBeVisible()
  await expect(slot(page, 'Automations')).toHaveCount(0)
  await command(page, 'Open Automations')
  await expect(list(page).getByText('Nothing that Flab knows of starts by itself.')).toBeVisible()
  await expect(list(page).getByText(/automations” in a product.yaml/)).toBeVisible()
})
