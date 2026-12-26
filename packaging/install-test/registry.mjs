// A registry for npm, pnpm and Bun that has only the packed files of one folder, so that an install
// picks the package of its system just as it does from npm's.

import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'

export async function registry(folder) {
  const packages = new Map()
  for (const file of fs.readdirSync(folder).filter((it) => it.endsWith('.tgz'))) {
    const tarball = fs.readFileSync(path.join(folder, file))
    const manifest = JSON.parse(
      execFileSync('tar', ['-xzOf', path.join(folder, file), 'package/package.json']),
    )
    const integrity = `sha512-${createHash('sha512').update(tarball).digest('base64')}`
    const shasum = createHash('sha1').update(tarball).digest('hex')
    packages.set(manifest.name, { file, tarball, manifest: { ...manifest, dist: { integrity, shasum } } })
  }
  const server = http.createServer((request, response) => {
    const at = `http://127.0.0.1:${server.address().port}`
    const asked = decodeURIComponent(new URL(request.url, at).pathname.slice(1))
    const file = [...packages.values()].find((it) => asked === `-/${it.file}`)
    if (file) return response.end(file.tarball)
    const found = packages.get(asked)
    if (!found) return response.writeHead(404).end('{}')
    const { manifest } = found
    const { version } = manifest
    // Old, so that nothing waits for a new version to have been there for a while.
    const then = '2020-01-01T00:00:00.000Z'
    manifest.dist.tarball = `${at}/-/${found.file}`
    response.setHeader('content-type', 'application/json')
    response.end(
      JSON.stringify({
        name: manifest.name,
        'dist-tags': { latest: version },
        versions: { [version]: manifest },
        time: { created: then, modified: then, [version]: then },
      }),
    )
  })
  await new Promise((listening) => server.listen(0, '127.0.0.1', listening))
  const url = `http://127.0.0.1:${server.address().port}/`
  const version = packages.get('@forkline/flab').manifest.version
  return { url, version, close: () => server.close() }
}
