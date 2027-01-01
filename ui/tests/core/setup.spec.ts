/** "Setup" and "First steps": from nothing to an accepted run by following the screen. */
import { mkdirSync, readFileSync, renameSync, rmSync, symlinkSync } from 'node:fs'
import { delimiter, join } from 'node:path'
import type { Page, Route } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { expectReadable, fits, forMouse, lowControls, sticksOut } from '../look.ts'
import { makes } from './asking.ts'
import { type Bench, errorsOf, expect, test, viewer } from './base.ts'
import type { Turns } from './bench.ts'
import { askFor, goTo } from './forms.ts'
import { field } from './talking.ts'

const engine = join(import.meta.dirname, '../../../target/debug/examples/fake-engine')

/**
 * Somebody who has a folder of their own and no more: no settings, no Git identity, and on the
 * `PATH` only what the checks need and an `opencode` that follows a script. No real engine.
 */
async function nobody(create: (options: object) => Promise<Bench>) {
  const bench = await create({ products: [] })
  const script = JSON.stringify([[{ run: 'echo right > answer' }]])
  bench.program('opencode', `exec '${engine}' '${bench.path('opencode.json')}' '${script}'\n`)
  const programs = bench.path('programs')
  for (const name of ['git', 'sh', 'bash', 'grep', 'cat', 'echo']) {
    const found = (process.env.PATH ?? '')
      .split(delimiter)
      .map((folder) => join(folder, name))
      .find((path) => bench.exists(path))
    if (found) symlinkSync(found, join(programs, name))
  }
  bench.variables = {
    PATH: programs,
    GIT_CONFIG_GLOBAL: bench.path('home/gitconfig'),
    GIT_AUTHOR_NAME: undefined,
    GIT_AUTHOR_EMAIL: undefined,
    GIT_COMMITTER_NAME: undefined,
    GIT_COMMITTER_EMAIL: undefined,
  }
  return bench
}

function project(bench: Bench) {
  bench.write('cart/greeting.txt', 'hello\n')
  bench.write('cart/justfile', 'test:\n  touch ran\n')
  // As the person made it, before they ever met Flab.
  bench.variables = { ...bench.variables, ...someone }
  bench.git('cart', 'init', '--quiet', '--initial-branch=main')
  bench.commit('cart')
  for (const name of Object.keys(someone)) bench.variables[name] = undefined
  return bench.path('cart')
}

const someone = {
  GIT_AUTHOR_NAME: 'Someone',
  GIT_AUTHOR_EMAIL: 'someone@example.com',
  GIT_COMMITTER_NAME: 'Someone',
  GIT_COMMITTER_EMAIL: 'someone@example.com',
}

const region = (page: Page, name: string) => page.getByRole('region', { name, exact: true })
/** One of the four steps, and a line of Settings, by its name. */
const step = (page: Page, name: string) =>
  page.getByRole('list', { name: 'Steps' }).getByRole('listitem', { name, exact: true })
const line = (page: Page, name: string) => page.getByRole('listitem', { name, exact: true })
const done = (page: Page, name: string) => expect(step(page, name)).toContainText(', done')
/** The first run, once all steps are done. */
const firstRun = (page: Page) => region(page, 'Try it with a small task')
const firstSteps = (page: Page) => region(page, 'First steps')
const heading = (page: Page) => page.getByRole('heading', { level: 1 })

const doIt = async (page: Page) => {
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  // It is called after what it does, such as “Add the product”, and is the first one.
  await plan.getByRole('button').first().click()
  await expect(plan).toHaveCount(0)
}

async function begin(page: Page, bench: Bench) {
  await bench.serve()
  await bench.openToday(page)
  // By following the screen: the one button of "First steps" leads there.
  await firstSteps(page).getByRole('button', { name: 'Set your name' }).click()
  await expect(heading(page)).toHaveText('Setup')
  await expect(page.getByRole('textbox', { name: 'Name', exact: true })).toBeFocused()
}

const plan = (page: Page) => page.getByRole('region', { name: 'What Flab will do' })

