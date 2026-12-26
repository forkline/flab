// Node's `buffer`: the package of the same name, and the few things that it hasn't.
const base = require('../buffer/index.js')
const { own } = flab

const invalid = (message) => new DOMException(message, 'InvalidCharacterError')
const view = (input) => {
  if (ArrayBuffer.isView(input)) {
    return new Uint8Array(input.buffer, input.byteOffset, input.byteLength)
  }
  if (input instanceof ArrayBuffer) return new Uint8Array(input)
  throw new TypeError('The "input" argument must be an instance of ArrayBuffer, Buffer, or TypedArray.')
}

module.exports = {
  Buffer: base.Buffer,
  INSPECT_MAX_BYTES: base.INSPECT_MAX_BYTES,
  kMaxLength: base.kMaxLength,
  kStringMaxLength: 2 ** 29 - 24,
  constants: { MAX_LENGTH: base.kMaxLength, MAX_STRING_LENGTH: 2 ** 29 - 24 },
  atob: (text) => atob(text),
  btoa: (text) => btoa(text),
  isUtf8: (input) => own.read(view(input).toBase64(), true) !== undefined,
  isAscii: (input) => view(input).every((byte) => byte < 128),
  get Blob() {
    return Blob
  },
  get File() {
    return File
  },
}
