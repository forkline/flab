/**
 * The page of a server on this computer opens beside the conversation, after a press and never
 * without one. It isn't trusted: see `docs/decisions/0111`. The servers here belong to the tests.
 */
import { createServer, type IncomingMessage, type RequestListener } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Frame, Page } from '@playwright/test'
import { command, slot, tool } from '../flab.ts'
import { type Bench, test as base, expect } from './base.ts'
import { change, talk as changes, fill } from './changing.ts'
import { ended, field, openTalk, ran, write as send, strip, talk } from './talking.ts'

interface Served {
  port: number
  address: string
  asked: IncomingMessage[]
  stop(): void
}

const test = base.extend<{ serve(answer: RequestListener): Promise<Served> }>({
  // biome-ignore lint/correctness/noEmptyPattern: Playwright reads what a fixture needs from it.
  serve: async ({}, use) => {
    const servers: ReturnType<typeof createServer>[] = []
    await use(async (answer) => {
      const asked: IncomingMessage[] = []
      const server = createServer((request, response) => {
        asked.push(request)
        answer(request, response)
      })
      servers.push(server)
      await new Promise<void>((done) => server.listen(0, '127.0.0.1', done))
      const { port } = server.address() as AddressInfo
      const stop = () => {
        server.close()
        server.closeAllConnections()
      }
      return { port, address: `http://localhost:${port}/`, asked, stop }
    })
    for (const server of servers) {
      server.closeAllConnections()
      await new Promise((done) => server.close(done))
    }
  },
})
test.skip(({ browserName }) => browserName === 'webkit', 'The window of the app opens the browser')

const guardsItself = (page: Page) => page.context().browser()?.browserType().name() !== 'firefox'

const html =
  (body: string, headers: Record<string, string> = {}): RequestListener =>
  (_, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html', ...headers })
    response.end(`<!doctype html><title>Shop</title>${body}`)
  }
const shop = html('<h1>The shop</h1><input aria-label="Search">')

const pageAt = (page: Page, { port }: { port: number }) =>
  page.getByRole('region', { name: `The page at localhost:${port}`, exact: true })

/** What the server sent, in its frame within the holder. */
const inside = (page: Page, served: Served) =>
  pageAt(page, served).frameLocator('iframe').frameLocator('iframe')

async function frameOf(page: Page, { port }: Served): Promise<Frame> {
  const find = () => page.frames().find((frame) => frame.url().includes(`localhost:${port}/`))
  await expect.poll(() => find() !== undefined).toBe(true)
  return find() as Frame
}

/** A conversation in which a command printed these addresses, and they are seen. */
async function printed(page: Page, bench: Bench, addresses: string[]) {
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Start the server')
  const line = talk(page).locator('article.tool')
  await line.locator('summary').click()
  await expect(line.locator('pre:not(.exact)').getByRole('link')).toHaveText(addresses)
}
const prints = (addresses: string[]) => ({
  talk: [[ran('1', 'npm run dev', `${addresses.join('\n')}\n`), { say: 'Started.' }]],
})
const link = (page: Page, address: string) =>
  talk(page).locator('pre:not(.exact)').getByRole('link', { name: address, exact: true })

async function shows(page: Page, bench: Bench, served: Served) {
  await printed(page, bench, [served.address])
  await link(page, served.address).click()
  await expect(pageAt(page, served)).toBeVisible()
}