async function nameAndRepository(page: Page) {
  const git = step(page, 'Your name in Git')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toContainText('name = Ana')
  await doIt(page)
  await done(page, 'Your name in Git')
  await expect(git).toContainText('Ana')

  const flab = step(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toContainText('flab_repository')
  await doIt(page)
  await done(page, 'Your Flab repository')
}

test('from nothing to an accepted run', async ({ page, create }) => {
  test.setTimeout(150_000)
  const bench = await nobody(create)
  const cart = project(bench)
  await begin(page, bench)

  // Without a name for Git there is nothing to press that would fail, and it says what it waits for.
  const flab = step(page, 'Your Flab repository')
  await expect(flab).toContainText('After your name in Git')
  await expect(flab.getByRole('button')).toHaveCount(0)
  await nameAndRepository(page)

  await step(page, 'An engine').getByRole('button', { name: 'Check OpenCode' }).click()
  await done(page, 'An engine')
  await expect(step(page, 'An engine')).toContainText('OpenCode')

  const product = step(page, 'A product')
  const path = product.getByRole('combobox', { name: 'Folder of the product' })
  await path.fill(bench.path('ca'))
  await expect(product.locator(`datalist option[value="${cart}"]`)).toHaveCount(1)
  await path.fill(cart)
  await product.getByRole('button', { name: 'Next' }).click()
  const test_ = product.getByRole('textbox', { name: 'Command of test' })
  await expect(test_).toHaveValue('just test')
  await test_.fill('grep -q right answer')
  await product.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toContainText('local/cart')
  await doIt(page)
  await done(page, 'A product')
  expect(bench.exists(join(cart, 'ran'))).toBe(false)

  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(firstRun(page).getByRole('combobox', { name: 'Model' })).toHaveValue('default')
  await firstRun(page).getByRole('button', { name: 'Start a small task' }).click()
  await doIt(page)
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByLabel('Factory')).toHaveValue(/^first@/)
  await dialog.getByLabel('What to do').fill('Answer right')
  await dialog.getByRole('button', { name: 'Start the run' }).click()
  const ship = viewer(page).getByRole('region', { name: 'Ship waits for you' })
  await ship.getByRole('button', { name: 'Accept', exact: true }).click()
  await expect(viewer(page).locator('.state')).toContainText('succeeded')

  // Ticked by what happened.
  await command(page, 'Go to Today')
  const steps = firstSteps(page)
  await expect(steps).toContainText('Add a product, done')
  await expect(steps).toContainText('Finish a run of a factory, done')
  await expect(steps).toContainText('Found: Git, OpenCode.')
  // A ticked and an open row begin at the same place.
  const starts = await steps
    .locator('.words')
    .evaluateAll((words) => words.map((word) => word.getBoundingClientRect().x))
  expect(new Set(starts).size).toBe(1)
  await expect(steps.getByRole('button', { name: 'Look at this repository' })).toBeVisible()
  await steps.getByRole('button', { name: 'Don’t show this again' }).click()
  await expect(steps).toHaveCount(0)
  await page.reload()
  await expect(tool(page, 'Needs you').locator('body')).toBeVisible()
  await expect(steps).toHaveCount(0)

  // Nothing is left, so the navigation has only Settings. Its address and its names still lead there.
  await expect(page.getByRole('link', { name: 'Setup', exact: true })).toHaveCount(0)
  await goTo(page, 'ready')
  await expect(heading(page)).toHaveText('Flab is ready')
  await command(page, 'Go to Today')
  await command(page, 'Setup')
  await expect(heading(page)).toHaveText('Flab is ready')
  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Find a command' }).fill('get ready')
  await expect(page.getByRole('option', { name: 'Setup' })).toBeVisible()
})

test('a press isn’t lost when “Setup” comes into the navigation', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  // The core answers this later than the rest, when it has looked for Git, an engine and more.
  const { promise, resolve: answer } = Promise.withResolvers<void>()
  await page.route(/\/api\/ready$/, async (route) => {
    await promise
    await route.continue()
  })
  await bench.open(page)
  await page.getByRole('button', { name: 'Commands' }).hover()
  await page.mouse.down()
  answer()
  await expect(page.getByRole('link', { name: /^Setup/ })).toBeVisible()
  await page.mouse.up()
  await expect(page.getByRole('combobox', { name: 'Find a command' })).toBeFocused()
})

test('on a phone and with the keyboard', async ({ page, create }) => {
  const bench = await nobody(create)
  await page.setViewportSize({ width: 390, height: 844 })
  await begin(page, bench)
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  const git = step(page, 'Your name in Git')
  await expect(git.getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.keyboard.type('Ana')
  await page.keyboard.press('Tab')
  await page.keyboard.type('ana@example.com')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(plan(page)).toBeFocused()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390)
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  await plan(page).getByRole('button', { name: 'Leave it as it is' }).click()
  await expect(plan(page)).toHaveCount(0)
  expect(bench.exists(bench.path('home/gitconfig'))).toBe(false)

  // Today says how much is missing, and leads back.
  await command(page, 'Go to Today')
  const link = page.getByRole('link', { name: /^Setup/ })
  await expect(link).toContainText('4 to do')
  await link.click()
  await expect(heading(page)).toHaveText('Setup')
})

