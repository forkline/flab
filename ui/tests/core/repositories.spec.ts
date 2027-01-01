/**
 * What goes on in one repository, with two trackers and a foreman that are fakes on this computer.
 * See `docs/decisions/0103-a-repository-is-an-address.md`.
 */
import { chmodSync, rmSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Page } from '@playwright/test'
import { allowClipboard, slot } from '../flab.ts'
import { type Bench, expect, test } from './base.ts'
import { goTo } from './forms.ts'
import { ago, asking, connect as connectForkline, Forkline, worker } from './there.ts'
import { addTickets, connect, setTickets, ticket } from './tickets.ts'

const token = 'made-up-0123456789abcdef'
const forge = { id: 1, full_name: 'acme/shop' }

/** A Forgejo with one issue in a repository of the same name as one on GitHub. */
async function forgejo() {
  const issue = {
    id: 700,
    number: 7,
    title: 'Fix the receipts of the forge',
    body: '',
    html_url: 'https://code.example/acme/shop/issues/7',
    state: 'open',
    updated_at: '2026-12-23T10:12:00+01:00',
    assignees: null,
    labels: [],
    milestone: null,
    repository: forge,
  }
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://127.0.0.1')
    let body: unknown = [issue]
    if (pathname.endsWith('/user')) body = { login: 'ana' }
    else if (pathname.endsWith('/timeline') || pathname.endsWith('/reviews')) body = []
    else if (pathname.endsWith('/status')) body = { total_count: 0 }
    response.end(JSON.stringify(body))
  })
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve))
  const { port } = server.address() as AddressInfo
  const close = () => {
    server.close()
    server.closeAllConnections()
  }
  return { url: `http://127.0.0.1:${port}`, close }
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

/** The tool of the workspace in front. The others stay as they were left. */
const shown = (page: Page, title: string) =>
  page.frameLocator(`.workspace:visible iframe[title="${title}"]`)
const where = (page: Page) => page.locator('.workspace:visible button.where')
const dialog = (page: Page) => page.getByRole('dialog', { name: 'What to look at' })
const pick = async (page: Page, name: string | RegExp) => {
  await where(page).click()
  await dialog(page).getByRole('button', { name }).click()
}
const heading = (page: Page) => page.getByRole('heading', { level: 1 })
const below = (page: Page) => page.locator('.workspace:visible footer')

/** Asks the trackers until what they show is in the list of repositories. */
async function seen(page: Page, address: string) {
  await expect(async () => {
    const all = await page.evaluate(async () => {
      const headers = {
        Authorization: `Bearer ${localStorage.getItem('key')}`,
        'Content-Type': 'application/json',
      }
      await fetch('/api/connections/look', { method: 'POST', headers, body: '{}' })
      return (await fetch('/api/repositories', { headers })).text()
    })
    expect(all).toContain(address)
  }).toPass({ timeout: 45_000 })
}

/** The pictures, if somebody wants them: `PICTURES=<folder>`. */
async function picture(page: Page, name: string) {
  const folder = process.env.PICTURES
  if (!folder) return
  for (const [width, height] of [
    [1440, 900],
    [1280, 720],
    [390, 844],
  ] as const) {
    await page.setViewportSize({ width, height })
    for (const colorScheme of ['light', 'dark'] as const) {
      await page.emulateMedia({ colorScheme })
      await page.screenshot({ path: `${folder}/${name}-${width}-${colorScheme}.png` })
    }
  }
  await page.setViewportSize({ width: 1360, height: 820 })
  await page.emulateMedia({ colorScheme: 'light' })
}

/** Nothing sticks out to the side. */
const fits = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)

test('with one repository there is no choice, and nothing says the word', async ({
  page,
  create,
}) => {
  const bench = await create()
  await bench.serve()
  await bench.openToday(page)
  for (const place of ['today', 'work', 'runs']) {
    await page.goto(new URL(`/#${place}`, page.url()).href)
    await expect(heading(page)).toHaveText(new RegExp(place, 'i'))
    await expect(where(page)).toHaveCount(0)
    await expect(page.locator('.workspace:visible > header')).not.toContainText(/repositor/i)
  }
})

