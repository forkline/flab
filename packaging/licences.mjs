// Writes the licences of what is inside of `flab` into one file, and fails at a licence that isn't
// known to fit a program under the MIT licence.
//
//   node packaging/licences.mjs <rust target> <file>
//
// The page has to be built, and `ui` installed.

import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const root = path.dirname(import.meta.dirname)
const [target, out] = process.argv.slice(2).map((given, i) => (i ? path.resolve(given) : given))
if (!target || !out) throw new Error('usage: node packaging/licences.mjs <rust target> <file>')

// Permissive ones. `OFL-1.1` is for the fonts, which stay under it. A new one is a decision.
const FITS = new Set([
  '0BSD',
  'Apache-2.0',
  'Apache-2.0 WITH LLVM-exception',
  'BSD-2-Clause',
  'BSD-3-Clause',
  'BSL-1.0',
  'CC0-1.0',
  'ISC',
  'MIT',
  'MIT-0',
  'OFL-1.1',
  'Unicode-3.0',
  'Unlicense',
  'Zlib',
])

/** Whether an SPDX expression, such as `(MIT OR Apache-2.0) AND Unicode-3.0`, can be followed. */
function fits(expression) {
  const words = expression.replaceAll('/', ' OR ').match(/\(|\)|[^\s()]+/g) ?? []
  const either = () => {
    let good = all()
    while (words[0] === 'OR') {
      words.shift()
      good = all() || good
    }
    return good
  }
  const all = () => {
    let good = one()
    while (words[0] === 'AND') {
      words.shift()
      good = one() && good
    }
    return good
  }
  const one = () => {
    let name = words.shift()
    if (name === '(') {
      const good = either()
      words.shift()
      return good
    }
    if (words[0] === 'WITH') name += ` ${words.splice(0, 2).join(' ')}`
    return FITS.has(name)
  }
  return either()
}

const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i

/** The licence files of a folder and below, such as of a C library that a crate carries. */
function licenceFiles(folder, depth = 0) {
  const found = []
  for (const entry of fs.readdirSync(folder, { withFileTypes: true })) {
    const at = path.join(folder, entry.name)
    if (entry.isDirectory() && depth < 3 && !['target', 'node_modules'].includes(entry.name)) {
      found.push(...licenceFiles(at, depth + 1))
    } else if (entry.isFile() && LICENCE_FILE.test(entry.name) && !/\.(rs|c|h|js)$/.test(at)) {
      found.push(at)
    }
  }
  return found.sort()
}

const read = (file) => fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n').trim()

/** `{ name, licence, texts, from }` for each crate that is linked into the program. */
function crates() {
  const metadata = JSON.parse(
    execFileSync(
      'cargo',
      ['metadata', '--format-version=1', '--locked', `--filter-platform=${target}`],
      { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 },
    ),
  )
  const packages = new Map(metadata.packages.map((it) => [it.id, it]))
  const nodes = new Map(metadata.resolve.nodes.map((it) => [it.id, it]))
  // `flab-connector` is in the program too, as the WebAssembly of its template.
  const next = metadata.packages.filter((it) => ['flab', 'flab-connector'].includes(it.name))
  const linked = new Set(next.map((it) => it.id))
  for (const id of linked) {
    for (const dependency of nodes.get(id).deps) {
      // Not what only builds or tests it.
      if (dependency.dep_kinds.some((it) => it.kind === null)) linked.add(dependency.pkg)
    }
  }
  const members = new Set(metadata.workspace_members)
  const others = [...linked].filter((id) => !members.has(id)).map((id) => packages.get(id))
  const texts = new Map(
    others.map((it) => [it, licenceFiles(path.dirname(it.manifest_path)).map(read)]),
  )
  // Some packages leave the file out, and another one of the same repository has it.
  const ofRepository = new Map()
  for (const [it, found] of texts) {
    if (it.repository && found.length) ofRepository.set(it.repository, found)
  }
  return others.map((it) => {
    const found = texts.get(it).length ? texts.get(it) : ofRepository.get(it.repository)
    const by = it.authors.length ? it.authors.join(', ') : `the authors of ${it.name}`
    return {
      name: `${it.name} ${it.version}`,
      licence: it.license ?? 'unknown',
      texts: found ?? [
        `The package has no licence file. Copyright (c) ${by}.\n` +
          `Its licence is ${it.license}, and its source is at ${it.repository ?? 'crates.io'}.`,
      ],
    }
  })
}

