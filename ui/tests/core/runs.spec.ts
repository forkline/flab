/** Runs from the page, against a real core. */
import { existsSync, readFileSync, rmSync } from 'node:fs'
import { command, openRaw, selectRun, title, tool } from '../flab.ts'
import {
  expect,
  holdProducts,
  list,
  press,
  question,
  runsOf,
  start,
  state,
  test,
  viewer,
} from './base.ts'
import { approve, Bench, write } from './bench.ts'

test('a run from start to finish, with a failed check and a rejected change', async ({
  page,
  create,
}) => {
  const bench = await create({
    builder: [
      [write('wrong'), { say: 'A first try.' }, { cost: 0.5 }],
      [Bench.until('go'), write('right'), { say: 'Now it is *right*.' }, { cost: 0.25 }],
      [write('right again'), { say: 'Better.' }, { cost: 0.25 }],
    ],
    reviewer: approve(2),
  })
  await bench.serve()
  await bench.open(page)
  await expect(list(page).getByText('No runs yet')).toBeVisible()

  await start(page, 'Answer right\nWith all details.')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(title(page)).toHaveText('Answer right')
  // Everything from here on arrives by itself.
  await expect(viewer(page).getByRole('button', { name: 'build 2' })).toBeVisible()
  await expect(state(page)).toHaveText('running')
  await viewer(page).getByRole('button', { name: 'build', exact: true }).click()
  await expect(viewer(page).getByText('wrong').first()).toBeVisible()
  await expect(viewer(page).getByText('A first try.')).toBeVisible()
  await viewer(page).getByRole('button', { name: 'build 2' }).click()

  bench.let('go')
  await expect(question(page)).toBeVisible()
  await expect(page).toHaveTitle('(1) Runs · Flab')
  await expect(page.getByRole('link', { name: 'Runs 1 needs you' })).toBeVisible()
  await expect(viewer(page).getByText('Reject goes back to build.')).toBeVisible()
  // It is still there in a new frame, once Flab has kept it.
  const kept = page.waitForResponse(
    (answer) =>
      answer.url().includes('/api/stored/') &&
      !!answer.request().postData()?.includes('Say it twice'),
  )
  await viewer(page).getByLabel('Message for the next worker').fill('Say it twice')
  await kept
  await page.reload()
  await expect(viewer(page).getByLabel('Message for the next worker')).toHaveValue('Say it twice')
  await press(page, 'Reject')

  await expect(viewer(page).getByRole('button', { name: 'build 3' })).toBeVisible()
  await expect(question(page)).toBeVisible()
  await press(page, 'Accept')
  await expect(
    viewer(page).getByText('The result is on the branch flab/answer-right'),
  ).toBeVisible()
  await expect(state(page)).toHaveText('succeeded')
  await expect(page).toHaveTitle('Runs · Flab')
  expect(bench.git('shop', 'show', 'flab/answer-right:answer')).toBe('right again')
  // The reviewer never said what it cost, so nobody knows the whole.
  await expect(viewer(page).locator('.spending')).toContainText(/Cost\s*unknown, no limit/)

  await viewer(page).getByText('Who decided what').click()
  await expect(viewer(page).getByText('ship: reject')).toBeVisible()
  await expect(viewer(page).locator('.history blockquote')).toHaveText('Say it twice')
  await expect(viewer(page).locator('.history')).toContainText('on this page')
})

test('an agent that began without Flab’s tools is said to have', async ({ page, create }) => {
  // Flab waits 15 of the usual 30 seconds here.
  test.slow()
  const bench = await create()
  // It says it is OpenCode, and doesn't list Flab's operations for as long as this test lasts.
  bench.changeSettings({
    engines: {
      builder: [...bench.engine('builder', [[write('right')]]), 'list:3600000'],
      reviewer: bench.engine('reviewer', approve(1)),
    },
  })
  await bench.serve()
  await bench.open(page)

  await start(page, 'Answer right')
  // The turn starts after the 15 seconds that Flab waits.
  await expect(question(page)).toBeVisible({ timeout: 25_000 })
  // Every stage ran once, so the page draws them, and the drawing chooses the visit.
  await viewer(page)
    .getByRole('button', { name: /^build builder/ })
    .click()
  await expect(viewer(page).getByText('The agent began without Flab’s tools')).toBeVisible()
})

