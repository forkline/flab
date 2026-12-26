// `require`, for the modules of Node that Flab has, and for what they are made of. It runs when one of
// them is used for the first time.
//
// `flab` is what only Flab's own modules get: `own`, and `hide`, which says that a class hides its
// content, so that `structuredClone` doesn't make an empty copy.
const names = () => load('flab/names.js')

/** What `require('x')` and `import 'node:x'` give. */
const PUBLIC = {
  assert: 'assert/build/assert.js',
  buffer: 'flab/buffer.js',
  crypto: 'flab/crypto.js',
  events: 'events/events.js',
  os: 'flab/os.js',
  path: 'path-browserify/index.js',
  process: 'flab/process.js',
  querystring: 'flab/querystring.js',
  stream: 'readable-stream/lib/stream.js',
  'stream/promises': 'readable-stream/lib/stream/promises.js',
  'stream/web': 'flab/streams.js',
  string_decoder: 'string_decoder/string_decoder.js',
  url: 'flab/url.js',
  util: 'flab/util.js',
}
/** Parts of the ones above. */
const PARTS = {
  'assert/strict': () => publicly('assert').strict,
  'path/posix': () => publicly('path'),
  'util/types': () => publicly('util').types,
  sys: () => publicly('util'),
}
/** What the packages that Flab took along ask for by another name. */
const ASKED = {
  'abort-controller': () => ({ AbortController, AbortSignal }),
  'base64-js': 'base64-js/index.js',
  'call-bind/callBound': () => (path) => {
    const [kind, , name] = path.split('.')
    return Function.prototype.call.bind(globalThis[kind].prototype[name])
  },
  ieee754: 'ieee754/index.js',
  'is-nan': () => Number.isNaN,
  'object-is': () => Object.is,
  'object-is/polyfill': () => () => Object.is,
  'object.assign/polyfill': () => () => Object.assign,
  'process/': () => publicly('process'),
  'punycode/': 'punycode/punycode.js',
  // What `url` calls `qs`, it uses as Node uses `querystring`, with options that say the same.
  qs: () => {
    const { parse, stringify } = publicly('querystring')
    return { parse: (text) => parse(text), stringify: (query) => stringify(query) }
  },
  'safe-buffer': () => publicly('buffer'),
  'string_decoder/': () => publicly('string_decoder'),
  'util/': () => publicly('util'),
}

const loaded = new Map()
/** A file of Flab's own, run once. */
const load = (file) => {
  let it = loaded.get(file)
  if (!it) {
    it = { exports: {} }
    // Before it runs, because files need each other.
    loaded.set(file, it)
    const needs = (name) => {
      // `fetch.js` is run by `web.js`, which has it already.
      if (!name.startsWith('.')) {
        if (name === 'flab:fetch') return require(name)
        if (!Object.hasOwn(ASKED, name)) return use(name)
        const it = ASKED[name]
        return typeof it === 'string' ? load(it) : it()
      }
      const parts = file.split('/').slice(0, -1)
      for (const part of name.split('/')) {
        if (part === '..') parts.pop()
        else if (part !== '.') parts.push(part)
      }
      const path = parts.join('/')
      return load(path.endsWith('.js') ? path : `${path}.js`)
    }
    flab.own.source(file)(it, it.exports, needs, flab)
  }
  return it.exports
}

// --- What isn't there ---

const NOTHING = 'This isn’t Node.'
const WHY = {
  fs: 'An extension has no files. Keep what you need in what you give, or ask a server.',
  net: 'An extension opens no connections of its own. Use `fetch`.',
  http: 'An extension has no HTTP of Node. Use `fetch`.',
  child_process: 'An extension starts no programs.',
  worker_threads: 'An extension has one thread.',
  zlib: 'Use a package that is built into the extension, such as `fflate` or `pako`.',
  async_hooks: 'Flab can’t carry a value along over an `await`. Hand it on as an argument.',
  crypto: 'Flab has hashes, HMAC, PBKDF2, AES-GCM, and signing with RSA, ECDSA and Ed25519.',
}
Object.assign(WHY, {
  tls: WHY.net,
  dgram: WHY.net,
  dns: WHY.net,
  'dns/promises': WHY.net,
  'fs/promises': WHY.fs,
  https: WHY.http,
  http2: WHY.http,
  cluster: WHY.child_process,
})
const why = (of) => WHY[of] ?? NOTHING
const fail = (of, name) => {
  throw new TypeError(`Flab doesn’t have \`${of}.${name}\`. ${why(of)}`)
}

