// What of requests isn't in `fetch.js`: `Request`, a `Response` that the code makes, and the bodies
// that aren't text or bytes.
const { hide } = flab
const { Body, Headers, Response, bodyOf, typeOf, checked, sendable } = require('flab:fetch')

const tagOf = (it) => Object.prototype.toString.call(it).slice(8, -1)
const isBlob = (it) => ['Blob', 'File'].includes(tagOf(it)) && typeof it.arrayBuffer === 'function'
const isForm = (it) => tagOf(it) === 'FormData' && typeof it.forEach === 'function'
const isStream = (it) => typeof it?.getReader === 'function'
const blobs = () => require('../flab/blob.js')

const collect = async (stream) => {
  const all = []
  let length = 0
  const reader = stream.getReader()
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    if (!ArrayBuffer.isView(value)) throw new TypeError('A stream of a body has to give bytes.')
    all.push(new Uint8Array(value.buffer, value.byteOffset, value.byteLength).slice())
    length += value.byteLength
  }
  const joined = new Uint8Array(length)
  let at = 0
  for (const one of all) {
    joined.set(one, at)
    at += one.length
  }
  return joined
}

const METHODS = ['DELETE', 'GET', 'HEAD', 'OPTIONS', 'POST', 'PUT']
const methodOf = (given) => {
  const method = sendable(String(given ?? 'GET'))
  return METHODS.includes(method.toUpperCase()) ? method.toUpperCase() : method
}

class Request extends Body {
  constructor(input, init) {
    super()
    if (arguments.length === 0) throw new TypeError("Failed to construct 'Request': 1 argument required.")
    init = checked(init)
    const from = input instanceof Request ? input : undefined
    let url = from?.url
    if (!from) {
      const address = new URL(String(input))
      if (address.username || address.password) {
        throw new TypeError('Request cannot be constructed from a URL that includes credentials')
      }
      url = address.href
    }
    this.url = url
    this.method = methodOf(init.method ?? from?.method)
    this.headers = new Headers(init.headers ?? from?.headers ?? {})
    this.signal = init.signal ?? from?.signal ?? new AbortController().signal
    this.redirect = init.redirect ?? from?.redirect ?? 'follow'
    this.cache = init.cache ?? from?.cache ?? 'default'
    this.credentials = init.credentials ?? from?.credentials ?? 'same-origin'
    this.mode = init.mode ?? from?.mode ?? 'cors'
    this.duplex = 'half'
    const given = init.body !== undefined && init.body !== null
    if ((given || from?._source) && ['GET', 'HEAD'].includes(this.method)) {
      throw new TypeError('Request with GET/HEAD method cannot have body.')
    }
    if (isStream(init.body) && init.duplex !== 'half') {
      throw new TypeError('RequestInit: duplex option is required when sending a body.')
    }
    const source = given ? bodyOf(init.body) : from ? from._share() : null
    this._keep(source)
    const type = given ? typeOf(init.body, source) : ''
    if (type && !this.headers.has('content-type')) this.headers.set('content-type', type)
  }
  clone() {
    const { url, method, headers, signal, redirect } = this
    const copy = new Request(url, { method, headers, signal, redirect })
    copy._keep(this._share())
    return copy
  }
}
hide(Request)

const NO_BODY = [101, 103, 204, 205, 304]
const REDIRECTS = [301, 302, 303, 307, 308]
/** `new Response`, for the code. */
const response = (made, body, init) => {
  const status = init?.status ?? 200
  if (status < 200 || status > 599) {
    throw new RangeError('init["status"] must be in the range of 200 to 599, inclusive.')
  }
  if (body !== null && body !== undefined && NO_BODY.includes(status)) {
    throw new TypeError(`Response constructor: Invalid response status code ${status}`)
  }
  made.status = status
  made.statusText = String(init?.statusText ?? '')
  made.headers = new Headers(init?.headers ?? {})
  made.url = ''
  made.redirected = false
  made.type = 'default'
  const source = bodyOf(body)
  made._keep(source)
  const type = typeOf(body, source)
  if (type && !made.headers.has('content-type')) made.headers.set('content-type', type)
}

module.exports = {
  Request,
  response,
  json: (data, init) => {
    const text = JSON.stringify(data)
    if (text === undefined) throw new TypeError('Value is not JSON serializable')
    const headers = new Headers(init?.headers ?? {})
    if (!headers.has('content-type')) headers.set('content-type', 'application/json')
    const { status, statusText } = init ?? {}
    return new Response(text, { status, statusText, headers })
  },
  redirect: (address, status = 302) => {
    if (!REDIRECTS.includes(status)) throw new RangeError(`Invalid status code ${status}`)
    return new Response(null, { status, headers: { location: new URL(address).href } })
  },
  bodyOf: (body) => {
    if (isBlob(body)) return { blob: body }
    if (isForm(body)) return { blob: require('../flab/formdata.js').formDataToBlob(body, blobs().Blob) }
    if (isStream(body)) return { stream: body }
    throw new TypeError(
      'A request can send a text, `URLSearchParams`, bytes, a `Blob`, `FormData` or a stream. For an object, use `JSON.stringify`.',
    )
  },
  bytesOf: async (source) =>
    source.blob ? new Uint8Array(await source.blob.arrayBuffer()) : collect(source.stream),
  streamOf: (bytes) => {
    const { ReadableStream } = require('stream/web')
    let done = false
    return new ReadableStream(
      {
        type: 'bytes',
        async pull(to) {
          if (done) return
          done = true
          const all = await bytes()
          if (all.length > 0) to.enqueue(all.slice())
          to.close()
        },
      },
      { highWaterMark: 0 },
    )
  },
  blobOf: (bytes, type) => new (blobs().Blob)([bytes], { type }),
  formOf: async (from) => {
    const type = from.headers.get('content-type') ?? ''
    if (!/^application\/x-www-form-urlencoded\b/i.test(type)) {
      throw new TypeError('Flab doesn’t have `formData()` for this kind of body. Use `text()`.')
    }
    const { FormData } = require('../flab/formdata.js')
    const form = new FormData()
    for (const [name, value] of new URLSearchParams(await from.text())) form.append(name, value)
    return form
  },
}