test('OpenCode with a fake model, started and accepted here', async ({ page, create }) => {
  const bench = await create()
  const installed = await bench.openCode([
    { tool: ['shell', { command: 'echo right > answer', description: 'test' }] },
    { text: 'I wrote it' },
  ])
  test.skip(!installed, 'OpenCode is not installed')
  bench.write(
    'flab/factories/quick/factory.yaml',
    `name: quick
start: build
stages:
  build: { worker: builder, checks: [test], next: ship }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
`,
  )
  const worker = '---\nengine: opencode\nmodel: mock/m\n---\nBuild it.\n'
  bench.write('flab/factories/quick/workers/builder.md', worker)
  bench.commit('flab')
  bench.settings({
    flab_repository: bench.path('flab'),
    repositories: { 'example.com/shop': bench.path('shop') },
  })
  await bench.serve()
  await bench.open(page)

  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill('Answer right')
  // What was typed is still there after the field was closed.
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await page.getByRole('button', { name: 'Start a run' }).click()
  await expect(page.getByLabel('What to do')).toHaveValue('Answer right')
  const factory = page.getByLabel('Factory')
  await factory.selectOption({ label: (await factory.getByText(/^quick/).textContent()) ?? '' })
  await page.getByRole('button', { name: 'Start the run' }).click()
  await expect(viewer(page).getByText('I wrote it')).toBeVisible({ timeout: 45_000 })
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
  expect(bench.git('shop', 'show', 'flab/answer-right:answer')).toBe('right')
})

test('a run asked for before the products are read waits for them in its form', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  const read = await holdProducts(page)
  await page.reload()
  await command(page, 'Start a run')
  await page.getByLabel('What to do').fill('Answer right')
  await expect(page.getByRole('dialog')).toContainText('Flab is still reading your products.')
  read()
  await expect(page.getByLabel('Product')).toHaveValue('shop')
  await expect(page.getByLabel('What to do')).toHaveValue('Answer right')
  await expect(page.getByRole('dialog')).not.toContainText('still reading')
})

test('without a product, a run asked for before that is read goes on to add one', async ({
  page,
  create,
}) => {
  const bench = await create()
  rmSync(bench.path('flab/products'), { recursive: true })
  await bench.serve()
  await bench.open(page)
  const read = await holdProducts(page)
  await page.reload()
  await command(page, 'Start a run')
  await expect(page.getByRole('dialog')).toContainText('Flab is still reading your products.')
  read()
  await expect(page.getByLabel('Folder of the product')).toBeVisible()
  await expect(page.getByRole('dialog')).toHaveCount(0)
})

test('when the products can’t be read, the form for a run says why and can try again', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await page.route('**/api/products', (route) =>
    route.fulfill({ status: 500, json: { error: 'the disk is gone' } }),
  )
  await page.reload()
  await command(page, 'Start a run')
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('Flab couldn’t load your products. The disk is gone')
  await page.unroute('**/api/products')
  await dialog.getByRole('button', { name: 'Try again' }).click()
  await expect(dialog.getByLabel('Product')).toHaveValue('shop')
  await expect(dialog).not.toContainText('couldn’t load your products')
})

test('Flab asks before it cancels, and then the agent stops', async ({ page, create }) => {
  const bench = await create({ builder: [[Bench.until('go'), write('right')]] })
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  await expect(viewer(page).getByText('An agent or a check works on it, since')).toBeVisible()

  await press(page, 'Cancel run')
  await expect(page.getByRole('dialog')).toContainText('Cancel “Answer right”?')
  // Enter alone keeps it.
  await page.keyboard.press('Enter')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await expect(viewer(page).getByRole('button', { name: 'Cancel run' })).toBeFocused()
  await expect(state(page)).toHaveText('running')

  await press(page, 'Cancel run')
  await page.getByRole('button', { name: 'Cancel the run' }).click()
  await expect(state(page)).toHaveText('cancelled')
  await expect(viewer(page).getByText('It was cancelled on this page')).toBeVisible()
  await expect(viewer(page).getByRole('button', { name: 'Cancel run' })).toHaveCount(0)
  await expect(title(page)).toBeFocused()
})

