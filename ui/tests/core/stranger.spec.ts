/** Another program takes the port of a Flab that stopped, while Flab's page is still open. */
import { connect, createServer, type Server, type Socket } from 'node:net'
import type { Page, Request } from '@playwright/test'
import { command, goToRuns, selectRun, slot, title } from '../flab.ts'
import { expect, list, press, question, state, test, viewer } from './base.ts'

const gone = (page: Page) => page.getByText('Flab isn’t answering.')
const signInTitle = (page: Page) => page.getByRole('heading', { name: 'Sign in to Flab' })
const keyOf = (page: Page) => page.evaluate(() => localStorage.getItem('key') as string)

/**
 * Waits until these pages have all that they asked for, apart from the stream of events, which stays
 * open. The browser asks once more for what had no answer when Flab ended, of whoever has the port
 * then (experiment 70), and a stranger should hear only what the page asks them. Call it before the
 * pages load.
 */
function answered(...pages: Page[]) {
  const open = new Set<Request>()
  for (const page of pages) {
    page.on('request', (request) => {
      if (!/\/api\/events(\?|$)/.test(request.url())) open.add(request)
    })
    page.on('requestfinished', (request) => open.delete(request))
    page.on('requestfailed', (request) => open.delete(request))
  }
  return () => expect.poll(() => [...open].map((request) => request.url())).toEqual([])
}

/** The page of the runs, with both of its tools there and nothing on its way. */
async function loaded(page: Page, quiet: () => Promise<void>) {
  await expect(list(page).getByText('No runs yet')).toBeVisible()
  await expect(viewer(page).getByText('Select a run to see what happened.')).toBeVisible()
  await quiet()
}

interface Heard {
  first: string
  host: string
  text: string
  body: string
}
type Said = { status?: number; body: string } | undefined
type Answer = (heard: Heard) => Said | Promise<Said>

const json = (body: object, status = 200) => ({ status, body: JSON.stringify(body) })

/** Listens on both addresses, as Flab does, and keeps its connections when it gives up the port. */
class Stranger {
  heard: Heard[] = []
  answer: Answer
  #servers: Server[] = []
  #sockets = new Set<Socket>()

  constructor(answer: Answer) {
    this.answer = answer
  }

  async listen(port: string) {
    for (const host of ['127.0.0.1', '::1']) {
      const server = createServer((socket) => this.#serve(socket))
      await new Promise<void>((resolve, reject) => {
        server.once('error', reject).listen(Number(port), host, resolve)
      }).catch((error) => {
        // A computer without IPv6 has only one address.
        if (host === '127.0.0.1' || error.code === 'EADDRINUSE') throw error
      })
      this.#servers.push(server)
    }
  }

  #serve(socket: Socket) {
    this.#sockets.add(socket)
    socket.on('error', () => {})
    let text = ''
    socket.on('data', async (data) => {
      text += data
      const [head = '', body] = text.split('\r\n\r\n')
      const length = Number(/content-length: (\d+)/i.exec(head)?.[1] ?? 0)
      if (body === undefined || body.length < length) return
      const heard = {
        first: head.split('\r\n')[0]?.replace(' HTTP/1.1', '') ?? '',
        host: /^host: (.*)$/im.exec(head)?.[1]?.trim() ?? '',
        text,
        body,
      }
      text = ''
      this.heard.push(heard)
      const answer = await this.answer(heard)
      if (!answer) return
      const { status = 200 } = answer
      const size = Buffer.byteLength(answer.body)
      const headers = `Content-Type: application/json\r\nContent-Length: ${size}`
      socket.write(`HTTP/1.1 ${status} X\r\n${headers}\r\n\r\n${answer.body}`)
    })
  }

  /** Lets Flab have the port again. */
  giveUpPort() {
    const closing = this.#servers.splice(0)
    // Without waiting for the connections to end.
    for (const server of closing) server.close()
    return expect.poll(() => closing.some((server) => server.listening)).toBe(false)
  }

