// `fetch`, `Headers` and `Response`, as far as a connector needs them to ask and to read. It runs
// when the first request is made. `Request`, a `Response` that the code makes, and bodies other than
// text and bytes are in `body.js`.
const { own, hide, ask, pairsOf, viewOf, addressOf } = flab
const { parse, stringify } = JSON

const missing = (what, instead) => {
  throw new TypeError(`Flab doesn’t have \`${what}\`. ${instead}`)
}
const more = () => require('flab:body')
const named = (name) => {
  const text = String(name)
  if (/^[!#$%&'*+\-.^_`|~0-9a-z]+$/i.test(text)) return text.toLowerCase()
  throw new TypeError(`This isn’t the name of a header: ${stringify(text)}`)
}
const valued = (value) => {
  const text = String(value).trim()
  if (/[\0\n\r]/.test(text)) throw new TypeError('A header can’t have a new line in it.')
  return text
}
/** Marks what Flab makes of an answer, which can have every status. */
const answer = Symbol('answer')
/** What the code writes, as in Node. What a server sent is taken as it came. */
const latin1 = (text) => {
  if (!/[^\0-\xff]/.test(text)) return text
  throw new TypeError('A header can only have characters of Latin-1.')
}
class Headers {
  #all = new Map()
  // Cookies can't be joined with a comma, so each stays for itself.
  #cookies = []
  constructor(from = {}, received) {
    for (const [name, value] of pairsOf(from)) {
      if (received === answer) this.#add(named(name), valued(value))
      else this.append(name, value)
    }
  }
  append(name, value) {
    this.#add(named(name), latin1(valued(value)))
  }
  #add(key, text) {
    this.#all.set(key, this.#all.has(key) ? `${this.#all.get(key)}, ${text}` : text)
    if (key === 'set-cookie') this.#cookies.push(text)
  }
  set(name, value) {
    const key = named(name)
    const text = latin1(valued(value))
    this.#all.set(key, text)
    if (key === 'set-cookie') this.#cookies = [text]
  }
  get(name) {
    return this.#all.get(named(name)) ?? null
  }
  getSetCookie() {
    missing('getSetCookie', 'It keeps no cookies, and leaves them out of answers.')
  }
  has(name) {
    return this.#all.has(named(name))
  }
  delete(name) {
    const key = named(name)
    this.#all.delete(key)
    if (key === 'set-cookie') this.#cookies = []
  }
  forEach(each, self) {
    for (const [name, value] of this) each.call(self, value, name, this)
  }
  keys() {
    return [...this].map((it) => it[0]).values()
  }
  values() {
    return [...this].map((it) => it[1]).values()
  }
  entries() {
    return this[Symbol.iterator]()
  }
  [Symbol.iterator]() {
    return [...this.#all]
      .sort((a, b) => (a[0] < b[0] ? -1 : 1))
      .flatMap(([name, value]) =>
        name === 'set-cookie' ? this.#cookies.map((one) => [name, one]) : [[name, value]],
      )
      .values()
  }
}

const bytesOf = async (source) => {
  if (source.bytes) return source.bytes
  if (source.base64 !== undefined) return Uint8Array.fromBase64(source.base64)
  if (source.text !== undefined) return own.write(source.text)
  return more().bytesOf(source)
}
const used = () => new TypeError('Body is unusable: Body has already been read')
/** What `Request` and `Response` share. */
class Body {
  #source = null
  #stream
  #read = false
  _keep(source) {
    this.#source = source
  }
  get _source() {
    return this.#source
  }
  get body() {
    const source = this.#source
    if (source === null) return null
    if (source.stream) return source.stream
    this.#stream ??= more().streamOf(() => {
      this.#read = true
      return bytesOf(source)
    })
    return this.#stream
  }
  get bodyUsed() {
    return this.#read
  }
  #once() {
    const source = this.#source
    if (source === null) return { text: '' }
    if (this.#read || this.#stream?.locked || source.stream?.locked) throw used()
    this.#read = true
    return source
  }
  /** A second one with the same body. */
  _share() {
    if (this.#read || this.#stream?.locked) throw new TypeError('Body has already been consumed.')
    if (!this.#source?.stream) return this.#source
    const [mine, other] = this.#source.stream.tee()
    this.#source = { stream: mine }
    return { stream: other }
  }
  async text() {
    const source = this.#once()
    const text =
      source.text ?? own.read(source.base64 ?? (await bytesOf(source)).toBase64(), false)
    return text.replace(/^\ufeff/, '')
  }
  async json() {
    return parse(await this.text())
  }
  async bytes() {
    return new Uint8Array(await bytesOf(this.#once()))
  }
  async arrayBuffer() {
    return (await this.bytes()).buffer
  }
  async blob() {
    const type = (this.headers.get('content-type') ?? '').toLowerCase()
    return more().blobOf(await this.bytes(), type)
  }
  async formData() {
    return more().formOf(this)
  }
}

const NO_BODY = [101, 103, 204, 205, 304]
const REDIRECTS = [301, 302, 303, 307, 308]
class Response extends Body {
  constructor(body = null, init = {}) {
    super()
    if (init?.[answer]) {
      this.status = init.status
      this.statusText = ''
      this.headers = new Headers(init.headers, answer)
      this.url = ''
      this.redirected = false
      this.type = 'default'
      this._keep(body)
    } else more().response(this, body, init)
  }
  get ok() {
    return this.status >= 200 && this.status < 300
  }
  clone() {
    const { status, statusText, headers, url, redirected, type } = this
    const copy = new Response(this._share(), { status, headers, [answer]: true })
    return Object.assign(copy, { statusText, url, redirected, type })
  }
  static json(data, init) {
    return more().json(data, init)
  }
  static redirect(address, status) {
    return more().redirect(address, status)
  }
}

// What `fetch` can be told, and with which values. Of those with a list, these are what Flab does
// anyway: it keeps no answers and no cookies, and tells no server where a request comes from. A name
// that `fetch` doesn't know is left alone, as Node does: packages keep their own things there.
const OPTIONS = {
  method: true,
  headers: true,
  body: true,
  signal: true,
  redirect: ['follow', 'manual', 'error'],
  cache: ['default', 'no-store', 'no-cache', 'reload'],
  credentials: ['omit', 'same-origin'],
  mode: ['cors'],
  duplex: ['half'],
  keepalive: [true, false],
  referrer: ['', 'about:client'],
  integrity: [''],
  window: [null],
  referrerPolicy: true,
  priority: true,
}
// These would change what is sent or believed, and Flab can't do them.
const CANT = ['agent', 'client', 'dispatcher']
// Each name is read on its own: what a `Request` or a class says is not an own property, and a copy
// with `...` would drop it without a word.
const checked = (init) => {
  if (init !== undefined && init !== null && !['object', 'function'].includes(typeof init)) {
    throw new TypeError('What a request is told has to be an object.')
  }
  const told = {}
  for (const name of [...Object.keys(OPTIONS), ...CANT]) {
    const value = init?.[name]
    if (value === undefined) continue
    if (CANT.includes(name)) throw new TypeError(`Flab can’t do \`${name}\` in a request.`)
    if (OPTIONS[name] !== true && !OPTIONS[name].includes(value)) {
      throw new TypeError(`Flab can’t do \`${name}: ${stringify(value)}\` in a request.`)
    }
    told[name] = value
  }
  return told
}
/** A method that `fetch` takes. */
const sendable = (method) => {
  if (!/^[!#$%&'*+\-.^_`|~0-9a-z]+$/i.test(method) || /^(connect|trace|track)$/i.test(method)) {
    throw new TypeError(`'${method}' isn’t a method that a request can have.`)
  }
  return method
}
/** The type that goes with a body, if it says one. */
const typeOf = (body, source) => {
  if (typeof body === 'string') return 'text/plain;charset=UTF-8'
  if (body instanceof URLSearchParams) return 'application/x-www-form-urlencoded;charset=UTF-8'
  return source?.blob?.type ?? ''
}
/** What a body is kept as. */
const bodyOf = (body) => {
  if (body === undefined || body === null) return null
  if (typeof body === 'string') return { text: body.toWellFormed() }
  if (body instanceof URLSearchParams) return { text: String(body) }
  if (ArrayBuffer.isView(body) || body instanceof ArrayBuffer) return { bytes: viewOf(body).slice() }
  return more().bodyOf(body)
}

const fetch = async (input, init) => {
  // A `Request`: only it has a body and a method.
  const from = input instanceof Body && 'method' in input ? input : undefined
  if (!from && typeof input !== 'string' && !(input instanceof URL)) {
    throw new TypeError('`fetch` needs an address, as a text, a `URL` or a `Request`.')
  }
  init = checked(init)
  const signal = init.signal ?? from?.signal
  signal?.throwIfAborted()
  const redirect = init.redirect ?? from?.redirect ?? 'follow'
  const method = String(init.method ?? from?.method ?? 'GET').toUpperCase()
  const given = init.body !== undefined && init.body !== null
  if ((given || from?._source) && ['GET', 'HEAD'].includes(method)) {
    throw new TypeError('Request with GET/HEAD method cannot have body.')
  }
  const headers = new Headers(init.headers ?? from?.headers ?? {})
  let source = null
  if (given) {
    source = bodyOf(init.body)
    const type = typeOf(init.body, source)
    if (type && !headers.has('content-type')) headers.set('content-type', type)
  } else if (from?._source) {
    if (from.bodyUsed) throw used()
    source = from._share()
  }
  const address = from?.url ?? String(input)
  const url = (addressOf(address)?.[0] ?? address).replace(/#.*$/, '')
  // Without a wait in between where there is none to do, so that it's asked at once.
  let body = {}
  if (source?.text !== undefined) body = { text: source.text }
  else if (source) body = { base64: (source.bytes ?? (await bytesOf(source))).toBase64() }
  const asked = ask({
    fetch: {
      ...{ url, method, headers: [...headers], ...body },
      // For Flab's side, an error is an answer that sends on.
      redirect: redirect === 'follow' ? 'follow' : 'manual',
    },
  })
  let got
  if (signal) {
    const { promise, reject } = Promise.withResolvers()
    const stop = () => reject(signal.reason)
    signal.addEventListener('abort', stop, { once: true })
    got = await Promise.race([asked, promise])
    signal.removeEventListener('abort', stop)
  } else got = await asked
  if (redirect === 'error' && REDIRECTS.includes(got.fetch?.status)) {
    throw new TypeError("The server sends on to another address, and the request has `redirect: 'error'`.")
  }
  const response = answered(got, got.fetch, method)
  response.redirected = got.fetch.url !== url
  return response
}
/** What Flab says that a server said, or the error if it said nothing. */
const answered = ({ failed }, it, method) => {
  if (failed) throw Object.assign(new TypeError(failed.message), { why: failed.why })
  const { status, headers, url, text, base64 } = it
  const isEmpty = NO_BODY.includes(status) || method === 'HEAD'
  const content = isEmpty ? null : base64 !== undefined ? { base64 } : { text: text ?? '' }
  const response = new Response(content, { status, headers, [answer]: true })
  return Object.assign(response, { url, type: 'basic' })
}

hide(Headers, Body)
module.exports = { fetch, answered, Headers, Response, Body, bodyOf, typeOf, checked, sendable, answer }