test('“First steps” end by themselves, and are not shown with what is closed', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const steps = firstSteps(page)
  await expect(steps).toContainText('Add a product, done')
  await expect(steps).toContainText('Look at it in a conversation after an engine that answers')
  await expect(steps).toContainText('Finish a run of a factory after the steps above')
  // One step has a button, and the other button closes all of it.
  await expect(steps.getByRole('button')).toHaveCount(2)
  await steps.getByRole('button', { name: 'Check your engines' }).click()
  await expect(heading(page)).toHaveText('Setup')
  await step(page, 'An engine').getByRole('button', { name: 'Check your engines' }).click()
  await expect(heading(page)).toHaveText('Flab is ready')
  await expect(firstRun(page)).toBeVisible()
  await command(page, 'Go to Today')
  await expect(steps).toContainText('Finish a run of a factory after the look')
  await steps.getByRole('button', { name: 'Look at this repository' }).click()
  await expect(heading(page)).toHaveText('Work')
})

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [1440, 390]) {
    test(`“Setup” can be read and pressed, ${colorScheme} at ${width}`, async ({
      page,
      create,
    }) => {
      const bench = await nobody(create)
      const cart = project(bench)
      await page.emulateMedia({ colorScheme })
      await page.setViewportSize({ width, height: 900 })
      await begin(page, bench)
      const sound = async () => {
        await expectReadable(page)
        expect(await lowControls(page, width < 760 ? undefined : forMouse)).toEqual([])
        expect(await sticksOut(page)).toEqual(fits)
      }
      await expect(step(page, 'An engine')).toBeVisible()
      await sound()
      await nameAndRepository(page)
      const product = step(page, 'A product')
      await product.locator('.line').click()
      await product.getByRole('combobox', { name: 'Folder of the product' }).fill(cart)
      await product.getByRole('button', { name: 'Next' }).click()
      await product.getByRole('button', { name: 'Review' }).click()
      await expect(plan(page)).toBeVisible()
      await sound()
    })
  }
}

test('Settings says what is there, where it is and what is missing', async ({ page, create }) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/repository')
  await expect(line(page, 'Your name in Git')).toContainText('Missing')
  await expect(line(page, 'Folder')).toContainText('Not set up')
  await goTo(page, 'settings/engines/engine-opencode')
  await expect(line(page, 'OpenCode')).toContainText('Not checked yet')
  await line(page, 'OpenCode').getByText('Details').click()
  await expect(line(page, 'OpenCode')).toContainText(bench.path('programs/opencode'))
  await expect(line(page, 'Claude Code')).toContainText('Not installed')
  // A product needs a repository first, and the way there is one press.
  await goTo(page, 'settings/products')
  await page.getByRole('main').getByRole('link', { name: 'Open Setup' }).click()
  await expect(heading(page)).toHaveText('Setup')

  const full = await create()
  await full.serve()
  await full.openToday(page)
  await goTo(page, 'settings/products/shop')
  await line(page, 'shop').getByText('Details').click()
  await expect(line(page, 'shop')).toContainText(full.path('shop'))
  await expect(line(page, 'shop')).toContainText('product.yaml')
})

test('each new thing is found by its name in the commands', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  for (const [name, title] of [
    ['Products', 'Products'],
    ['Engines', 'Engines'],
    ['Connections', 'Connections'],
    ['Appearance', 'Appearance'],
    ['Your day', 'Your day'],
  ] as const) {
    await command(page, 'Go to Today')
    await command(page, name)
    await expect(page.getByRole('heading', { level: 2, name: title, exact: true })).toBeVisible()
  }
  await page.getByRole('button', { name: 'Set up the end of the day' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')

  // An agent can find checks for a product.
  await goTo(page, 'settings/checks')
  await page.getByRole('button', { name: 'Ask an agent to find some' }).click()
  await expect(field(page)).toHaveValue(/about the product `shop`/)
})

test('an address fills in the folder of a new product, and reads nothing', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write('new one/greeting.txt', 'hello\n')
  bench.git('new one', 'init', '--quiet', '--initial-branch=main')
  bench.commit('new one')
  await bench.serve()
  await bench.openToday(page)
  const read: string[] = []
  page.on('request', (request) => {
    if (/\/api\/ready\/(look|folders|change)/.test(request.url())) read.push(request.url())
  })
  const folder = bench.path('new one')
  await goTo(page, `setup/add-product/${encodeURIComponent(folder)}`)
  const form = line(page, 'Add a product')
  const field_ = form.getByRole('combobox', { name: 'Folder of the product' })
  await expect(field_).toHaveValue(folder)
  await expect(form).toContainText('The address filled this in')
  await page.waitForTimeout(300)
  expect(read).toEqual([])
  await form.getByRole('button', { name: 'Next' }).click()
  await expect(form.getByRole('textbox', { name: 'Name', exact: true })).toHaveValue('new-one')

  // A folder that is a product already leads to it.
  await goTo(page, 'today')
  await goTo(page, `setup/add-product/${encodeURIComponent(`${bench.path('shop')}/`)}`)
  await expect(line(page, 'shop').getByRole('textbox').first()).toBeFocused()
  await expect(page.getByRole('combobox', { name: 'Folder of the product' })).toHaveCount(0)

  // Anybody can write an address.
  await goTo(page, 'today')
  await goTo(page, 'setup/add-product/%E0%A4')
  await expect(heading(page)).toHaveText('Settings')
  await goTo(page, 'today')
  await goTo(page, `setup/add-product/${encodeURIComponent('<img src=x onerror=alert(1)>\u202e')}`)
  await expect(page.getByRole('combobox', { name: 'Folder of the product' })).toBeVisible()
  await expect(page.locator('main img[src="x"]')).toHaveCount(0)
})

/** Somebody with Claude Code and no OpenCode, whose settings name no engine. */
async function onlyClaude(create: (options: object) => Promise<Bench>) {
  const bench = await nobody(create)
  rmSync(bench.path('programs/opencode'))
  bench.write('claude/script.json', JSON.stringify({ turns: [] }))
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = join(engine, '../fake-claude')
  return bench
}