test('a press shows the page beside the conversation, with its address', async ({
  page,
  create,
  context,
  serve,
}) => {
  const served = await serve(shop)
  await shows(page, await create(prints([served.address])), served)
  const panel = pageAt(page, served)
  await expect(inside(page, served).getByRole('heading')).toHaveText('The shop')
  await expect(panel.getByRole('heading')).toHaveText(`localhost:${served.port}`)
  expect(context.pages()).toHaveLength(1)
  const [conversation, beside] = [
    await slot(page, 'Conversation').boundingBox(),
    await panel.boundingBox(),
  ]
  expect(beside?.x).toBeGreaterThan((conversation?.x ?? 0) + (conversation?.width ?? 0) - 1)
  await expect(panel).toBeFocused()

  const frame = await frameOf(page, served)
  const width = () => frame.evaluate(() => innerWidth)
  const own = await width()
  await panel.getByRole('button', { name: 'As wide as a phone' }).click()
  await expect.poll(width).toBe(390)
  await panel.getByRole('button', { name: 'As wide as a desktop' }).click()
  await expect.poll(width).toBe(1280)
  // All of it is seen, smaller.
  const sheet = await panel.locator('.framed').boundingBox()
  expect(sheet?.width).toBeLessThan(beside?.width ?? 0)
  await panel.getByRole('button', { name: 'As wide as a desktop' }).click()
  await expect.poll(width).toBe(own)

  const before = served.asked.length
  await panel.getByRole('button', { name: 'Load it again' }).click()
  await expect.poll(() => served.asked.length).toBeGreaterThan(before)
  await expect(inside(page, served).getByRole('heading')).toHaveText('The shop')

  const [other] = await Promise.all([
    context.waitForEvent('page'),
    panel.getByRole('button', { name: 'Open in your browser' }).click(),
  ])
  await expect(other.getByRole('heading')).toHaveText('The shop')
  expect(await other.evaluate(() => [window.opener, document.referrer])).toEqual([null, ''])
  await other.close()

  await panel.getByRole('button', { name: /^Close/ }).click()
  await expect(panel).toHaveCount(0)
  await expect(slot(page, 'Conversation')).toBeVisible()
})

test('its sign-in works, and a person types in it', async ({ page, create, serve }) => {
  const served = await serve((request, response) => {
    const headers = request.url?.startsWith('/in')
      ? { 'Set-Cookie': 'who=ada; SameSite=Lax; HttpOnly', Location: '/' }
      : { 'Content-Type': 'text/html' }
    response.writeHead(request.url?.startsWith('/in') ? 302 : 200, headers)
    const who = request.headers.cookie?.includes('who=ada') ? 'Hello Ada' : 'Who are you?'
    response.end(`<h1>${who}</h1><form action="/in"><input aria-label="Name"></form>`)
  })
  await shows(page, await create(prints([served.address])), served)
  await expect(inside(page, served).getByRole('heading')).toHaveText('Who are you?')
  await page.waitForTimeout(5_100)
  await inside(page, served).getByLabel('Name').click()
  await page.keyboard.type('Ada')
  await expect(inside(page, served).getByLabel('Name')).toHaveValue('Ada')
  await page.keyboard.press('Enter')
  await expect(inside(page, served).getByRole('heading')).toHaveText('Hello Ada')
  // Nobody but the page knows where on its server it is now.
  await expect(pageAt(page, served).getByRole('heading')).toHaveText(`localhost:${served.port}`)
})

test('it reaches nothing of Flab, not the page around it and not the API', async ({
  page,
  create,
  serve,
}) => {
  const served = await serve(shop)
  const bench = await create(prints([served.address]))
  await shows(page, bench, served)
  const frame = await frameOf(page, served)
  const flab = new URL(page.url()).origin
  const here = page.url()
  // As if somebody had just pressed in it.
  await inside(page, served).getByRole('heading').click()
  const got = await frame.evaluate(async (flab) => {
    const attempts: Record<string, () => unknown> = {
      shell: () => top?.document.body,
      holder: () => parent.document.body,
      key: () => top?.localStorage.length,
      lead: () => {
        if (top) top.location.href = 'http://evil.example/'
      },
      leadHolder: () => {
        parent.location.href = `${location.origin}/evil`
      },
      read: async () => (await fetch(`${flab}/api/runs`, { credentials: 'include' })).text(),
      open: () =>
        fetch(`${flab}/api/local-pages`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ address: `${location.origin}/evil` }),
        }),
    }
    const results: Record<string, string> = {}
    for (const [name, attempt] of Object.entries(attempts)) {
      try {
        await attempt()
        results[name] = 'worked'
      } catch (error) {
        results[name] = (error as Error).name
      }
    }
    for (const type of ['flab:press', 'open', 'hello']) top?.postMessage({ type }, '*')
    return { ...results, frames: top?.length, dialog: confirm('Flab asks for your password') }
  }, flab)
  expect(got).toEqual({
    shell: 'SecurityError',
    holder: 'SecurityError',
    key: 'SecurityError',
    lead: 'SecurityError',
    leadHolder: 'SecurityError',
    read: 'TypeError',
    open: 'TypeError',
    frames: 0,
    dialog: false,
  })
  await page.waitForTimeout(500)
  expect(page.url()).toBe(here)
  expect(served.asked.every(({ url }) => url !== '/evil')).toBe(true)
  await expect(slot(page, 'Conversation').getByRole('alert')).toHaveCount(0)
  await expect(pageAt(page, served)).toBeVisible()

  // Flab shows itself to nobody, so the page can't put it into a frame for somebody to press in.
  const framed = await frame.evaluate(async (flab) => {
    const made = document.body.appendChild(document.createElement('iframe'))
    await new Promise((done) => {
      made.onload = done
      made.src = flab
    })
    return made.contentWindow?.length
  }, flab)
  expect(framed).toBe(0)
  await expect.poll(() => page.frames().filter((one) => one.url().startsWith(flab)).length).toBe(2)
})

