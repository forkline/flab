// Node's `util`. The package for it on npm shows a `Map` as `{}`, so this is Flab's own.
//
// What `inspect` shows is for people, as in Node, but not the same in every case: where Node breaks
// long values into lines, and what it says about rare kinds of objects.

const tagOf = (it) => Object.prototype.toString.call(it).slice(8, -1)
const is = (tag) => (it) => tagOf(it) === tag
const boxed = (tag) => (it) => typeof it === 'object' && it !== null && tagOf(it) === tag
const TYPED = [
  'Int8Array', 'Uint8Array', 'Uint8ClampedArray', 'Int16Array', 'Uint16Array', 'Int32Array',
  'Uint32Array', 'Float16Array', 'Float32Array', 'Float64Array', 'BigInt64Array', 'BigUint64Array',
]

const types = {
  isAnyArrayBuffer: (it) => tagOf(it) === 'ArrayBuffer' || tagOf(it) === 'SharedArrayBuffer',
  isArrayBuffer: is('ArrayBuffer'),
  isArrayBufferView: (it) => ArrayBuffer.isView(it),
  isAsyncFunction: (it) => tagOf(it).startsWith('Async') && typeof it === 'function',
  isGeneratorFunction: (it) => typeof it === 'function' && tagOf(it).endsWith('GeneratorFunction'),
  isGeneratorObject: (it) => /^(Async)?Generator$/.test(tagOf(it)),
  isDataView: is('DataView'),
  isDate: is('Date'),
  isMap: is('Map'),
  isSet: is('Set'),
  isWeakMap: is('WeakMap'),
  isWeakSet: is('WeakSet'),
  isMapIterator: is('Map Iterator'),
  isSetIterator: is('Set Iterator'),
  isPromise: (it) => it instanceof Promise,
  isRegExp: is('RegExp'),
  isNativeError: (it) => it instanceof Error,
  isNumberObject: boxed('Number'),
  isStringObject: boxed('String'),
  isBooleanObject: boxed('Boolean'),
  isBigIntObject: boxed('BigInt'),
  isSymbolObject: boxed('Symbol'),
  isBoxedPrimitive: (it) =>
    typeof it === 'object' && ['Number', 'String', 'Boolean', 'BigInt', 'Symbol'].includes(tagOf(it)),
  isTypedArray: (it) => ArrayBuffer.isView(it) && tagOf(it) !== 'DataView',
}
for (const name of TYPED) types[`is${name}`] = is(name)

const custom = Symbol.for('nodejs.util.inspect.custom')
const NAME = /^[A-Za-z_$][\w$]*$/

const quote = (text) => {
  const mark = !text.includes("'") ? "'" : !text.includes('"') ? '"' : !text.includes('`') ? '`' : "'"
  const escaped = text
    .replaceAll('\\', '\\\\')
    .replaceAll(mark, `\\${mark}`)
    .replace(/[\x00-\x1f\x7f]/g, (one) => {
      const short = { '\b': '\\b', '\t': '\\t', '\n': '\\n', '\f': '\\f', '\r': '\\r' }[one]
      return short ?? `\\x${one.charCodeAt(0).toString(16).padStart(2, '0').toUpperCase()}`
    })
  return `${mark}${escaped}${mark}`
}
const number = (value) => (Object.is(value, -0) ? '-0' : String(value))
const key = (name) => (typeof name === 'symbol' ? String(name) : NAME.test(name) ? name : quote(name))

/** Classes whose content is private, with what is shown of the ones that aren't lists. */
const HIDDEN = new Map([
  ['Headers'],
  ['URLSearchParams'],
  ['FormData'],
  ['Blob', ['size', 'type']],
  ['File', ['size', 'type', 'name', 'lastModified']],
  [
    'URL',
    [
      ...['href', 'origin', 'protocol', 'username', 'password', 'host'],
      ...['hostname', 'port', 'pathname', 'search', 'searchParams', 'hash'],
    ],
  ],
])