/** The npm packages in the page and in Flab's own tools, as Vite sees what it bundles. */
async function page() {
  const tools = path.join(root, 'ui/tools')
  const folders = fs
    .readdirSync(tools)
    .map((it) => path.join(tools, it))
    .filter((it) => fs.existsSync(path.join(it, 'vite.config.ts')))
  const found = new Map()
  const before = process.cwd()
  for (const folder of [path.join(root, 'ui/shell'), ...folders]) {
    const vite = createRequire(path.join(folder, 'package.json')).resolve('vite')
    const { build } = await import(pathToFileURL(vite))
    process.chdir(folder)
    const built = await build({
      root: folder,
      logLevel: 'error',
      build: { write: false, license: { fileName: 'licences.json' } },
    })
    const files = [built].flat().flatMap((it) => it.output)
    for (const file of files.filter((it) => it.fileName === 'licences.json')) {
      for (const it of JSON.parse(file.source)) {
        found.set(`${it.name} ${it.version}`, {
          name: `${it.name} ${it.version}`,
          licence: it.identifier ?? 'unknown',
          texts: it.text ? [it.text.trim()] : [],
        })
      }
    }
  }
  process.chdir(before)
  // Vite puts a few lines of its own into what it builds. Its file also has what only it uses.
  const vite = createRequire(path.join(root, 'ui/shell/package.json')).resolve('vite/package.json')
  const [own] = read(path.join(path.dirname(vite), 'LICENSE.md')).split('# Licenses of bundled')
  const { version } = JSON.parse(read(vite))
  found.set('vite', { name: `vite ${version}`, licence: 'MIT', texts: [own.trim()] })
  return [...found.values()]
}

/** The parts of Node that extensions can use. See `vendor/README.md`. */
function vendored() {
  const folder = path.join(root, 'vendor/npm')
  const listed = read(path.join(root, 'vendor/README.md'))
  return fs.readdirSync(folder).map((name) => {
    const row = listed.split('\n').find((line) => line.startsWith(`| [\`${name}\`]`))
    const [, , version, licence] = (row ?? '').split('|').map((it) => it.trim())
    if (!licence) throw new Error(`vendor/README.md doesn't list ${name} with its licence`)
    return {
      name: `${name} ${version.split(',')[0]} (in vendor/npm)`,
      licence,
      texts: licenceFiles(path.join(folder, name)).map(read),
    }
  })
}

const standard = [
  {
    name: 'The Rust standard library and what is in it',
    licence: 'MIT OR Apache-2.0',
    texts: ['Copyright (c) The Rust Project Developers. https://github.com/rust-lang/rust'],
  },
  // Zig links its copy of this into the program, in place of the one of the system.
  {
    name: 'LLVM libunwind',
    licence: 'Apache-2.0 WITH LLVM-exception',
    texts: ['Copyright (c) The LLVM Project contributors. https://github.com/llvm/llvm-project'],
  },
]

const all = [...crates(), ...(await page()), ...vendored(), ...standard]
const wrong = all.filter((it) => !fits(it.licence) || !it.texts.length)
if (wrong.length) {
  for (const it of wrong) console.error(`${it.name}: ${it.licence}`)
  throw new Error('these have a licence that nobody has looked at, or none of its text')
}

// The same text once, with everything that it is for.
const texts = new Map()
for (const it of all.sort((a, b) => a.name.localeCompare(b.name))) {
  for (const text of it.texts) {
    if (!texts.has(text)) texts.set(text, [])
    texts.get(text).push(it.name)
  }
}
const line = `\n${'-'.repeat(80)}\n`
const list = all.map((it) => `${it.name}: ${it.licence}`).join('\n')
// The two licences that whole families of packages share, and that some don't carry.
const shared = ['MIT', 'Apache-2.0', 'LLVM-exception'].map((name) => {
  const text = fs.readFileSync(path.join(root, `packaging/licences/${name}.txt`), 'utf8').trim()
  return `The ${name} text\n\n${text}`
})
const parts = [...texts].map(([text, names]) => `For ${[...new Set(names)].join(', ')}\n\n${text}`)
fs.mkdirSync(path.dirname(out), { recursive: true })
fs.writeFileSync(
  out,
  'Flab is under the MIT licence, see LICENSE. Inside of the program are these parts of others,\n' +
    `each under its own licence. Their texts follow.\n\n${list}\n` +
    [...shared, ...parts].map((it) => `${line}${it}\n`).join(''),
)
console.log(`${out}: ${all.length} parts, ${texts.size} texts`)
