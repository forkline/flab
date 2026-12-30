/**
 * Flab in a window of its own: a window that is opened on a folder, and what the page does
 * differently in the desktop app, whose engine is WebKit.
 */
import type { Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { type Bench, expect, saved, test } from './base.ts'
import { form, goTo } from './forms.ts'
import { field, openTalk, strip } from './talking.ts'
import { add, itemTitle, row } from './work.ts'

const openFolder = (page: Page, folder: string) =>
  goTo(page, `folder/${encodeURIComponent(folder)}`)
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const dialog = (page: Page) => page.getByRole('dialog')

/** The choice at the top: a list of its own, or a plain one while there is one repository. */
async function isChosenAtTop(page: Page, product: string) {
  const list = page.locator('button.where:visible')
  const plain = page.locator('label.product:visible select')
  await expect(list.or(plain)).toBeVisible()
  if (await plain.isVisible()) await expect(plain).toHaveValue(product)
  else await expect(list).toContainText(product)
}

/** The product is chosen for all that can be begun here. */
async function isAbout(page: Page, product: string) {
  await expect(page).toHaveTitle(`${product} · Flab`)
  await isChosenAtTop(page, product)
  await command(page, 'New work item')
  await expect(dialog(page).getByLabel('Product')).toHaveValue(product)
  await page.keyboard.press('Escape')
  await command(page, 'Start a run')
  await expect(dialog(page).getByLabel('Product')).toHaveValue(product)
  await page.keyboard.press('Escape')
  await command(page, 'New conversation')
  await expect(strip(page).getByLabel('About')).toHaveValue(product)
}

test('a window opened on a folder is about its product, also after a reload', async ({
  page,
  create,
}) => {
  const bench = await create({ products: ['cart', 'shop'] })
  bench.write('shop/src/deep/one.txt', 'one\n')
  await bench.serve()
  await bench.open(page)
  await openFolder(page, bench.path('shop/src/deep'))
  await expect(heading(page)).toHaveText('Work')
  expect(new URL(page.url()).hash).toBe('#work')
  await isAbout(page, 'shop')
  await page.reload()
  await expect(heading(page)).toHaveText('Work')
  await isAbout(page, 'shop')
})

test('two windows on two products don’t change each other', async ({ page, context, create }) => {
  const bench = await create({ products: ['cart', 'shop'] })
  await bench.serve()
  await bench.open(page)
  await openFolder(page, bench.path('shop'))
  await expect(page).toHaveTitle('shop · Flab')

  const other = await context.newPage()
  await bench.open(other)
  await openFolder(other, bench.path('cart'))
  await expect(other).toHaveTitle('cart · Flab')
  await expect(page).toHaveTitle('shop · Flab')
  await page.reload()
  await isAbout(page, 'shop')
  await other.reload()
  await isAbout(other, 'cart')
})

test('an address with a folder doesn’t change what a new window begins with', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ products: ['cart', 'shop'] })
  await bench.serve()
  await bench.open(page)
  await page.locator('button.where:visible').click()
  await dialog(page).getByRole('button', { name: 'cart', exact: true }).click()
  await isChosenAtTop(page, 'cart')

  const linked = await context.newPage()
  await bench.open(linked)
  await openFolder(linked, bench.path('shop'))
  await expect(linked).toHaveTitle('shop · Flab')

  const next = await context.newPage()
  await bench.open(next)
  await isChosenAtTop(next, 'cart')
})

test('the work item of one window doesn’t follow into one about another product', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ products: ['cart', 'shop'] })
  await bench.serve()
  await add(bench, 'Pay twice', '--product', 'cart')
  await add(bench, 'Round the total', '--product', 'shop')
  await bench.open(page)
  await openFolder(page, bench.path('shop'))
  await row(page, /Round the total/).click()
  await expect(itemTitle(page)).toHaveText('Round the total')

  const other = await context.newPage()
  await bench.open(other)
  await openFolder(other, bench.path('cart'))
  await expect(other).toHaveTitle('cart · Flab')
  await expect(itemTitle(other)).toHaveText('Pay twice')
  await expect(itemTitle(page)).toHaveText('Round the total')
})

test('a folder that is no product leads to a new one, and the window becomes its product', async ({
  page,
  create,
}) => {
  test.setTimeout(150_000)
  // Another product, so that there is a choice at the top.
  const bench = await create({ products: ['cart'] })
  bench.write('new one/greeting.txt', 'hello\n')
  bench.write('new one/justfile', 'test:\n  true\n')
  bench.git('new one', 'init', '--quiet', '--initial-branch=main')
  bench.commit('new one')
  await bench.serve()
  await bench.openToday(page)
  await openFolder(page, bench.path('new one'))
  await expect(heading(page)).toHaveText('Settings')
  const form = page.getByRole('listitem', { name: 'Add a product', exact: true })
  const folder = form.getByRole('combobox', { name: 'Folder of the product' })
  await expect(folder).toHaveValue(bench.path('new one'))

  // It leads there once. Somebody who looks elsewhere stays there.
  await goTo(page, 'work')
  await page.reload()
  await expect(heading(page)).toHaveText('Work')
  await expect(page).toHaveTitle('Work · Flab')

  await goTo(page, `setup/add-product/${encodeURIComponent(bench.path('new one'))}`)
  await form.getByRole('button', { name: 'Next' }).click()
  await form.getByRole('button', { name: 'Review' }).click()
  const plan = page.getByRole('region', { name: 'What Flab will do' })
  await plan.getByRole('button', { name: 'Add the product' }).click()
  await expect(page).toHaveTitle('new-one · Flab')
  await goTo(page, 'work')
  await isAbout(page, 'new-one')
})

