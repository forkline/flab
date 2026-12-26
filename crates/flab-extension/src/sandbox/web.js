// What extensions know from the web, made of the few things that Flab's process can do. It runs before
// the code of the extension, and gives what it returns only to Flab.
//
// Nothing in here keeps an extension away from anything: it can change all of it. Flab's side checks
// each question, and the process is locked.
;(own) => {
  const { parse, stringify } = JSON

  const add = (things) => {
    for (const [name, value] of Object.entries(things)) {
      Object.defineProperty(globalThis, name, { value, writable: true, configurable: true })
    }
  }

  // --- What would be wrong without a word ---

  // This engine has no `Intl`. It has functions that need it, and they answer as if there was only
  // one language. An error is better than a wrong text.
  const never = (of, name, instead) => {
    const value = () => {
      throw new TypeError(`Flab knows no languages, so \`${name}\` doesn’t work here. ${instead}`)
    }
    Object.defineProperty(of, name, { value, writable: true, configurable: true })
  }
  for (const name of ['toLocaleString', 'toLocaleDateString', 'toLocaleTimeString']) {
    never(Date.prototype, name, 'Hand over `toISOString()`.')
  }
  const { prototype: typed } = Object.getPrototypeOf(Uint8Array)
  for (const of of [Number.prototype, BigInt.prototype, Array.prototype, typed]) {
    never(of, 'toLocaleString', 'Hand over the plain value, or use `String()`.')
  }
  for (const name of ['toLocaleUpperCase', 'toLocaleLowerCase']) {
    const plain = String.prototype[name]
    const value = function (language) {
      if (language === undefined) return plain.call(this)
      throw new TypeError(
        `Flab knows no languages, so \`${name}\` can’t have one. Use it without, or \`${name.replace('Locale', '')}\`.`,
      )
    }
    Object.defineProperty(String.prototype, name, { value, writable: true, configurable: true })
  }
  // Plain characters in the order that every browser and Node put them. For the others it depends on
  // the language.
  const ORDER = '\t\n\v\f\r _-,;:!?.\'"()[]{}@*/\\&#%`^+<=>|~$0123456789abcdefghijklmnopqrstuvwxyz'
  const ranks = new Map(Array.from(ORDER, (one, rank) => [one, rank]))
  const rankOf = (text) =>
    Array.from(text, (one) => {
      const rank = ranks.get(one >= 'A' && one <= 'Z' ? one.toLowerCase() : one)
      if (rank !== undefined) return rank
      throw new TypeError(
        "Flab knows no languages, so `localeCompare` only works for plain letters, digits and signs. Compare with `<`, and leave the order to Flab.",
      )
    })
  const compare = function (other, language, options) {
    if (language !== undefined || options !== undefined) {
      throw new TypeError(
        "Flab knows no languages, so `localeCompare` can’t have one, and no options. Compare with `<`, and leave the order to Flab.",
      )
    }
    const [a, b] = [String(this), String(other)]
    const [first, second] = [rankOf(a), rankOf(b)]
    for (let at = 0; at < first.length && at < second.length; at++) {
      if (first[at] !== second[at]) return first[at] < second[at] ? -1 : 1
    }
    if (first.length !== second.length) return first.length < second.length ? -1 : 1
    // The same letters: a small one comes first.
    for (let at = 0; at < a.length; at++) {
      if (a[at] !== b[at]) return a[at] > b[at] ? -1 : 1
    }
    return 0
  }
  Object.defineProperty(String.prototype, 'localeCompare', {
    value: compare,
    writable: true,
    configurable: true,
  })

  // --- What isn't there ---

  // Memory that several threads share. There is only one here.
  delete globalThis.SharedArrayBuffer
  delete globalThis.Atomics
  // It would hand out functions of the engine itself.
  delete Error.prepareStackTrace
  Object.defineProperty(Error, 'prepareStackTrace', { writable: false, configurable: false })
  // Code from Node sets this one. Here it's only a number that nothing reads.
  delete Error.stackTraceLimit
  Object.defineProperty(Error, 'stackTraceLimit', { value: 10, writable: true, configurable: false })

  // --- Questions ---

  const waiting = new Map()
  let last = 0
  const ask = (question) => {
    const id = ++last
    const { promise, resolve } = Promise.withResolvers()
    own.ask(stringify({ ask: id, ...question }))
    waiting.set(id, resolve)
    return promise
  }

  // --- Addresses ---

  const PARTS = [
    'href',
    'protocol',
    'username',
    'password',
    'host',
    'hostname',
    'port',
    'pathname',
    'search',
    'hash',
    'origin',
  ]
  const pairsOf = (from) => {
    if (from === null || typeof from !== 'object') throw new TypeError("This isn’t a list of pairs.")
    const pairs = typeof from[Symbol.iterator] === 'function' ? [...from] : Object.entries(from)
    return pairs.map((pair) => {
      const [name, value, ...more] = pair
      if (value === undefined || more.length > 0) throw new TypeError("This isn’t a pair.")
      return [String(name).toWellFormed(), String(value).toWellFormed()]
    })
  }
  const unescape = (text) => {
    const spaced = text.replaceAll('+', ' ')
    if (!spaced.includes('%')) return spaced
    const bytes = []
    const plain = own.write(spaced)
    for (let at = 0; at < plain.length; at++) {
      const digits = plain[at] === 37 ? String.fromCharCode(...plain.subarray(at + 1, at + 3)) : ''
      if (/^[0-9a-f]{2}$/i.test(digits)) {
        bytes.push(Number.parseInt(digits, 16))
        at += 2
      } else bytes.push(plain[at])
    }
    return own.read(Uint8Array.from(bytes).toBase64(), false)
  }
  const pairsIn = (text) =>
    text
      .replace(/^\?/, '')
      .split('&')
      .filter(Boolean)
      .map((pair) => {
        const [name, ...value] = pair.split('=')
        return [unescape(name), unescape(value.join('='))]
      })
  /** Lets an address and its `searchParams` follow each other. */
  let follow
  let refill
  class URLSearchParams {
    #list = []
    #changed
    constructor(from = '') {
      const isText = from === null || typeof from !== 'object'
      this.#list = isText ? pairsIn(String(from).toWellFormed()) : pairsOf(from)
    }
    static {
      follow = (params, changed) => {
        params.#changed = changed
      }
      refill = (params, text) => {
        params.#list = pairsIn(text)
      }
    }
    append(name, value) {
      this.#list.push([String(name), String(value)])
      this.#changed?.()
    }
    set(name, value) {
      const at = this.#list.findIndex((it) => it[0] === String(name))
      if (at < 0) this.append(name, value)
      else {
        this.#list[at][1] = String(value)
        this.#list = this.#list.filter((it, index) => it[0] !== String(name) || index === at)
        this.#changed?.()
      }
    }
    delete(name, value) {
      const goes = (it) => it[0] === String(name) && (value === undefined || it[1] === String(value))
      this.#list = this.#list.filter((it) => !goes(it))
      this.#changed?.()
    }
    get(name) {
      return this.#list.find((it) => it[0] === String(name))?.[1] ?? null
    }
    getAll(name) {
      return this.#list.filter((it) => it[0] === String(name)).map((it) => it[1])
    }
    has(name, value) {
      const all = this.getAll(name)
      return value === undefined ? all.length > 0 : all.includes(String(value))
    }
    sort() {
      this.#list.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0))
      this.#changed?.()
    }
    forEach(each) {
      for (const [name, value] of this.#list) each(value, name, this)
    }
    get size() {
      return this.#list.length
    }
    keys() {
      return this.#list.map((it) => it[0]).values()
    }
    values() {
      return this.#list.map((it) => it[1]).values()
    }
    entries() {
      return this.#list.map((it) => [...it]).values()
    }
    [Symbol.iterator]() {
      return this.entries()
    }
    toString() {
      const safe = (text) =>
        encodeURIComponent(text.toWellFormed())
          .replace(/[!'()~]/g, (one) => `%${one.charCodeAt(0).toString(16).toUpperCase()}`)
          .replaceAll('%20', '+')
      return this.#list.map(([name, value]) => `${safe(name)}=${safe(value)}`).join('&')
    }
  }
  const addressOf = (text, base) =>
    own.address(
      String(text).toWellFormed(),
      base === undefined ? undefined : String(base).toWellFormed(),
    )
  class URL {
    #parts
    #params
    constructor(text, base) {
      this.#parts = addressOf(text, base)
      if (!this.#parts) throw new TypeError(`This isn’t an address: ${text}`)
    }
    static canParse(text, base) {
      return !!addressOf(text, base)
    }
    static parse(text, base) {
      return URL.canParse(text, base) ? new URL(text, base) : null
    }
    get searchParams() {
      if (!this.#params) {
        this.#params = new URLSearchParams(this.#parts[8])
        follow(this.#params, () => this.#change('search', this.#params.toString()))
      }
      return this.#params
    }
    #change(part, value) {
      if (part === 'href') this.#parts = new URL(value).#parts
      else this.#parts = own.address(this.#parts[0], undefined, part, value) ?? this.#parts
    }
    toString() {
      return this.#parts[0]
    }
    toJSON() {
      return this.#parts[0]
    }
    static {
      PARTS.forEach((name, at) => {
        Object.defineProperty(URL.prototype, name, {
          get() {
            return this.#parts[at]
          },
          set(value) {
            if (name === 'origin') return
            this.#change(name, String(value).toWellFormed())
            if (this.#params) refill(this.#params, this.#parts[8])
          },
          configurable: true,
        })
      })
    }
  }

  // --- Texts and bytes ---

  const viewOf = (input) => {
    if (ArrayBuffer.isView(input)) {
      return new Uint8Array(input.buffer, input.byteOffset, input.byteLength)
    }
    if (input instanceof ArrayBuffer) return new Uint8Array(input)
    throw new TypeError("These aren’t bytes.")
  }
  class TextEncoder {
    encoding = 'utf-8'
    encode(text = '') {
      return own.write(String(text).toWellFormed())
    }
  }
  class TextDecoder {
    encoding = 'utf-8'
    ignoreBOM = false
    constructor(label = 'utf-8', options = {}) {
      if (!/^\s*utf-?8\s*$/i.test(label)) {
        throw new RangeError(`Flab only knows utf-8, and not ${label}.`)
      }
      if (options.ignoreBOM) throw new TypeError("Flab doesn’t know `ignoreBOM`.")
      this.fatal = !!options.fatal
    }
    decode(input, options) {
      if (options?.stream) throw new TypeError('Flab only decodes whole texts.')
      if (input === undefined) return ''
      const text = own.read(viewOf(input).toBase64(), this.fatal)
      if (text === undefined) throw new TypeError("These bytes aren’t utf-8.")
      return text.replace(/^\ufeff/, '')
    }
  }

  // --- Time, and stopping ---

  const timers = new Map()
  let lastTimer = 0
  const timer =
    (repeats) =>
    (then, ms = 0, ...given) => {
      if (typeof then !== 'function') throw new TypeError('A timer needs a function.')
      const id = ++lastTimer
      const wait = Math.trunc(Number(ms)) || 0
      own.wait(id, wait)
      timers.set(id, () => {
        if (repeats) own.wait(id, Math.max(wait, 1))
        else timers.delete(id)
        then(...given)
      })
      return id
    }
  const forget = (id) => {
    if (timers.delete(id)) own.forget(id)
  }
  const later = timer(false)

  class EventTarget {
    #heard = new Map()
    addEventListener(type, then, options) {
      options?.signal?.addEventListener('abort', () => this.removeEventListener(type, then))
      if (then === null || then === undefined) return
      if (!this.#heard.has(type)) this.#heard.set(type, new Map())
      // The same one a second time changes nothing.
      const heard = this.#heard.get(type)
      if (!heard.has(then)) heard.set(then, !!options?.once)
    }
    removeEventListener(type, then) {
      this.#heard.get(type)?.delete(then)
    }
    dispatchEvent(event) {
      // An `Event` of Flab's has a target and can be stopped. A plain object will do too.
      if (event.target === null) event.target = this
      if (event.eventPhase === 0) event.eventPhase = 2
      for (const [then, once] of [...(this.#heard.get(event.type) ?? [])]) {
        if (event.stopped) break
        if (once) this.removeEventListener(event.type, then)
        if (typeof then === 'function') then.call(this, event)
        else then.handleEvent(event)
      }
      if (event.eventPhase === 2) event.eventPhase = 0
      return !event.defaultPrevented
    }
  }
  class AbortSignal extends EventTarget {
    aborted = false
    reason = undefined
    onabort = null
    throwIfAborted() {
      if (this.aborted) throw this.reason
    }
    static abort(reason) {
      const control = new AbortController()
      control.abort(reason)
      return control.signal
    }
    static timeout(ms) {
      const control = new AbortController()
      later(() => control.abort(new DOMException('It took too long.', 'TimeoutError')), ms)
      return control.signal
    }
    static any(signals) {
      const control = new AbortController()
      for (const one of signals) {
        if (one.aborted) control.abort(one.reason)
        else one.addEventListener('abort', () => control.abort(one.reason), { once: true })
      }
      return control.signal
    }
  }
  class AbortController {
    signal = new AbortSignal()
    abort(reason = new DOMException('It was stopped.', 'AbortError')) {
      const { signal } = this
      if (signal.aborted) return
      signal.aborted = true
      signal.reason = reason
      const event = { type: 'abort', target: signal }
      signal.onabort?.(event)
      signal.dispatchEvent(event)
    }
  }

  // --- Requests ---

  // All of it is in `node/fetch.js`, which runs when the first request is made.
  const fetch = (input, init) => require('flab:fetch').fetch(input, init)

  // --- What loads when it is used ---

  // Their content is hidden, so a copy would be empty.
  const HIDDEN = [URL, URLSearchParams, TextDecoder, TextEncoder, EventTarget]
  HIDDEN.push(AbortController, Promise, WeakMap, WeakSet)

  let modules
  let requests
  const hide = (...kinds) => HIDDEN.push(...kinds)
  /** A file of Flab's own in `node/`, as the module that it is. */
  const run = (file, flab) => {
    const it = { exports: {} }
    own.source(file)(it, it.exports, require, flab)
    return it.exports
  }
  /** The modules of Node that Flab has, and, as `flab:…`, files of Flab's own in `node/`. */
  const require = (name) => {
    name = String(name)
    // `fetch` needs nothing of the rest, so it doesn't wait for it.
    if (name === 'flab:fetch') {
      requests ??= run('flab/fetch.js', { own, hide, ask, pairsOf, viewOf, addressOf })
      return requests
    }
    modules ??= run('flab/require.js', { own, hide })
    return name.startsWith('flab:') ? modules.load(`flab/${name.slice(5)}.js`) : modules(name)
  }

  // --- Programs ---

  /** Starts a program that the file of the extension names, and waits for its end. */
  const keep = async (text) => {
    const answer = await ask({ keep: { text: String(text).toWellFormed() } })
    if (answer.failed) {
      const { why, message } = answer.failed
      throw Object.assign(new TypeError(message), { why })
    }
  }

  /** Has Flab send what a person pressed a button for. Nothing can be said about it here. */
  const send = async () => {
    const got = await ask({ send: {} })
    return require('flab:fetch').answered(got, got.send)
  }

  const startProgram = async (program, args = []) => {
    if (typeof program !== 'string' || !Array.isArray(args)) {
      throw new TypeError('`run` needs the name of a program and a list of arguments.')
    }
    const answer = await ask({
      run: { program: program.toWellFormed(), args: args.map((it) => String(it).toWellFormed()) },
    })
    if (answer.failed) {
      const { why, message } = answer.failed
      throw Object.assign(new TypeError(message), { why })
    }
    const { code, text, base64, errors } = answer.run
    return { code, output: text ?? own.read(base64, false), errors }
  }

  // --- Settings ---

  /**
   * Reading a setting that the file doesn't declare is a mistake, and not `undefined`. Flab sends
   * every declared one, also an empty one. A token's is only named, in `secrets`, and reads as
   * `undefined`.
   */
  const declaredOnly = (declared, secrets) =>
    new Proxy(declared, {
      get(all, name, receiver) {
        // What the language and JSON look for by themselves.
        const isDeclared = name in all || secrets.includes(name)
        if (typeof name === 'string' && !isDeclared && name !== 'then' && name !== 'toJSON') {
          throw new TypeError(
            `There is no setting \`${name}\` that the code can read. There are: ${Object.keys(all).join(', ')}. ` +
              'Check `settings` in extension.yaml.',
          )
        }
        return Reflect.get(all, name, receiver)
      },
    })

  // --- The rest ---

  const shown = (it) => {
    if (typeof it === 'string') return it
    if (it instanceof Error) return it.stack ? `${it}\n${it.stack.trimEnd()}` : `${it}`
    try {
      return stringify(it) ?? String(it)
    } catch {
      return String(it)
    }
  }
  const log = (...given) => own.log(given.map(shown).join(' ').slice(0, 4_000).toWellFormed())
  const failed = (it) => {
    const what = typeof it === 'object' ? (it.constructor?.name ?? 'object') : typeof it
    throw new DOMException(`A \`${what}\` can’t be copied.`, 'DataCloneError')
  }
  const KINDS = [EvalError, RangeError, ReferenceError, SyntaxError, TypeError, URIError]
  /** Plain data, dates, maps, sets, bytes and errors. Anything else is a mistake, as in the web. */
  const clone = (it, seen) => {
    if (typeof it === 'function' || typeof it === 'symbol') failed(it)
    if (typeof it !== 'object' || it === null) return it
    if (seen.has(it)) return seen.get(it)
    const keep = (copy) => {
      seen.set(it, copy)
      return copy
    }
    const put = (into, name, value) =>
      Object.defineProperty(into, name, {
        ...{ value: clone(value, seen), writable: true, enumerable: true, configurable: true },
      })
    if (HIDDEN.some((kind) => it instanceof kind)) failed(it)
    if ([Boolean, Number, String, BigInt].some((kind) => it instanceof kind)) {
      return keep(Object(it.valueOf()))
    }
    if (it instanceof Date) return keep(new Date(it))
    if (it instanceof RegExp) return keep(new RegExp(it))
    if (it instanceof ArrayBuffer) return keep(it.slice())
    if (it instanceof DataView) {
      return keep(new DataView(it.buffer.slice(), it.byteOffset, it.byteLength))
    }
    if (ArrayBuffer.isView(it)) {
      // `slice` of a `Buffer` is no copy, and a copy of one is a plain `Uint8Array`.
      const bytes = new Uint8Array(it.buffer.slice(), it.byteOffset, it.byteLength)
      if (it instanceof Uint8Array) return keep(bytes.slice())
      return keep(it.slice())
    }
    if (it instanceof DOMException) return keep(new DOMException(it.message, it.name))
    if (it instanceof Error) {
      const Kind = KINDS.find((kind) => kind.name === it.name) ?? Error
      const copy = keep(new Kind(it.message))
      for (const name of ['stack', 'cause']) {
        if (Object.hasOwn(it, name)) put(copy, name, it[name])
        if (Object.hasOwn(copy, name)) Object.defineProperty(copy, name, { enumerable: false })
      }
      return copy
    }
    if (it instanceof Map) {
      const copy = keep(new Map())
      for (const [name, value] of [...it]) copy.set(clone(name, seen), clone(value, seen))
      return copy
    }
    if (it instanceof Set) {
      const copy = keep(new Set())
      for (const value of [...it]) copy.add(clone(value, seen))
      return copy
    }
    const copy = keep(Array.isArray(it) ? new Array(it.length) : {})
    for (const [name, value] of Object.entries(it)) put(copy, name, value)
    return copy
  }
  // Globals that are made when somebody asks for them the first time.
  const whenUsed = (module, ...names) => {
    for (const name of names) {
      const put = (value) =>
        Object.defineProperty(globalThis, name, { value, writable: true, configurable: true })
      const get = () => {
        const from = require(module)
        const value = name === 'process' ? from : from[name]
        put(value)
        return value
      }
      Object.defineProperty(globalThis, name, { get, set: put, configurable: true })
    }
  }
  whenUsed('process', 'process')
  whenUsed('buffer', 'Buffer')
  whenUsed('flab:event', 'Event', 'CustomEvent')
  whenUsed('flab:fetch', 'Headers', 'Response')
  whenUsed('flab:body', 'Request')
  whenUsed('flab:blob', 'Blob', 'File')
  whenUsed('flab:formdata', 'FormData')
  whenUsed(
    'stream/web',
    ...['ReadableStream', 'ReadableStreamDefaultReader', 'ReadableStreamBYOBReader'],
    ...['ReadableStreamDefaultController', 'ReadableByteStreamController', 'ReadableStreamBYOBRequest'],
    ...['WritableStream', 'WritableStreamDefaultWriter', 'WritableStreamDefaultController'],
    ...['TransformStream', 'TransformStreamDefaultController'],
    ...['ByteLengthQueuingStrategy', 'CountQueuingStrategy'],
  )
  // Also for the modules that Flab's loader writes, and for bundles that call `require`.
  Object.defineProperty(globalThis, '__flabRequire', { value: require })

  add({
    ...{ URL, URLSearchParams, TextEncoder, TextDecoder, fetch },
    require,
    global: globalThis,
    self: globalThis,
    setImmediate: (then, ...given) => later(then, 0, ...given),
    clearImmediate: forget,
    // Packages ask which program they run in, and with how many threads.
    navigator: Object.freeze({ userAgent: 'Flab', hardwareConcurrency: 1 }),
    ...{ EventTarget, AbortSignal, AbortController },
    ...{ setTimeout: later, setInterval: timer(true), clearTimeout: forget, clearInterval: forget },
    console: { log, info: log, warn: log, error: log, debug: log },
    structuredClone(it, options) {
      if (options?.transfer?.length > 0) {
        throw new TypeError("Flab only copies, and doesn’t know `transfer`.")
      }
      return clone(it, new Map())
    },
    btoa(text) {
      const codes = Array.from(String(text), (one) => one.codePointAt(0))
      if (codes.some((code) => code > 255)) {
        throw new DOMException('`btoa` only takes bytes as a text.', 'InvalidCharacterError')
      }
      return Uint8Array.from(codes).toBase64()
    },
    atob(text) {
      try {
        const bytes = Uint8Array.fromBase64(String(text))
        return Array.from(bytes, (byte) => String.fromCharCode(byte)).join('')
      } catch {
        throw new DOMException("This isn’t base 64.", 'InvalidCharacterError')
      }
    },
    crypto: {
      get subtle() {
        return require('crypto').subtle
      },
      getRandomValues(into) {
        if (!ArrayBuffer.isView(into) || /^(Float|Data)/.test(into.constructor.name)) {
          throw new DOMException('This needs an array of whole numbers.', 'TypeMismatchError')
        }
        const bytes = viewOf(into)
        if (bytes.length > 65_536) {
          throw new DOMException('These are too many at once.', 'QuotaExceededError')
        }
        bytes.set(own.random(bytes.length))
        return into
      },
      randomUUID() {
        const bytes = own.random(16)
        bytes[6] = (bytes[6] & 15) | 64
        bytes[8] = (bytes[8] & 63) | 128
        return bytes.toHex().replace(/(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-')
      },
    },
  })

  return {
    /** An answer of Flab. Returns whether something waited for it. */
    hear(line) {
      const answer = parse(line)
      const then = waiting.get(answer.answer)
      then?.(answer)
      return waiting.delete(answer.answer)
    },
    /** A timer is due. */
    ring(id) {
      timers.get(id)?.()
    },
    /** Asks the extension, and hands over what it yields. */
    async start(main, line) {
      if (typeof main !== 'function') {
        throw new TypeError('`main.ts` needs an `export default connector(async function* …)`.')
      }
      const first = parse(line)
      const { change } = first
      const { about } = first
      const asked = about === undefined ? [first.give?.split('/').at(-1), 'count'] : ['talk', 'entry']
      const known = change ? ['changed'] : [...asked, 'note']
      const settings = declaredOnly(first.settings, first.secrets)
      const signedIn = first.secrets.length > 0
      const { kept, find, give } = first
      const more = { run: startProgram, give, kept, keep, change, send, about, find }
      const given = main({ settings, signedIn, fetch, ...more })
      const steps = given?.[Symbol.asyncIterator] ?? given?.[Symbol.iterator]
      if (typeof given !== 'object' || typeof steps !== 'function') {
        // One that fails says more than this.
        await given
        throw new TypeError('The function has to be an `async function*`, and to `yield` what it finds.')
      }
      for await (const it of given) {
        // What it is as JSON, because an object can say that it is something else.
        const text = stringify(it)
        const names = text?.startsWith('{') ? Object.keys(parse(text)) : []
        if (names.length !== 1 || !known.includes(names[0])) {
          const what = names.length > 0 ? `{ ${names.slice(0, 5).join(', ')} }` : String(it)
          throw new TypeError(
            `It gave \`${what}\`, and Flab knows only \`{ ${known.join(' }`, `{ ')} }\`.`,
          )
        }
        own.say(text)
      }
    },
  }
}
