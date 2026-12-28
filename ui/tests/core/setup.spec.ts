/** "Setup" and "First steps": from nothing to an accepted run by following the screen. */
import { mkdirSync, readFileSync, renameSync, rmSync, symlinkSync } from 'node:fs'
import { delimiter, join } from 'node:path'
import type { Page, Route } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { makes } from './asking.ts'
import { type Bench, expect, test, viewer } from './base.ts'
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
/** What is left to do, what is there, and what can be added. */
const todo = (page: Page) => region(page, 'To do')
const computer = (page: Page) => region(page, 'On this computer')
const addNew = (page: Page) => region(page, 'Add something new')
/** One thing to do, and one thing that is there, by its name. */
const task = (page: Page, name: string) => todo(page).getByRole('listitem', { name, exact: true })
const there = (page: Page, name: string) =>
  computer(page).getByRole('listitem', { name, exact: true })
const firstSteps = (page: Page) => region(page, 'First steps')
const heading = (page: Page) => page.getByRole('heading', { level: 1 })

const doIt = async (page: Page) => {
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  await plan.getByRole('button', { name: 'Do it' }).click()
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

async function nameAndRepository(page: Page) {
  const git = task(page, 'Git’s name for you')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Show what it would write' }).click()
  await expect(git.getByRole('region', { name: 'What Flab will do' })).toContainText('name = Ana')
  await doIt(page)
  await expect(git).toHaveCount(0)
  // What is done says what it is, and where it is from.
  await expect(there(page, 'Git’s name for you')).toContainText('Ready')
  await expect(there(page, 'Git’s name for you')).toContainText('Ana <ana@example.com>')
  await expect(there(page, 'Git’s name for you')).toContainText('From ')

  const flab = task(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Show what it would do' }).click()
  await expect(flab.getByRole('region', { name: 'What Flab will do' })).toContainText(
    'flab_repository',
  )
  await doIt(page)
  await expect(flab).toHaveCount(0)
  await expect(there(page, 'Your Flab repository')).toContainText('Ready')
}

test('from nothing to an accepted run', async ({ page, create }) => {
  test.setTimeout(150_000)
  const bench = await nobody(create)
  const cart = project(bench)
  await begin(page, bench)

  // Without a name for Git there is nothing to press that would fail, and it says what it waits for.
  const flab = task(page, 'Your Flab repository')
  await expect(flab).toContainText('After Git’s name for you.')
  await expect(flab.getByRole('button')).toHaveCount(0)
  await nameAndRepository(page)

  const opencode = there(page, 'OpenCode')
  await expect(opencode).toContainText('Not checked')
  await expect(opencode).toContainText('also outside the folder of the work')
  await expect(there(page, 'Claude Code')).toContainText('Not installed')
  await task(page, 'An engine').getByRole('button', { name: 'Check OpenCode' }).click()
  await expect(task(page, 'An engine')).toHaveCount(0)
  await expect(opencode).toContainText('Ready')
  await expect(opencode).toContainText('Used for new conversations')

  const product = task(page, 'A product')
  const path = product.getByRole('combobox', { name: 'Folder of a product to add' })
  await path.fill(bench.path('ca'))
  await expect(product.locator(`datalist option[value="${cart}"]`)).toHaveCount(1)
  await path.fill(cart)
  await product.getByRole('button', { name: 'Look at the folder' }).click()
  const test_ = product.getByRole('textbox', { name: 'Command of test' })
  await expect(test_).toHaveValue('just test')
  await expect(product.getByRole('complementary', { name: 'Good checks' })).toBeVisible()
  await test_.fill('grep -q right answer')
  await product.getByRole('button', { name: 'Show what Flab would add' }).click()
  await expect(product.getByRole('region', { name: 'What Flab will do' })).toContainText(
    'local/cart',
  )
  await doIt(page)
  await expect(there(page, 'cart')).toContainText('grep -q right answer')
  await expect(there(page, 'cart')).toContainText('Ready')
  expect(bench.exists(join(cart, 'ran'))).toBe(false)

  await expect(todo(page)).toContainText('Nothing is left to do.')
  const first = region(page, 'A first run')
  await expect(first.getByRole('textbox', { name: 'Model, as the engine calls it' })).toHaveValue(
    'default',
  )
  await first.getByRole('button', { name: 'Start a small task' }).click()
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

  // Still there in the navigation, under its old address and under its old name.
  await page.getByRole('link', { name: 'Setup', exact: true }).click()
  await expect(page.getByText('Flab has all that it needs.')).toBeVisible()
  await command(page, 'Go to Today')
  await goTo(page, 'ready')
  await expect(heading(page)).toHaveText('Setup')
  await command(page, 'Go to Today')
  await command(page, 'Setup')
  await expect(heading(page)).toHaveText('Setup')
  await page.keyboard.press('Control+k')
  await page.getByRole('combobox', { name: 'Find a command' }).fill('get ready')
  await expect(page.getByRole('option', { name: 'Setup' })).toBeVisible()
})

test('on a phone and with the keyboard', async ({ page, create }) => {
  const bench = await nobody(create)
  await page.setViewportSize({ width: 390, height: 844 })
  await begin(page, bench)
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  const git = task(page, 'Git’s name for you')
  await expect(git.getByRole('textbox', { name: 'Name' })).toBeFocused()
  await page.keyboard.type('Ana')
  await page.keyboard.press('Tab')
  await page.keyboard.type('ana@example.com')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  const plan = git.getByRole('region', { name: 'What Flab will do' })
  await expect(plan).toBeFocused()
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390)
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  await plan.getByRole('button', { name: 'Leave it as it is' }).click()
  await expect(plan).toHaveCount(0)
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
  await steps.getByRole('button', { name: 'Check OpenCode' }).click()
  await expect(heading(page)).toHaveText('Setup')
  await task(page, 'An engine').getByRole('button', { name: 'Check OpenCode' }).click()
  await expect(todo(page)).toContainText('Nothing is left to do.')
  await expect(region(page, 'A first run')).toBeVisible()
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
        expect(await lowControls(page)).toEqual([])
        expect(await sticksOut(page)).toEqual(fits)
      }
      await expect(task(page, 'An engine')).toBeVisible()
      await sound()
      await nameAndRepository(page)
      const product = task(page, 'A product')
      await product.getByRole('combobox', { name: 'Folder of a product to add' }).fill(cart)
      await product.getByRole('button', { name: 'Look at the folder' }).click()
      await product.getByRole('button', { name: 'Show what Flab would add' }).click()
      await expect(page.getByRole('region', { name: 'What Flab will do' })).toBeVisible()
      await sound()
    })
  }
}