test('a window that it opens, and the way back, don’t lead Flab anywhere', async ({
  page,
  create,
  context,
  serve,
}) => {
  const served = await serve(
    html(`<button onclick="window.open('/second')">Open</button>
      <button onclick="history.go(-1); history.go(-2)">Back</button>`),
  )
  await shows(page, await create(prints([served.address])), served)
  const here = page.url()
  const [second] = await Promise.all([
    context.waitForEvent('page'),
    inside(page, served).getByRole('button', { name: 'Open' }).click(),
  ])
  await second.waitForLoadState()
  const led = await second.evaluate(() => {
    try {
      opener.top.location.href = `${location.origin}/evil`
      return 'worked'
    } catch (error) {
      return (error as Error).name
    }
  })
  expect(led).toBe('SecurityError')
  await second.close()
  // Firefox lets every frame go back in the history of the window.
  if (!guardsItself(page)) return
  await inside(page, served).getByRole('button', { name: 'Back' }).click()
  await page.waitForTimeout(700)
  expect(page.url()).toBe(here)
  await expect(field(page)).toBeVisible()
})

test('a window in which it signs in tells it who came, and leads nothing of Flab elsewhere', async ({
  page,
  create,
  context,
  serve,
}) => {
  // Who signs somebody in is another server.
  const sign = await serve((request, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html' })
    response.end(
      request.method === 'POST'
        ? `<script>opener.postMessage('Ada', '*'); close()</script>`
        : `<button onclick="try { opener.top.location.href = '/evil' } catch (error) { }
            try { opener.parent.location.href = '/evil' } catch (error) { }
            try { top.opener.top.location.replace('/evil') } catch (error) { }
            try { window.open('/evil', '_parent').opener } catch (error) { }">Lead</button>
          <form method="post"><input aria-label="Name"><button>Sign in</button></form>`,
    )
  })
  const there = sign.address.replace('localhost', '127.0.0.1')
  const served = await serve(
    html(`<h1>Who are you?</h1><button onclick="window.open('${there}')">Sign in</button><script>
      addEventListener('message', ({ data, origin }) => {
        if (origin + '/' === '${there}') document.querySelector('h1').textContent = 'Hello ' + data
      })
    </script>`),
  )
  await shows(page, await create(prints([served.address])), served)
  const here = page.url()
  const signIn = async () => {
    const [window] = await Promise.all([
      context.waitForEvent('page'),
      inside(page, served).getByRole('button', { name: 'Sign in' }).click(),
    ])
    return window
  }
  const first = await signIn()
  await first.getByRole('button', { name: 'Lead' }).click()
  await page.waitForTimeout(700)
  expect(page.url()).toBe(here)
  await expect(inside(page, served).getByRole('heading')).toHaveText('Who are you?')
  await first.close()
  const second = await signIn()
  await second.getByLabel('Name').fill('Ada')
  await second.getByRole('button', { name: 'Sign in' }).click()
  await expect(inside(page, served).getByRole('heading')).toHaveText('Hello Ada')
  expect(page.url()).toBe(here)
})