const settingsOf = (bench: Bench) =>
  JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))

test('with only Claude Code, everything goes to Claude Code', async ({ page, create }) => {
  const bench = await onlyClaude(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await step(page, 'An engine').locator('.line').click()
  await step(page, 'An engine').getByRole('button', { name: 'Check Claude Code' }).click()
  await done(page, 'An engine')

  await goTo(page, 'settings/engines')
  for (const name of ['New conversations use', 'Tools are made with']) {
    await expect(page.getByRole('combobox', { name, exact: true })).toHaveValue('claude')
  }

  await bench.flab('talk', 'Hello', '--no-wait')
  const [made] = (await bench.flab('conversations')).conversations
  expect(made.engine).toBe('claude')
})

test('an engine that the settings name and that is missing is left to do', async ({
  page,
  create,
}) => {
  const bench = await onlyClaude(create)
  bench.settings({ conversation: { engine: 'opencode' }, tool_maker: { engine: 'opencode' } })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const engines = step(page, 'An engine')
  await engines.locator('.line').click()
  await expect(engines).toContainText(
    'New conversations use OpenCode, which isn’t on this computer',
  )
  await engines.getByRole('button', { name: 'Use Claude Code for new conversations' }).click()
  await expect.poll(() => settingsOf(bench).conversation.engine).toBe('claude')
  await expect(engines).toContainText('Tools are made with OpenCode, which isn’t on this computer')
  await engines.getByRole('button', { name: 'Use Claude Code to make tools' }).click()
  await expect.poll(() => settingsOf(bench).tool_maker.engine).toBe('claude')
})

test('a product with several repositories has one row, and Setup opens', async ({
  page,
  create,
}) => {
  const bench = await create()
  const errors = errorsOf(page)
  bench.write(
    'flab/products/pair/product.yaml',
    'name: pair\nrepositories: [example.com/pair-a, example.com/pair-b]\n',
  )
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await step(page, 'Where your products are').locator('.line').click()
  await expect(step(page, 'Where your products are').getByRole('combobox')).toHaveCount(2)
  await goTo(page, 'settings/products')
  const pair = line(page, 'pair')
  await expect(pair).toHaveCount(1)
  await expect(pair).toContainText('Folder missing')
  await pair.locator('.line').click()
  await expect(pair.getByRole('combobox', { name: 'Folder of pair' })).toHaveCount(2)
  await expect(pair).toContainText('example.com/pair-a')
  await expect(pair).toContainText('example.com/pair-b')

  // Both in place: a first run is offered on what Flab can run on.
  bench.changeSettings({
    repositories: {
      'example.com/shop': bench.path('shop'),
      'example.com/pair-a': bench.path('shop'),
      'example.com/pair-b': bench.path('shop'),
    },
  })
  await page.reload()
  await pair.locator('.line').click()
  await expect(pair.getByRole('form', { name: 'Change pair' })).toBeVisible()
  await goTo(page, 'setup')
  await step(page, 'An engine').getByRole('button', { name: 'Check your engines' }).click()
  // With one product to run on, there is nothing to choose.
  await expect(firstRun(page).getByRole('combobox', { name: 'Model' })).toBeVisible()
  await expect(firstRun(page).getByRole('combobox', { name: 'Product' })).toHaveCount(0)
  expect(errors).toEqual([])
})

test('an address leads to a product however its folder is written, and follows no link', async ({
  page,
  create,
}) => {
  const bench = await create()
  symlinkSync(bench.path('shop'), bench.path('home/link'))
  await bench.serve()
  await bench.openToday(page)
  const field = page.getByRole('combobox', { name: 'Folder of the product' })
  for (const written of [bench.path('shop'), '~/../shop/', `${bench.path('flab')}/../shop`]) {
    await goTo(page, 'today')
    await goTo(page, `setup/add-product/${encodeURIComponent(written)}`)
    await expect(line(page, 'shop').getByRole('textbox').first()).toBeFocused()
    await expect(field).toHaveCount(0)
  }
  // Anybody can write an address, so where a link in it leads isn't looked at.
  for (const written of ['~/link', bench.path('home/link')]) {
    await goTo(page, 'today')
    await goTo(page, `setup/add-product/${encodeURIComponent(written)}`)
    await expect(field).toHaveValue(written)
  }
})

test('an edit after the plan takes the plan away', async ({ page, create }) => {
  const bench = await nobody(create)
  const cart = project(bench)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const git = step(page, 'Your name in Git')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toBeVisible()
  await git.getByRole('textbox', { name: 'Name' }).fill('Bea')
  await expect(plan(page)).toHaveCount(0)
  await git.getByRole('button', { name: 'Review' }).click()
  // What Flab knows then comes late. Until it is there the plan stays, and the form isn't back.
  let answer = () => {}
  const held = new Promise<void>((resolve) => {
    answer = resolve
  })
  await expect(plan(page)).toBeVisible()
  await page.route('**/api/ready', async (route) => {
    await held
    await route.continue()
  })
  const asked = page.waitForRequest('**/api/ready')
  await plan(page).getByRole('button').first().click()
  await asked
  await expect(plan(page)).toBeVisible()
  await expect(git.getByRole('button', { name: 'Review' })).toHaveCount(0)
  answer()
  await expect(plan(page)).toHaveCount(0)

  const flab = step(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toBeVisible()
  await flab.getByRole('combobox').fill(bench.path('home/other'))
  await expect(plan(page)).toHaveCount(0)
  await flab.getByRole('button', { name: 'Review' }).click()
  await doIt(page)

  const product = step(page, 'A product')
  await product.locator('.line').click()
  await product.getByRole('combobox', { name: 'Folder of the product' }).fill(cart)
  await product.getByRole('button', { name: 'Next' }).click()
  await product.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toBeVisible()
  await product.getByRole('textbox', { name: 'Name', exact: true }).fill('basket')
  await expect(plan(page)).toHaveCount(0)
  await product.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toBeVisible()
  await product.getByRole('checkbox').first().uncheck()
  await expect(plan(page)).toHaveCount(0)
})

test('a yes is sent once, and its plan stays until the next step can be opened', async ({
  page,
  create,
}) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const git = step(page, 'Your name in Git')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Review' }).click()
  await expect(plan(page)).toBeVisible()

  let answer = () => {}
  const held = new Promise<void>((resolve) => {
    answer = resolve
  })
  let sent = 0
  await page.route('**/api/ready/change', async (route) => {
    sent += 1
    await held
    await route.continue()
  })
  await plan(page).getByRole('button', { name: 'Save the name' }).click()
  await expect(plan(page).getByRole('button', { name: 'Working…' })).toBeVisible()
  // Nor does the form ask again by itself, or with Enter in a field.
  await git.getByRole('textbox', { name: 'Name' }).press('Enter')
  await expect(plan(page).getByRole('button', { name: 'Working…' })).toBeVisible()
  expect(sent).toBe(1)
  answer()
  await done(page, 'Your name in Git')
  expect(sent).toBe(1)
})

test('a press on a step that opened by itself just now leaves it open', async ({
  page,
  create,
}) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await expect(step(page, 'An engine')).toBeVisible()
  // Somebody aims at the next step, and it opens before the press arrives.
  await page.evaluate(() => {
    const row = document.querySelector('#row-engine') as HTMLElement
    row.addEventListener(
      'focusin',
      () => {
        row.querySelector<HTMLElement>('button.line')?.click()
        document.body.dataset.pressed = 'yes'
      },
      { once: true },
    )
  })
  await nameAndRepository(page)
  await expect(page.locator('body[data-pressed]')).toHaveCount(1)
  const line = step(page, 'An engine').getByRole('button', { name: /^An engine/ })
  await expect(line).toHaveAttribute('aria-expanded', 'true')
  await expect(
    step(page, 'An engine').getByRole('button', { name: 'Check OpenCode' }),
  ).toBeVisible()
  // It is theirs now, so the next press closes it.
  await line.click()
  await expect(line).toHaveAttribute('aria-expanded', 'false')
})