test('what is there is seen at once, in an empty home and in one that is set up', async ({
  page,
  create,
}) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await expect(there(page, 'Git’s name for you')).toContainText('Needs a value')
  await expect(there(page, 'Your Flab repository')).toContainText('Not set up')
  await expect(there(page, 'OpenCode')).toContainText('Not checked')
  await expect(there(page, 'OpenCode')).toContainText(`Found at ${bench.path('programs/opencode')}`)
  await expect(there(page, 'Claude Code')).toContainText('Not installed')
  await expect(there(page, 'No product yet')).toBeVisible()
  await expect(there(page, 'No connection yet')).toContainText('Optional')
  await expect(there(page, 'gh')).toContainText('Optional')
  await expect(there(page, 'gh')).toContainText('Not on this computer')

  const full = await create()
  await full.serve()
  await full.openToday(page)
  await goTo(page, 'setup')
  await expect(there(page, 'Your Flab repository')).toContainText(full.path('flab'))
  const shop = there(page, 'shop')
  await expect(shop).toContainText(`Folder ${full.path('shop')}`)
  await expect(shop).toContainText('test cat answer; grep -q right answer')
  await expect(shop).toContainText('Default factory: feature, at commit')
  await expect(shop).toContainText('In ')
})

test('an engine that didn’t answer stays visible beside one that did', async ({ page, create }) => {
  const bench = await create()
  bench.changeSettings({
    engines: {
      opencode: bench.engine('talk', []),
      broken: ['sh', '-c', 'echo this one is broken >&2; exit 1'],
    },
  })
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const broken = there(page, 'broken')
  await broken.getByRole('button', { name: 'Check that broken answers' }).click()
  await expect(broken).toContainText('Didn’t answer')
  const opencode = there(page, 'OpenCode')
  await opencode.getByRole('button', { name: 'Check that OpenCode answers' }).click()
  await expect(opencode).toContainText('Ready')
  await expect(broken).toContainText('Didn’t answer')
  await expect(broken).toContainText('it didn’t answer.')
  await expect(broken.getByText('this one is broken', { exact: false }).first()).toBeHidden()
  await broken.getByText('What Flab and broken said').click()
  await expect(broken.locator('pre')).toContainText('this one is broken')

  // Another engine for new conversations is one press, and one more takes it back.
  await broken.getByRole('button', { name: 'Use broken for new conversations' }).click()
  await expect(broken).toContainText('Used for new conversations')
  const file = () => JSON.parse(readFileSync(join(bench.data, 'settings.json'), 'utf8'))
  expect(file().conversation).toEqual({ engine: 'broken' })
  await broken.getByRole('button', { name: 'Undo' }).click()
  await expect(opencode).toContainText('Used for new conversations')
  expect(file().conversation?.engine).toBeUndefined()
})

