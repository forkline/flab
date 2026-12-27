// Makes the npm packages from built programs, and packs them.
//
//   node packaging/pack.mjs --out <folder> x64=<flab>:<flab-app>:<licences> [arm64=...]
//
// The version is the one of the Cargo workspace.

import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { parseArgs } from 'node:util'
import { version } from './version.mjs'

const root = path.dirname(import.meta.dirname)
const ARCHES = ['x64', 'arm64']
const { values, positionals } = parseArgs({
  options: { out: { type: 'string' } },
  allowPositionals: true,
})
const given = positionals.map((it) => it.match(/^(\w+)=([^:]+):([^:]+):(.+)$/))
if (!values.out || !given.length || given.some((it) => !it || !ARCHES.includes(it[1]))) {
  throw new Error('usage: node packaging/pack.mjs --out <folder> x64=<flab>:<flab-app>:<licences> ...')
}
const out = path.resolve(values.out)
fs.rmSync(out, { recursive: true, force: true })

const common = {
  version: version(),
  license: 'MIT',
  homepage: 'https://github.com/forkline/flab#readme',
  // npm compares it with the repository that a package was built in, for its provenance.
  repository: { type: 'git', url: 'git+https://github.com/forkline/flab.git' },
}

/** Writes the folder of one package, packs it into `out`, and says how large it is. */
function pack(folder, manifest, files) {
  const at = path.join(out, 'packages', folder)
  fs.mkdirSync(at, { recursive: true })
  for (const [name, from, mode = 0o644] of files) {
    fs.mkdirSync(path.dirname(path.join(at, name)), { recursive: true })
    fs.copyFileSync(from, path.join(at, name))
    fs.chmodSync(path.join(at, name), mode)
  }
  fs.writeFileSync(path.join(at, 'package.json'), `${JSON.stringify(manifest, null, 2)}\n`)
  const said = execFileSync('npm', ['pack', '--json', '--pack-destination', out], {
    cwd: at,
    encoding: 'utf8',
  })
  // A list until npm 11, by name since npm 12.
  const [packed] = Object.values(JSON.parse(said))
  const size = (bytes) =>
    bytes < 1e6 ? `${(bytes / 1e3).toFixed(1)} kB` : `${(bytes / 1e6).toFixed(1)} MB`
  const { name, size: small, unpackedSize } = packed
  console.log(`${name}: ${size(small)} packed, ${size(unpackedSize)} unpacked`)
}

for (const [, arch, program, window, licences] of given) {
  pack(
    `flab-linux-${arch}-gnu`,
    {
      name: `@forkline/flab-linux-${arch}-gnu`,
      description: `The programs of @forkline/flab for Linux with glibc on ${arch}`,
      ...common,
      os: ['linux'],
      cpu: [arch],
      libc: ['glibc'],
      // Yarn would otherwise keep it in an archive, where nothing can run it.
      preferUnplugged: true,
    },
    [
      ['bin/flab', program, 0o755],
      // Flab's window. `flab` looks for it beside itself, and does without it where it can't start.
      ['bin/flab-app', window, 0o755],
      ['LICENSE', path.join(root, 'LICENSE')],
      ['THIRD-PARTY-LICENSES.txt', licences],
    ],
  )
}

pack(
  'flab',
  {
    name: '@forkline/flab',
    description: 'The factory lab for your agents',
    ...common,
    bin: { flab: 'bin/flab.js' },
    engines: { node: '^22.15.0 || >=23.11.0' },
    // Also those of a system that isn't built here: they are published with this one.
    optionalDependencies: Object.fromEntries(
      ARCHES.map((arch) => [`@forkline/flab-linux-${arch}-gnu`, common.version]),
    ),
  },
  [
    ['bin/flab.js', path.join(root, 'packaging/npm/flab.js'), 0o755],
    ['README.md', path.join(root, 'packaging/npm/README.md')],
    ['LICENSE', path.join(root, 'LICENSE')],
  ],
)