test('a tool of yours gets the repository of its input, and no list of them', async ({
  page,
  create,
}) => {
  const bench = await create()
  bench.write(
    'flab/tools/where/extension.yaml',
    'kind: tool\ntitle: Where\ninputs: { repository: flab/repository }\n',
  )
  bench.write(
    'flab/tools/where/main.ts',
    `import { connect } from '@forkline/flab-tool'
const flab = await connect<any>()
flab.watch('repository', async (ref: any, view: any) => {
  const all = await view.list('flab/repository').then(JSON.stringify, String)
  document.body.textContent = ref?.id + ' ' + all
})
`,
  )
  const inputs = '{ repository: { pin: "example.com/shop" } }'
  bench.write(
    'flab/workspaces/one.yaml',
    `title: One\nlayout: { columns: [{ panels: [{ id: where, tool: local/where, inputs: ${inputs} }] }] }\n`,
  )
  await bench.serve(undefined, [])
  await bench.open(page)
  await goTo(page, 'one')
  await expect(shown(page, 'Where').locator('body')).toHaveText(
    'example.com/shop Error: Refused: a tool gets the repository that is chosen, and no list of them.',
  )
})

test.describe('with a tracker on each of two hosts and a foreman', () => {
  let stop: (() => unknown)[] = []
  test.afterEach(async () => {
    await Promise.all(stop.map((one) => one()))
    stop = []
  })

  test('the page of a repository shows only what is in it', async ({ page, create }) => {
    test.setTimeout(180_000)
    const fake = new Forkline()
    stop.push(await fake.start())
    asking(fake)
    fake.workers.r1 = [worker('w1', 'Count the receipts', 'running', { started_at: ago(5) })]
    fake.entries = [
      {
        id: 'e1',
        repository_id: 'r1',
        repository_owner: 'acme',
        repository_name: 'shop',
        repository_url: 'https://github.com/acme/shop.git',
      },
    ]
    const server = await forgejo()
    stop.push(server.close)
    const bench: Bench = await create()
    addTickets(bench)
    setTickets(bench, [
      ticket(12, { title: 'Round the totals', pulls: [{ checks: 'FAILURE', asked: ['ana'] }] }),
      ticket(3, { title: 'Print the date', repository: 'acme/website' }),
    ])
    bench.write('home/secret/token', `${token}\n`)
    chmodSync(bench.path('home/secret/token'), 0o600)
    connect(
      bench,
      'forge',
      'Our forge',
      { server: server.url, from: 'acme/shop', token: '~/secret/token' },
      'forgejo',
    )
    connectForkline(bench, fake)
    await bench.serve()
    await bench.openToday(page)
    await allow(page, 'work', 'forge', 'fl')
    await seen(page, 'code.example/acme/shop')
    await seen(page, 'github.com/acme/website')
    await page.reload()

    // Today only leads there.
    await expect(where(page)).toHaveText('Repositories')
    await where(page).click()
    await expect(dialog(page).getByRole('region', { name: 'Products' })).toHaveCount(0)
    await expect(dialog(page).getByRole('searchbox')).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(where(page)).toBeFocused()

    await pick(page, /^acme\/shop github\.com$/)
    await expect(heading(page)).toHaveText('acme/shop')
    await expect(page.locator('.workspace:visible > header')).toContainText('On github.com')
    await expect(shown(page, 'Open').getByText('Round the totals')).toBeVisible()
    await expect(shown(page, 'Open').getByText('Fix the receipts of the forge')).toHaveCount(0)
    await expect(shown(page, 'Open').getByText('Print the date')).toHaveCount(0)
    await expect(shown(page, 'At work').getByText('Count the receipts')).toBeVisible({
      timeout: 45_000,
    })
    await expect(shown(page, 'Needs you').getByText('Which database')).toBeVisible()
    await expect(below(page)).toContainText('No product names it')
    await expect(below(page)).toContainText('Shown by')
    await expect(slot(page, 'Open').getByRole('button', { name: /More/ })).toHaveCount(0)
    await expect(page).toHaveTitle(/acme\/shop · Flab$/)
    await picture(page, 'page')
    expect(await fits(page)).toBe(true)

    // The same path on another host is another repository, and the button says which.
    await pick(page, /^acme\/shop code\.example$/)
    await expect(where(page)).toContainText('code.example/acme/shop')
    await expect(shown(page, 'Open').getByText('Fix the receipts of the forge')).toBeVisible()
    await expect(shown(page, 'Open').getByText('Round the totals')).toHaveCount(0)
    await expect(shown(page, 'At work').getByText('Nothing works right now.')).toBeVisible()

    // The page is there again after a reload, and an address that Flab doesn't know says so.
    await page.reload()
    await expect(heading(page)).toHaveText('acme/shop')
    await page.goto(new URL('/#repository/nowhere.example%2Fa%2Fb', page.url()).href)
    await expect(below(page)).toContainText('Flab has nothing from this address.')

    await allowClipboard(page.context())
    await below(page).getByRole('button', { name: 'Copy this page as a file' }).click()
    const file = await page.evaluate(() => navigator.clipboard.readText())
    expect(file).toContain('follow: workspace.repository')

    // The copy is a page of the person, which follows the choice and stays.
    bench.write('flab/workspaces/one-repository.yaml', file)
    await page.reload()
    await page.goto(new URL('/#one-repository', page.url()).href)
    await expect(heading(page)).toHaveText('One repository')
    await expect(shown(page, 'Open').getByText('Fix the receipts of the forge')).toBeVisible()
    await expect(shown(page, 'Open').getByText('Round the totals')).toBeVisible()
    await pick(page, /^acme\/shop github\.com$/)
    await expect(heading(page)).toHaveText('One repository')
    await expect(shown(page, 'Open').getByText('Fix the receipts of the forge')).toHaveCount(0)
    await expect(shown(page, 'Open').getByText('Round the totals')).toBeVisible()
    await picture(page, 'own')

    // With one product there is none to choose, and everything is how one gets back.
    await page.goto(new URL('/#work', page.url()).href)
    await expect(where(page)).toContainText('Everything')
    await pick(page, /^acme\/shop code\.example$/)
    await expect(heading(page)).toHaveText('acme/shop')
    await pick(page, /^Everything$/)
    await expect(heading(page)).toHaveText('Work')
  })
})