test('a product’s checks and default factory are changed where it is', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const shop = there(page, 'shop')
  await shop.getByRole('button', { name: 'Change shop' }).click()
  const form = shop.getByRole('form', { name: 'Change shop' })
  await form.getByRole('button', { name: 'Show what it would change' }).click()
  await expect(form).toContainText('Nothing is different.')
  await form.getByRole('textbox', { name: 'Command of test' }).fill('grep -q right answer')
  await form.getByRole('button', { name: 'Show what it would change' }).click()
  await expect(page.getByRole('region', { name: 'What Flab will do' })).toContainText(
    'grep -q right answer',
  )
  await doIt(page)
  await expect(form).toHaveCount(0)
  await expect(shop.getByRole('listitem')).toHaveText('test grep -q right answer')
})

test('each new thing has a button that leads to where it is made', async ({ page, create }) => {
  test.slow()
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const back = async () => {
    await goTo(page, 'setup')
    await expect(heading(page)).toHaveText('Setup')
  }
  const inRow = (name: string) => addNew(page).getByRole('listitem', { name, exact: true })

  await back()
  await inRow('Product').getByRole('button', { name: 'Add a product' }).click()
  await expect(
    inRow('Product').getByRole('combobox', { name: 'Folder of a product to add' }),
  ).toBeVisible()
  await inRow('Checks for a product').getByRole('button', { name: 'Change checks' }).click()
  await expect(there(page, 'shop').getByRole('form', { name: 'Change shop' })).toBeVisible()

  await inRow('Checks for a product')
    .getByRole('button', { name: 'Ask an agent to set up checks' })
    .click()
  await expect(field(page)).toHaveValue(/about the product `shop`/)

  await back()
  await inRow('Factory').getByRole('button', { name: 'Open Factories' }).click()
  await expect(heading(page)).toHaveText('Factories')
  await back()
  await inRow('Factory').getByRole('button', { name: 'Ask an agent to make a factory' }).click()
  await expect(field(page)).toHaveValue(/factory/)

  // Flab starts no other automation yet, so none is offered.
  await back()
  await expect(addNew(page)).not.toContainText(/automation/i)
  await inRow('The end of your day')
    .getByRole('button', { name: 'Set up the end of the day' })
    .click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')

  await inRow('GitHub').getByRole('link', { name: 'Set up GitHub' }).click()
  await expect(page.getByRole('textbox', { name: 'Title' })).toBeVisible()
  await back()
  await inRow('Tool or panel').getByRole('link', { name: 'Make a panel' }).click()
  await expect(page.getByRole('form', { name: 'New panel' })).toBeVisible()
  // It doesn't begin with mistakes about what nobody has written yet.
  await expect(page.getByRole('form', { name: 'New panel' })).not.toContainText('not right yet')
  await back()
  await inRow('Tool or panel').getByRole('link', { name: 'Ask an agent for a tool' }).click()
  await expect(page.getByRole('textbox', { name: 'What are you missing?' })).toBeVisible()
  await back()
  await inRow('Workspace').getByRole('button', { name: 'New workspace' }).click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await inRow('Extension').getByRole('link', { name: 'Extensions of others' }).click()
  await expect(heading(page)).toHaveText('Tools')
  await back()
  await inRow('Daily file').getByRole('link', { name: 'Choose your file' }).click()
  await expect(heading(page)).toHaveText('Settings')
  await expect(page.getByRole('textbox', { name: 'Daily file' })).toBeFocused()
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
  const form = addNew(page).getByRole('listitem', { name: 'Product', exact: true })
  const field_ = form.getByRole('combobox', { name: 'Folder of a product to add' })
  await expect(field_).toHaveValue(folder)
  await expect(form).toContainText('The address filled in the folder')
  await page.waitForTimeout(300)
  expect(read).toEqual([])
  await form.getByRole('button', { name: 'Look at the folder' }).click()
  await expect(form.getByRole('textbox', { name: 'Name of the product' })).toHaveValue('new-one')

  // A folder that is a product already leads to it.
  await goTo(page, 'today')
  await goTo(page, `setup/add-product/${encodeURIComponent(`${bench.path('shop')}/`)}`)
  await expect(there(page, 'shop')).toBeFocused()
  await expect(page.getByRole('combobox', { name: 'Folder of a product to add' })).toHaveCount(0)

  // Anybody can write an address.
  await goTo(page, 'today')
  await goTo(page, 'setup/add-product/%E0%A4')
  await expect(heading(page)).toHaveText('Setup')
  await goTo(page, 'today')
  await goTo(page, `setup/add-product/${encodeURIComponent('<img src=x onerror=alert(1)>\u202e')}`)
  await expect(page.getByRole('combobox', { name: 'Folder of a product to add' })).toBeVisible()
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
  await expect(there(page, 'Claude Code')).toContainText('Used for new conversations')
  await task(page, 'An engine').getByRole('button', { name: 'Check Claude Code' }).click()
  await expect(task(page, 'An engine')).toHaveCount(0)

  await goTo(page, 'settings')
  for (const name of ['Engine for new conversations', 'Engine that makes tools']) {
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
  const engines = task(page, 'An engine')
  await expect(engines).toContainText('New conversations are set to use OpenCode')
  await engines.getByRole('button', { name: 'Use Claude Code for new conversations' }).click()
  await expect.poll(() => settingsOf(bench).conversation.engine).toBe('claude')
  await expect(engines).toContainText('Tools are set to be made with OpenCode')
  await engines.getByRole('button', { name: 'Use Claude Code to make tools' }).click()
  await expect.poll(() => settingsOf(bench).tool_maker.engine).toBe('claude')
})

test('a product with several repositories has one row, and Setup opens', async ({
  page,
  create,
}) => {
  const bench = await create()
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(error.message))
  bench.write(
    'flab/products/pair/product.yaml',
    'name: pair\nrepositories: [example.com/pair-a, example.com/pair-b]\n',
  )
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await expect(task(page, 'Where your products are').getByRole('combobox')).toHaveCount(2)
  const pair = there(page, 'pair')
  await expect(pair).toHaveCount(1)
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
  await there(page, 'OpenCode').getByRole('button', { name: 'Check that OpenCode answers' }).click()
  const first = todo(page).getByRole('combobox', { name: 'Product' })
  await expect(first.getByRole('option')).toHaveText(['shop'])
  await expect(pair.getByRole('button', { name: 'Change pair' })).toHaveCount(1)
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
  const field = page.getByRole('combobox', { name: 'Folder of a product to add' })
  for (const written of [bench.path('shop'), '~/../shop/', `${bench.path('flab')}/../shop`]) {
    await goTo(page, 'today')
    await goTo(page, `setup/add-product/${encodeURIComponent(written)}`)
    await expect(there(page, 'shop')).toBeFocused()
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
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  const git = task(page, 'Git’s name for you')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Show what it would write' }).click()
  await expect(plan).toBeVisible()
  await git.getByRole('textbox', { name: 'Name' }).fill('Bea')
  await expect(plan).toHaveCount(0)
  await git.getByRole('button', { name: 'Show what it would write' }).click()
  await doIt(page)

  const flab = task(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Show what it would do' }).click()
  await expect(plan).toBeVisible()
  await flab.getByRole('combobox').fill(bench.path('home/other'))
  await expect(plan).toHaveCount(0)
  await flab.getByRole('button', { name: 'Show what it would do' }).click()
  await doIt(page)

  const product = task(page, 'A product')
  await product.getByRole('combobox', { name: 'Folder of a product to add' }).fill(cart)
  await product.getByRole('button', { name: 'Look at the folder' }).click()
  await product.getByRole('button', { name: 'Show what Flab would add' }).click()
  await expect(plan).toBeVisible()
  await product.getByRole('textbox', { name: 'Name of the product' }).fill('basket')
  await expect(plan).toHaveCount(0)
  await product.getByRole('button', { name: 'Show what Flab would add' }).click()
  await expect(plan).toBeVisible()
  await product.getByRole('checkbox').first().uncheck()
  await expect(plan).toHaveCount(0)
})

test('the keyboard stays near what was just done', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const shop = there(page, 'shop')
  const change = shop.getByRole('button', { name: 'Change shop' })
  await change.click()
  const form = shop.getByRole('form', { name: 'Change shop' })
  await form.getByRole('button', { name: 'Add a check' }).click()
  await form.getByRole('textbox', { name: 'Name of check 2' }).fill('lint')
  await form.getByRole('textbox', { name: 'Command of lint' }).fill('true')
  await form.getByRole('button', { name: 'Remove test' }).click()
  await expect(form.getByRole('textbox', { name: 'Name of check 1' })).toBeFocused()
  await form.getByRole('button', { name: 'Remove lint' }).click()
  await expect(form.getByRole('button', { name: 'Add a check' })).toBeFocused()

  const show = form.getByRole('button', { name: 'Show what it would change' })
  await show.click()
  await page.getByRole('button', { name: 'Leave it as it is' }).click()
  await expect(show).toBeFocused()
  await form.getByRole('button', { name: 'Cancel' }).click()
  await expect(change).toBeFocused()

  await change.click()
  await form.getByRole('textbox', { name: 'Command of test' }).fill('true')
  await show.click()
  await doIt(page)
  await expect(shop).toBeFocused()
})

test('what is done leads on to the next thing to do', async ({ page, create }) => {
  const bench = await nobody(create)
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await nameAndRepository(page)
  const check = task(page, 'An engine').getByRole('button', { name: 'Check OpenCode' })
  await expect(check).toBeFocused()
  await check.click()
  await expect(task(page, 'A product').getByRole('combobox')).toBeFocused()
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
  await goTo(page, 'tools/connect')
  const main = page.getByRole('main')
  await expect(main.getByRole('heading', { name: 'My bugs' })).toBeVisible()
  await expect(main.getByText('cli.github.com').first()).toBeVisible()
  await expect(main.getByText('cli.github.com')).toHaveCount(1)
})

test('GitHub comes first among what can be connected', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await expect(addNew(page).getByText(/^Set up (GitHub|Forgejo|Forkline)$/)).toHaveText([
    'Set up GitHub',
    'Set up Forgejo',
    'Set up Forkline',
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
  await goTo(page, 'setup')
  await there(page, 'Claude Code')
    .getByRole('button', { name: 'Check that Claude Code answers' })
    .click()
  await expect(there(page, 'Claude Code')).toContainText('Ready')
  await expect(there(page, 'OpenCode')).toContainText('Used for new conversations')
  await goTo(page, 'settings')
  for (const name of ['Engine for new conversations', 'Engine that makes tools']) {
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
  const engines = task(page, 'An engine')
  await expect(engines).toContainText(
    'The model “some/large” for new conversations has no engine of its own',
  )
  await expect(engines).toContainText('The model “some/small” for making tools has no engine')

  await engines.getByRole('button', { name: 'Use Claude Code for new conversations' }).click()
  await expect.poll(() => settingsOf(bench).conversation).toEqual({ engine: 'claude' })
  const claude = there(page, 'Claude Code')
  await expect(claude).toContainText('New conversations now use Claude Code')
  await expect(claude).toContainText('The model “some/large” is cleared')
  await claude.getByRole('button', { name: 'Undo' }).click()
  await expect.poll(() => settingsOf(bench).conversation).toEqual(before.conversation)
  await expect(engines).toContainText('“some/large”')

  await engines.getByRole('button', { name: 'Use Claude Code to make tools' }).click()
  await expect.poll(() => settingsOf(bench).tool_maker).toEqual({ engine: 'claude' })
  await expect(claude).toContainText('The model “some/small” is cleared')
  await claude.getByRole('button', { name: 'Undo' }).click()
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
  await expect(page.getByText('An agent wrote this tool')).toBeVisible()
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

const inMenu = (page: Page) => there(page, 'Flab in the applications menu')
const entryOf = (bench: Bench) => bench.path('home/data/applications/flab-app.desktop')

test('Flab is added to the applications menu and taken out, by a person only', async ({
  page,
  create,
}) => {
  const bench = await onADesktop(create)
  await page.setViewportSize({ width: 390, height: 844 })
  const { url } = await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  const row = inMenu(page)
  await expect(row).toContainText('Not added')
  // It works without, so it is never left to do.
  await expect(todo(page)).not.toContainText('menu')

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
  await expect(row).toContainText(`It starts ${program}`)
  await expect(row).toContainText(`The entry is ${entryOf(bench)}`)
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
  await goTo(page, 'setup')
  const row = inMenu(page)
  await expect(row).toContainText(`${entryOf(bench)} isn't Flab's`)
  await expect(row.getByRole('button')).toHaveCount(0)
  await expectReadable(page)
  expect(await sticksOut(page)).toEqual(fits)

  // Gone, and looked at again, it can be added. A file that appears after that look is refused.
  rmSync(entryOf(bench))
  await computer(page).getByRole('button', { name: 'Look again' }).click()
  const add = row.getByRole('button', { name: 'Add to the menu' })
  await expect(add).toBeVisible()
  // It appears when the press is on its way. The page looks again by itself too, and would take the
  // button away if it saw the file before.
  const appears = (route: Route) => {
    bench.write('home/data/applications/flab-app.desktop', '[Desktop Entry]\nName=Mine\n')
    return route.continue()
  }
  await page.route('**/api/ready/menu', appears, { times: 1 })
  await add.click()
  await expect(row.getByRole('alert')).toContainText("isn't Flab's")
  expect(readFileSync(entryOf(bench), 'utf8')).toBe('[Desktop Entry]\nName=Mine\n')

  // What was refused isn't said any more once it is put right.
  rmSync(entryOf(bench))
  await computer(page).getByRole('button', { name: 'Look again' }).click()
  await expect(row.getByRole('button', { name: 'Add to the menu' })).toBeVisible()
  await expect(row.getByRole('alert')).toHaveCount(0)
})

test('over SSH there is no applications menu', async ({ page, create }) => {
  const bench = await onADesktop(create)
  bench.variables.SSH_CONNECTION = '1 2 3 4'
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'setup')
  await expect(there(page, 'Your Flab repository')).toBeVisible()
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
  await goTo(page, 'setup')
  await addNew(page).getByRole('button', { name: 'Add a product' }).click()
  const path = page.getByRole('combobox', { name: 'Folder of a product to add' })
  const choose = page.getByRole('button', { name: 'Choose… Folder of a product to add' })
  const stop = page.getByRole('button', { name: 'Stop waiting' })
  const form = addNew(page).getByRole('listitem', { name: 'Product', exact: true })
  const submitted: string[] = []
  page.on('request', (request) => {
    if (/\/api\/ready\/(look|change)/.test(request.url())) submitted.push(request.url())
  })

  // It begins where the field points, and fills in what is chosen.
  await path.fill(bench.path('shop/gone'))
  await choose.press('Enter')
  await expect(form.getByRole('status')).toContainText('A folder dialog is open')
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
  const flab = task(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Show what it would do' }).click()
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
  await goTo(page, 'setup')
  await addNew(page).getByRole('button', { name: 'Add a product' }).click()
  await expect(page.getByRole('combobox', { name: 'Folder of a product to add' })).toBeVisible()
  await expect(page.getByRole('button', { name: /^Choose…/ })).toHaveCount(0)
})
