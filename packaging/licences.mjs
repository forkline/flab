// Writes the licences of what is inside of `flab` and `flab-app`, its window, into one file, and fails
// at a licence that isn't known to fit a program under the MIT licence. The libraries of the system
// that they use, such as WebKitGTK, don't come with them.
//
//   node packaging/licences.mjs <rust target> <file>
//
// The packages of `ui` have to be installed. Nothing has to be built first.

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

// Crates under a licence that asks more than those, looked at one by one. MPL-2.0 is about its own
// files: they stay under it, and whoever gets the program is told where their source is.
const EXCEPTIONS = new Map([['option-ext', 'MPL-2.0']])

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

/** `{ name, licence, texts }` for each crate that is linked into one of the programs. */
function crates() {
  const cargo = (...args) =>
    execFileSync('cargo', [...args, '--locked'], { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28 })
  const metadata = JSON.parse(
    cargo('metadata', '--format-version=1', `--filter-platform=${target}`),
  )
  // `flab-connector` is in `flab` too, as the WebAssembly of its template.
  const roots = ['flab', 'flab-app', 'flab-connector'].flatMap((it) => ['--package', it])
  // Not what only builds or tests them, and not macros: those run in the compiler. Cargo's tree says
  // this more exactly than its metadata, which has one set of features for both.
  const tree = cargo(
    'tree',
    ...roots,
    `--target=${target}`,
    '--edges=normal,no-proc-macro',
    '--prefix=none',
    '--format={p}',
  )
  const linked = new Set(
    tree
      .split('\n')
      .filter(Boolean)
      .map((line) => line.split(' ', 2).join(' ')),
  )
  const members = new Set(metadata.workspace_members)
  const others = metadata.packages.filter(
    (it) => !members.has(it.id) && linked.has(`${it.name} v${it.version}`),
  )
  const texts = new Map(
    others.map((it) => [it, licenceFiles(path.dirname(it.manifest_path)).map(read)]),
  )
  // Some packages leave the file out, and another one of the same repository has it.
  const ofRepository = new Map()
  for (const [it, found] of texts) {
    if (it.repository && found.length) ofRepository.set(it.repository, found)
  }
  return others.map((it) => {
    let found = texts.get(it).length ? texts.get(it) : ofRepository.get(it.repository)
    if (EXCEPTIONS.has(it.name)) {
      const source = `https://crates.io/crates/${it.name}/${it.version}`
      found = found && [...found, `The source of ${it.name} ${it.version}, unchanged: ${source}`]
    }
    const by = it.authors.length ? it.authors.join(', ') : `the authors of ${it.name}`
    return {
      crate: it.name,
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
const looked = (it) => fits(it.licence) || (it.crate && EXCEPTIONS.get(it.crate) === it.licence)
const wrong = all.filter((it) => !looked(it) || !it.texts.length)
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
  'Flab is under the MIT licence, see LICENSE. Inside of its programs are these parts of others,\n' +
    `each under its own licence. Their texts follow.\n\n${list}\n` +
    [...shared, ...parts].map((it) => `${line}${it}\n`).join(''),
)
console.log(`${out}: ${all.length} parts, ${texts.size} texts`)