test('what is done leads on to the next thing to do', async ({ page, create }) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await nameAndRepository(page)
  const check = step(page, 'An engine').getByRole('button', { name: 'Check OpenCode' })
  await expect(check).toBeFocused()
  await check.click()
  await expect(step(page, 'A product').getByRole('combobox')).toBeFocused()
})

test('without a Flab repository, Factories leads to Setup', async ({ page, create }) => {
  const bench = await create({ products: [] })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'factories')
  const main = page.getByRole('main')
  await expect(main.getByText('Factories are files in your Flab repository')).toBeVisible()
  await expect(main.locator('iframe:visible')).toHaveCount(0)
  await main.getByRole('button', { name: 'Open Setup' }).click()
  await expect(heading(page)).toHaveText('Setup')
})

test('a program that is missing is said once on a connection', async ({ page, create }) => {
  const bench = await nobody(create)
  bench.write(
    'home/data/flab/connections/mine.yaml',
    'uses: github\ntitle: My bugs\nsettings:\n  filter: is:open\n',
  )
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/connections')
  const main = page.getByRole('main')
  await expect(line(page, 'My bugs')).toContainText('Program missing')
  await expect(main.getByText('cli.github.com').first()).toBeVisible()
  await expect(main.getByText('cli.github.com')).toHaveCount(1)
})

test('GitHub comes first among what can be connected', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/connections')
  await expect(page.locator('main .tiles').getByRole('link')).toHaveText([
    /^GitHub/,
    /^Forgejo/,
    /^Forkline/,
  ])
})

test('a model without an engine stays with OpenCode, whatever else answers', async ({
  page,
  create,
}) => {
  const bench = await onlyClaude(create)
  const script = JSON.stringify([[{ say: 'Hello.' }]])
  bench.program('opencode', `exec '${engine}' '${bench.path('opencode.json')}' '${script}'\n`)
  bench.settings({
    conversation: { model: 'fake/m' },
    tool_maker: { model: 'fake/m' },
    // The engine ends soon, so that no test waits for it.
    idle_minutes: 0.005,
  })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/engines/engine-claude')
  const claude = line(page, 'Claude Code')
  await claude.getByRole('button', { name: 'Check that Claude Code answers' }).click()
  await expect(claude).toContainText('It answered on')
  for (const name of ['New conversations use', 'Tools are made with']) {
    await expect(page.getByRole('combobox', { name, exact: true })).toHaveValue('opencode')
  }
  await bench.flab('talk', 'Hello', '--no-wait')
  const [made] = (await bench.flab('conversations')).conversations
  expect([made.engine, made.model]).toEqual(['opencode', 'fake/m'])
})