  async close() {
    await this.giveUpPort()
    for (const socket of this.#sockets) socket.destroy()
  }

  /** That it heard questions, and nothing else at all. */
  expectOnlyQuestions(secrets: string[]) {
    expect(this.heard.length).toBeGreaterThan(0)
    for (const { first, text, body } of this.heard) {
      expect(first).toBe('POST /api/here')
      expect(Object.keys(JSON.parse(body)).sort()).toEqual(['asks', 'number'])
      expect(text.toLowerCase()).not.toContain('authorization')
      for (const secret of secrets) expect(text).not.toContain(secret)
    }
    const numbers = this.heard.map(({ body }) => JSON.parse(body).number)
    expect(new Set(numbers).size).toBe(numbers.length)
  }
}

for (const [what, answer] of Object.entries<Answer>({
  'answers everything': () => ({ body: '<!doctype html><title>Not Flab</title>' }),
  'makes up an answer': () => json({ start: '0'.repeat(64), answer: '0'.repeat(64) }),
  'says nothing': () => undefined,
})) {
  test(`a program that ${what} on Flab’s port hears no key and no content`, async ({
    create,
    context,
    page,
  }) => {
    const bench = await create()
    const server = await bench.serve()
    const pageHasAll = answered(page)
    await bench.open(page)
    const run = await bench.start()
    await bench.waitFor(run, 'waiting')
    await selectRun(page, /Answer right/)
    await expect(question(page)).toBeVisible()
    await viewer(page).getByLabel('Message for the next worker').fill('Typed before')
    const second = await context.newPage()
    const secondHasAll = answered(second)
    await second.goto(page.url())
    await expect(list(second).getByRole('button', { name: /Answer right/ })).toBeVisible()
    // Its tools have loaded. What a tool that is still loading does is another test.
    await expect(question(second)).toBeVisible()
    // One form is filled in before Flab goes away, and can start the run. It has the list of engines.
    await second.bringToFront()
    await second.getByRole('button', { name: 'Start a run' }).click()
    const startIt = second.getByRole('button', { name: 'Start the run' })
    await expect(startIt).toBeEnabled()
    // Another one is opened only when Flab is gone.
    const third = await context.newPage()
    const thirdHasAll = answered(third)
    await third.goto(page.url())
    await expect(question(third)).toBeVisible()
    for (const one of [page, second])
      await one.evaluate(() => Object.assign(window, { same: true }))
    const key = await keyOf(page)

    const stranger = new Stranger(answer)
    for (const hasAll of [pageHasAll, secondHasAll, thirdHasAll]) await hasAll()
    await server.stop()
    await stranger.listen(server.port)
    try {
      for (const one of [page, second]) await expect(gone(one)).toBeVisible()
      // Everything that a person can press goes nowhere.
      await expect(gone(third)).toBeVisible()
      await second.bringToFront()
      await second.getByLabel('What to do').fill('Typed meanwhile')
      await expect(startIt).toBeEnabled()
      await startIt.click()
      // The press was taken: the form waits for Flab.
      const waiting = second
        .getByRole('dialog')
        .getByRole('button', { name: /Starting…|Ask again/ })
      await expect(waiting).toBeVisible()
      // Without the list of engines, nothing is started: the button says so, and a press on it, also
      // one that comes anyway, sends nothing.
      await third.bringToFront()
      await third.getByRole('button', { name: 'Start a run' }).click()
      await third.getByLabel('What to do').fill('Typed without engines')
      const withoutEngines = third.getByRole('button', { name: 'Start the run' })
      await expect(withoutEngines).toBeDisabled()
      await withoutEngines.click({ force: true })
      await page.bringToFront()
      await press(page, 'Accept')
      await command(page, 'Open Raw')
      await expect(slot(page, 'Raw')).toBeVisible()
      await page.waitForTimeout(3_000)
      for (const one of [page, second]) {
        await expect(gone(one)).toBeVisible()
        await expect(signInTitle(one)).toHaveCount(0)
      }
      stranger.expectOnlyQuestions([
        key,
        'Typed before',
        'Typed meanwhile',
        'Typed without engines',
        run,
      ])
      // Not in a hurry either.
      expect(stranger.heard.length).toBeLessThan(40)
    } finally {
      await stranger.close()
    }

    await bench.serve(server.port)
    // The longest wait between two tries is 15 seconds, and a silent program costs 10.
    for (const one of [page, second]) {
      await expect(gone(one)).toHaveCount(0, { timeout: 30_000 })
      await expect(signInTitle(one)).toHaveCount(0)
      expect(await one.evaluate(() => 'same' in window)).toBe(true)
    }
    // The form that was pressed asks again, now that Flab is back, and the run starts.
    await expect(second.getByRole('dialog')).toHaveCount(0, { timeout: 30_000 })
    // The form without the list of engines gets it now, and still has what was typed.
    await third.bringToFront()
    await third.getByRole('button', { name: 'Try again' }).click()
    await expect(third.getByRole('button', { name: 'Start the run' })).toBeEnabled()
    await expect(third.getByLabel('What to do')).toHaveValue('Typed without engines')
    // The tool that was opened meanwhile comes from Flab.
    await expect(page.frameLocator('iframe[title="Raw"]').getByText('Raw tool')).toBeVisible()
    expect(await keyOf(page)).toBe(key)
  })
}

test('a tool that was still loading when Flab went away begins again with Flab', async ({
  create,
  page,
}) => {
  const bench = await create()
  const server = await bench.serve()
  await bench.open(page)
  await expect(list(page).getByText('No runs yet')).toBeVisible()
  // Its script doesn't arrive before Flab is gone.
  const held = (url: URL) => url.pathname.includes('/raw/') && url.pathname.endsWith('.js')
  await page.route(held, () => {})
  await command(page, 'Open Raw')
  const frame = page.locator('iframe[title="Raw"]')
  await expect(frame).toHaveCount(1)
  const before = await frame.getAttribute('src')
  const stranger = new Stranger(() => json({}))
  await server.stop()
  await stranger.listen(server.port)
  try {
    await expect(gone(page)).toBeVisible()
    await expect(frame).toHaveCount(0)
    await expect(page.locator('iframe[title="Runs"]')).toHaveCount(1)
  } finally {
    await stranger.close()
  }
  await page.unroute(held)
  await bench.serve(server.port)
  await expect(page.frameLocator('iframe[title="Raw"]').getByText('Raw tool')).toBeVisible({
    timeout: 30_000,
  })
  expect(await frame.getAttribute('src')).not.toBe(before)
})

test('an answer of Flab from before is worth nothing', async ({ create, page }) => {
  const bench = await create()
  const server = await bench.serve()
  const answers: string[] = []
  page.on('response', async (response) => {
    if (!response.url().endsWith('/api/here')) return
    // The browser drops an answer when the page is opened again before the test has read it.
    const answer = await response.text().catch(() => undefined)
    if (answer !== undefined) answers.push(answer)
  })
  const quiet = answered(page)
  await bench.open(page)
  await expect.poll(() => answers.length).toBeGreaterThan(1)
  await loaded(page, quiet)
  const stranger = new Stranger(() => ({ body: answers.at(-1) as string }))
  await server.stop()
  await stranger.listen(server.port)
  try {
    await expect(gone(page)).toBeVisible()
    await expect.poll(() => stranger.heard.length).toBeGreaterThan(2)
    await expect(gone(page)).toBeVisible()
    stranger.expectOnlyQuestions([await keyOf(page)])
  } finally {
    await stranger.close()
  }
})

test('a program that says it doesn’t know the key signs nobody out', async ({ create, page }) => {
  const bench = await create()
  const server = await bench.serve()
  const quiet = answered(page)
  await bench.open(page)
  await loaded(page, quiet)
  const key = await keyOf(page)
  const stranger = new Stranger(() => json({ known: false }, 401))
  await server.stop()
  await stranger.listen(server.port)
  try {
    await expect(signInTitle(page)).toBeVisible()
    stranger.expectOnlyQuestions([key])
  } finally {
    await stranger.close()
  }
  await bench.serve(server.port)
  await expect(signInTitle(page)).toHaveCount(0, { timeout: 30_000 })
  await expect(gone(page)).toHaveCount(0)
  await goToRuns(page)
  await bench.start('After that')
  await selectRun(page, /After that/)
  await expect(title(page)).toHaveText('After that')
})

test('a program that keeps its connection and passes questions on hears nothing else', async ({
  create,
  page,
  browserName,
}) => {
  // A fault that is open: WebKit sends a request with a pass over the connection that the program
  // kept, though Flab has the port again. See docs/decisions/0027-signing-in-a-page.md.
  test.fixme(browserName === 'webkit', 'WebKit sends a pass over a connection to a stranger')
  const bench = await create()
  const server = await bench.serve()
  const quiet = answered(page)
  await bench.open(page)
  await bench.start()
  await selectRun(page, /Answer right/)
  await expect(question(page)).toBeVisible()
  const key = await keyOf(page)
  const stranger = new Stranger(() => json({}))
  await quiet()
  await server.stop()
  await stranger.listen(server.port)
  let passedOn = 0
  try {
    await expect(gone(page)).toBeVisible()
    await expect.poll(() => stranger.heard.length).toBeGreaterThan(0)
    // Now Flab gets its port back, and the connection that is open leads to the stranger.
    stranger.answer = async ({ text }) => {
      const answer = await askElsewhere(server.port, text)
      // Until Flab listens again, it is as before: an answer without a proof.
      if (!answer) return json({})
      passedOn++
      return answer
    }
    await stranger.giveUpPort()
    await bench.serve(server.port)
    await expect(gone(page)).toHaveCount(0, { timeout: 30_000 })
    await press(page, 'Accept')
    await expect(state(page)).toHaveText('succeeded')
    // Otherwise this test shows nothing.
    expect(passedOn).toBeGreaterThan(0)
    stranger.expectOnlyQuestions([key])
  } finally {
    await stranger.close()
  }
})

/** Sends the same bytes to whoever has the port now. Nothing comes back if nobody has it. */
function askElsewhere(port: string, text: string) {
  return new Promise<{ status: number; body: string } | undefined>((resolve, reject) => {
    let all = ''
    const socket = connect(Number(port), '127.0.0.1', () => socket.write(text))
    socket.on('data', (data) => {
      all += data
    })
    socket.on('error', (error: NodeJS.ErrnoException) =>
      error.code === 'ECONNREFUSED' ? resolve(undefined) : reject(error),
    )
    socket.on('close', () => {
      const [head = '', body = ''] = all.split('\r\n\r\n')
      resolve({ status: Number(head.split(' ')[1]), body })
    })
  })
}

test('the way to the recovery screen waits for Flab too', async ({ create, page }) => {
  const bench = await create()
  const server = await bench.serve()
  const quiet = answered(page)
  await bench.openToday(page)
  const key = await keyOf(page)
  // The bundle doesn't arrive any more, so the page can't start.
  await page.route('**/assets/*.js', (route) => route.abort())
  await page.reload()
  const link = page.getByRole('link', { name: 'Open the recovery screen' })
  await expect(link).toBeVisible({ timeout: 15_000 })
  const stranger = new Stranger(() => json({}))
  await quiet()
  await server.stop()
  await stranger.listen(server.port)
  try {
    await link.click()
    await expect(page.getByRole('alert')).toContainText('Flab isn’t answering')
    stranger.expectOnlyQuestions([key])
  } finally {
    await stranger.close()
  }
  await bench.serve(server.port)
  await link.click()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Flab recovery screen')
  await expect(page.getByRole('button', { name: 'Look again' })).toBeVisible()
})

test('the key is in no request, and a page asks once', async ({ create, page }) => {
  const bench = await create()
  await bench.serve()
  await bench.open(page)
  const key = await keyOf(page)
  const sent: string[] = []
  page.on('request', (request) => {
    sent.push(`${request.url()} ${JSON.stringify(request.headers())} ${request.postData()}`)
  })
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Runs')
  await bench.start()
  await selectRun(page, /Answer right/)
  await press(page, 'Accept')
  await expect(state(page)).toHaveText('succeeded')
  expect(sent.length).toBeGreaterThan(10)
  expect(sent.filter((one) => one.includes(key))).toEqual([])
  // The first ones wait for the same answer, and the stream asks for itself when it opens.
  expect(sent.filter((one) => one.includes('/api/here')).length).toBeLessThan(5)
})
