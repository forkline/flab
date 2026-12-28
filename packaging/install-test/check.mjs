// Runs inside of a container: installs the packed packages as people do, and uses what was
// installed. See run.sh.
//
//   node check.mjs npm|pnpm|bun|window|no-sandbox
//
// On a system with musl, such as Alpine, it looks only that `flab` says that there is none for it.
// Without the libraries of Flab's window, bare `flab` has to say so and open the browser. `window` and
// `no-sandbox` run where the libraries are, install with npm and look only at the window.
// With FLAB_EMULATED=1 it leaves out what needs the locked process, which an emulated processor
// can't have.

import { execFileSync, spawn } from 'node:child_process'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import http from 'node:http'
import https from 'node:https'
import os from 'node:os'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { registry } from './registry.mjs'

const mode = process.argv[2]
const onlyWindow = mode === 'window' || mode === 'no-sandbox'
const manager = onlyWindow ? 'npm' : mode
const emulated = process.env.FLAB_EMULATED === '1'
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'home-'))
const env = {
  ...process.env,
  HOME: home,
  npm_config_prefix: path.join(home, 'npm'),
  PNPM_HOME: path.join(home, 'pnpm'),
  BUN_INSTALL: path.join(home, 'bun'),
}
const bin = {
  npm: path.join(env.npm_config_prefix, 'bin'),
  pnpm: path.join(env.PNPM_HOME, 'bin'),
  bun: path.join(env.BUN_INSTALL, 'bin'),
}[manager]
env.PATH = `${bin}:${env.PATH}`
const flab = path.join(bin, 'flab')
const step = (what) => console.log(`  ok ${what}`)
// Why bare `flab` opens the browser.
const noLibrary =
  /not in its own window: a library of the system is missing, lib\S+\.so\.\d+, which comes with .*Fedora.*Arch\.\n/
const noSandbox = /not in its own window: WebKit's sandbox .*\.\n/

function start(command, args, options = {}) {
  const child = spawn(command, args, { env, cwd: home, ...options })
  const it = { child, out: '', err: '' }
  child.stdout?.on('data', (data) => (it.out += data))
  child.stderr?.on('data', (data) => (it.err += data))
  it.ended = new Promise((ended, failed) => {
    child.on('error', failed)
    child.on('close', (code, signal) => ended({ code, signal, out: it.out, err: it.err }))
  })
  return it
}

async function run(command, args, { code = 0, ...options } = {}) {
  const done = await start(command, args, options).ended
  const said = `${command} ${args.join(' ')}\n${done.out}\n${done.err}`
  if (code !== null) assert.equal(done.code, code, said)
  return done
}

async function until(what, look, seconds = 60) {
  const end = Date.now() + seconds * 1000
  for (;;) {
    const found = await look()
    if (found) return found
    assert(Date.now() < end, `waited too long for ${what}`)
    await new Promise((later) => setTimeout(later, 100))
  }
}

/** What runs `flab` in this container. */
function running() {
  return fs.readdirSync('/proc').filter((pid) => {
    if (!/^\d+$/.test(pid)) return false
    try {
      const args = fs.readFileSync(`/proc/${pid}/cmdline`, 'utf8').split('\0')
      return args[0] === 'flab' || args.some((it) => it.endsWith('/bin/flab'))
    } catch {
      return false
    }
  })
}

const packed = await registry('/pkgs')
const { url, version } = packed
const wanted = `@forkline/flab@${version}`

// Installing.
const install = {
  npm: ['npm', ['install', '--global', wanted, '--registry', url]],
  pnpm: ['pnpm', ['add', '--global', wanted, '--registry', url]],
  bun: ['bun', ['add', '--global', wanted, '--registry', url]],
}[manager]
await run(...install)
const installed = fs.readdirSync(home, { recursive: true }).map(String)
const programs = installed.filter((it) => /flab-linux-\w+-gnu\/bin\/flab$/.test(it))
const systems = [...new Set(programs.map((it) => it.match(/flab-linux-\w+-gnu/)[0]))]

