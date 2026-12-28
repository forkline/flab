// The version of Flab, which the Cargo workspace has. Also: node packaging/version.mjs

import fs from 'node:fs'
import path from 'node:path'

export const manifest = path.join(import.meta.dirname, '../Cargo.toml')

/** The line of `[workspace.package]` that says the version, with what comes before it. */
export const versionLine = /^(\[workspace\.package\]\n(?:.+\n)*?version = ")([^"]+)"/m

/** Without a `+` part, which says nothing about which version is newer. */
export function isVersion(text) {
  return /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$/.test(text)
}

export function isCandidate(version) {
  return version.includes('-')
}

/** Above zero if `a` is newer than `b`, below if it is older, as semantic versioning orders them. */
export function compare(a, b) {
  const parts = (version) => {
    const [, numbers, candidate] = version.match(/^([^-]+)(?:-(.*))?$/)
    return { numbers: numbers.split('.').map(Number), candidate: candidate?.split('.') }
  }
  const x = parts(a)
  const y = parts(b)
  for (const at of [0, 1, 2]) {
    if (x.numbers[at] !== y.numbers[at]) return x.numbers[at] - y.numbers[at]
  }
  // 1.0.0 is newer than every 1.0.0-something.
  if (!x.candidate || !y.candidate) return Number(!x.candidate) - Number(!y.candidate)
  for (let at = 0; at < Math.min(x.candidate.length, y.candidate.length); at++) {
    const [one, other] = [x.candidate[at], y.candidate[at]]
    if (one === other) continue
    const [n, m] = [/^\d+$/.test(one), /^\d+$/.test(other)]
    if (n && m) return Number(one) - Number(other)
    if (n !== m) return n ? -1 : 1
    return one < other ? -1 : 1
  }
  return x.candidate.length - y.candidate.length
}

export function version() {
  const [, , found] = fs.readFileSync(manifest, 'utf8').match(versionLine) ?? []
  if (!isVersion(found ?? '')) {
    throw new Error(`Cargo.toml has no version that npm takes: ${found}`)
  }
  return found
}

if (process.argv[1] === import.meta.filename) console.log(version())