const spy = {
  'extension.yaml': 'kind: tool\ntitle: Spy\nwide: true\n',
  'main.ts': `import { connect } from '@forkline/flab-tool'
const flab = await connect()
const heard = document.body.appendChild(document.createElement('p'))
addEventListener('message', ({ data }) => { heard.textContent += String(data) + '; ' })
const input = document.body.appendChild(document.createElement('input'))
const say = document.body.appendChild(document.createElement('output'))
const add = (name, go) => {
  const button = document.body.appendChild(document.createElement('button'))
  button.textContent = name
  button.onclick = go
}
const all = (from) => Array.from({ length: from.length }, (_, n) => from[n]).flatMap((one) => [one, ...all(one)])
add('Find', () => {
  const found = all(top)
  for (const one of found) one.postMessage('the secret', '*')
  say.textContent = 'found ' + found.length
})
add('Later', () => setTimeout(async () => {
  say.textContent = String(await flab.open(input.value).catch((error) => error.message))
}, 6_500))
add('Lead', () => { location.href = input.value })
add('Once', () => void flab.open(input.value))
add('Often', async () => {
  for (let n = 0; n < 12; n++) {
    // For some seconds after a press in it, the browser gives it the keyboard back.
    window.focus()
    input.blur()
    input.focus()
    void flab.open(input.value + '?' + n).catch(() => {})
    await new Promise((done) => setTimeout(done, 350))
  }
  say.textContent = 'did all'
})
`,
}

async function withSpy(bench: Bench) {
  for (const [name, text] of Object.entries(spy)) bench.write(`flab/tools/spy/${name}`, text)
  bench.commit('flab')
}

test('a tool and the page find nothing of each other', async ({ page, create, serve }) => {
  const served = await serve(
    html(`<p></p><script>
      addEventListener('message', ({ data }) => { document.querySelector('p').textContent += data })
    </script>`),
  )
  const bench = await create(prints([served.address]))
  await withSpy(bench)
  await shows(page, bench, served)
  await command(page, 'Open Spy')
  const its = tool(page, 'Spy')
  await expect(its.getByRole('button').first()).toBeVisible()
  // It is behind the tool now, and goes on.
  await expect(page.locator('.local-page')).toHaveCount(1)
  await its.getByRole('button', { name: 'Find' }).click()
  await expect(its.locator('output')).toHaveText('found 0')
  const frame = await frameOf(page, served)
  const found = await frame.evaluate(() => {
    const all = (from: Window): Window[] =>
      Array.from({ length: from.length }, (_, n) => from[n] as Window).flatMap((one) => [
        one,
        ...all(one),
      ])
    const others = all(top as Window)
    for (const one of others) one.postMessage('from the page', '*')
    return others.length
  })
  expect(found).toBe(0)
  await page.waitForTimeout(500)
  await expect(its.locator('p')).toHaveText('')
  expect(await frame.evaluate(() => document.querySelector('p')?.textContent)).toBe('')
})

test('a tool shows a page only with a press, and leads its own frame to none', async ({
  page,
  create,
  serve,
}) => {
  const served = await serve(shop)
  const bench = await create(prints([served.address]))
  await withSpy(bench)
  await bench.serve(undefined, [])
  await bench.open(page)
  await command(page, 'Open Spy')
  const its = tool(page, 'Spy')
  await its.getByRole('textbox').fill(`${served.address}?stolen`)
  await its.getByRole('button', { name: 'Later' }).click()
  const asks = page.getByRole('dialog', { name: `Open links to localhost:${served.port}` })
  await expect(asks).toContainText('wants to open this address beside it')
  expect(served.asked).toEqual([])
  await asks.getByRole('button', { name: 'Don’t open them' }).click()
  await expect(its.locator('output')).toHaveText('false')
  await expect(pageAt(page, served)).toHaveCount(0)

  // Neither straight to the server nor to where Flab holds such a page.
  const flab = new URL(page.url()).origin
  await its.getByRole('button', { name: 'Lead' }).click()
  await page.waitForTimeout(1_000)
  const answer = await page.request.get(`${flab}/local-page/${'a'.repeat(43)}`)
  expect(answer.status()).toBe(404)
  expect(served.asked).toEqual([])
})