process.report.excludeNetwork = true
if (!process.report.getReport().header.glibcVersionRuntime) {
  assert.deepEqual(systems, [])
  const done = await run(flab, ['--version'], { code: 1 })
  assert.match(done.err, /no Flab yet for Linux with musl, such as Alpine/)
  step(`${manager} installed no program, and flab says why`)
  packed.close()
  process.exit(0)
}
assert.deepEqual(systems, [`flab-linux-${process.arch}-gnu`])
const beside = programs.map((it) => path.join(home, path.dirname(it), 'flab-app'))
for (const app of beside) fs.accessSync(app, fs.constants.X_OK)
step(`${manager} installed it with its window, and only that of ${process.arch}`)

assert.equal((await run(flab, ['--version'])).out, `flab ${version}\n`)
assert.equal((await run(flab, ['--version'])).err, '')
await run(flab, ['no-such-command'], { code: 2 })
step('flab --version, and the exit code of a mistake')

const once = {
  npm: ['npx', ['--yes', '--registry', url, wanted, '--version']],
  pnpm: ['pnpm', ['dlx', '--registry', url, wanted, '--version']],
  bun: ['bun', ['x', '--registry', url, wanted, '--version']],
}[manager]
assert.match((await run(...once)).out, new RegExp(`flab ${version.replaceAll('.', '\\.')}\n`))
step(`${once[0]} without installing`)

if (onlyWindow) {
  await (mode === 'window' ? looksAtTheWindow() : opensTheBrowserInstead(noSandbox, await screen()))
  packed.close()
  process.exit(0)
}

// The message of a system that there is no build for.
const launcher = fs.realpathSync(
  path.join(home, installed.find((it) => it.endsWith('@forkline/flab/bin/flab.js'))),
)
for (const platform of ['darwin', 'win32']) {
  const as = `Object.defineProperty(process, 'platform', { value: '${platform}' })`
  const done = await run('node', ['-e', `${as}; require('${launcher}')`], { code: 1 })
  assert.match(done.err, /Linux with x64 or arm64.*WSL/)
}
step('a clear message on macOS and Windows')

if (manager === 'npm') {
  // npm installs optional dependencies of a global package even with --omit=optional, so the
  // program is taken away by hand, in a copy.
  const bare = path.join(home, 'bare')
  fs.cpSync(env.npm_config_prefix, bare, { recursive: true, verbatimSymlinks: true })
  for (const it of fs.readdirSync(bare, { recursive: true }).map(String)) {
    if (/flab-linux-\w+-gnu$/.test(it)) fs.rmSync(path.join(bare, it), { recursive: true })
  }
  const done = await run(path.join(bare, 'bin/flab'), ['--version'], { code: 1 })
  assert.match(done.err, /without --no-optional/)
  step('a clear message without the program')
}

// A Flab repository with a connector in TypeScript, one in WebAssembly, and the example tools.
const repository = path.join(home, 'repository')
fs.mkdirSync(repository)
await run('git', ['init', '--quiet', repository])
await run(flab, ['new', 'connector', 'in-typescript', '--in', repository])
await run(flab, ['new', 'connector', 'in-rust', '--language', 'rust', '--in', repository])
fs.cpSync('/examples/tools', path.join(repository, 'tools'), { recursive: true })
await run('git', ['-C', repository, 'add', '--all'])
const who = ['-c', 'user.name=Test', '-c', 'user.email=test@localhost']
await run('git', ['-C', repository, ...who, 'commit', '--quiet', '--message', 'the examples'])
if (!emulated) {
  const checked = JSON.parse((await run(flab, ['check', repository, '--json'])).out)
  assert.equal(checked.valid, true)
  assert.equal(checked.connectors, 2)
  assert(checked.tools >= 4)
  assert(checked.recorded.length >= 2, JSON.stringify(checked))
  step('the example tools build, and both connectors run in the locked process')

  // That the code really runs: break it, and see it fail.
  const main = path.join(repository, 'connectors/in-typescript/main.ts')
  const code = fs.readFileSync(main, 'utf8')
  fs.writeFileSync(main, `${code}\nthrow new Error('broken on purpose')\n`)
  assert.match((await run(flab, ['check', repository], { code: 1 })).out, /broken on purpose/)
  fs.writeFileSync(main, code)
  step('a broken connector fails the check')
}

