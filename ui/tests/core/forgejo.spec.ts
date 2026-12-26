/**
 * The connector for Forgejo on Flab's page, with a small server on this computer that answers as
 * Forgejo does. What it gives in every case is in `crates/flab/tests/forgejo.rs`. The token is made
 * up, and no test reaches another computer.
 */
import { execFileSync } from 'node:child_process'
import { chmodSync } from 'node:fs'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { command, tool } from '../flab.ts'
import { expect, test } from './base.ts'
import { addTickets, allow, connect, openTickets, sources } from './tickets.ts'

const token = 'made-up-0123456789abcdef'
const repository = { id: 1, full_name: 'acme/shop' }
const issue = {
  id: 700,
  number: 7,
  title: 'Issue 7',
  body: 'It is one cent off.',
  html_url: 'https://code.example/acme/shop/issues/7',
  state: 'open',
  updated_at: '2026-12-23T10:12:00+01:00',
  assignees: null,
  labels: [],
  milestone: null,
  repository,
}
const pull = {
  id: 800,
  number: 8,
  state: 'open',
  html_url: 'https://code.example/acme/shop/pulls/8',
  user: { login: 'ana' },
  pull_request: { merged: false, draft: false },
  repository,
}

/** A server that has one issue, with one pull request that closes it. */
async function serve() {
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url ?? '/', 'http://127.0.0.1')
    let body: unknown = [issue]
    if (pathname.endsWith('/user')) body = { login: 'ana' }
    else if (pathname.endsWith('/timeline')) {
      body = [{ id: 1, type: 'pull_ref', ref_action: 'closes', ref_issue: pull }]
    } else if (pathname.endsWith('/reviews')) body = []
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

test('GitHub and Forgejo are on one board', async ({ page, create }) => {
  const bench = await create()
  addTickets(bench)
  bench.write('home/secret/token', `${token}\n`)
  chmodSync(bench.path('home/secret/token'), 0o600)
  const server = await serve()
  connect(
    bench,
    'forge',
    'Our forge',
    { server: server.url, from: 'acme/shop', token: '~/secret/token' },
    'forgejo',
  )
  const board = await openTickets(page, bench, 'My work')
  await allow(page, 'Our forge')
  await expect(board.getByRole('listitem').filter({ hasText: 'Issue 7' })).toBeVisible()
  await expect(tool(page, 'Tickets').getByText('#8').first()).toBeVisible()
  await expect(sources(page)).toContainText('Our forge')
  server.close()
  // A short token works, and where the connection is set up, Flab says that it could be guessed.
  await command(page, 'Connections')
  await expect(page.getByRole('main').getByText('`token` is short.')).toHaveCount(0)
  bench.write('home/secret/token', 'made-up-1\n')
  await page.reload()
  await command(page, 'Connections')
  await expect(page.getByRole('main').getByText('`token` is short.')).toBeVisible()
  // Nothing that Flab keeps has the token.
  const found = execFileSync(
    'bash',
    [
      '-c',
      'grep -rlF -- "$0" "$1" "$2" || true',
      token,
      bench.path('home/data'),
      bench.path('flab'),
    ],
    { encoding: 'utf8' },
  )
  expect(found).toBe('')
})
