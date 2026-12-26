// A `process` that says nothing about this computer: no environment and no arguments. What would end
// it, or change it, is missing, and says so.
const { own, hide } = flab

const write = (text) => {
  console.log(String(text).replace(/\n$/, ''))
  return true
}
const stream = () => {
  const it = { write, isTTY: false, on: () => it, once: () => it, off: () => it, emit: () => false }
  return it
}
const nanoseconds = () => BigInt(Math.round(performance.now() * 1e6))
const hrtime = (before) => {
  const now = nanoseconds()
  let seconds = Number(now / 1_000_000_000n)
  let rest = Number(now % 1_000_000_000n)
  if (before) {
    seconds -= before[0]
    rest -= before[1]
    if (rest < 0) {
      seconds -= 1
      rest += 1e9
    }
  }
  return [seconds, rest]
}
hrtime.bigint = nanoseconds

const none = () => process
const process = {
  env: {},
  argv: [],
  execArgv: [],
  // Not Node, so no version of it.
  version: '',
  versions: {},
  browser: true,
  title: 'flab',
  platform: 'linux',
  arch: own.arch,
  stdout: stream(),
  stderr: stream(),
  cwd: () => '/',
  uptime: () => performance.now() / 1_000,
  hrtime,
  nextTick: (then, ...given) => {
    if (typeof then !== 'function') {
      throw new TypeError('The "callback" argument must be of type function.')
    }
    queueMicrotask(() => then(...given))
  },
  emitWarning: (warning) => console.warn(String(warning)),
  // Nothing here sends a signal or an event, so there is nothing to hear.
  on: none,
  once: none,
  off: none,
  addListener: none,
  prependListener: none,
  removeListener: none,
  removeAllListeners: none,
  setMaxListeners: none,
  emit: () => false,
  listeners: () => [],
  listenerCount: () => 0,
  // `undefined` for what isn't there, so that code takes its other way.
  getBuiltinModule: (name) => (flab.has(String(name)) ? require(name) : undefined),
}
// A value that Node has and this hasn't is `undefined`, as in every bundle for a browser.
const [functions] = require('./names.js').process
for (const name of functions.split(' ')) {
  if (name in process) continue
  process[name] = () => {
    const instead =
      name === 'exit' || name === 'reallyExit' || name === 'abort' || name === 'kill'
        ? 'An extension can’t end itself. Return from the function, or throw a `Problem`.'
        : 'This isn’t Node.'
    throw new TypeError(`Flab doesn’t have \`process.${name}\`. ${instead}`)
  }
}
module.exports = process
