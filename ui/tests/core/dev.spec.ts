/** `pnpm dev` with a running `flab serve`. */
import { request } from 'node:http'
import { join } from 'node:path'
import { createServer, type ViteDevServer } from 'vite'
import { passOn } from '../../shell/server/proxy.ts'
import { goToRuns, tool } from '../flab.ts'
import { expect, list, start, state, test, viewer } from './base.ts'

/** Beside the port of these tests, so that two worktrees can test at the same time. */
const devPort = Number(process.env.PORT ?? 5190) + 101
const shell = join(import.meta.dirname, '../../shell')
let dev: ViteDevServer | undefined

test.afterEach(async () => {
  await dev?.close()
  dev = undefined
})

/** The answer to a request with exactly these headers. */
const ask = (port: number, headers: Record<string, string>) =>
  new Promise<number>((resolve, reject) => {
    const options = { host: '127.0.0.1', port, path: '/api/runs', headers }
    request(options, (answer) => {
      answer.resume()
      resolve(answer.statusCode ?? 0)
    })
      .on('error', reject)
      .end()
  })

const head = (port: number, host: string, path: string) =>
  new Promise<Record<string, string>>((resolve, reject) => {
    request({ host: '127.0.0.1', port, path, headers: { host } }, (answer) => {
      answer.resume()
      resolve({ ...(answer.headers as Record<string, string>), status: String(answer.statusCode) })
    })
      .on('error', reject)
      .end()
  })

test('the development page shows real runs, and only that page gets through', async ({
  page,
  create,
}) => {
  const bench = await create()
  const { url, port } = await bench.serve()
  process.env.FLAB_URL = url
  dev = await createServer({
    root: shell,
    configFile: join(shell, 'vite.config.ts'),
    cacheDir: bench.path('vite'),
    server: { port: devPort, strictPort: true, host: '127.0.0.1' },
    logLevel: 'error',
  })
  await dev.listen()
  const link = (await bench.link()).replace(`:${port}/`, `:${devPort}/`)
  await page.goto(link)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Today', { timeout: 20_000 })
  await goToRuns(page)
  await expect(list(page).getByText('No runs yet')).toBeVisible({ timeout: 20_000 })
  await start(page, 'Answer right')
  await viewer(page).getByRole('button', { name: 'Accept', exact: true }).click()
  await expect(state(page)).toHaveText('succeeded')

  // The core says no because there is no key. The others don't even get that far.
  expect(await ask(devPort, { host: `localhost:${devPort}` })).toBe(401)
  expect(await ask(devPort, { host: 'evil.example' })).toBe(403)
  expect(await ask(devPort, { host: `localhost:${devPort}`, origin: 'https://evil.example' })).toBe(
    403,
  )
  // A tool's own address only has files.
  expect(await ask(devPort, { host: `x.localhost:${devPort}` })).toBe(404)
  expect(passOn(url).configurePreviewServer).toBeUndefined()

  // A tool of the Flab repository comes from the core, with the policy for this address.
  const write = (word: string) =>
    bench.write(
      'flab/tools/hello/main.ts',
      `import { connect } from '@forkline/flab-tool'\nawait connect()\ndocument.body.append('${word}')\n`,
    )
  bench.write('flab/tools/hello/extension.yaml', 'kind: tool\ntitle: Hello\n')
  write('First')
  await page.getByRole('button', { name: 'Commands' }).click()
  await page.getByRole('combobox', { name: 'Find a command' }).fill('Open Hello')
  await expect(page.getByRole('option', { name: 'Open Hello' })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(tool(page, 'Hello').locator('body')).toHaveText('First')
  write('Second')
  await expect(tool(page, 'Hello').locator('body')).toHaveText('Second')
  const src = await page.locator('iframe[title="Hello"]').getAttribute('src')
  const frame = new URL(src as string)
  expect(frame.port).toBe(String(devPort))
  const headers = await head(devPort, frame.host, frame.pathname)
  expect(headers['content-security-policy']).toContain(`script-src ${frame.href}`)
  expect(headers['content-security-policy']).toContain(
    `frame-ancestors http://localhost:${devPort}`,
  )
  expect(headers['content-security-policy']).not.toContain(port)
  expect(headers['connection-allowlist']).toBe('(response-origin)')
  const wrong = frame.host.replace(/[0-9a-f]{4}\.localhost/, '0000.localhost')
  expect((await head(devPort, wrong, frame.pathname)).status).toBe('404')
})