test('what an engine writes is read once while it works, not again and again', async ({
  page,
  create,
}) => {
  const bench = await create({
    builder: [[{ say: 'Thinking.' }, Bench.until('go'), write('right')]],
  })
  await bench.serve()
  let reads = 0
  page.on('request', (request) => {
    if (request.url().includes('/evidence/')) reads++
  })
  await bench.open(page)
  await start(page, 'Answer right')
  // What is going on is open.
  await expect(viewer(page).getByText('Nothing so far.')).toBeVisible()
  await page.waitForTimeout(1_000)
  expect(reads).toBeLessThan(8)
})

test('a run that stopped half way goes on', async ({ page, create }) => {
  const bench = await create({ builder: [[write('right')]], reviewer: approve(2) })
  await bench.serve()
  const run = await bench.start()
  await bench.waitFor(run, 'waiting')
  // As if the computer had restarted during the review.
  bench.cutAfterFirstStage(run)
  await bench.open(page)
  await expect(state(page)).toHaveText('unknown')
  await expect(viewer(page).getByText('This run stopped half way')).toBeVisible()
  await press(page, 'Go on with this run')
  await expect(question(page)).toBeVisible()
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
  await viewer(page).getByText('Who decided what').click()
  await expect(viewer(page).locator('.history')).toContainText('resumed')
})

test('a command and the page see what the other one does', async ({ page, create }) => {
  const bench = await create({
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
  })
  await bench.serve()
  await bench.open(page)
  const run = await bench.start('Started with a command')
  await selectRun(page, /Started with a command/)
  await expect(question(page)).toBeVisible()
  await expect(viewer(page).locator('dl.facts')).toContainText('with a command')
  await bench.flab('answer', run, 'accept')
  await expect(state(page)).toHaveText('succeeded')
  await expect(viewer(page).getByRole('button', { name: 'Accept', exact: true })).toHaveCount(0)

  await start(page, 'Started here')
  await expect(title(page)).toHaveText('Started here')
  expect((await runsOf(bench)).map(({ title }) => title).sort()).toEqual([
    'Started here',
    'Started with a command',
  ])
})

test('a diff of 50,000 lines', async ({ page, create }) => {
  const lines = `for f in $(seq 50); do seq -f "line %g of file $f" 1000 > part-$f; done`
  const bench = await create({
    builder: [[{ run: lines }, write('right')]],
    reviewer: [[Bench.until('go'), ...(approve(1)[0] ?? [])]],
  })
  await bench.serve()
  await bench.open(page)
  await bench.start('Write a lot')
  await selectRun(page, /Write a lot/)
  await expect(viewer(page).getByText('51 files')).toBeVisible()
  const diff = viewer(page).getByRole('region', { name: 'Diff' })
  // The review still runs, and it is about what was built.
  await expect(viewer(page).getByText('The changes so far, from build')).toBeVisible()
  // WebKit brings it into view a moment after it gets the keyboard, and not at all if a key scrolls
  // before that. No hand is that fast.
  await diff.focus()
  await expect(diff).toBeInViewport()
  await page.keyboard.press('End')
  const last = diff.getByText('line 1000 of file 9', { exact: true })
  await expect(last).toBeInViewport()
  // The run goes on, and the diff stays where you are in it.
  bench.let('go')
  await expect(question(page)).toBeAttached()
  await expect(viewer(page).getByRole('region', { name: 'Stage review' })).toBeAttached()
  // The question is above it and needs room.
  await diff.scrollIntoViewIfNeeded()
  await expect(last).toBeInViewport()
  expect(await diff.locator('.row').count()).toBeLessThan(200)
})