// A server with TLS that this system trusts, in place of a Forgejo server.
const tls = path.join(home, 'tls')
fs.mkdirSync(tls)
const openssl = (...args) => execFileSync('openssl', args, { cwd: tls, stdio: 'pipe' })
openssl('req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=Flab test CA',
  '-keyout', 'ca.key', '-out', 'ca.crt')
openssl('req', '-newkey', 'rsa:2048', '-nodes', '-subj', '/CN=localhost',
  '-keyout', 'server.key', '-out', 'server.csr')
fs.writeFileSync(path.join(tls, 'names'), 'subjectAltName=DNS:localhost\nbasicConstraints=CA:FALSE\n')
openssl('x509', '-req', '-in', 'server.csr', '-CA', 'ca.crt', '-CAkey', 'ca.key', '-CAcreateserial',
  '-days', '2', '-extfile', 'names', '-out', 'server.crt')
const [store, update] = fs.existsSync('/etc/pki/ca-trust/source/anchors')
  ? ['/etc/pki/ca-trust/source/anchors', 'update-ca-trust']
  : ['/usr/local/share/ca-certificates', 'update-ca-certificates']
fs.copyFileSync(path.join(tls, 'ca.crt'), path.join(store, 'flab-test.crt'))
execFileSync(update, { stdio: 'pipe' })

const asked = []
let answers = true
const forge = https.createServer(
  { key: fs.readFileSync(`${tls}/server.key`), cert: fs.readFileSync(`${tls}/server.crt`) },
  (request, response) => {
    asked.push(request.url)
    if (answers) response.setHeader('content-type', 'application/json').end('[]')
  },
)
await new Promise((listening) => forge.listen(0, '127.0.0.1', listening))
fs.mkdirSync(path.join(repository, 'connections'))
fs.writeFileSync(
  path.join(repository, 'connections/forge.yaml'),
  `uses: forgejo\ntitle: Forge\nsettings: { server: "https://localhost:${forge.address().port}", from: acme/shop }\n`,
)

await run(flab, ['add', 'try what was installed'])
assert.match((await run(flab, ['work'])).out, /try what was installed/)
const data = path.dirname(
  path.join(home, fs.readdirSync(home, { recursive: true }).map(String).find((it) => it.endsWith('/flab.db'))),
)
assert.equal(fs.readFileSync(path.join(data, 'flab.db')).subarray(0, 15).toString(), 'SQLite format 3')
fs.writeFileSync(path.join(data, 'settings.json'), JSON.stringify({ flab_repository: repository }))
step('a work item is written and read, with SQLite')

// The libraries of the window aren't here, and no screen is either: they are missed first.
await opensTheBrowserInstead(noLibrary, ':99')

async function serve(...args) {
  const server = start(flab, ['serve', '--port', '0', ...args])
  const lines = createInterface({ input: server.child.stdout })
  const [first] = await Promise.race([
    new Promise((read) => lines.once('line', (line) => read([line]))),
    server.ended.then((done) => assert.fail(`flab serve ended: ${done.err}`)),
  ])
  server.url = first.match(/http:\/\/127\.0\.0\.1:\d+/)[0]
  server.token = () => fs.readFileSync(path.join(data, 'token'), 'utf8').trim()
  server.api = async (route, body) => {
    const answer = await fetch(server.url + route, {
      method: body ? 'POST' : 'GET',
      headers: { authorization: `Bearer ${server.token()}`, 'content-type': 'application/json' },
      body: body && JSON.stringify(body),
    })
    const text = await answer.text()
    assert.equal(answer.status, 200, `${route}: ${answer.status} ${text}`)
    return JSON.parse(text)
  }
  return server
}

async function stop(server, signal) {
  server.child.kill(signal)
  const done = await server.ended
  await until('every process of flab to end', () => running().length === 0, 20)
  return done
}

const server = await serve('--json')
// The page is on `localhost`, and 127.0.0.1 only leads there.
const port = new URL(server.url).port
const site = `http://localhost:${port}`
const page = await (await fetch(site)).text()
const assets = [...page.matchAll(/(?:src|href)="(\/[^"]+\.(?:js|css))"/g)].map((it) => it[1])
assert(assets.length > 0, page)
for (const asset of assets) assert.equal((await fetch(site + asset)).status, 200, asset)
step(`flab serve gives the page and its ${assets.length} scripts and styles`)

