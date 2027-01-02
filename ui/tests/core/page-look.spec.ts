/**
 * The agent looks at the page that the person has open beside the conversation, in a browser of its
 * own. Here that is the real Chromium of these tests: see `docs/decisions/0111`. What a stand-in can
 * show is in `crates/flab/tests/runs/page_look.rs`.
 */
import { chmodSync, writeFileSync } from 'node:fs'
import { chromium, type Page } from '@playwright/test'
import { expect } from './base.ts'
import type { Bench, Step } from './bench.ts'
import { html, prints, type Served, shows, test } from './serving.ts'
import { ended, write as send, talk } from './talking.ts'

test.skip(({ browserName }) => browserName === 'webkit', 'The window of the app opens the browser')
// Each look starts a browser.
test.setTimeout(90_000)

const look = (...looks: object[]): Step[] => [
  ...looks.map((one): Step => ({ flab_shown: ['look_at_page', one] })),
  { say: 'I looked.' },
]
const talks = (address: string, ...looks: object[]) => ({
  talk: [...prints([address]).talk, look(...looks)],
})

/** Started as Playwright starts it, because what runs the tests may allow no sandbox. */
function withChromium(bench: Bench) {
  const program = bench.path('chromium')
  writeFileSync(program, `#!/bin/sh\nexec '${chromium.executablePath()}' --no-sandbox "$@"\n`)
  chmodSync(program, 0o755)
  bench.variables = { ...bench.variables, FLAB_LOOK_BROWSER: program }
}

/** The steps of the looks, once all are done. */
async function looked(page: Page, bench: Bench, served: Served, words: string) {
  await shows(page, bench, served)
  await send(page, words)
  await ended(bench, 2)
  await expect(talk(page).getByText('I looked.')).toBeVisible()
  // Once the turn has ended, all that it did is one line, which opens.
  await talk(page)
    .getByRole('button', { name: /looked at \d page/i })
    .click()
  return talk(page).locator('article.tool').filter({ hasText: 'ooked at' })
}

test('it looks by itself, and its picture is in the conversation', async ({
  page,
  create,
  serve,
}) => {
  const body = `<style>body { margin: 0; height: 3000px; font: 20px sans-serif }
h1 { margin: 0; padding: 24px; background: #0b6b4f; color: white }</style>
<h1>Your cart</h1><p>Two lamps</p><script>console.error('No price for', 'lamp'); nowhere()</script>`
  const served = await serve(html(body, { 'Content-Type': 'text/html' }))
  const bench = await create(
    talks(served.address, { path: '/cart', size: 'phone' }, { whole: true, from: 2_000 }),
  )
  withChromium(bench)
  const steps = await looked(page, bench, served, 'Is the cart right?')
  await expect(steps).toHaveCount(2)
  const [cart, whole] = [steps.first(), steps.last()]
  await expect(cart.locator('summary')).toContainText('Looked at /cart')
  await expect(whole.locator('summary')).toContainText('Looked at the page')

  // Folded, as the others.
  const picture = cart.getByRole('button', { name: /^Picture .* Open it large\.$/ })
  await expect(picture).toBeHidden()
  await cart.locator('summary').click()
  await expect(picture).toHaveAccessibleName(
    `Picture “${served.address}cart”, 390 × 844. Open it large.`,
  )
  const size = (image: HTMLImageElement) => [image.naturalWidth, image.naturalHeight]
  await expect.poll(() => picture.locator('img').evaluate(size)).toEqual([390, 844])
  const words = cart.locator('pre:not(.exact)')
  await expect(words).toContainText('No price for lamp')
  await expect(words).toContainText('nowhere is not defined')
  await picture.click()
  const large = talk(page).getByRole('dialog', { name: `${served.address}cart` })
  await expect(large).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(large).toHaveCount(0)

  await whole.locator('summary').click()
  await expect(whole.getByRole('button', { name: /1,280 × 1,000\. Open/ })).toBeVisible()
})

test('from no page does it get to Flab or to another server', async ({ page, create, serve }) => {
  const other = await serve(html('<h1>Another</h1>'))
  const flab = () => `http://localhost:${new URL(page.url()).port}/`
  const leads = (where: () => string) => `<script>location = '${where()}'</script>`
  const pages: Record<string, () => string> = {
    '/script': () => leads(() => other.address),
    '/later': () =>
      `<h1>Here</h1><script>setTimeout(() => location = '${other.address}', 100)</script>
<img src="/slow">`,
    '/frames': () => `<h1>Here</h1><iframe src="${flab()}"></iframe><script>
const says = (what) => console.error(what)
for (const at of ['${flab()}', '${flab().replace('localhost', '127.0.0.1')}'])
  fetch(at, { mode: 'no-cors' }).then(() => says('fetch came'), () => says('fetch stopped ' + at))
const socket = new WebSocket('${flab().replace('http', 'ws')}')
socket.onclose = () => says('socket stopped')
</script>`,
  }
  const served = await serve((request, response) => {
    const path = request.url ?? ''
    const to = { '/to-flab': flab(), '/to-another': other.address }[path]
    if (to) return response.writeHead(302, { Location: to }).end()
    if (path === '/slow') return setTimeout(() => response.end(), 1_000)
    return html(pages[path]?.() ?? '<h1>Shop</h1>')(request, response)
  })
  const refused = ['/to-flab', '/to-another', '/script', '/later']
  const paths = [...refused, '/frames'].map((path) => ({ path }))
  const bench = await create(talks(served.address, ...paths))
  withChromium(bench)
  const steps = await looked(page, bench, served, 'Look at all of them')
  await expect(steps).toHaveCount(paths.length)
  for (const [at, path] of refused.entries()) {
    const step = steps.nth(at)
    await expect(step.locator('summary'), path).toContainText(path)
    if (!(await step.locator('pre:not(.exact)').isVisible())) await step.locator('summary').click()
    await expect(step.locator('pre:not(.exact)'), path).toContainText('wants to go to')
    await expect(step.getByRole('button', { name: /^Picture/ }), path).toHaveCount(0)
  }
  expect(other.asked).toHaveLength(0)

  const frames = steps.last()
  await frames.locator('summary').click()
  const words = frames.locator('pre:not(.exact)')
  await expect(words).toContainText(`fetch stopped ${flab()}`)
  await expect(words).toContainText('fetch stopped http://127.0.0.1')
  await expect(words).toContainText('socket stopped')
  await expect(words).not.toContainText('came')
})