for (const count of [3, 30, 300]) {
  test(`${count} repositories from one connection, without a product`, async ({ page, create }) => {
    test.setTimeout(180_000)
    const bench = await create()
    addTickets(bench)
    rmSync(bench.path('flab/products'), { recursive: true })
    const name = (n: number) => `acme/repo-${String(n).padStart(3, '0')}`
    setTickets(
      bench,
      Array.from({ length: count }, (_, n) =>
        ticket(n + 1, { title: `Ticket of ${name(n)}`, repository: name(n) }),
      ),
    )
    await bench.serve()
    await bench.openToday(page)
    await allow(page, 'work')
    await seen(page, `github.com/${name(count - 1)}`)
    await page.reload()
    await where(page).click()
    const all = dialog(page).getByRole('region', { name: 'Repositories' }).getByRole('button')
    await expect(all).toHaveCount(count)
    await expect(dialog(page).getByRole('searchbox')).toHaveCount(count >= 10 ? 1 : 0)
    await picture(page, `choose-${count}`)
    expect(await fits(page)).toBe(true)

    // With the keyboard alone.
    if (count >= 10) {
      await expect(dialog(page).getByRole('searchbox')).toBeFocused()
      await page.keyboard.type('nothing like it')
      await expect(dialog(page)).toContainText('Nothing has these words.')
      await page.keyboard.press('ControlOrMeta+a')
      await page.keyboard.type(name(count - 1).slice(5))
      await expect(all).toHaveCount(1)
      await page.keyboard.press('ArrowDown')
      await expect(all).toBeFocused()
      await page.keyboard.press('ArrowUp')
      await expect(dialog(page).getByRole('searchbox')).toBeFocused()
      await page.keyboard.press('Enter')
    } else {
      await expect(all.first()).toBeFocused()
      await page.keyboard.press('ArrowDown')
      await page.keyboard.press('ArrowDown')
      await page.keyboard.press('Enter')
    }
    await expect(heading(page)).toHaveText(name(count - 1))
    await expect(shown(page, 'Open').getByText(`Ticket of ${name(count - 1)}`)).toBeVisible()
    await expect(shown(page, 'Open').getByText('1 open.')).toBeVisible()
    await picture(page, `page-of-${count}`)
    expect(await fits(page)).toBe(true)
  })
}
