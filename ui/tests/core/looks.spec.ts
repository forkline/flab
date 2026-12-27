/** Without a product, without a mouse, on a phone, in every theme and in other browsers. */
import type { Page } from '@playwright/test'
import { chooseProduct, goToRuns, title } from '../flab.ts'
import { expectReadable, fits, frameOf, lowControls, sticksOut } from '../look.ts'
import { expect, list, question, start, state, test, viewer } from './base.ts'
import { approve, Bench, write } from './bench.ts'

test('without settings, the page leads to Setup and goes on once they are', async ({
  page,
  create,
}) => {
  const bench = await create({ products: [] })
  await bench.serve()
  await bench.open(page)
  await expect(page.getByRole('heading', { name: 'There is no product yet' })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Open Setup' })).toBeVisible()
  await expect(page.getByText('products/shop/product.yaml')).toBeHidden()
  await page.getByText('Or write the files yourself').click()
  await expect(page.getByText('products/shop/product.yaml')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Start a run' })).toHaveCount(0)

  // Now somebody writes them, and comes back to the page.
  bench.write('flab/README.md', 'Mine\n')
  bench.git('flab', 'init', '--quiet', '--initial-branch=main')
  bench.commit('flab')
  bench.settings({ flab_repository: bench.path('flab') })
  await page.getByRole('button', { name: 'Look again' }).click()
  await expect(page.getByRole('heading', { name: 'There is no product yet' })).toBeVisible()

  bench.write(
    'flab/products/shop/product.yaml',
    'name: shop\nrepositories: [example.com/shop]\nchecks: { test: "true" }\n',
  )
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(list(page).getByText('No runs yet')).toBeVisible()
})

test('several products, one at a time or all of them', async ({ page, create }) => {
  const bench = await create({
    products: ['shop', 'website'],
    builder: [[write('right')], [write('right')]],
    reviewer: approve(2),
  })
  await bench.serve()
  await bench.start('For the shop', 'shop')
  await bench.start('For the website', 'website')
  await bench.open(page)
  const rows = list(page).getByRole('button')
  await expect(rows).toHaveCount(2)
  await chooseProduct(page, 'website')
  await expect(rows).toHaveCount(1)
  await expect(rows).toContainText('For the website')
  await page.reload()
  await expect(rows).toHaveCount(1)
  await page.getByRole('button', { name: 'Start a run' }).click()
  await expect(page.getByRole('dialog').getByLabel('Product')).toHaveValue('website')
  await page.keyboard.press('Escape')
  await expect(page.locator('dialog')).toHaveCount(0)
  await chooseProduct(page, 'Everything')
  await expect(rows).toHaveCount(2)
})

test('a run from start to finish without a mouse', async ({ page, create }) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  await expect(list(page).getByText('No runs yet')).toBeVisible()
  const reach = async (name: string | RegExp, where: 'page' | 'tool') => {
    const target = (where === 'page' ? page : viewer(page))
      .getByRole('button', { name, exact: true })
      .or((where === 'page' ? page : viewer(page)).getByLabel(name))
    for (let n = 0; n < 60; n++) {
      await page.keyboard.press('Tab')
      // Between the page and a tool the focus takes a moment.
      await page.waitForTimeout(30)
      if (await target.evaluateAll((all) => all.some((one) => one.matches(':focus-visible'))))
        return
    }
    throw new Error(`Tab never reached ${name}`)
  }
  await reach('Start a run', 'page')
  await page.keyboard.press('Enter')
  await expect(page.getByLabel('What to do')).toBeFocused()
  await page.keyboard.type('Answer right')
  await reach('Start the run', 'page')
  // It became available a moment ago, and a key counts only after that.
  await expect(page.getByRole('button', { name: 'Start the run' })).not.toHaveAttribute(
    'aria-disabled',
    'true',
  )
  await page.keyboard.press('Enter')
  await expect(question(page)).toBeVisible()
  await reach(/^Message for/, 'tool')
  // These letters move through a diff elsewhere.
  await page.keyboard.type('No problem, thanks')
  await expect(viewer(page).getByLabel(/^Message for/)).toHaveValue('No problem, thanks')
  await page.keyboard.press('Tab')
  await expect(viewer(page).getByRole('button', { name: 'Accept', exact: true })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(state(page)).toHaveText('succeeded')
  // The button is gone, and the keyboard goes on from the title.
  await expect(title(page)).toBeFocused()
})

for (const theme of ['paper', 'night', 'ink', 'blueprint']) {
  test(`${theme}: a real run can be read, also on a phone`, async ({ page, create, browser }) => {
    const bench = await create({
      builder: [
        [write('wrong'), { say: 'A [link](https://example.com).' }],
        [Bench.until('go'), write('right'), { say: 'Done.' }],
      ],
    })
    const server = await bench.serve()
    const phone = await browser.newPage({
      viewport: { width: 390, height: 844 },
      hasTouch: true,
      isMobile: true,
    })
    const setTheme = (theme: string) => {
      if (location.hostname === 'localhost') localStorage.setItem('theme', theme)
    }
    for (const one of [page, phone]) {
      await one.addInitScript(setTheme, theme)
      await one.goto(server.url)
      await expect(one.getByRole('heading', { name: 'Sign in to Flab' })).toBeVisible()
      if (one === page) await expectReadable(one)
      else await check(one)
      await one.goto(await bench.link())
      await expect(one.getByRole('heading', { level: 1 })).toHaveText('Today')
      await goToRuns(one)
    }
    await page.getByRole('button', { name: 'Start a run' }).click()
    await expectReadable(page)
    await page.keyboard.press('Escape')
    await start(phone, 'Answer right')
    await expect(title(phone)).toHaveText('Answer right')
    await expect(viewer(page).getByRole('button', { name: 'build 2' })).toBeVisible()
    await expectReadable(await frameOf(page, 'Run'))
    bench.let('go')
    await expect(question(page)).toBeVisible()
    await expectReadable(page)
    await expectReadable(await frameOf(page, 'Run'))
    await expectReadable(await frameOf(page, 'Runs'))

    await expect(question(phone)).toBeVisible()
    await check(phone)
    await check(await frameOf(phone, 'Run'))
    await phone.getByRole('button', { name: 'Start a run' }).tap()
    await check(phone)
    await phone.keyboard.press('Escape')
    await viewer(phone).getByRole('button', { name: 'Accept', exact: true }).tap()
    await expect(state(phone)).toHaveText('succeeded')
    await check(await frameOf(phone, 'Run'))
    await expect(state(page)).toHaveText('succeeded')
    await expectReadable(await frameOf(page, 'Run'))
    await server.stop()
    await expect(phone.getByText('Flab isn’t answering.')).toBeVisible()
    await check(phone)
    await expect(page.getByText('Flab isn’t answering.')).toBeVisible()
    await expectReadable(page)
    await phone.close()
  })
}

async function check(target: Parameters<typeof sticksOut>[0]) {
  expect(await sticksOut(target)).toEqual(fits)
  expect(await lowControls(target)).toEqual([])
}

/** The page is in a browser, not in Flab’s own window, whatever the project says it is. */
function asBrowser() {
  const agent = navigator.userAgent.replace(/ FlabApp\/\S+$/, '')
  Object.defineProperty(Navigator.prototype, 'userAgent', { get: () => agent })
}

test('a browser that can’t keep tools offline says so once', async ({ page, create }) => {
  // What Firefox doesn't have. See experiment 13.
  await page.addInitScript(asBrowser)
  await page.addInitScript(() => {
    delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
  })
  const warning = (page: Page) => page.getByRole('note', { name: 'About this browser' })
  const bench = await create({ builder: [[Bench.until('go')]] })
  await bench.serve()
  await bench.open(page)
  await expect(warning(page)).toContainText('can’t keep a tool completely offline')
  await expect(warning(page).getByRole('link')).toHaveCount(0)
  await warning(page).getByRole('button', { name: 'I understand' }).click()
  await expect(warning(page)).toHaveCount(0)
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await expect(warning(page)).toHaveCount(0)
})

// `Connection-Allowlist` came with Chromium 152. See experiment 3.
for (const [version, warned] of [
  ['151', true],
  ['152', false],
] as const) {
  test(`Chromium ${version} ${warned ? 'says' : 'doesn’t say'} that tools aren’t offline`, async ({
    page,
    create,
  }) => {
    await page.addInitScript(asBrowser)
    await page.addInitScript((version) => {
      const brands = [
        { brand: 'Not?A_Brand', version: '99' },
        { brand: 'Chromium', version },
      ]
      Object.defineProperty(Navigator.prototype, 'userAgentData', { get: () => ({ brands }) })
    }, version)
    const bench = await create()
    await bench.serve()
    await bench.open(page)
    await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
    await expect(page.getByRole('note', { name: 'About this browser' })).toHaveCount(warned ? 1 : 0)
  })
}

test('Flab says why a product can’t start a run', async ({ page, create }) => {
  const bench = await create()
  bench.settings({ flab_repository: bench.path('flab') })
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  await page.getByLabel('What to do').fill('Answer right')
  await expect(page.getByRole('dialog')).toContainText('shop can’t start a run yet.')
  await expect(page.getByRole('dialog')).toContainText('settings.json')
  await expect(page.getByRole('button', { name: 'Start the run' })).toHaveAttribute(
    'aria-disabled',
    'true',
  )
})

test('the only factory is chosen for a product that names none', async ({ page, create }) => {
  const bench = await create()
  bench.write(
    'flab/products/shop/product.yaml',
    "name: shop\nrepositories: [example.com/shop]\nchecks: { test: 'true' }\n",
  )
  await bench.serve()
  await bench.open(page)
  await page.getByRole('button', { name: 'Start a run' }).click()
  await expect(page.getByLabel('Factory').locator('option:checked')).toContainText('feature')
  await page.getByLabel('What to do').fill('Answer right')
  await page.getByRole('button', { name: 'Start the run' }).click()
  await expect(question(page)).toBeVisible()
})