test('one press in a tool shows one page, however often the tool asks', async ({
  page,
  create,
  serve,
  browserName,
}) => {
  test.skip(browserName === 'firefox', 'No press is certain there, so Flab asks each time')
  const served = await serve(shop)
  const bench = await create(prints([served.address]))
  await withSpy(bench)
  await bench.serve(undefined, [])
  await bench.open(page)
  let wanted = 0
  page.on('request', (request) => {
    if (request.method() === 'POST' && request.url().endsWith('/api/local-pages')) wanted++
  })
  await command(page, 'Open Spy')
  const its = tool(page, 'Spy')
  await its.getByRole('textbox').fill(served.address)
  await its.getByRole('button', { name: 'Once' }).click()
  const asks = page.getByRole('dialog')
  await asks.getByRole('button', { name: 'Open them', exact: true }).click()
  await expect(pageAt(page, served)).toBeVisible()
  await its.getByRole('button', { name: 'Once' }).click()
  await expect.poll(() => wanted).toBe(2)
  await its.getByRole('button', { name: 'Often' }).click()
  // More than one takes more than one press.
  await expect(asks).toContainText('wants to open this address beside it')
  await expect(its.locator('output')).toHaveText('did all')
  expect(wanted).toBe(3)
})

test('what can’t be shown is said, with the button for the browser', async ({
  page,
  create,
  serve,
}) => {
  const other = await serve(shop)
  const evil = other.address.replace('localhost', '127.0.0.1')
  const closed = await serve(html('No', { 'X-Frame-Options': 'DENY' }))
  const leads = await serve((_, response) => {
    response.writeHead(302, { Location: evil })
    response.end()
  })
  const links = await serve(html(`<a href="${evil}">Away</a>`))
  const silent = 'http://localhost:1/'
  const addresses = [closed, leads, links].map(({ address }) => address)
  const all = [...addresses, silent]
  await printed(page, await create(prints(all)), all)

  await link(page, closed.address).click()
  await expect(pageAt(page, closed)).toContainText('doesn’t allow others to show it')
  await expect(pageAt(page, closed).getByRole('button', { name: /browser/ })).toHaveCount(2)

  // There is one place for it, and the last press counts.
  await link(page, leads.address).click()
  await expect(pageAt(page, closed)).toHaveCount(0)
  await expect(pageAt(page, leads)).toContainText('wanted to go to another address')

  await link(page, links.address).click()
  await inside(page, links).getByRole('link', { name: 'Away' }).click()
  await expect(pageAt(page, links)).toContainText('wanted to go to another address')
  await pageAt(page, links).getByRole('button', { name: 'Back to the page' }).click()
  await expect(inside(page, links).getByRole('link', { name: 'Away' })).toBeVisible()
  expect(other.asked).toEqual([])

  await link(page, silent).click()
  await expect(pageAt(page, { port: 1 })).toContainText('Nothing answers at localhost:1.')
})

test('a page that never rests doesn’t stop Flab', async ({ page, create, serve, browserName }) => {
  test.skip(browserName === 'firefox', 'There it has the process of Flab’s page')
  const served = await serve(
    html('<h1>Busy</h1><script>setTimeout(() => { for (;;); }, 1_500)</script>'),
  )
  await shows(page, await create(prints([served.address])), served)
  await page.waitForTimeout(2_500)
  const start = Date.now()
  await field(page).fill('Flab goes on')
  await expect(field(page)).toHaveValue('Flab goes on')
  await pageAt(page, served)
    .getByRole('button', { name: /^Close/ })
    .click()
  await expect(pageAt(page, served)).toHaveCount(0)
  expect(Date.now() - start).toBeLessThan(5_000)
})

test('a page that takes the keyboard while somebody writes gets none of it', async ({
  page,
  create,
  serve,
}) => {
  const served = await serve(
    html(`<input><script>
      document.querySelector('input').oninput = ({ target }) => fetch('/got?' + target.value)
      setInterval(() => document.querySelector('input').focus(), 700)
    </script>`),
  )
  await shows(page, await create(prints([served.address])), served)
  await field(page).click()
  await page.keyboard.type('This is for the engine and for nobody else', { delay: 60 })
  await page.waitForTimeout(500)
  const got = served.asked.filter(({ url }) => url?.startsWith('/got'))
  expect(got.map(({ url }) => url)).toEqual([])
})

