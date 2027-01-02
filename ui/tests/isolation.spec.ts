import { createSocket } from 'node:dgram'
import { readFile } from 'node:fs/promises'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { chromium, expect, type Frame } from '@playwright/test'
import { test } from './base.ts'
import { openRaw, openRuns, slot, title, tool } from './flab.ts'
import { connects, integrity, leaks, navigations, webrtc } from './leaks.ts'

const all = { ...leaks, ...navigations }

async function attempt(frame: Frame, name: string, host: string) {
  const code = `(${all[name]})('${host}', '${integrity}')`
  await frame.evaluate(`Promise.resolve().then(() => { ${code} }).catch(() => {})`).catch(() => {})
}

test('nothing a tool does reaches the network', async ({ baseURL, enter, browserName }, info) => {
  test.skip(browserName === 'webkit', 'It starts a Chromium of its own, and reads its net log')
  // It tries one way after the other, and opens the page again for each that leaves it.
  test.slow()
  // Without isolation the same code must show up in the log, otherwise the test proves nothing.
  const open = createServer((_, res) => res.setHeader('Content-Type', 'text/html').end('<body>'))
  await new Promise<void>((resolve) => open.listen(0, 'localhost', resolve))
  const log = info.outputPath('network.json')
  // Of these ways, those whose name is in the log, which grows while the browser runs.
  const reached = async (place: string, names = Object.keys(all)) => {
    const entries = await readFile(log, 'utf8')
    return names.filter((name) => new RegExp(`(?<![\\w-])${name}\\.${place}\\.test`).test(entries))
  }
  // A profile on disk, because private windows never preconnect.
  const browser = await chromium.launchPersistentContext(info.outputPath('profile'), {
    channel: 'chromium',
    args: [`--log-net-log=${log}`],
  })

  const control = await browser.newPage()
  const url = `http://localhost:${(open.address() as AddressInfo).port}/`
  await control.goto(url)
  for (const name in leaks) await attempt(control.mainFrame(), name, `${name}.control.test`)
  await expect.poll(() => reached('control', Object.keys(leaks))).toEqual(Object.keys(leaks))
  for (const name in navigations) {
    // A page for each: one that is still on its way somewhere can't be sent back for the next.
    const leaving = await browser.newPage()
    await leaving.goto(url)
    await attempt(leaving.mainFrame(), name, `${name}.control.test`)
    await expect.poll(() => reached('control', [name])).toEqual([name])
    await leaving.close()
  }

  const page = await browser.newPage()
  await enter(page)
  await page.goto(`${baseURL}/#runs`)
  const frame = await openRaw(page)
  for (const name in leaks) await attempt(frame, name, `${name}.tool.test`)
  await page.waitForTimeout(1_000)
  for (const name in navigations) {
    await page.goto(`${baseURL}/#runs`)
    await attempt(await openRaw(page), name, `${name}.tool.test`)
    await page.waitForTimeout(300)
  }

  await browser.close()
  open.close()
  expect(await reached('control')).toEqual(Object.keys(all))
  expect(await reached('tool')).toEqual([])
})