test('a model without an engine and without OpenCode is left to do, and undone as one', async ({
  page,
  create,
}) => {
  const bench = await onlyClaude(create)
  const before = { conversation: { model: 'some/large' }, tool_maker: { model: 'some/small' } }
  bench.settings(before)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const engines = step(page, 'An engine')
  await engines.locator('.line').click()
  await expect(engines).toContainText(
    'The model “some/large” for new conversations is one of OpenCode',
  )
  await expect(engines).toContainText('The model “some/small” for making tools is one of OpenCode')

  await engines.getByRole('button', { name: 'Use Claude Code for new conversations' }).click()
  await expect.poll(() => settingsOf(bench).conversation).toEqual({ engine: 'claude' })
  const said = page.getByRole('main').getByRole('status')
  await expect(said.first()).toContainText('New conversations now use Claude Code')
  await expect(said.first()).toContainText('The model “some/large” is cleared')
  await page.getByRole('button', { name: 'Undo' }).click()
  await expect.poll(() => settingsOf(bench).conversation).toEqual(before.conversation)
  await expect(engines).toContainText('“some/large”')

  await engines.getByRole('button', { name: 'Use Claude Code to make tools' }).click()
  await expect.poll(() => settingsOf(bench).tool_maker).toEqual({ engine: 'claude' })
  await expect(said.first()).toContainText('The model “some/small” is cleared')
  await page.getByRole('button', { name: 'Undo' }).click()
  await expect.poll(() => settingsOf(bench).tool_maker).toEqual(before.tool_maker)
})

/** With a Flab repository and a product, and Claude Code as the only engine. */
async function claudeAlone(create: (options?: object) => Promise<Bench>, turns: Turns) {
  const bench = await create()
  const programs = bench.path('programs')
  mkdirSync(programs, { recursive: true })
  for (const name of ['git', 'sh', 'bash', 'grep', 'cat', 'echo', 'mkdir']) {
    const found = (process.env.PATH ?? '')
      .split(delimiter)
      .map((folder) => join(folder, name))
      .find((path) => bench.exists(path))
    if (found) symlinkSync(found, join(programs, name))
  }
  rmSync(join(programs, 'opencode'))
  bench.write('claude/script.json', JSON.stringify({ turns }))
  bench.variables.PATH = programs
  bench.variables.FAKE_CLAUDE = bench.path('claude')
  bench.variables.FLAB_CLAUDE = join(engine, '../fake-claude')
  const { flab_repository, repositories } = settingsOf(bench)
  // An engine ends soon, so that no test waits for it.
  bench.settings({ flab_repository, repositories, idle_minutes: 0.005 })
  return bench
}

test('with only Claude Code, it makes a tool', async ({ page, create }) => {
  const cost =
    'kind: tool\ntitle: Cost by factory\nquery: { from: flab/run, group: factory }\nshow: bars\n'
  const bench = await claudeAlone(create, [
    [...makes('new-tool', { 'extension.yaml': cost }), { say: 'Made.' }],
  ])
  await bench.serve(undefined, [])
  await bench.open(page)
  const run = await askFor(page, 'What does each factory cost?')
  await expect(page.getByText('It reads runs.')).toBeVisible()
  const record = JSON.parse(readFileSync(join(bench.data, `runs/${run}/run.json`), 'utf8'))
  expect(JSON.stringify(record)).toContain('"claude"')
})

test('with only Claude Code, the end of the day starts with it', async ({ page, create }) => {
  const bench = await claudeAlone(create, [[{ say: 'Summed up.' }]])
  await bench.serve(undefined, [])
  await bench.openToday(page)
  await page.getByRole('button', { name: 'Use my own', exact: true }).click()
  const form = page.getByRole('dialog', { name: 'Your end of the day' })
  await form.getByRole('textbox', { name: 'Message' }).fill('Sum up my day.')
  await form.getByRole('button', { name: 'Save' }).click()
  await expect(form).toBeHidden()
  // The start, as a press on "eod" in the commands.
  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Find a command' }).fill('eod')
  await page.keyboard.press('Enter')
  const day = page.getByRole('dialog', { name: 'End of the day' })
  await expect(day).toContainText('Done. You can close your laptop.')
  const [made] = (await bench.flab('conversations')).conversations
  expect(made.engine).toBe('claude')
})

/** On a desktop of its own, so that neither the screen nor SSH of whoever runs the tests counts. */
async function onADesktop(create: (options?: object) => Promise<Bench>) {
  const bench = await create()
  bench.variables = {
    DISPLAY: ':none',
    SSH_CONNECTION: undefined,
    WSL_DISTRO_NAME: undefined,
    WSL_INTEROP: undefined,
  }
  return bench
}