const inspect = (value, options = {}) => {
  const { depth = 2 } = typeof options === 'object' ? options : {}
  const seen = []
  const circular = new Map()
  const show = (it, level) => {
    switch (typeof it) {
      case 'string':
        return quote(it)
      case 'number':
        return number(it)
      case 'bigint':
        return `${it}n`
      case 'undefined':
      case 'boolean':
      case 'symbol':
        return String(it)
    }
    if (it === null) return 'null'
    if (typeof it[custom] === 'function' && it[custom] !== inspect) {
      const said = it[custom](depth - level, { ...options, depth: depth - level }, inspect)
      if (said !== it) return typeof said === 'string' ? said : show(said, level)
    }
    if (seen.includes(it)) {
      if (!circular.has(it)) circular.set(it, circular.size + 1)
      return `[Circular *${circular.get(it)}]`
    }
    seen.push(it)
    const shown = object(it, level)
    seen.pop()
    return circular.has(it) ? `<ref *${circular.get(it)}> ${shown}` : shown
  }
  const object = (it, level) => {
    const tag = tagOf(it)
    const kind = Object.getPrototypeOf(it)
    const made = kind === null ? null : kind.constructor?.name
    const entries = []
    let names = Reflect.ownKeys(it).filter((name) => Object.prototype.propertyIsEnumerable.call(it, name))
    let start = ''
    let braces = ['{', '}']
    if (typeof it === 'function') {
      const isClass = Function.prototype.toString.call(it).startsWith('class')
      const named = it.name || '(anonymous)'
      const parent = Object.getPrototypeOf(it)?.name
      const kindOf = tag === 'Function' ? 'Function' : tag
      start = isClass
        ? `[class ${named}${parent ? ` extends ${parent}` : ''}]`
        : `[${kindOf}${it.name ? `: ${it.name}` : ' (anonymous)'}]`
      if (names.length === 0) return start
    } else if (Array.isArray(it) || (ArrayBuffer.isView(it) && tag !== 'DataView')) {
      braces = ['[', ']']
      if (!Array.isArray(it)) start = `${made}(${it.length})`
      else if (made !== 'Array') start = `${made}(${it.length})`
      if (level > depth) return `[${made ?? 'Array'}]`
      const most = Math.min(it.length, 100)
      let holes = 0
      const flush = () => {
        if (holes) entries.push(`<${holes} empty item${holes > 1 ? 's' : ''}>`)
        holes = 0
      }
      for (let at = 0; at < most; at++) {
        if (!(at in it)) holes++
        else {
          flush()
          entries.push(show(it[at], level + 1))
        }
      }
      flush()
      if (it.length > most) entries.push(`... ${it.length - most} more item${it.length - most > 1 ? 's' : ''}`)
      names = names.filter((name) => typeof name === 'symbol' || !/^(0|[1-9]\d*)$/.test(name))
    } else if (tag === 'Map' || tag === 'Set') {
      start = `${made ?? tag}(${it.size})`
      if (level > depth) return `[${tag}]`
      for (const one of it) {
        entries.push(tag === 'Set' ? show(one, level + 1) : `${show(one[0], level + 1)} => ${show(one[1], level + 1)}`)
      }
    } else if (tag === 'Date') {
      start = Number.isNaN(it.getTime()) ? 'Invalid Date' : it.toISOString()
      if (names.length === 0) return start
    } else if (tag === 'RegExp') {
      start = String(it)
      if (names.length === 0) return start
    } else if (it instanceof Error) {
      const stack = it.stack ? `\n${it.stack.trimEnd()}` : ''
      start = `${it}${stack}`
      // These two are not enumerable, and say the most.
      for (const name of ['cause', 'errors']) {
        if (Object.hasOwn(it, name) && !names.includes(name)) names.push(name)
      }
      names = names.filter((name) => name !== 'stack' && name !== 'message')
      if (names.length === 0) return it.stack ? start : `[${start}]`
    } else if (HIDDEN.has(made) && it instanceof globalThis[made]) {
      // What they hold isn't in properties, so it's asked for.
      start = made
      if (made === 'Headers' || made === 'URLSearchParams' || made === 'FormData') {
        if (level > depth) return `[${made}]`
        for (const [name, held] of it) {
          entries.push(
            made === 'Headers'
              ? `${key(name)}: ${show(held, level + 1)}`
              : `${quote(name)} => ${show(held, level + 1)}`,
          )
        }
      } else {
        for (const name of HIDDEN.get(made)) entries.push(`${name}: ${show(it[name], level + 1)}`)
      }
      names = []
    } else if (tag === 'Promise') {
      // Only the engine knows what came of it.
      return 'Promise { <state unknown> }'
    } else if (tag === 'WeakMap' || tag === 'WeakSet') {
      return `${tag} { <items unknown> }`
    } else if (tag === 'ArrayBuffer') {
      const bytes = [...new Uint8Array(it, 0, Math.min(it.byteLength, 50))]
      const more = it.byteLength > 50 ? ` ... ${it.byteLength - 50} more bytes` : ''
      entries.push(`[Uint8Contents]: <${bytes.map((byte) => byte.toString(16).padStart(2, '0')).join(' ')}${more}>`)
      entries.push(`byteLength: ${it.byteLength}`)
      start = 'ArrayBuffer'
    } else if (types.isBoxedPrimitive(it)) {
      start = `[${tag}: ${show(it.valueOf(), level + 1)}]`
      if (tag === 'String') names = names.filter((name) => !/^\d+$/.test(name))
      if (names.length === 0) return start
    } else {
      if (made === null) start = '[Object: null prototype]'
      else if (made !== 'Object') start = made || ''
      if (tag !== 'Object' && tag !== made) start = `${start || 'Object'} [${tag}]`
      if (level > depth) return `[${made ?? 'Object'}]`
    }
    for (const name of names) {
      const property = Object.getOwnPropertyDescriptor(it, name)
      const shown = property.get
        ? property.set
          ? '[Getter/Setter]'
          : '[Getter]'
        : property.set
          ? '[Setter]'
          : show(property.value, level + 1)
      entries.push(`${key(name)}: ${shown}`)
    }
    const lead = start ? `${start} ` : ''
    if (entries.length === 0) return `${lead}${braces.join('')}`
    const line = `${lead}${braces[0]} ${entries.join(', ')} ${braces[1]}`
    if (line.length <= 72 && !line.includes('\n')) return line
    const lines = entries.map((entry) => `  ${entry.replaceAll('\n', '\n  ')}`)
    return `${lead}${braces[0]}\n${lines.join(',\n')}\n${braces[1]}`
  }
  return show(value, 0)
}
inspect.custom = custom