test('a tool hears about what it has read, and about nothing else', async ({ page, create }) => {
  const bench = await create({
    builder: [[write('right')], [write('right')], [write('right')]],
    reviewer: approve(3),
  })
  await bench.serve()
  const [mine, other] = [await bench.start('Mine'), await bench.start('Other')]
  for (const run of [mine, other]) await bench.waitFor(run, 'waiting')
  await bench.open(page)
  await selectRun(page, /Mine/)
  const raw = await openRaw(page)
  const read = () =>
    raw.evaluate((id) => {
      const { binding } = (window.received.findLast(({ type }) => type === 'input') as never) ?? {
        binding: window.start.inputs.run?.binding,
      }
      return window.ask({
        type: 'read',
        binding,
        ref: { connection: 'local', kind: 'flab/run', id },
      })
    }, mine)
  const inputs = () =>
    raw.evaluate(() => window.received.filter(({ type }) => type === 'input').length)

  // It hasn't read its run yet.
  await bench.flab('answer', other, 'accept')
  await expect(list(page).getByRole('button', { name: /Other.*Succeeded/i })).toBeVisible()
  expect(await inputs()).toBe(0)

  expect(await read()).toMatchObject({ type: 'reply', value: { title: 'Mine' } })
  const third = await bench.start('Third')
  await bench.waitFor(third, 'waiting')
  await expect(list(page).getByRole('button', { name: /Third.*Waiting/i })).toBeVisible()
  expect(await inputs()).toBe(0)

  await bench.flab('answer', mine, 'accept')
  await expect.poll(inputs).toBe(1)
  // Until it reads again, one message is all.
  await expect(state(page)).toHaveText('succeeded')
  await page.waitForTimeout(500)
  expect(await inputs()).toBe(1)
  // Nothing in it says what changed.
  const message = await raw.evaluate(() => window.received.find(({ type }) => type === 'input'))
  expect(Object.keys(message ?? {}).sort()).toEqual(['bound', 'name', 'type'])
})

test('hostile text stays text', async ({ page, create }) => {
  const evil = `<img src=x onerror="document.title='owned'"><script>document.title='owned'</script>`
  const bench = await create({
    builder: [
      [
        write('right'),
        { run: `printf '%s\\n' '${evil.replaceAll("'", '"')}' > '<b>file<b>'` },
        {
          say: `${evil}\n\n[a](javascript:alert(1)) [b](https://example.com/x) ![c](https://example.com/i.png)`,
        },
      ],
    ],
  })
  await bench.serve()
  const requests: string[] = []
  page.on('request', (request) => requests.push(new URL(request.url()).hostname))
  await bench.open(page)
  await start(page, `${evil} \u202Eabc \u001B[31mred`)
  await expect(question(page)).toBeVisible()
  await expect(title(page)).toContainText('<img src=x onerror=')
  await expect(list(page).getByText('<img src=x onerror=').first()).toBeVisible()
  await expect(viewer(page).locator('.report')).toContainText('Looks good.')
  await viewer(page)
    .getByRole('button', { name: /^build/ })
    .first()
    .click()
  await expect(viewer(page).locator('.report')).toContainText('<script>')
  await expect(viewer(page).getByText('<b>file<b>').first()).toBeVisible()
  await press(page, 'Cancel run')
  await expect(page.getByRole('dialog')).toContainText('<img src=x')
  await page.getByRole('button', { name: 'Keep it' }).click()
  for (const frame of page.frames()) {
    expect(await frame.locator('img, script:not([src]):not([type])').count()).toBe(0)
    expect(await frame.title()).not.toBe('owned')
  }
  expect(requests.filter((host) => !host.endsWith('localhost'))).toEqual([])
})

test('a link in what an agent wrote opens with a press, and knows nothing of Flab', async ({
  page,
  create,
  context,
}) => {
  const address = 'https://example.com/a?secret=1'
  await context.route('https://example.com/**', (route) => route.fulfill({ body: 'elsewhere' }))
  const bench = await create({
    builder: [[write('right'), { say: `See [the manual](${address}).` }]],
  })
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  await expect(question(page)).toBeVisible()
  await viewer(page)
    .getByRole('button', { name: /^build/ })
    .first()
    .click()
  const link = viewer(page).locator('.report').getByText('the manual', { exact: true })
  expect(context.pages()).toHaveLength(1)
  const [other] = await Promise.all([context.waitForEvent('page'), link.click()])
  await expect(other.locator('body')).toHaveText('elsewhere')
  expect(other.url()).toBe(address)
  expect(await other.evaluate(() => [window.opener, document.referrer])).toEqual([null, ''])
  await other.close()

  // The test tool tries it with something that isn't a web page.
  await command(page, 'Open Raw')
  const raw = await openRaw(page)
  await page.frameLocator('iframe[title="Raw"]').last().getByText('Raw tool').click()
  const asked = raw.evaluate(() => window.ask({ type: 'open', address: 'file:///etc/passwd' }))
  await expect(page.getByRole('dialog')).toContainText('Flab doesn’t open this address')
  await page.getByRole('button', { name: 'Close', exact: true }).last().click()
  expect(JSON.stringify(await asked)).toContain('false')
})