/** A function that says what is missing. It can be extended, as a class. */
const missing = (of, name) => {
  const value = function () {
    fail(of, name)
  }
  Object.defineProperty(value, 'name', { value: name, configurable: true })
  return value
}
/** Anything else: whoever looks into it hears what is missing. */
const hole = (of, name) => {
  const no = (part) => fail(of, typeof part === 'string' ? `${name}.${part}` : name)
  return new Proxy(Object.create(null), {
    get: (_, part) => (typeof part === 'symbol' || part === 'then' ? undefined : no(part)),
    has: (_, part) => no(part),
    ownKeys: () => no(),
    set: (_, part) => no(part),
  })
}
/**
 * Adds to a module every function that Node has and it hasn't. With `values`, also the rest: a module
 * that Flab has leaves those `undefined`, because code asks whether they are there.
 */
const fill = (into, of, values = false) => {
  const [functions, others] = names()[of] ?? ['', '']
  for (const [list, make] of [
    [functions, missing],
    [values ? others : '', hole],
  ]) {
    for (const name of list.split(' ')) {
      if (name && !(name in into)) {
        const it = { value: make(of, name), writable: true, enumerable: true, configurable: true }
        Object.defineProperty(into, name, it)
      }
    }
  }
  return into
}

// Flab can't carry a value along over an `await`, so what stores one fails. Binding a function to
// where it was made is then nothing to do, and packages do it without storing anything.
const asyncHooks = (into) => {
  const bound = (fn, self) => (self === undefined ? fn : fn.bind(self))
  const fails = (of, kind, names) => {
    for (const name of names) {
      const value = () => fail('async_hooks', `${kind}.${name}`)
      Object.defineProperty(of, name, { value, writable: true, configurable: true })
    }
  }
  class AsyncLocalStorage {}
  const stores = ['run', 'exit', 'getStore', 'enterWith', 'disable']
  fails(AsyncLocalStorage.prototype, 'AsyncLocalStorage', stores)
  fails(AsyncLocalStorage, 'AsyncLocalStorage', ['bind', 'snapshot'])
  class AsyncResource {
    runInAsyncScope(fn, self, ...args) {
      return fn.apply(self, args)
    }
    bind(fn, self) {
      return bound(fn, self)
    }
    emitDestroy() {
      return this
    }
    static bind(fn, _type, self) {
      return bound(fn, self)
    }
  }
  fails(AsyncResource.prototype, 'AsyncResource', ['asyncId', 'triggerAsyncId'])
  Object.assign(into, { AsyncLocalStorage, AsyncResource })
}

/** A module that Flab doesn't have at all. Importing it works, and using it doesn't. */
const absent = (of) => {
  const it = {}
  // Making these does nothing, and packages make them before they use anything.
  if (of === 'http' || of === 'https') {
    it.Agent = class Agent {
      constructor(options = {}) {
        this.options = options
      }
    }
    it.globalAgent = new it.Agent()
  }
  if (of === 'fs') it.promises = publicly('fs/promises')
  if (of === 'async_hooks') asyncHooks(it)
  return fill(it, of, true)
}

const complete = new Map()
const publicly = (name) => {
  let it = complete.get(name)
  if (it !== undefined) return it
  if (Object.hasOwn(PARTS, name)) it = PARTS[name]()
  else if (Object.hasOwn(PUBLIC, name)) {
    it = load(PUBLIC[name])
    // Set first, because filling in can lead back here.
    complete.set(name, it)
    // Only Windows has another form for a path.
    if (name === 'path') it.toNamespacedPath = (path) => path
    // What `process` doesn't have is `undefined`, see there.
    if (name !== 'process') fill(it, name)
    // The package has `null` for the paths of Windows.
    if (name === 'path') {
      it.win32 = hole('path', 'win32')
    }
  } else if (Object.hasOwn(names(), name)) it = absent(name)
  else throw new TypeError(`Flab has no module \`${name}\`. ${NOTHING}`)
  complete.set(name, it)
  return it
}

const use = (name) => {
  name = String(name)
  return publicly(name.startsWith('node:') ? name.slice(5) : name)
}
/** Whether Flab has this module of Node, so that there is something in it. */
const has = (name) => {
  const short = name.replace(/^node:/, '')
  return Object.hasOwn(PUBLIC, short) || Object.hasOwn(PARTS, short)
}
flab.has = has
module.exports = Object.assign(use, { load })
