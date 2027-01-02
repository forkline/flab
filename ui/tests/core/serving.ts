/** The page of a server beside a conversation, for the tests. The servers belong to them. */
import { createServer, type IncomingMessage, type RequestListener } from 'node:http'
import type { AddressInfo } from 'node:net'
import type { Frame, Page } from '@playwright/test'
import { type Bench, test as base, expect } from './base.ts'
import { openTalk, ran, write as send, talk } from './talking.ts'

export interface Served {
  port: number
  address: string
  asked: IncomingMessage[]
  stop(): void
}

export const test = base.extend<{ serve(answer: RequestListener): Promise<Served> }>({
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

export const html =
  (body: string, headers: Record<string, string> = {}): RequestListener =>
  (_, response) => {
    response.writeHead(200, { 'Content-Type': 'text/html', ...headers })
    response.end(`<!doctype html><title>Shop</title>${body}`)
  }
export const shop = html('<h1>The shop</h1><input aria-label="Search">')

export const pageAt = (page: Page, { port }: { port: number }) =>
  page.getByRole('region', { name: `The page at localhost:${port}`, exact: true })

/** What the server sent, in its frame within the holder. */
export const inside = (page: Page, served: Served) =>
  pageAt(page, served).frameLocator('iframe').frameLocator('iframe')

export async function frameOf(page: Page, { port }: Served): Promise<Frame> {
  const find = () => page.frames().find((frame) => frame.url().includes(`localhost:${port}/`))
  await expect.poll(() => find() !== undefined).toBe(true)
  return find() as Frame
}

/** A conversation in which a command printed these addresses, and they are seen. */
export async function printed(page: Page, bench: Bench, addresses: string[]) {
  await bench.serve()
  await openTalk(page, bench)
  await send(page, 'Start the server')
  const line = talk(page).locator('article.tool')
  await line.locator('summary').click()
  await expect(line.locator('pre:not(.exact)').getByRole('link')).toHaveText(addresses)
}
export const prints = (addresses: string[]) => ({
  talk: [[ran('1', 'npm run dev', `${addresses.join('\n')}\n`), { say: 'Started.' }]],
})
export const link = (page: Page, address: string) =>
  talk(page).locator('pre:not(.exact)').getByRole('link', { name: address, exact: true })

export async function shows(page: Page, bench: Bench, served: Served) {
  await printed(page, bench, [served.address])
  await link(page, served.address).click()
  await expect(pageAt(page, served)).toBeVisible()
}