/** As when somebody comes back to the window from another program. */
const comeBack = (page: Page) => page.evaluate(() => window.dispatchEvent(new Event('focus')))
const inMenu = (page: Page) => line(page, 'Flab in your applications menu')
const entryOf = (bench: Bench) => bench.path('home/data/applications/flab-app.desktop')

test('Flab is added to the applications menu and taken out, by a person only', async ({
  page,
  create,
}) => {
  const bench = await onADesktop(create)
  await page.setViewportSize({ width: 390, height: 844 })
  const { url } = await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/look')
  const row = inMenu(page)
  await expect(row).toContainText('Not added')
  await row.locator('.line').click()

  // A program with the token can't press it.
  const token = readFileSync(join(bench.data, 'token'), 'utf8').trim()
  const answer = await fetch(`${url}/api/ready/menu`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
    body: JSON.stringify({ add: true }),
  })
  expect(answer.status).toBe(403)
  expect(bench.exists(entryOf(bench))).toBe(false)

  await row.getByRole('button', { name: 'Add to the menu' }).press('Enter')
  await expect(row).toContainText('Added')
  // The suite runs a copy of the program, see `programs.ts`.
  const built = process.env.FLAB_TARGET ?? join(import.meta.dirname, '../../../target')
  const program = join(built, 'debug/flab')
  await expect(row).toContainText(program)
  await expect(row).toContainText(entryOf(bench))
  expect(readFileSync(entryOf(bench), 'utf8')).toContain(`Exec="${program}" --from-menu`)
  // The keyboard stays on the one button.
  const remove = row.getByRole('button', { name: 'Remove from the menu' })
  await expect(remove).toBeFocused()
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  expect(await sticksOut(page)).toEqual(fits)

  await remove.press('Enter')
  await expect(row).toContainText('Not added')
  expect(bench.exists(entryOf(bench))).toBe(false)
})

test('a file of somebody else in its place is said, and stays', async ({ page, create }) => {
  const bench = await onADesktop(create)
  bench.write('home/data/applications/flab-app.desktop', '[Desktop Entry]\nName=Mine\n')
  await page.setViewportSize({ width: 390, height: 844 })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/look')
  const row = inMenu(page)
  await expect(row).toContainText('Has a problem')
  await row.locator('.line').click()
  await expect(row).toContainText(`${entryOf(bench)} isn't Flab's`)
  await expect(row.locator('.inside').getByRole('button')).toHaveCount(0)
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)

  // Gone, and looked at again, it can be added. A file that appears after that look is refused.
  // One look is on its way while the file goes, and reaches Flab only after.
  const asked = Promise.withResolvers<void>()
  const late = Promise.withResolvers<void>()
  const holdBack = (route: Route) => {
    asked.resolve()
    return late.promise.then(() => route.continue())
  }
  await page.route('**/api/ready', holdBack, { times: 1 })
  await comeBack(page)
  await asked.promise
  rmSync(entryOf(bench))
  late.resolve()
  const add = row.getByRole('button', { name: 'Add to the menu' })
  await expect(add).toBeVisible()
  // The page also looks by itself, at any moment, and takes the button away once it sees a file.
  const looked = page.waitForResponse('**/api/ready')
  await comeBack(page)
  await (await looked).finished()
  // So the file comes while the press is on its way.
  await page.route('**/api/ready/menu', (route) => {
    bench.write('home/data/applications/flab-app.desktop', '[Desktop Entry]\nName=Mine\n')
    return route.continue()
  })
  const pressed = page.waitForResponse('**/api/ready/menu')
  await add.click()
  expect((await pressed).status()).toBe(409)
  await expect(row.getByRole('alert')).toContainText("isn't Flab's")
  expect(readFileSync(entryOf(bench), 'utf8')).toBe('[Desktop Entry]\nName=Mine\n')

  // What was refused isn't said any more once it is put right.
  rmSync(entryOf(bench))
  await comeBack(page)
  await expect(row.getByRole('button', { name: 'Add to the menu' })).toBeVisible()
  await expect(row.getByRole('alert')).toHaveCount(0)
})

test('over SSH there is no applications menu', async ({ page, create }) => {
  const bench = await onADesktop(create)
  bench.variables.SSH_CONNECTION = '1 2 3 4'
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/look')
  await expect(page.getByRole('radio', { name: 'Paper' })).toBeVisible()
  await expect(inMenu(page)).toHaveCount(0)
})

/**
 * A desktop with a stand-in for the program that shows the folder dialog: it writes down how it was
 * asked and prints what the test puts into `answer`. Nothing is ever shown.
 */
