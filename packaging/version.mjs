// The version of Flab, which the Cargo workspace has. Also: node packaging/version.mjs

import fs from 'node:fs'
import path from 'node:path'

export function version() {
  const manifest = fs.readFileSync(path.join(import.meta.dirname, '../Cargo.toml'), 'utf8')
  const [, found] = manifest.match(/^\[workspace\.package\]\n(?:.+\n)*?version = "([^"]+)"/m) ?? []
  if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(found ?? '')) {
    throw new Error(`Cargo.toml has no version that npm takes: ${found}`)
  }
  return found
}

if (process.argv[1] === import.meta.filename) console.log(version())