const formatWithOptions = (options, ...given) => {
  const [first] = given
  let at = 0
  let text = ''
  if (typeof first === 'string') {
    at = 1
    text = first.replace(/%([sdifjoOc%])/g, (all, kind) => {
      if (kind === '%') return given.length > 1 ? '%' : all
      if (at >= given.length) return all
      const value = given[at++]
      switch (kind) {
        case 's': {
          if (typeof value === 'string') return value
          if (typeof value === 'bigint') return `${value}n`
          if (typeof value === 'number') return number(value)
          if (typeof value === 'object' && value !== null) {
            const own = value.toString
            const plain = own === Object.prototype.toString || own === Array.prototype.toString
            if (value instanceof Error || tagOf(value) === 'Date' || plain || !own) return inspect(value, { ...options, depth: 0 })
          }
          return String(value)
        }
        case 'd':
        case 'i': {
          if (typeof value === 'bigint') return `${value}n`
          if (typeof value === 'symbol') return 'NaN'
          return number(kind === 'd' ? Number(value) : Number.parseInt(value))
        }
        case 'f':
          return typeof value === 'symbol' ? 'NaN' : number(Number.parseFloat(value))
        case 'j':
          try {
            return JSON.stringify(value)
          } catch (error) {
            if (/circular/i.test(error.message)) return '[Circular]'
            throw error
          }
        case 'c':
          return ''
        default:
          return inspect(value, { ...options, depth: 4 })
      }
    })
    if (given.length === 1) text = first
  }
  for (; at < given.length; at++) {
    const value = given[at]
    const shown = typeof value === 'string' ? value : inspect(value, options)
    text += at > 0 ? ` ${shown}` : shown
  }
  return text
}
const format = (...given) => formatWithOptions({}, ...given)

const customPromise = Symbol.for('nodejs.util.promisify.custom')
const wantsFunction = (it) => {
  if (typeof it !== 'function') {
    throw Object.assign(new TypeError('The "original" argument must be of type function'), {
      code: 'ERR_INVALID_ARG_TYPE',
    })
  }
}
const promisify = (original) => {
  wantsFunction(original)
  if (original[customPromise]) {
    wantsFunction(original[customPromise])
    return original[customPromise]
  }
  function promised(...given) {
    return new Promise((resolve, reject) => {
      original.call(this, ...given, (error, value) => (error ? reject(error) : resolve(value)))
    })
  }
  Object.setPrototypeOf(promised, Object.getPrototypeOf(original))
  Object.defineProperty(promised, customPromise, { value: promised })
  return Object.defineProperties(promised, Object.getOwnPropertyDescriptors(original))
}
promisify.custom = customPromise

const callbackify = (original) => {
  wantsFunction(original)
  return function (...given) {
    const then = given.pop()
    wantsFunction(then)
    original.apply(this, given).then(
      (value) => queueMicrotask(() => then.call(this, null, value)),
      (reason) => {
        let error = reason
        if (!reason) {
          error = Object.assign(new Error('Promise was rejected with a falsy value'), { reason })
          error.code = 'ERR_FALSY_VALUE_REJECTION'
        }
        queueMicrotask(() => then.call(this, error))
      },
    )
  }
}

const inherits = (ctor, parent) => {
  if (typeof ctor !== 'function' || typeof parent?.prototype !== 'object') {
    throw Object.assign(new TypeError('The "superCtor.prototype" property must be of type object'), {
      code: 'ERR_INVALID_ARG_TYPE',
    })
  }
  Object.defineProperty(ctor, 'super_', { value: parent, writable: true, configurable: true })
  Object.setPrototypeOf(ctor.prototype, parent.prototype)
}

const deprecate = (original, message) => {
  wantsFunction(original)
  let said = false
  return function (...given) {
    if (!said) console.warn(`DeprecationWarning: ${message}`)
    said = true
    return new.target ? Reflect.construct(original, given, new.target) : original.apply(this, given)
  }
}

module.exports = {
  types,
  inspect,
  format,
  formatWithOptions,
  promisify,
  callbackify,
  inherits,
  deprecate,
  debuglog: () => Object.assign(() => {}, { enabled: false }),
  debug: () => Object.assign(() => {}, { enabled: false }),
  isArray: Array.isArray,
  isDeepStrictEqual: (a, b) => require('../assert/build/internal/util/comparisons.js').isDeepStrictEqual(a, b),
  toUSVString: (text) => String(text).toWellFormed(),
  stripVTControlCharacters: (text) =>
    String(text).replace(/\x1b(\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(\x07|\x1b\\))/g, ''),
  TextEncoder,
  TextDecoder,
}