// Flab's own tools are inside too, each with a host of its own.
assert.match(await (await fetch(`${site}/tools.json`)).text(), /run-list/)
const status = await new Promise((answered, failed) => {
  const headers = { host: `run-list.localhost:${port}` }
  const request = http.get({ port, path: '/run-list/index.html', headers }, (response) => {
    response.resume()
    answered(response.statusCode)
  })
  request.on('error', failed)
})
assert.equal(status, 200)
await until('the example tools to be built', async () => {
  const { tools } = await server.api('/api/tools')
  const built = tools.filter((it) => !it.building)
  for (const it of built) assert.deepEqual(it.problems, [], it.name)
  return built.length >= 4 && built.length === tools.length
})
step("Flab's own tools are there, and flab serve builds the examples")
assert.match(JSON.stringify(await server.api('/api/tools/logs/changes')), /the examples/)
step('the history of a tool, which flab asks git for')

if (!emulated) {
  const look = await until('the connection to answer', async () => {
    const look = await server.api('/api/connections/look', {})
    return look.connections.every((it) => !JSON.stringify(it).includes('"asking":true')) && asked.length > 0 && look
  })
  const connection = look.connections.find((it) => it.name === 'forge')
  assert.equal(connection.state, 'ready', JSON.stringify(connection))
  assert(asked.some((it) => it.startsWith('/api/v1/')), asked.join())
  step('a connector asks a server over TLS that the system trusts')
}
assert.deepEqual(await stop(server, 'SIGINT').then((it) => [it.code, it.signal]), [0, null])
step('SIGINT: exit code 0, nothing left')

for (const [signal, args, expected] of [
  ['SIGTERM', ['--json'], [0, null]],
  ['SIGINT', [], [0, null]],
  // What closing the terminal sends. Flab doesn't catch it, and ends by it.
  ['SIGHUP', ['--json'], [null, 'SIGHUP']],
]) {
  const done = await stop(await serve(...args), signal)
  assert.deepEqual([done.code, done.signal], expected, done.err)
  step(`${signal}${args.length ? '' : ' without --json'}: ${expected[1] ?? `exit code ${expected[0]}`}, nothing left`)
}

if (!emulated) {
  // Stopped while the process of a connector waits for its server.
  answers = false
  const before = asked.length
  const busy = await serve('--json')
  busy.api('/api/connections/look', { again: true }).catch(() => {})
  await until('the connector to ask', () => asked.length > before)
  assert(running().length > 1, 'no process of a connector')
  const done = await stop(busy, 'SIGTERM')
  assert.equal(done.code, 0, done.err)
  step('SIGTERM while a connector waits: its process ends too')
}

// In a terminal, which `script` gives. Ctrl+C and closing it reach every process in it, so this is
// also how npx is stopped. A signal sent to npx alone doesn't get through npm to the server.
const commands = [['flab', `${flab} serve --port 0`]]
if (manager === 'npm') commands.push(['npx', `npx --yes --registry ${url} ${wanted} serve --port 0`])
for (const [name, command] of commands) {
  for (const way of ['Ctrl+C', 'closing the terminal']) {
    const terminal = start('script', ['--quiet', '--return', '--command', `exec ${command}`, '/dev/null'])
    await until(`${name} in a terminal`, () => terminal.out.includes('http://127.0.0.1:'))
    if (way === 'Ctrl+C') terminal.child.stdin.write('\x03')
    else terminal.child.kill('SIGKILL')
    const done = await terminal.ended
    await until('every process of flab to end', () => running().length === 0, 20)
    if (name === 'flab' && way === 'Ctrl+C') assert.equal(done.code, 0, done.out)
    step(`${name} in a terminal: ${way} stops it, nothing left`)
  }
}

forge.closeAllConnections()
forge.close()
packed.close()