test('a warning next to the question when the result has a binary or large file', async ({
  page,
  create,
}) => {
  // Create a binary file (2 MB) and a large text file (1.5 MB).
  const binary = `dd if=/dev/zero of=core.dump bs=1024 count=2048 2>/dev/null`
  const large = `head -c 1500000 /dev/zero | tr '\\0' 'x' > big.txt`
  const bench = await create({
    builder: [[{ run: binary }, { run: large }, write('right')]],
    reviewer: approve(1),
  })
  await bench.serve()
  await bench.open(page)
  await bench.start('Binary and large files')
  await expect(question(page)).toBeVisible()
  // The warning shows both files.
  await expect(viewer(page).getByText(/core\.dump.*binary/)).toBeVisible()
  await expect(viewer(page).getByText(/big\.txt.*large/)).toBeVisible()
  // The warning also comes from the command.
  const shown = await bench.flab('show', (await runsOf(bench))[0].ref.id)
  expect(shown.warning).toEqual([
    { name: 'big.txt', binary: false, size: 1_500_000 },
    { name: 'core.dump', binary: true, size: 2_097_152 },
  ])
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
})

test('a warning with many files shows the first three and how many more', async ({
  page,
  create,
}) => {
  // Create five binary files (2 MB each).
  const files = ['a.bin', 'b.bin', 'c.bin', 'd.bin', 'e.bin']
  const commands = files.map((name) => `dd if=/dev/zero of=${name} bs=1024 count=2048 2>/dev/null`)
  const bench = await create({
    builder: [[...commands.map((cmd) => ({ run: cmd })), write('right')]],
    reviewer: approve(1),
  })
  await bench.serve()
  await bench.open(page)
  await bench.start('Many binary files')
  await expect(question(page)).toBeVisible()
  // The warning shows the first three files and says "and 2 more".
  await expect(viewer(page).getByText(/a\.bin.*binary/)).toBeVisible()
  await expect(viewer(page).getByText(/b\.bin.*binary/)).toBeVisible()
  await expect(viewer(page).getByText(/c\.bin.*binary/)).toBeVisible()
  await expect(viewer(page).getByText(/and 2 more/)).toBeVisible()
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
})

const WITH_LIMITS = `name: feature
limits: { visits: 1 }
start: build
stages:
  build: { worker: builder, checks: [test], next: { passed: review, failed: build } }
  review: { worker: reviewer, next: { approved: ship, changes: build } }
  ship: { ask: Accept this change?, next: { accept: done, reject: build } }
`

const limitQuestion = (page: import('@playwright/test').Page) =>
  viewer(page).getByRole('region', { name: 'The run reached a limit' })

test('a limit question shows what a review said next to it, open and not behind a click', async ({
  page,
  create,
}) => {
  // The review sends the work back with a reason, and then build reaches its limit.
  // The question is about build, but what led to it is what the review said.
  const bench = await create({
    factory: WITH_LIMITS,
    builder: [[write('right')]],
    reviewer: [[{ say: 'The sizes are wrong.\n\nOutcome: changes' }]],
  })
  await bench.serve()
  await bench.open(page)
  await bench.start('Check the sizes')
  // The limit question shows what the review said, without needing a click.
  const q = limitQuestion(page)
  await expect(q).toBeVisible()
  const heading = q.getByText('Last time `review`')
  await expect(heading).toBeVisible()
  const said = q.getByText('The sizes are wrong.')
  await expect(said).toBeVisible()
  // Below its heading, with the whole width for a long review.
  expect((await said.boundingBox())?.x).toBe((await heading.boundingBox())?.x)
  // The context is open, not behind a click.
  await expect(q.locator('details')).toHaveCount(0)
})

test('a limit question shows a failed check next to it, open and not behind a click', async ({
  page,
  create,
}) => {
  // The builder writes the wrong answer, the check fails, and build reaches its limit.
  const bench = await create({
    factory: WITH_LIMITS,
    builder: [[write('wrong')]],
    reviewer: [],
  })
  await bench.serve()
  await bench.open(page)
  await bench.start('Answer right')
  const q = limitQuestion(page)
  await expect(q).toBeVisible()
  await expect(q.getByText('Check `test` failed')).toBeVisible()
  // The check output is visible without a click.
  await expect(q.getByText('wrong')).toBeVisible()
  await expect(q.locator('details')).toHaveCount(0)
})

