// Node's `querystring`. The packages for it on npm are old, and answer differently.
const { Buffer } = require('buffer')

const escape = (text) => encodeURIComponent(text)
const unescapeBuffer = (text, spaces = false) => {
  const bytes = Buffer.from(spaces ? text.replaceAll('+', ' ') : text)
  const out = Buffer.alloc(bytes.length)
  let at = 0
  for (let from = 0; from < bytes.length; from++) {
    const digits = bytes[from] === 37 ? bytes.toString('latin1', from + 1, from + 3) : ''
    if (/^[0-9a-f]{2}$/i.test(digits)) {
      out[at++] = Number.parseInt(digits, 16)
      from += 2
    } else out[at++] = bytes[from]
  }
  return out.subarray(0, at)
}
const unescape = (text, spaces) => {
  try {
    return decodeURIComponent(text)
  } catch {
    return unescapeBuffer(text, spaces).toString()
  }
}

const plain = (value) => {
  if (typeof value === 'string') return value
  if (typeof value === 'number') return Number.isFinite(value) ? String(value) : ''
  if (typeof value === 'bigint' || typeof value === 'boolean') return String(value)
  return ''
}
const stringify = (object, separator, equals, options) => {
  separator ||= '&'
  equals ||= '='
  const encode = options?.encodeURIComponent ?? module.exports.escape
  if (object === null || typeof object !== 'object') return ''
  const pairs = []
  for (const [name, value] of Object.entries(object)) {
    const key = encode(plain(name)) + equals
    for (const one of Array.isArray(value) ? value : [value]) pairs.push(key + encode(plain(one)))
  }
  return pairs.join(separator)
}

const parse = (text, separator, equals, options) => {
  const into = { __proto__: null }
  if (typeof text !== 'string' || text.length === 0) return into
  separator = String(separator || '&')
  equals = String(equals || '=')
  const most = typeof options?.maxKeys === 'number' ? options.maxKeys : 1000
  const own = options?.decodeURIComponent
  const given = own ?? module.exports.unescape
  const decode = (part) => {
    const spaced = part.replaceAll('+', ' ')
    if (!own && !spaced.includes('%')) return spaced
    try {
      return given(spaced)
    } catch {
      return unescape(spaced)
    }
  }
  let count = 0
  for (const pair of text.split(separator)) {
    if (most > 0 && count >= most) break
    count++
    if (!pair) continue
    const at = pair.indexOf(equals)
    const name = decode(at < 0 ? pair : pair.slice(0, at))
    const value = at < 0 ? '' : decode(pair.slice(at + equals.length))
    if (!(name in into)) into[name] = value
    else if (Array.isArray(into[name])) into[name].push(value)
    else into[name] = [into[name], value]
  }
  return into
}

module.exports = {
  escape,
  unescape,
  unescapeBuffer,
  stringify,
  encode: stringify,
  parse,
  decode: parse,
}