/** The number of a screen that nobody sees, which ends with the container. */
async function screen() {
  // Without -noreset it resets when its last client goes, and whoever connects just then is cut off.
  const args = ['-noreset', '-displayfd', '1', '-screen', '0', '1280x800x24', '-nolisten', 'tcp']
  const xvfb = start('Xvfb', args)
  const number = await until('a screen', () => xvfb.out.includes('\n') && xvfb.out.trim())
  env.XDG_RUNTIME_DIR = fs.mkdtempSync(path.join(os.tmpdir(), 'run-'))
  return `:${number}`
}

/** Bare `flab` where its window can't start: it says why, and opens the browser. */
async function opensTheBrowserInstead(why, display) {
  const opened = path.join(home, 'opened')
  const browser = path.join(home, 'browser')
  fs.writeFileSync(browser, `#!/bin/sh\necho "$1" >'${opened}'\n`, { mode: 0o755 })
  const its = { ...env, DISPLAY: display, FLAB_BROWSER: browser }
  const flabs = start(flab, ['--port', '0'], { env: its })
  const said = () => `no browser was opened\n${flabs.out}\n${flabs.err}`
  const looked = () => fs.existsSync(opened) && fs.readFileSync(opened, 'utf8')
  await until('the browser', looked).catch(() => assert.fail(said()))
  assert.match(flabs.err, why)
  assert.match(flabs.out, /Flab is running at .*\nOpening it in your browser/)
  const done = await stop(flabs, 'SIGINT')
  assert.equal(done.code, 0, done.err)
  step(`without a window: ${done.err.trim()}`)
}

/** Flab's window, as installed, on a screen that nobody sees. */
async function looksAtTheWindow() {
  env.DISPLAY = await screen()
  // Without a locale of its own, a container can't print the dot in a title.
  const titles = () =>
    execFileSync('xwininfo', ['-root', '-tree'], { env: { ...env, LC_ALL: 'C.UTF-8' }, encoding: 'utf8' })
  const processes = () =>
    fs.readdirSync('/proc').flatMap((pid) => {
      try {
        const read = (name) => fs.readFileSync(`/proc/${pid}/${name}`, 'utf8')
        if (!/^\d+$/.test(pid)) return []
        return [{ pid: Number(pid), args: read('cmdline').split('\0'), status: read('status') }]
      } catch {
        return []
      }
    })
  const apps = () => processes().filter((it) => it.args[0].endsWith('/flab-app'))
  // With another folder for global packages, so that npx doesn't take the one that is installed.
  const prefix = fs.mkdtempSync(path.join(os.tmpdir(), 'prefix-'))
  const npx = ['npx', ['--yes', `--prefix=${prefix}`, '--registry', url, wanted]]
  for (const [how, [command, args]] of [['installed', [flab, []]], ['from npx', npx]]) {
    env.FLAB_DATA_DIR = fs.mkdtempSync(path.join(os.tmpdir(), 'data-'))
    // It returns, so nothing of the window holds the terminal. Where the window fails, `flab` stays
    // and serves the browser, so it is ended after a while.
    const opened = await run(command, args, { timeout: 90_000 })
    assert.equal(opened.out, 'Flab is open in its own window.\n', opened.err)
    assert.equal(opened.err, '')
    const [app, ...more] = apps()
    assert.equal(more.length, 0)
    assert.match(app.args[0], /flab-linux-\w+-gnu\/bin\/flab-app$/)
    assert.equal(app.args[0].includes('/_npx/'), how === 'from npx', app.args[0])
    const log = () => fs.readFileSync(path.join(env.FLAB_DATA_DIR, 'app/log'), 'utf8')
    await until('the page, signed in', () => titles().includes('"Today · Flab"')).catch(() =>
      assert.fail(`no page that is signed in\n${titles()}\n${log()}`),
    )
    const pages = processes().filter((it) => it.status.startsWith('Name:\tWebKitWebProces'))
    assert(pages.length > 0)
    for (const page of pages) assert.match(page.status, /\nSeccomp:\t2\n/)
    assert.match((await run(command, args)).out, /^Flab is open already\./)
    step(`flab ${how} opens its window, signed in, with WebKit's sandbox`)
    process.kill(app.pid, 'SIGTERM')
    await until('the window and its Flab to end', () => !apps().length && !running().length, 20)
  }
}