test('the policy alone lets no request of a tool out', async ({ page, context }) => {
  const asked = new Set<string>()
  const server = createServer((request, res) => {
    asked.add(request.url?.split('/', 3).slice(1).join(' ') ?? '')
    res.setHeader('Access-Control-Allow-Origin', '*')
    res.setHeader('Content-Type', 'text/html')
    res.end('<!doctype html><body>')
  })
  server.on('upgrade', (request, socket) => {
    asked.add(request.url?.split('/', 3).slice(1).join(' ') ?? '')
    socket.destroy()
  })
  await new Promise<void>((resolve) => server.listen(0, 'localhost', resolve))
  const host = `localhost:${(server.address() as AddressInfo).port}`
  const names = Object.keys(leaks).filter((name) => !connects.includes(name))
  const reached = (place: string) => names.filter((name) => asked.has(`${place} ${name}`))

  // Without isolation, a browser asks for most of these, each as far as it knows it.
  const control = await context.newPage()
  await control.goto(`http://${host}/`)
  for (const name of names) await attempt(control.mainFrame(), name, `${host}/control/${name}`)
  const known = ['fetch', 'script', 'known-script', 'known-modulepreload', 'known-preload']
  await expect.poll(() => reached('control')).toEqual(expect.arrayContaining(known))
  await control.close()

  // As in a browser that doesn't know this header.
  let without = 0
  await page.route(/^http:\/\/[\w-]+\.localhost:/, async (route) => {
    const response = await route.fetch()
    const { 'connection-allowlist': allowlist, ...headers } = response.headers()
    if (allowlist) without++
    await route.fulfill({ response, headers })
  })
  await openRuns(page)
  const frame = await openRaw(page)
  expect(without).toBeGreaterThan(0)
  for (const name of names) await attempt(frame, name, `${host}/tool/${name}`)
  await page.waitForTimeout(1_000)
  // It ran all of them, and is still there.
  expect(await frame.evaluate(() => document.querySelectorAll('script[integrity]').length)).toBe(1)
  expect(reached('tool')).toEqual([])
  server.close()
})

test('WebRTC cannot send anything', async ({ page, browserName }) => {
  // The app's window switches it off itself (experiment 81).
  test.skip(browserName !== 'chromium', 'WebKit and Firefox let a tool send through WebRTC')
  const socket = createSocket('udp4')
  await new Promise<void>((resolve) => socket.bind(0, '127.0.0.1', resolve))
  const { port } = socket.address()
  let packets = 0
  socket.on('message', () => packets++)

  await openRuns(page)
  const frame = await openRaw(page)
  await frame.evaluate(webrtc, port).catch(() => {})
  await page.waitForTimeout(1_000)
  expect(packets).toBe(0)

  await page.evaluate(webrtc, port)
  await expect.poll(() => packets).toBeGreaterThan(0)
  socket.close()
})