test('an address with a folder that can’t be read is only the page of Work', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  await goTo(page, 'folder/%E0%A4')
  await expect(heading(page)).toHaveText('Work')
  await expect(page).toHaveTitle('Work · Flab')
})

test('a tool’s link to a new server opens from the press on the question itself', async ({
  page,
  context,
  create,
}) => {
  const address = 'https://example.com/a'
  await context.route('https://example.com/**', (route) => route.fulfill({ body: 'elsewhere' }))
  // WebKit opens a window only while a press is handled.
  await page.addInitScript(() => {
    const open = window.open
    window.open = (...given) => {
      Object.assign(window, { openedIn: window.event?.type ?? 'nothing' })
      return open.apply(window, given)
    }
  })
  const bench = await create()
  writeNotes(
    bench,
    `const flab = await connect()
const button = document.body.appendChild(document.createElement('button'))
button.textContent = 'Outside'
button.onclick = () => void flab.open('${address}')
`,
  )
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Notes')
  await tool(page, 'Notes').getByRole('button', { name: 'Outside' }).click()
  // This server is new for the tool.
  await expect(dialog(page)).toContainText(address)
  const [other] = await Promise.all([
    context.waitForEvent('page'),
    dialog(page).getByRole('button', { name: 'Open them', exact: true }).click(),
  ])
  await expect(other.locator('body')).toHaveText('elsewhere')
  expect(await page.evaluate(() => (window as unknown as { openedIn: string }).openedIn)).toBe(
    'click',
  )
})

test('a link to a heading in a tool goes there, and the tool stays', async ({ page, create }) => {
  const bench = await create()
  writeNotes(
    bench,
    `await connect()
document.body.innerHTML = '<a href="#more">More</a><div style="height: 3000px"></div><h2 id="more">Further down</h2>'
`,
  )
  await bench.serve()
  await bench.open(page)
  await command(page, 'Open Notes')
  await tool(page, 'Notes').getByRole('link', { name: 'More' }).click()
  await expect(tool(page, 'Notes').getByRole('heading', { name: 'Further down' })).toBeInViewport()
  // Longer than Flab takes to find out that a tool isn't there any more.
  await page.waitForTimeout(3_000)
  await expect(page.locator('iframe[title="Notes"]')).toHaveCount(1)
  await expect(slot(page, 'Notes').getByRole('alert')).toHaveCount(0)
})

test('what was typed and not sent is still there after the window was closed', async ({
  page,
  context,
  create,
}) => {
  const bench = await create({ talk: [['answered']], maker: [['answered']] })
  await bench.serve()
  const texts = async (window: Page) => {
    await command(window, 'New work item')
    const work = dialog(window).getByLabel('What is to be done?')
    await expect(work).toBeVisible()
    return [work, () => window.keyboard.press('Escape')] as const
  }
  await openTalk(page, bench)
  await field(page).fill('A message')
  const [work, closeWork] = await texts(page)
  await work.fill('A work item')
  await closeWork()
  await command(page, 'Start a run')
  await dialog(page).getByLabel('What to do').fill('A run')
  await page.keyboard.press('Escape')
  await goTo(page, 'tools/ask')
  await form(page).getByLabel('What are you missing?').fill('A tool')
  // Nothing would be lost, so nothing asks before the window closes.
  await saved(page)
  await page.close()

  const again = await context.newPage()
  await openTalk(again, bench)
  await expect(field(again)).toHaveValue('A message')
  const [workAgain, closeAgain] = await texts(again)
  await expect(workAgain).toHaveValue('A work item')
  await closeAgain()
  await command(again, 'Start a run')
  await expect(dialog(again).getByLabel('What to do')).toHaveValue('A run')
  await again.keyboard.press('Escape')
  await goTo(again, 'tools/ask')
  await expect(form(again).getByLabel('What are you missing?')).toHaveValue('A tool')
})

test('Flab’s own window says nothing about the browser', async ({ page, create }) => {
  // What the app adds to the user agent. What Chromium has and WebKit doesn't is taken away too.
  await page.addInitScript(() => {
    const agent = `${navigator.userAgent} FlabApp/0.1.0`
    Object.defineProperty(Navigator.prototype, 'userAgent', { get: () => agent })
    delete (Navigator.prototype as { userAgentData?: unknown }).userAgentData
  })
  const bench = await create()
  const server = await bench.serve()
  await page.goto(server.url)
  await expect(page.getByText('It signs you in here.')).toBeVisible()
  await expect(page.getByText('signs this browser in')).toHaveCount(0)
  await bench.open(page)
  await expect(page.getByRole('note', { name: 'About this browser' })).toHaveCount(0)
})

test('the desktop app signs its window in by the address, and sees by an id that the page asks', async ({
  page,
  create,
}) => {
  const bench = await create()
  const server = await bench.serve()
  await page.goto(server.url)
  // The app looks for exactly this, and writes exactly that address. See `crates/flab-app`.
  const asks = page.locator('#sign-in')
  await expect(asks).toHaveText('Sign in to Flab')
  const code = new URL(await bench.link()).hash.slice('#sign-in='.length)
  await page.evaluate((code) => {
    location.hash = `sign-in=${code}`
  }, code)
  await expect(asks).toHaveCount(0)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today')
  expect(new URL(page.url()).hash).not.toContain('sign-in')
})

/** A tool of the Flab repository, with this code. */
function writeNotes(bench: Bench, code: string) {
  bench.write('flab/tools/notes/extension.yaml', 'kind: tool\ntitle: Notes\ninputs: {}\n')
  bench.write('flab/tools/notes/main.ts', `import { connect } from '@forkline/flab-tool'\n${code}`)
}
