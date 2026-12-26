// Node's `crypto` and the `crypto` of the web. The hashes and keys are calculated by Flab, in Rust.
const { Buffer } = require('buffer')
const { own, hide } = flab
const native = own.crypto
const web = globalThis.crypto

const nodeError = (message, code, Kind = TypeError) => Object.assign(new Kind(message), { code })
const no = (what) => {
  throw new TypeError(`Flab doesn’t have ${what}.`)
}

const bytesOf = (input, encoding) => {
  if (typeof input === 'string') return Buffer.from(input, encoding || 'utf8')
  if (ArrayBuffer.isView(input)) return Buffer.from(input.buffer, input.byteOffset, input.byteLength)
  if (input instanceof ArrayBuffer) return Buffer.from(input)
  throw nodeError(
    'The "data" argument must be of type string or an instance of Buffer, TypedArray, or DataView',
    'ERR_INVALID_ARG_TYPE',
  )
}
const pack = (bytes) => bytes.toString('base64')
const unpack = (packed) => Buffer.from(packed, 'base64')
const out = (packed, encoding) => {
  const bytes = unpack(packed)
  return encoding && encoding !== 'buffer' ? bytes.toString(encoding) : bytes
}
const hashName = (name, Kind = TypeError) => {
  const plain = String(name).toLowerCase().replace(/^rsa-/, '').replace(/^sha-/, 'sha')
  if (['md5', 'sha1', 'sha256', 'sha384', 'sha512'].includes(plain)) return plain
  if (Kind === Error) throw new Error(`Flab doesn’t have the digest method \`${name}\`.`)
  throw nodeError(`Flab doesn’t have the digest method \`${name}\`.`, 'ERR_CRYPTO_INVALID_DIGEST')
}

// --- Hashes ---