test('a tool cannot touch the shell or keep browser data', async ({ page, context }) => {
  await openRuns(page)
  await context.addCookies([{ name: 'session', value: 'secret', domain: 'localhost', path: '/' }])
  await page.evaluate(() => localStorage.setItem('secret', 'secret'))
  const frame = await openRaw(page)

  const errors = await frame.evaluate(async () => {
    const attempts: Record<string, () => unknown> = {
      document: () => parent.document.body,
      location: () => parent.location.href,
      sibling: () => (parent.frames[0] as Window).document.body,
      frameElement: () => (window.frameElement as Element).ownerDocument,
      cookie: () => document.cookie,
      localStorage: () => localStorage.length,
      sessionStorage: () => sessionStorage.length,
      indexedDB: () => indexedDB.open('x'),
      caches: () => caches.open('x'),
      serviceWorker: () => navigator.serviceWorker.register('./raw.js'),
      broadcast: () => new BroadcastChannel('x').postMessage('x'),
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
    return { ...results, origin: self.origin, frames: parent.length }
  })
  expect(errors).toEqual({
    document: 'SecurityError',
    location: 'SecurityError',
    sibling: 'SecurityError',
    frameElement: 'TypeError', // It is null.
    cookie: 'SecurityError',
    localStorage: 'SecurityError',
    sessionStorage: 'SecurityError',
    indexedDB: 'SecurityError',
    caches: 'SecurityError',
    serviceWorker: 'SecurityError',
    broadcast: 'worked', // Only reaches the same opaque origin, so nobody.
    origin: 'null',
    frames: 0, // No tool finds another frame, not even to send it a message.
  })
})

test('no file of a tool takes the place of Flab’s own script in it', async ({ page }) => {
  const scripts: string[] = []
  page.on('response', async (response) => {
    if (/\/raw\/(\w+\/)?flab-first\.js$/.test(response.url())) scripts.push(await response.text())
  })
  await openRuns(page)
  const frame = await openRaw(page)
  const first = await readFile(new URL('../shell/server/first.js', import.meta.url), 'utf8')
  await expect.poll(() => scripts).toEqual([first])
  expect(await frame.evaluate(() => 'taken' in window)).toBe(false)
  // It ran before the tool's own, and is gone.
  expect(
    await frame.evaluate(() => [...document.scripts].map((one) => one.getAttribute('src'))),
  ).toEqual(['./raw.js'])
})

test('navigating away stops the tool, and the page and other tools stay', async ({
  page,
  context,
}) => {
  await openRuns(page)
  const frame = await openRaw(page)
  await frame.evaluate(() => {
    location.search = '?again'
  })
  await expect(slot(page, 'Raw').getByRole('alert')).toContainText('navigated away')
  await expect(page.locator('iframe[title="Raw"]')).toHaveCount(0)

  const other = await openRaw(page)
  await other
    .evaluate(() => {
      window.open('about:blank')
      ;(top as Window).location.href = 'about:blank'
    })
    .catch(() => {})
  await expect(slot(page, 'Runs')).toBeVisible()
  expect(page.url()).toMatch(/localhost:\d+\/#runs$/)
  expect(context.pages()).toHaveLength(1)
})

test('requests outside extension.yaml are refused', async ({ page, receipt }) => {
  await openRuns(page)
  // When the list selects its run, Raw gets a new binding, and Flab doesn't answer the old one.
  await expect(title(page)).not.toBeEmpty()
  const frame = await openRaw(page)
  const refusals = await frame.evaluate(async (receipt) => {
    const { binding } = window.start.inputs.run as { binding: number }
    const ref = (kind: string, id: string) => ({ connection: 'local', kind, id })
    const requests = [
      { type: 'read', binding, ref: ref('flab/run', receipt) },
      { type: 'read', binding, ref: ref('flab/evidence', 'test-failed') },
      { type: 'act', action: 'flab/run.cancel', target: ref('flab/run', receipt) },
      { type: 'select', name: 'run', ref: ref('flab/run', receipt) },
      { type: 'select', name: 'product', ref: ref('flab/run', receipt) },
      { type: 'select', name: 'constructor', ref: null },
    ]
    const answers = []
    for (const request of requests) answers.push(await window.ask(request))
    return answers.map((answer) => answer.message ?? answer.type)
  }, receipt)
  expect(refusals).toEqual([
    'reply',
    'Refused: “reads” in extension.yaml doesn’t have flab/evidence.',
    'Refused: “requests” in extension.yaml doesn’t have flab/run.cancel.',
    'Refused: “selects” in extension.yaml doesn’t have run.',
    'Refused: “selects” in extension.yaml doesn’t have product: flab/run.',
    'Refused: “selects” in extension.yaml doesn’t have constructor.',
  ])
})

test('a tool cannot pass for another one', async ({ page }) => {
  await openRuns(page)
  await expect(tool(page, 'Runs').getByRole('button').first()).toBeVisible()
  const frame = await openRaw(page)
  // The run list stored something under this key.
  const answer = await frame.evaluate(() =>
    window.ask({ type: 'load', key: 'selected', name: 'flab/run-list', tool: 'flab/run-list' }),
  )
  expect(answer).toMatchObject({ type: 'reply', value: null })
})

for (const [what, send] of Object.entries({
  'a malformed message': () => window.port.postMessage({ type: 'read', id: 1, ref: 'everything' }),
  'a message to the window': () => parent.postMessage({ type: 'alive' }, '*'),
  'a press that it only says': () =>
    parent.postMessage(['1,2,3,4', performance.now(), performance.now()], '*'),
  // One of these says that somebody pressed something, and more is a flood.
  'the word for a press, over and over': () => {
    for (let n = 0; n < 20_000; n++) parent.postMessage('flab:pressed', '*')
  },
})) {
  test(`${what} stops the tool`, async ({ page }) => {
    await openRuns(page)
    const frame = await openRaw(page)
    await frame.evaluate(send).catch(() => {})
    await expect(slot(page, 'Raw').getByRole('alert')).toContainText('Flab stopped this tool')
    await expect(page.locator('iframe[title="Raw"]')).toHaveCount(0)
  })
}