function withADialog(bench: Bench) {
  bench.program(
    'chooser',
    `PATH=/usr/bin:/bin
cd ${bench.path('dialog')}
printf '%s\\0' "$@" > asked
echo $$ >> pids
printf 'open\\n'
for i in $(seq 1500); do
  if [ -e answer ]; then cat answer; rm answer; exit 0; fi
  sleep 0.02
done`,
  )
  bench.write('dialog/pids', '')
  Object.assign(bench.variables, {
    FLAB_APP: bench.path('programs/chooser'),
    DISPLAY: ':none',
    SSH_CONNECTION: undefined,
    WSL_DISTRO_NAME: undefined,
    WSL_INTEROP: undefined,
  })
  const pids = () => readFileSync(bench.path('dialog/pids'), 'utf8').split('\n').filter(Boolean)
  return {
    /** The process of the dialog that is the `times`th one. */
    async opened(times: number) {
      await expect.poll(() => pids().length).toBe(times)
      return pids().at(-1) as string
    },
    asked: () => readFileSync(bench.path('dialog/asked'), 'utf8').split('\0').slice(0, -1),
    answer(text: string) {
      bench.write('dialog/answer.new', text)
      renameSync(bench.path('dialog/answer.new'), bench.path('dialog/answer'))
    },
  }
}

/** Whether the process is gone, or only waits to be reaped. */
function gone(pid: string) {
  try {
    return /\) Z /.test(readFileSync(`/proc/${pid}/stat`, 'utf8'))
  } catch {
    return true
  }
}

test('a folder is chosen in a dialog, which only fills in the field', async ({ page, create }) => {
  const bench = await create()
  const dialog = withADialog(bench)
  await page.setViewportSize({ width: 390, height: 844 })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/products/new')
  const path = page.getByRole('combobox', { name: 'Folder of the product' })
  const choose = page.getByRole('button', { name: 'Choose… Folder of the product' })
  const stop = page.getByRole('button', { name: 'Stop waiting' })
  const form = line(page, 'Add a product')
  const submitted: string[] = []
  page.on('request', (request) => {
    if (/\/api\/ready\/(look|change)/.test(request.url())) submitted.push(request.url())
  })

  // It begins where the field points, and fills in what is chosen.
  await path.fill(bench.path('shop/gone'))
  const next = form.getByRole('button', { name: 'Next' })
  const before = await next.boundingBox()
  await choose.press('Enter')
  // Nothing moves: what is said takes the place of the help.
  await expect(form.getByRole('status')).toContainText('The dialog is open')
  await expect(stop).toBeFocused()
  expect(await next.boundingBox()).toEqual(before)
  await dialog.opened(1)
  expect(dialog.asked()).toEqual(['--choose-folder', bench.path('shop')])
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  expect(await sticksOut(page)).toEqual(fits)
  const chosen = bench.path('home/a folder é')
  dialog.answer(`${chosen}\0`)
  await expect(path).toHaveValue(chosen)
  // Not in the field, where a browser would offer its suggestions over what comes next.
  await expect(choose).toBeFocused()
  await expect(stop).toHaveCount(0)
  expect(submitted).toEqual([])
  // As high as the field, and to the right of it.
  const [field_, button] = [await path.boundingBox(), await choose.boundingBox()]
  expect(button?.height).toBe(field_?.height)
  expect(button?.x).toBeGreaterThan(field_?.x ?? 0)

  // Nothing chosen changes nothing.
  await choose.click()
  await dialog.opened(2)
  dialog.answer('')
  await expect(stop).toHaveCount(0)
  await expect(path).toHaveValue(chosen)
  await expect(choose).toBeFocused()

  // Who stops waiting ends the dialog, and can open another one.
  await choose.press('Enter')
  const second = await dialog.opened(3)
  expect(gone(second)).toBe(false)
  await stop.press('Enter')
  await expect.poll(() => gone(second)).toBe(true)
  await expect(stop).toHaveCount(0)
  await expect(choose).toBeFocused()
  await expect(path).toHaveValue(chosen)
  await expect(form.getByRole('alert')).toHaveCount(0)

  // A name that no line can hold is said, and the field stays.
  await choose.click()
  await dialog.opened(4)
  dialog.answer(`${bench.path('home')}/two\nlines\0`)
  await expect(form.getByRole('alert')).toContainText('line break')
  await expect(path).toHaveValue(chosen)

  // Leaving the page ends the dialog too.
  await choose.click()
  await expect(form.getByRole('alert')).toHaveCount(0)
  const last = await dialog.opened(5)
  await goTo(page, 'today')
  await expect.poll(() => gone(last)).toBe(true)
})

test('a chosen folder takes away the plan for another one', async ({ page, create }) => {
  const bench = await nobody(create)
  bench.write('home/gitconfig', '[user]\n\tname = Ana\n\temail = ana@example.com\n')
  const dialog = withADialog(bench)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const flab = step(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Review' }).click()
  const plan = flab.getByRole('region', { name: 'What Flab will do' })
  await expect(plan).toBeVisible()

  await flab.getByRole('button', { name: 'Choose… Folder' }).click()
  await dialog.opened(1)
  dialog.answer(`${bench.path('home/other')}\0`)
  await expect(flab.getByRole('combobox', { name: 'Folder' })).toHaveValue(bench.path('home/other'))
  await expect(plan).toHaveCount(0)
})

test('where no dialog can open, there is only the field', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'settings/products/new')
  await expect(page.getByRole('combobox', { name: 'Folder of the product' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Choose…/ })).toHaveCount(0)
})