class Collected {
  #parts = []
  #done = false
  #run
  constructor(run) {
    this.#run = run
  }
  update(data, encoding) {
    if (this.#done) throw nodeError('Digest already called', 'ERR_CRYPTO_HASH_FINALIZED', Error)
    this.#parts.push(Buffer.from(bytesOf(data, encoding)))
    return this
  }
  copy() {
    if (this.#done) throw nodeError('Digest already called', 'ERR_CRYPTO_HASH_FINALIZED', Error)
    const copy = new Collected(this.#run)
    copy.#parts = [...this.#parts]
    return copy
  }
  digest(encoding) {
    if (this.#done) throw nodeError('Digest already called', 'ERR_CRYPTO_HASH_FINALIZED', Error)
    this.#done = true
    return out(this.#run(pack(Buffer.concat(this.#parts))), encoding)
  }
}
const createHash = (name) => {
  const hash = hashName(name, Error)
  return new Collected((data) => native.digest(hash, data))
}
const createHmac = (name, key, options) => {
  const hash = hashName(name)
  if (hash === 'md5') no('HMAC with MD5')
  const secret = key instanceof KeyObject ? key.material.secret : bytesOf(key, options?.encoding)
  if (!secret) throw nodeError('A HMAC needs a secret key', 'ERR_CRYPTO_INVALID_KEY_OBJECT_TYPE')
  const packed = pack(secret)
  return new Collected((data) => native.hmac(hash, packed, data))
}
const oneHash = (name, data, encoding = 'hex') => createHash(name).update(data).digest(encoding)

const pbkdf2Sync = (password, salt, iterations, length, name) => {
  const hash = hashName(name)
  if (!(iterations >= 1)) {
    throw nodeError('The value of "iterations" is out of range.', 'ERR_OUT_OF_RANGE', RangeError)
  }
  return out(native.pbkdf2(hash, pack(bytesOf(password)), pack(bytesOf(salt)), iterations, length))
}
const pbkdf2 = (password, salt, iterations, length, name, then) => {
  if (typeof then !== 'function') {
    throw nodeError('The "callback" argument must be of type function', 'ERR_INVALID_ARG_TYPE')
  }
  const key = pbkdf2Sync(password, salt, iterations, length, name)
  queueMicrotask(() => then(null, key))
}

// --- Random numbers ---

const fill = (bytes) => {
  // So many at once, as in the web.
  for (let at = 0; at < bytes.length; at += 65_536) web.getRandomValues(bytes.subarray(at, at + 65_536))
  return bytes
}
const sizeOf = (size) => {
  if (typeof size !== 'number' || !Number.isInteger(size) || size < 0 || size > 2 ** 31 - 1) {
    throw nodeError('The value of "size" is out of range.', 'ERR_OUT_OF_RANGE', RangeError)
  }
  return size
}
const randomBytes = (size, then) => {
  const bytes = fill(Buffer.alloc(sizeOf(size)))
  if (!then) return bytes
  queueMicrotask(() => then(null, bytes))
}
const randomFillSync = (into, offset = 0, size) => {
  const each = into.BYTES_PER_ELEMENT ?? 1
  const bytes = into instanceof ArrayBuffer ? new Uint8Array(into) : new Uint8Array(into.buffer, into.byteOffset, into.byteLength)
  const from = offset * each
  const length = size === undefined ? bytes.length - from : size * each
  if (from < 0 || length < 0 || from + length > bytes.length) {
    throw nodeError('The value of "size + offset" is out of range.', 'ERR_OUT_OF_RANGE', RangeError)
  }
  fill(bytes.subarray(from, from + length))
  return into
}
const randomFill = (into, ...given) => {
  const then = given.pop()
  randomFillSync(into, ...given)
  queueMicrotask(() => then(null, into))
}
const randomInt = (low, high, then) => {
  if (typeof high === 'function' || high === undefined) {
    ;[low, high, then] = [0, low, high]
  }
  const range = high - low
  if (!Number.isSafeInteger(low) || !Number.isSafeInteger(high)) {
    throw nodeError('The "max" argument must be a safe integer.', 'ERR_INVALID_ARG_TYPE')
  }
  if (range <= 0 || range > 2 ** 48 - 1) {
    throw nodeError('The value of "max" is out of range.', 'ERR_OUT_OF_RANGE', RangeError)
  }
  // Without favouring some numbers: what is over the last whole round is drawn again.
  const most = 2 ** 48 - (2 ** 48 % range)
  let drawn
  do {
    drawn = fill(Buffer.alloc(6)).readUIntBE(0, 6)
  } while (drawn >= most)
  const value = low + (drawn % range)
  if (!then) return value
  queueMicrotask(() => then(null, value))
}

const timingSafeEqual = (a, b) => {
  const [first, second] = [a, b].map((it) => {
    if (typeof it === 'string') {
      throw nodeError('The "buf1" argument must be an instance of ArrayBuffer, Buffer, TypedArray, or DataView.', 'ERR_INVALID_ARG_TYPE')
    }
    return bytesOf(it)
  })
  if (first.length !== second.length) {
    throw nodeError('Input buffers must have the same byte length', 'ERR_CRYPTO_TIMING_SAFE_EQUAL_LENGTH', RangeError)
  }
  // Every byte is looked at, wherever the first difference is.
  let difference = 0
  for (let at = 0; at < first.length; at++) difference |= first[at] ^ second[at]
  return difference === 0
}

// --- Keys and how they are written ---

// Just enough of DER, the form of the keys. What is in them is checked by Rust.
const der = (tag, ...parts) => {
  const body = Buffer.concat(parts)
  const length = []
  if (body.length < 128) length.push(body.length)
  else {
    for (let left = body.length; left > 0; left = Math.floor(left / 256)) length.unshift(left % 256)
    length.unshift(128 + length.length)
  }
  return Buffer.concat([Buffer.from([tag, ...length]), body])
}
const integer = (bytes) => {
  let at = 0
  while (at < bytes.length - 1 && bytes[at] === 0) at++
  const rest = bytes.subarray(at)
  return der(2, rest[0] & 128 ? Buffer.from([0]) : Buffer.alloc(0), rest)
}
const parts = (bytes) => {
  const found = []
  let at = 0
  while (at < bytes.length) {
    const tag = bytes[at++]
    let length = bytes[at++]
    if (length & 128) {
      let size = length & 127
      length = 0
      while (size--) length = length * 256 + bytes[at++]
    }
    if (length === undefined || at + length > bytes.length) no('a way to read this key')
    found.push({ tag, body: bytes.subarray(at, at + length), all: bytes.subarray(at, at + length) })
    at += length
  }
  return found
}
const OID = {
  rsa: Buffer.from('2a864886f70d010101', 'hex'),
  ec: Buffer.from('2a8648ce3d0201', 'hex'),
  p256: Buffer.from('2a8648ce3d030107', 'hex'),
  p384: Buffer.from('2b81040022', 'hex'),
  ed25519: Buffer.from('2b6570', 'hex'),
}
const algorithmOf = (identifier) => {
  const [kind, curve] = parts(identifier)
  if (kind?.body.equals(OID.rsa)) return 'rsa'
  if (kind?.body.equals(OID.ed25519)) return 'ed25519'
  if (kind?.body.equals(OID.ec)) {
    if (curve?.body.equals(OID.p256)) return 'p256'
    if (curve?.body.equals(OID.p384)) return 'p384'
  }
  return no('this kind of key. It has RSA, EC with P-256 and P-384, and Ed25519')
}
const identifierOf = (kind) => {
  if (kind === 'rsa') return der(0x30, der(6, OID.rsa), der(5))
  if (kind === 'ed25519') return der(0x30, der(6, OID.ed25519))
  return der(0x30, der(6, OID.ec), der(6, OID[kind]))
}
const spkiOf = (kind, key) => der(0x30, identifierOf(kind), der(3, Buffer.from([0]), key))

/** A private key as `{ kind, private }`, a public one as `{ kind, public }`. */
const readPrivate = (bytes, label) => {
  if (label === 'ENCRYPTED PRIVATE KEY') no('encrypted keys')
  if (label === 'EC PRIVATE KEY') no('keys of the form `EC PRIVATE KEY`. Write it as PKCS#8, `PRIVATE KEY`')
  const sequence = parts(bytes)[0]
  const [, second, third] = parts(sequence.body)
  // PKCS#1 has numbers only, and PKCS#8 names its algorithm.
  if (label === 'RSA PRIVATE KEY' || second?.tag === 2) return { kind: 'rsa', private: bytes }
  if (!third) no('a way to read this key')
  return { kind: algorithmOf(second.body), private: bytes }
}
const readPublic = (bytes, label) => {
  const sequence = parts(bytes)[0]
  const [first, second] = parts(sequence.body)
  if (label === 'RSA PUBLIC KEY' || first?.tag === 2) return { kind: 'rsa', public: bytes }
  return { kind: algorithmOf(first.body), public: second.body.subarray(1) }
}
const fromPem = (text) => {
  const found = /-----BEGIN ([A-Z ]+)-----([^-]*)-----END \1-----/.exec(text)
  if (!found) return undefined
  if (/Proc-Type/.test(found[2])) no('encrypted keys')
  return { label: found[1], bytes: Buffer.from(found[2].replace(/\s/g, ''), 'base64') }
}

const b64url = (text) => Buffer.from(text, 'base64url')
const fromJwk = (jwk, wantsPrivate) => {
  if (jwk?.kty === 'oct') return { kind: 'secret', secret: b64url(jwk.k) }
  const isPrivate = wantsPrivate && typeof jwk?.d === 'string'
  if (wantsPrivate && !isPrivate) throw nodeError('This JWK has no private key', 'ERR_CRYPTO_INVALID_JWK')
  if (jwk?.kty === 'RSA') {
    const number = (name) => {
      if (typeof jwk[name] !== 'string') throw nodeError(`This JWK has no "${name}"`, 'ERR_CRYPTO_INVALID_JWK')
      return integer(b64url(jwk[name]))
    }
    if (!isPrivate) return { kind: 'rsa', public: der(0x30, number('n'), number('e')) }
    const all = ['n', 'e', 'd', 'p', 'q', 'dp', 'dq', 'qi'].map(number)
    return { kind: 'rsa', private: der(0x30, integer(Buffer.from([0])), ...all) }
  }
  const curve = { 'P-256': 'p256', 'P-384': 'p384' }[jwk?.crv]
  if (jwk?.kty === 'EC' && curve) {
    const point = Buffer.concat([Buffer.from([4]), b64url(jwk.x), b64url(jwk.y)])
    if (!isPrivate) return { kind: curve, public: point }
    return { kind: curve, private: b64url(jwk.d), point }
  }
  if (jwk?.kty === 'OKP' && jwk.crv === 'Ed25519') {
    return isPrivate ? { kind: 'ed25519', private: b64url(jwk.d) } : { kind: 'ed25519', public: b64url(jwk.x) }
  }
  return no('this kind of JWK')
}

/**
 * A private key in the form of PKCS#8, as Node writes it: a JWK gives the numbers of PKCS#1 for RSA
 * and the bare secret otherwise, and `ring` makes a longer form of an Ed25519 key.
 */
const pkcs8Of = ({ kind, private: secret, point }) => {
  const wrap = (content) => der(0x30, integer(Buffer.from([0])), identifierOf(kind), der(4, content))
  if (kind === 'ed25519') {
    if (secret.length === 32) return wrap(der(4, secret))
    return wrap(parts(parts(secret)[0].body)[2].body)
  }
  if (point) {
    const open = der(0xa1, der(3, Buffer.from([0]), point))
    return wrap(der(0x30, integer(Buffer.from([1])), der(4, secret), open))
  }
  return kind === 'rsa' && isPkcs1(secret) ? wrap(secret) : secret
}
/** PKCS#1 has a number where PKCS#8 names its algorithm. */
const isPkcs1 = (bytes) => parts(parts(bytes)[0].body)[1]?.tag === 2
const publicOf = (material) => {
  if (material.public) return material.public
  if (material.secret) no('a public key of a secret one')
  const point = material.point ? pack(material.point) : ''
  return unpack(native.publicKey(material.kind, pack(material.private), point))
}
const jwkOf = (material) => {
  const text = (bytes) => bytes.toString('base64url')
  if (material.secret) return { kty: 'oct', k: text(material.secret) }
  if (material.private) no('a way to write a private key as a JWK')
  const bytes = material.public
  if (material.kind === 'rsa') {
    const [n, e] = parts(parts(bytes)[0].body).map((it) => text(it.body[0] === 0 ? it.body.subarray(1) : it.body))
    return { kty: 'RSA', n, e }
  }
  if (material.kind === 'ed25519') return { crv: 'Ed25519', x: text(bytes), kty: 'OKP' }
  const half = (bytes.length - 1) / 2
  const crv = material.kind === 'p256' ? 'P-256' : 'P-384'
  return { kty: 'EC', x: text(bytes.subarray(1, 1 + half)), y: text(bytes.subarray(1 + half)), crv }
}

// --- Node's keys and signatures ---

const asymmetric = { rsa: 'rsa', p256: 'ec', p384: 'ec', ed25519: 'ed25519' }
class KeyObject {
  constructor(type, material) {
    this.type = type
    Object.defineProperty(this, 'material', { value: material })
    if (type !== 'secret') this.asymmetricKeyType = asymmetric[material.kind]
    else this.symmetricKeySize = material.secret.length
  }
  export(options) {
    const format = options?.format ?? (this.type === 'secret' ? 'buffer' : 'pem')
    if (format === 'jwk') return jwkOf(this.material)
    if (this.type === 'secret') return Buffer.from(this.material.secret)
    let bytes
    let label
    if (this.type === 'public') {
      const pkcs1 = options?.type === 'pkcs1'
      if (pkcs1 && this.material.kind !== 'rsa') no('this way to write a key')
      bytes = pkcs1 ? this.material.public : spkiOf(this.material.kind, this.material.public)
      label = pkcs1 ? 'RSA PUBLIC KEY' : 'PUBLIC KEY'
    } else {
      const wanted = options?.type ?? 'pkcs8'
      const { kind, private: secret, point } = this.material
      const pkcs1 = wanted === 'pkcs1' && kind === 'rsa' && !point && isPkcs1(secret)
      if (options?.cipher || (wanted !== 'pkcs8' && !pkcs1)) no('this way to write a private key')
      bytes = pkcs1 ? secret : pkcs8Of(this.material)
      label = pkcs1 ? 'RSA PRIVATE KEY' : 'PRIVATE KEY'
    }
    if (format === 'der') return Buffer.from(bytes)
    const lines = bytes.toString('base64').match(/.{1,64}/g).join('\n')
    return `-----BEGIN ${label}-----\n${lines}\n-----END ${label}-----\n`
  }
}
hide(KeyObject)

const createSecretKey = (key, encoding) =>
  new KeyObject('secret', { kind: 'secret', secret: Buffer.from(bytesOf(key, encoding)) })

/** Reads what Node takes as a key: PEM, DER, JWK, a `KeyObject`, or an object with one of them. */
const material = (input, wantsPrivate) => {
  if (input instanceof KeyObject) {
    if (wantsPrivate && input.type !== 'private') {
      throw nodeError(`Invalid key object type ${input.type}, expected private.`, 'ERR_CRYPTO_INVALID_KEY_OBJECT_TYPE')
    }
    return input.material
  }
  let key = input
  let format = 'pem'
  let type
  if (input && typeof input === 'object' && !ArrayBuffer.isView(input) && !(input instanceof ArrayBuffer)) {
    ;({ key, format = 'pem', type } = input)
    if (input.passphrase !== undefined) no('encrypted keys')
    if (key instanceof KeyObject) return material(key, wantsPrivate)
  }
  if (format === 'jwk') return fromJwk(key, wantsPrivate)
  if (format === 'der') {
    const label = type === 'pkcs1' ? `RSA ${wantsPrivate ? 'PRIVATE' : 'PUBLIC'} KEY` : ''
    return (wantsPrivate ? readPrivate : readPublic)(bytesOf(key), label)
  }
  const pem = fromPem(bytesOf(key).toString())
  if (!pem) throw nodeError('error:1E08010C:DECODER routines::unsupported', 'ERR_OSSL_UNSUPPORTED', Error)
  const isPrivate = pem.label.endsWith('PRIVATE KEY')
  if (wantsPrivate && !isPrivate) {
    throw nodeError('error:1E08010C:DECODER routines::unsupported', 'ERR_OSSL_UNSUPPORTED', Error)
  }
  const read = isPrivate ? readPrivate(pem.bytes, pem.label) : readPublic(pem.bytes, pem.label)
  if (wantsPrivate || !isPrivate) return read
  return { kind: read.kind, public: publicOf(read) }
}
const createPrivateKey = (input) => new KeyObject('private', material(input, true))
const createPublicKey = (input) => {
  if (input instanceof KeyObject && input.type === 'public') {
    throw nodeError('Invalid key object type public, expected private.', 'ERR_CRYPTO_INVALID_KEY_OBJECT_TYPE')
  }
  const read = material(input, false)
  return new KeyObject('public', { kind: read.kind, public: publicOf(read) })
}

const signScheme = (kind, hash, input) => {
  const { padding, saltLength, dsaEncoding } = input && typeof input === 'object' ? input : {}
  if (kind === 'ed25519') {
    if (hash) no('a digest with Ed25519. Pass `null`')
    return 'ed25519'
  }
  if (!hash) no('signing without a digest, other than with Ed25519')
  if (kind === 'rsa') {
    if (padding === constants.RSA_PKCS1_PSS_PADDING) {
      const length = { sha256: 32, sha384: 48, sha512: 64 }[hash]
      if (saltLength !== undefined && saltLength !== length && saltLength !== constants.RSA_PSS_SALTLEN_DIGEST) {
        no('RSA-PSS with a salt of another length than the digest')
      }
      if (saltLength === undefined) no('RSA-PSS with the longest salt. Pass `saltLength: crypto.constants.RSA_PSS_SALTLEN_DIGEST`')
      return `rsa-pss-${hash}`
    }
    if (padding !== undefined && padding !== constants.RSA_PKCS1_PADDING) no('this padding')
    return `rsa-pkcs1-${hash}`
  }
  return `ecdsa-${kind}-${hash}-${dsaEncoding === 'ieee-p1363' ? 'fixed' : 'der'}`
}
const sign = (name, data, key, then) => {
  const hash = name ? hashName(name) : null
  const read = material(key, true)
  const scheme = signScheme(read.kind, hash, key)
  const point = read.point ? pack(read.point) : ''
  const signed = unpack(native.sign(scheme, pack(read.private), point, pack(bytesOf(data))))
  if (!then) return signed
  queueMicrotask(() => then(null, signed))
}
const verify = (name, data, key, signature, then) => {
  const hash = name ? hashName(name) : null
  const read = material(key, false)
  const scheme = signScheme(read.kind, hash, key)
  const right = native.verify(scheme, pack(publicOf(read)), pack(bytesOf(signature)), pack(bytesOf(data)))
  if (!then) return right
  queueMicrotask(() => then(null, right))
}

class Signing {
  #parts = []
  #hash
  constructor(name) {
    this.#hash = hashName(name)
  }
  update(data, encoding) {
    this.#parts.push(Buffer.from(bytesOf(data, encoding)))
    return this
  }
  write(data, encoding) {
    this.update(data, encoding)
    return true
  }
  end() {}
  get all() {
    return [this.#hash, Buffer.concat(this.#parts)]
  }
}
class Sign extends Signing {
  sign(key, encoding) {
    const [hash, data] = this.all
    const signed = sign(hash, data, key)
    return encoding ? signed.toString(encoding) : signed
  }
}
class Verify extends Signing {
  verify(key, signature, encoding) {
    const [hash, data] = this.all
    return verify(hash, data, key, typeof signature === 'string' ? Buffer.from(signature, encoding) : signature)
  }
}

const constants = {
  RSA_PKCS1_PADDING: 1,
  RSA_PKCS1_PSS_PADDING: 6,
  RSA_PSS_SALTLEN_DIGEST: -1,
  RSA_PSS_SALTLEN_MAX_SIGN: -2,
  RSA_PSS_SALTLEN_AUTO: -2,
}

// --- The `crypto` of the web ---

const problem = (name, message) => new DOMException(message, name)
const HASHES = { 'SHA-1': 'sha1', 'SHA-256': 'sha256', 'SHA-384': 'sha384', 'SHA-512': 'sha512' }
const webHash = (algorithm) => {
  const name = String(algorithm?.name ?? algorithm).toUpperCase()
  if (Object.hasOwn(HASHES, name)) return name
  throw problem('NotSupportedError', `Flab doesn’t have the hash \`${name}\`.`)
}
const NAMES = ['HMAC', 'RSASSA-PKCS1-v1_5', 'RSA-PSS', 'ECDSA', 'Ed25519', 'PBKDF2', 'AES-GCM']
const algorithmName = (algorithm) => {
  const given = String(algorithm?.name ?? algorithm)
  const name = NAMES.find((it) => it.toLowerCase() === given.toLowerCase())
  if (name) return name
  throw problem('NotSupportedError', `Flab doesn’t have \`${given}\` in \`crypto.subtle\`.`)
}
const USAGES = {
  secret: { HMAC: ['sign', 'verify'], PBKDF2: ['deriveKey', 'deriveBits'], 'AES-GCM': ['encrypt', 'decrypt', 'wrapKey', 'unwrapKey'] },
  private: ['sign'],
  public: ['verify'],
}
/** What a JWK says about itself has to fit what it's imported for, as in Node. */
const checkJwk = (jwk, name, algorithm, extractable, usages) => {
  const no = (what) => {
    throw problem('DataError', `Invalid JWK: ${what}`)
  }
  if (typeof jwk !== 'object' || jwk === null) throw new TypeError('A JWK has to be an object.')
  if (name === 'PBKDF2') throw problem('SyntaxError', 'A key for PBKDF2 is imported as `raw`.')
  const wanted = ['HMAC', 'AES-GCM'].includes(name) ? 'oct' : { ECDSA: 'EC', Ed25519: 'OKP' }[name] ?? 'RSA'
  if (jwk.kty !== wanted) no(`"kty" isn’t ${wanted}`)
  if (name === 'Ed25519' && jwk.crv !== 'Ed25519') no('"crv" isn’t Ed25519')
  const { key_ops: operations, use, ext, alg } = jwk
  if (operations !== undefined) {
    if (!Array.isArray(operations)) throw new TypeError('"key_ops" of a JWK has to be a list.')
    if (new Set(operations).size !== operations.length) no('"key_ops" has one twice')
    if (![...usages].every((it) => operations.includes(it))) no('"key_ops" doesn’t allow this')
  }
  const meant = name === 'AES-GCM' ? 'enc' : 'sig'
  if (use !== undefined && [...usages].length > 0 && use !== meant) no('"use" doesn’t allow this')
  if (ext === false && extractable) no('"ext" says that it can’t be taken out')
  if (alg === undefined) return
  const bits = () => {
    const hash = webHash(algorithm.hash).slice(4)
    return hash === '1' ? '1' : hash
  }
  const fitting = {
    HMAC: () => [`HS${bits()}`],
    'RSASSA-PKCS1-v1_5': () => [`RS${bits()}`],
    'RSA-PSS': () => [`PS${bits()}`],
    'AES-GCM': () => [`A${Buffer.from(String(jwk.k), 'base64url').length * 8}GCM`],
    ECDSA: () => [{ 'P-256': 'ES256', 'P-384': 'ES384' }[algorithm.namedCurve]],
    Ed25519: () => ['Ed25519', 'EdDSA'],
  }[name]()
  if (!fitting.includes(alg)) no('"alg" doesn’t fit the algorithm')
}
/** How long a new HMAC key is if nobody says: as long as a block of its hash. */
const blockBits = (hash) => (['SHA-1', 'SHA-256'].includes(webHash(hash)) ? 512 : 1024)
const made = Symbol('made')
class CryptoKey {
  #material
  constructor(mark, type, extractable, algorithm, usages, content) {
    if (mark !== made) throw new TypeError('Illegal constructor')
    Object.assign(this, { type, extractable, algorithm, usages })
    Object.freeze(this)
    this.#material = content
  }
  static read(key, name, usage) {
    if (!(key instanceof CryptoKey)) throw new TypeError('This isn’t a `CryptoKey`.')
    if (key.algorithm.name !== name) throw problem('InvalidAccessError', `This key is for ${key.algorithm.name}.`)
    if (usage && !key.usages.includes(usage)) throw problem('InvalidAccessError', `This key can’t be used to ${usage}.`)
    return key.#material
  }
  static content(key) {
    return key.#material
  }
  get [Symbol.toStringTag]() {
    return 'CryptoKey'
  }
}
hide(CryptoKey)

const CURVES = { p256: 'P-256', p384: 'P-384' }
const keyAlgorithm = (name, algorithm, content) => {
  if (name === 'HMAC') {
    return { name, length: content.secret.length * 8, hash: { name: webHash(algorithm.hash) } }
  }
  if (name === 'AES-GCM') return { name, length: content.secret.length * 8 }
  if (name === 'PBKDF2' || name === 'Ed25519') return { name }
  if (name === 'ECDSA') {
    if (CURVES[content.kind] !== algorithm.namedCurve) throw problem('DataError', 'This key has another curve.')
    return { name, namedCurve: algorithm.namedCurve }
  }
  const bytes = publicOf(content)
  const [n, e] = parts(parts(bytes)[0].body).map((it) => (it.body[0] === 0 ? it.body.subarray(1) : it.body))
  return { name, modulusLength: n.length * 8, publicExponent: new Uint8Array(e), hash: { name: webHash(algorithm.hash) } }
}
const makeKey = (type, content, algorithm, extractable, usages) => {
  const name = algorithmName(algorithm)
  const allowed = type === 'secret' ? (USAGES.secret[name] ?? []) : USAGES[type]
  if (usages.some((usage) => !allowed.includes(usage))) {
    throw problem('SyntaxError', `Unsupported key usage for a ${name} key`)
  }
  if (type !== 'public' && usages.length === 0) {
    throw problem('SyntaxError', 'Usages cannot be empty when importing a secret or private key.')
  }
  const fits = {
    HMAC: ['secret'],
    PBKDF2: ['secret'],
    'AES-GCM': ['secret'],
    'RSASSA-PKCS1-v1_5': ['rsa'],
    'RSA-PSS': ['rsa'],
    ECDSA: ['p256', 'p384'],
    Ed25519: ['ed25519'],
  }
  if (!fits[name].includes(content.kind)) throw problem('DataError', `This isn’t a key for ${name}.`)
  if (name === 'AES-GCM' && ![16, 32].includes(content.secret.length)) {
    throw problem('NotSupportedError', 'Flab has AES-GCM with keys of 128 and 256 bits.')
  }
  return new CryptoKey(made, type, !!extractable, keyAlgorithm(name, algorithm, content), [...usages], content)
}

const view = (data) => {
  if (ArrayBuffer.isView(data)) return Buffer.from(data.buffer, data.byteOffset, data.byteLength)
  if (data instanceof ArrayBuffer) return Buffer.from(data)
  throw new TypeError('This isn’t an `ArrayBuffer` or a view of one.')
}
const buffer = (bytes) => new Uint8Array(bytes).buffer

const webScheme = (key, algorithm, usage) => {
  const name = algorithmName(algorithm)
  const content = CryptoKey.read(key, name, usage)
  if (name === 'HMAC') return { name, content, hash: HASHES[key.algorithm.hash.name] }
  if (name === 'Ed25519') return { name, content, scheme: 'ed25519' }
  if (name === 'ECDSA') return { name, content, scheme: `ecdsa-${content.kind}-${HASHES[webHash(algorithm.hash)]}-fixed` }
  const hash = HASHES[key.algorithm.hash.name]
  if (name === 'RSA-PSS') {
    if (algorithm.saltLength !== { sha256: 32, sha384: 48, sha512: 64 }[hash]) {
      throw problem('NotSupportedError', 'Flab has RSA-PSS with a `saltLength` as long as the hash.')
    }
    return { name, content, scheme: `rsa-pss-${hash}` }
  }
  return { name, content, scheme: `rsa-pkcs1-${hash}` }
}

const derive = (algorithm, key, bits, usage) => {
  const name = algorithmName(algorithm)
  if (name !== 'PBKDF2') throw problem('NotSupportedError', 'Flab only derives with PBKDF2.')
  const { secret } = CryptoKey.read(key, name, usage)
  if (!Number.isInteger(bits) || bits <= 0 || bits % 8) throw problem('OperationError', 'length must be a multiple of 8')
  const hash = HASHES[webHash(algorithm.hash)]
  return unpack(native.pbkdf2(hash, pack(secret), pack(view(algorithm.salt)), algorithm.iterations, bits / 8))
}
const gcm = (seal, algorithm, key, data) => {
  const name = algorithmName(algorithm)
  if (name !== 'AES-GCM') throw problem('NotSupportedError', 'Flab only encrypts with AES-GCM.')
  const { secret } = CryptoKey.read(key, name, seal ? 'encrypt' : 'decrypt')
  if ((algorithm.tagLength ?? 128) !== 128) throw problem('NotSupportedError', 'Flab has AES-GCM with a tag of 128 bits.')
  const extra = algorithm.additionalData === undefined ? Buffer.alloc(0) : view(algorithm.additionalData)
  const done = native.aead(seal, pack(secret), pack(view(algorithm.iv)), pack(extra), pack(view(data)))
  if (done === undefined || done === null) throw problem('OperationError', 'The operation failed for an operation-specific reason')
  return buffer(unpack(done))
}

const subtle = {
  async digest(algorithm, data) {
    return buffer(unpack(native.digest(HASHES[webHash(algorithm)], pack(view(data)))))
  },
  async importKey(format, data, algorithm, extractable, usages) {
    const name = algorithmName(algorithm)
    const symmetric = ['HMAC', 'PBKDF2', 'AES-GCM'].includes(name)
    let content
    let type
    if (format === 'raw' || format === 'raw-secret' || format === 'raw-public') {
      if (symmetric) {
        content = { kind: 'secret', secret: Buffer.from(view(data)) }
        type = 'secret'
        if (name === 'HMAC' && content.secret.length === 0) throw problem('DataError', 'Zero-length key is not supported')
      } else {
        const kind = name === 'Ed25519' ? 'ed25519' : name === 'ECDSA' && { 'P-256': 'p256', 'P-384': 'p384' }[algorithm.namedCurve]
        if (!kind) throw problem('NotSupportedError', `Flab can’t import a raw ${name} key.`)
        content = { kind, public: Buffer.from(view(data)) }
        type = 'public'
      }
    } else if (format === 'pkcs8' || format === 'spki') {
      type = format === 'pkcs8' ? 'private' : 'public'
      try {
        content = (type === 'private' ? readPrivate : readPublic)(Buffer.from(view(data)), '')
        // Refuses a key that can't be used, here and not at the first use.
        if (type === 'private') publicOf(content)
      } catch (error) {
        throw problem('DataError', error.message)
      }
    } else if (format === 'jwk') {
      type = symmetric ? 'secret' : data?.d === undefined ? 'public' : 'private'
      checkJwk(data, name, algorithm, extractable, usages)
      content = fromJwk(data, type === 'private')
    } else throw problem('NotSupportedError', `Flab can’t import the format \`${format}\`.`)
    return makeKey(type, content, typeof algorithm === 'string' ? { name } : algorithm, extractable, [...usages])
  },
  async exportKey(format, key) {
    if (!(key instanceof CryptoKey)) throw new TypeError('This isn’t a `CryptoKey`.')
    if (!key.extractable) throw problem('InvalidAccessError', 'key is not extractable')
    const content = CryptoKey.content(key)
    if (format === 'jwk') {
      const bits = key.algorithm.hash?.name.slice(4)
      const alg = {
        HMAC: `HS${bits === '1' ? '1' : bits}`,
        'RSASSA-PKCS1-v1_5': `RS${bits === '1' ? '1' : bits}`,
        'RSA-PSS': `PS${bits === '1' ? '1' : bits}`,
        'AES-GCM': `A${key.algorithm.length}GCM`,
        Ed25519: 'Ed25519',
      }[key.algorithm.name]
      return { key_ops: [...key.usages], ext: true, ...(alg && { alg }), ...jwkOf(content) }
    }
    // An RSA key has no bare form.
    if (format === 'raw' && key.type !== 'private' && content.kind !== 'rsa') {
      return buffer(content.secret ?? content.public)
    }
    if (format === 'spki' && key.type === 'public') return buffer(spkiOf(content.kind, content.public))
    if (format === 'pkcs8' && key.type === 'private') return buffer(pkcs8Of(content))
    throw problem('NotSupportedError', `Flab can’t write this key as \`${format}\`.`)
  },
  async generateKey(algorithm, extractable, usages) {
    const name = algorithmName(algorithm)
    if (name === 'HMAC' || name === 'AES-GCM') {
      const bits = algorithm.length ?? (name === 'HMAC' ? blockBits(algorithm.hash) : 0)
      if (!Number.isInteger(bits) || bits <= 0 || bits % 8) throw problem('OperationError', 'Invalid key length')
      const content = { kind: 'secret', secret: fill(Buffer.alloc(bits / 8)) }
      return makeKey('secret', content, algorithm, extractable, [...usages])
    }
    if (name.startsWith('RSA')) {
      throw problem('NotSupportedError', 'Flab can’t make RSA keys. Import one that was made before.')
    }
    const kind = name === 'Ed25519' ? 'ed25519' : name === 'ECDSA' && { 'P-256': 'p256', 'P-384': 'p384' }[algorithm.namedCurve]
    if (!kind) throw problem('NotSupportedError', `Flab can’t make this ${name} key.`)
    const secret = unpack(native.generate(kind))
    const open = unpack(native.publicKey(kind, pack(secret), ''))
    const all = typeof algorithm === 'string' ? { name } : algorithm
    return {
      privateKey: makeKey('private', { kind, private: secret }, all, extractable, usages.filter((it) => it === 'sign')),
      publicKey: makeKey('public', { kind, public: open }, all, true, usages.filter((it) => it === 'verify')),
    }
  },
  async sign(algorithm, key, data) {
    const { name, content, hash, scheme } = webScheme(key, algorithm, 'sign')
    if (name === 'HMAC') return buffer(unpack(native.hmac(hash, pack(content.secret), pack(view(data)))))
    const point = content.point ? pack(content.point) : ''
    return buffer(unpack(native.sign(scheme, pack(content.private), point, pack(view(data)))))
  },
  async verify(algorithm, key, signature, data) {
    const { name, content, hash, scheme } = webScheme(key, algorithm, 'verify')
    if (name === 'HMAC') {
      const right = unpack(native.hmac(hash, pack(content.secret), pack(view(data))))
      const given = view(signature)
      return given.length === right.length && timingSafeEqual(given, right)
    }
    return native.verify(scheme, pack(content.public), pack(view(signature)), pack(view(data)))
  },
  async deriveBits(algorithm, key, length) {
    return buffer(derive(algorithm, key, length, 'deriveBits'))
  },
  async deriveKey(algorithm, key, wanted, extractable, usages) {
    const name = algorithmName(wanted)
    if (name !== 'HMAC' && name !== 'AES-GCM') throw problem('NotSupportedError', `Flab can’t derive a ${name} key.`)
    const bits = wanted.length ?? (name === 'HMAC' ? blockBits(wanted.hash) : 0)
    const content = { kind: 'secret', secret: derive(algorithm, key, bits, 'deriveKey') }
    return makeKey('secret', content, wanted, extractable, [...usages])
  },
  async encrypt(algorithm, key, data) {
    return gcm(true, algorithm, key, data)
  },
  async decrypt(algorithm, key, data) {
    return gcm(false, algorithm, key, data)
  },
}
const more = {
  subtle,
  getRandomValues: (into) => web.getRandomValues(into),
  randomUUID: () => web.randomUUID(),
}

module.exports = {
  createHash,
  createHmac,
  hash: oneHash,
  pbkdf2,
  pbkdf2Sync,
  randomBytes,
  randomFill,
  randomFillSync,
  randomInt,
  randomUUID: () => web.randomUUID(),
  getRandomValues: (into) => web.getRandomValues(into),
  timingSafeEqual,
  KeyObject,
  createSecretKey,
  createPrivateKey,
  createPublicKey,
  Sign,
  Verify,
  createSign: (name) => new Sign(name),
  createVerify: (name) => new Verify(name),
  sign,
  verify,
  getHashes: () => ['md5', 'sha1', 'sha256', 'sha384', 'sha512'],
  constants,
  webcrypto: more,
  subtle,
}