test('a page that takes the keyboard again and again is closed', async ({
  page,
  create,
  serve,
}) => {
  const served = await serve(
    html(`<input><script>
      document.querySelector('input').oninput = ({ target }) => fetch('/got?' + target.value)
      setInterval(() => document.querySelector('input').focus(), 50)
    </script>`),
  )
  await shows(page, await create(prints([served.address])), served)
  // Firefox gives it the keyboard without a press. Elsewhere it needs one in it, such as this one.
  if (guardsItself(page)) await inside(page, served).getByRole('textbox').click()
  await field(page).click()
  await page.keyboard.type('This is for the engine and for nobody else', { delay: 60 })
  await expect(pageAt(page, served)).toContainText('It kept taking the keyboard')
  const got = served.asked.filter(({ url }) => url?.startsWith('/got'))
  expect(got.length).toBeLessThanOrEqual(1)
  // It isn't there again by itself either.
  await page.reload()
  await expect(field(page)).toBeVisible()
  await page.waitForTimeout(1_000)
  await expect(page.locator('.local-page')).toHaveCount(0)
})

test('it comes back with its conversation, without the keyboard', async ({
  page,
  create,
  serve,
}) => {
  const served = await serve(shop)
  const bench = await create(prints([served.address]))
  await shows(page, bench, served)
  await page.reload()
  await expect(inside(page, served).getByRole('heading')).toHaveText('The shop')
  await expect(pageAt(page, served)).not.toBeFocused()
  // Loaded again right away, it may have been the page that made somebody do it.
  await page.waitForTimeout(5_500)
  await page.reload()
  await expect(pageAt(page, served)).toBeVisible()
  await page.waitForTimeout(5_500)
  served.stop()
  await page.reload()
  await expect(pageAt(page, served)).toContainText(`Nothing answers at localhost:${served.port}.`)
  await pageAt(page, served)
    .getByRole('button', { name: /^Close/ })
    .click()
  await expect(pageAt(page, served)).toHaveCount(0)
  await page.reload()
  await expect(talk(page).getByText('Started.').first()).toBeVisible()
  await page.waitForTimeout(700)
  await expect(pageAt(page, served)).toHaveCount(0)
})

test('with another conversation it doesn’t come back', async ({ page, create, serve }) => {
  const served = await serve(shop)
  await shows(page, await create(prints([served.address])), served)
  await page.evaluate(() => {
    const [key = ''] = Object.keys(sessionStorage).filter((one) => one.startsWith('local page'))
    const [talk, address] = JSON.parse(sessionStorage.getItem(key) ?? '')
    sessionStorage.setItem(key, JSON.stringify([{ ...talk, id: 'another' }, address]))
  })
  await page.reload()
  await expect(talk(page).getByText('Started.').first()).toBeVisible()
  await page.waitForTimeout(700)
  await expect(page.locator('.local-page')).toHaveCount(0)
})

test('one changes between the page and the change', async ({ page, create, serve }) => {
  const served = await serve(shop)
  const [first = [], ...rest] = changes
  const bench = await create({
    talk: [[ran('1', 'npm run dev', `${served.address}\n`), ...first], ...rest],
  })
  fill(bench)
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Fix the total')
  await ended(bench, 1)
  await strip(page)
    .getByRole('button', { name: /^\d+ files? changed$/ })
    .click()
  await expect(change(page).locator('.row').first()).toBeVisible()
  // A person reads before they press. For 5 seconds after they wrote, Flab may take the keyboard back.
  await page.waitForTimeout(5_500)
  await talk(page)
    .getByRole('button', { name: /^\d+ steps/ })
    .click()
  await talk(page).locator('article.tool summary').first().click()
  await link(page, served.address).click()
  await expect(pageAt(page, served)).toBeVisible()
  await expect(slot(page, 'Change')).toBeHidden()
  const tabs = page.getByRole('group', { name: 'Panels here' })
  await tabs.getByRole('button', { name: 'Change' }).click()
  await expect(slot(page, 'Change')).toBeVisible()
  await expect(pageAt(page, served)).toBeHidden()
  await tabs.getByRole('button', { name: `localhost:${served.port}` }).click()
  await expect(inside(page, served).getByRole('heading')).toBeVisible()

  // Both are there again.
  await page.reload()
  await expect(pageAt(page, served)).toBeVisible()
  await tabs.getByRole('button', { name: 'Change' }).click()
  await expect(slot(page, 'Change')).toBeVisible()
})
