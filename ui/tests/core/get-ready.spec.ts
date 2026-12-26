/** "Get ready" and "First steps": from nothing to an accepted run by following the screen. */
import { symlinkSync } from 'node:fs'
import { delimiter, join } from 'node:path'
import type { Page } from '@playwright/test'
import { command, tool } from '../flab.ts'
import { expectReadable, fits, lowControls, sticksOut } from '../look.ts'
import { type Bench, expect, test, viewer } from './base.ts'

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

/** One thing on "Get ready", by its title. */
const row = (page: Page, title: string) =>
  page.locator('details').filter({ has: page.getByRole('heading', { name: title, exact: true }) })

const doIt = async (page: Page) => {
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  await plan.getByRole('button', { name: 'Do it' }).click()
  await expect(plan).toHaveCount(0)
}

async function begin(page: Page, bench: Bench) {
  await bench.serve()
  await bench.openToday(page)
  // By following the screen: the first row of "First steps" leads there.
  const steps = page.getByRole('region', { name: 'First steps' })
  await steps.getByRole('button', { name: 'Get ready' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Get ready')
}

async function nameAndRepository(page: Page) {
  const git = row(page, 'Git’s name for you')
  await git.getByRole('textbox', { name: 'Name' }).fill('Ana')
  await git.getByRole('textbox', { name: 'Email' }).fill('ana@example.com')
  await git.getByRole('button', { name: 'Show what it would write' }).click()
  await expect(git.getByRole('region', { name: 'What Flab will do' })).toContainText('name = Ana')
  await doIt(page)
  await expect(git.locator('summary')).toContainText('Done')

  const flab = row(page, 'Your Flab repository')
  await flab.getByRole('button', { name: 'Show what it would do' }).click()
  await expect(flab.getByRole('region', { name: 'What Flab will do' })).toContainText(
    'flab_repository',
  )
  await doIt(page)
  await expect(flab.locator('summary')).toContainText('Done')
  // What is done folds.
  await expect(flab.getByRole('textbox', { name: 'Folder' })).toBeHidden()
}

test('from nothing to an accepted run', async ({ page, create }) => {
  test.setTimeout(150_000)
  const bench = await nobody(create)
  const cart = project(bench)
  await begin(page, bench)

  // Without a name for Git there is nothing to press that would fail, only the way there.
  const flab = row(page, 'Your Flab repository')
  await expect(flab).toContainText('Git needs your name first.')
  await expect(flab.getByRole('button', { name: 'Show what it would do' })).toHaveCount(0)
  await flab.getByRole('button', { name: 'Go to Git’s name' }).click()
  await expect(page.getByRole('textbox', { name: 'Name' })).toBeFocused()
  await nameAndRepository(page)

  const engines = row(page, 'An engine')
  const opencode = engines.getByRole('listitem', { name: 'opencode' })
  await expect(opencode).toContainText('Found, not tried')
  await expect(opencode).toContainText('also outside the folder of the work')
  await expect(engines.getByRole('listitem', { name: 'claude' })).toContainText(
    'Not on this computer',
  )
  await opencode.getByRole('button', { name: 'Check that it answers' }).click()
  await expect(engines.locator('summary')).toContainText('opencode answers')

  const product = row(page, 'A product')
  const field = product.getByRole('combobox', { name: 'Folder of a product to add' })
  await field.fill(bench.path('ca'))
  await expect(product.locator(`datalist option[value="${cart}"]`)).toHaveCount(1)
  await field.fill(cart)
  await product.getByRole('button', { name: 'Look at the folder' }).click()
  const test_ = product.getByRole('textbox', { name: 'Command of test' })
  await expect(test_).toHaveValue('just test')
  await test_.fill('grep -q right answer')
  await product.getByRole('button', { name: 'Show what Flab would add' }).click()
  await expect(product.getByRole('region', { name: 'What Flab will do' })).toContainText(
    'local/cart',
  )
  await doIt(page)
  await expect(product.locator('summary')).toContainText('cart')
  expect(bench.exists(join(cart, 'ran'))).toBe(false)

  const first = row(page, 'A first run')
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
  const steps = page.getByRole('region', { name: 'First steps' })
  await expect(steps).toContainText('Add a product, done')
  await expect(steps).toContainText('Finish a run of a factory, done')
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

  // Still there from Settings.
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('link', { name: /^Get ready/ }).click()
  await expect(page.getByText('Flab has all that it needs.')).toBeVisible()
})

test('on a phone and with the keyboard', async ({ page, create }) => {
  const bench = await nobody(create)
  await page.setViewportSize({ width: 390, height: 844 })
  await begin(page, bench)
  await expectReadable(page)
  expect(await lowControls(page)).toEqual([])
  const git = row(page, 'Git’s name for you')
  await git.getByRole('textbox', { name: 'Name' }).focus()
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
})

test('“First steps” end by themselves, and are not shown with what is closed', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  const steps = page.getByRole('region', { name: 'First steps' })
  await expect(steps).toContainText('Add a product, done')
  await expect(steps.getByRole('button', { name: 'Start a small task' })).toBeVisible()
  await steps.getByRole('button', { name: 'Start a small task' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Get ready')
  const first = row(page, 'A first run')
  await expect(first).toBeVisible()
  await command(page, 'Go to Today')
  await steps.getByRole('button', { name: 'Look at this repository' }).click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Work')
})

for (const colorScheme of ['light', 'dark'] as const) {
  for (const width of [1440, 390]) {
    test(`“Get ready” can be read and pressed, ${colorScheme} at ${width}`, async ({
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
      await expect(row(page, 'An engine')).toBeVisible()
      await sound()
      await nameAndRepository(page)
      const product = row(page, 'A product')
      await product.getByRole('combobox', { name: 'Folder of a product to add' }).fill(cart)
      await product.getByRole('button', { name: 'Look at the folder' }).click()
      await product.getByRole('button', { name: 'Show what Flab would add' }).click()
      await expect(page.getByRole('region', { name: 'What Flab will do' })).toBeVisible()
      await sound()
    })
  }
}