test('a very long log of what is running shows its newest part', async ({ page, create }) => {
  const bench = await create({ builder: [[write('right')]] })
  const product = bench.path('flab/products/shop/product.yaml')
  const wait = (Bench.until('go') as { run: string }).run
  const long = `seq 1 5000000; echo THE NEWEST; touch "$HOME/../written"; ${wait}`
  bench.write(
    'flab/products/shop/product.yaml',
    readFileSync(product, 'utf8').replace(/checks: .*/, `checks: { test: '${long}' }`),
  )
  bench.commit('flab')
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  // All of it is there before it's looked at.
  await expect.poll(() => existsSync(bench.path('written')), { timeout: 20_000 }).toBe(true)
  await page.reload()
  const log = viewer(page).getByRole('log', { name: 'Output of test' })
  await expect(log).toContainText('THE NEWEST', { timeout: 20_000 })
  await expect(viewer(page).getByText('only the newest part is here')).toBeVisible()
  bench.let('go')
})

test('a log that finishes keeps your place in it', async ({ page, create }) => {
  const bench = await create({ builder: [[write('right')]], reviewer: approve(1) })
  const product = bench.path('flab/products/shop/product.yaml')
  const wait = (Bench.until('go') as { run: string }).run
  bench.write(
    'flab/products/shop/product.yaml',
    readFileSync(product, 'utf8').replace(/checks: .*/, `checks: { test: 'seq 1 500; ${wait}' }`),
  )
  bench.commit('flab')
  await bench.serve()
  await bench.open(page)
  await start(page, 'Answer right')
  const log = viewer(page).getByRole('log', { name: 'Output of test' })
  await expect(log).toContainText('500', { timeout: 20_000 })
  // With the wheel, as a person goes up. It also keeps this stage on the screen.
  await log.hover()
  await page.mouse.wheel(0, -2000)
  await expect(viewer(page).getByRole('button', { name: 'Go to the end' })).toBeVisible()
  // The browser may still be on its way there.
  await expect
    .poll(() => log.evaluate((one) => one.scrollHeight - one.clientHeight - one.scrollTop))
    .toBe(2000)
  const place = await log.evaluate((one) => one.scrollTop)

  bench.let('go')
  await expect(question(page)).toBeVisible()
  await expect.poll(() => log.evaluate((one) => one.scrollTop)).toBe(place)
  await expect(viewer(page).getByRole('button', { name: 'Go to the end' })).toBeVisible()
})

test('a tool that reads runs and no work items gets nothing of the goal', async ({
  page,
  create,
}) => {
  const bench = await create({ builder: [[write('right')]], reviewer: approve(1) })
  const code = `import { connect } from '@forkline/flab-tool'
const flab = await connect()
flab.watch(async (_, view) => {
  const [run] = await view.list('flab/run')
  if (run) document.body.textContent = JSON.stringify(await view.read(run.ref))
})
`
  for (const [name, reads] of [
    ['plain', '[flab/run]'],
    ['both', '[flab/run, flab/work]'],
  ]) {
    bench.write(
      `flab/tools/${name}/extension.yaml`,
      `kind: tool\ntitle: ${name}\nreads: ${reads}\n`,
    )
    bench.write(`flab/tools/${name}/main.ts`, code)
  }
  await bench.serve(undefined, [])
  await bench.open(page)
  await page.evaluate(async () => {
    const headers = {
      Authorization: `Bearer ${localStorage.getItem('key')}`,
      'Content-Type': 'application/json',
    }
    const post = async (path: string, body: object) => {
      const answer = await fetch(path, { method: 'POST', headers, body: JSON.stringify(body) })
      if (!answer.ok) throw new Error(await answer.text())
      return answer.json()
    }
    const goal = await post('/api/work', { text: 'Sell abroad', product: 'shop' })
    const { id } = goal.ref
    await post(`/api/work/${id}/notes/change`, { text: 'Kim is ill', revision: 0 })
    await post('/api/runs', { work: id })
  })
  await command(page, 'Open both')
  await expect(tool(page, 'both').locator('body')).toContainText('Kim is ill')
  await command(page, 'Open plain')
  await expect(tool(page, 'plain').locator('body')).toContainText('"stages"')
  await expect(tool(page, 'plain').locator('body')).not.toContainText('Kim is ill')
  await expect(tool(page, 'plain').locator('body')).not.toContainText('"goal"')
})
