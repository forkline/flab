// Node's `url`: the old functions from the package of the same name, and the classes of the web.
const old = require('../url/url.js')

const code = (error, name) => Object.assign(new TypeError(error), { code: name })
const pathToFileURL = (path) => {
  const full = require('path').resolve(String(path))
  const slash = String(path).endsWith('/') && !full.endsWith('/') ? '/' : ''
  const address = new URL('file://')
  address.pathname = (full + slash).replaceAll('%', '%25').replaceAll('?', '%3F').replaceAll('#', '%23')
  return address
}
const fileURLToPath = (from) => {
  const address = typeof from === 'string' ? new URL(from) : from
  if (address?.protocol !== 'file:') {
    throw code('The URL must be of scheme file', 'ERR_INVALID_URL_SCHEME')
  }
  if (address.hostname !== '') {
    throw code('File URL host must be "localhost" or empty on linux', 'ERR_INVALID_FILE_URL_HOST')
  }
  if (/%2f/i.test(address.pathname)) {
    throw code('File URL path must not include encoded / characters', 'ERR_INVALID_FILE_URL_PATH')
  }
  return decodeURIComponent(address.pathname)
}

module.exports = {
  Url: old.Url,
  parse: old.parse,
  resolve: old.resolve,
  resolveObject: old.resolveObject,
  format: (from, options) => {
    if (!(from instanceof URL)) return old.format(from)
    const { auth = true, fragment = true, search = true, unicode = false } = options ?? {}
    const { protocol, username, password, hostname, port, pathname } = from
    const user = auth && (username || password) ? `${username}${password && `:${password}`}@` : ''
    const host = unicode ? require('punycode/').toUnicode(hostname) : hostname
    const slashes = from.href.startsWith(`${protocol}//`) ? '//' : ''
    const at = slashes ? `${user}${host}${port && `:${port}`}` : ''
    return `${protocol}${slashes}${at}${pathname}${search ? from.search : ''}${fragment ? from.hash : ''}`
  },
  URL,
  URLSearchParams,
  pathToFileURL,
  fileURLToPath,
  domainToASCII: (name) => URL.parse(`http://${name}`)?.hostname ?? '',
  domainToUnicode: (name) => require('punycode/').toUnicode(URL.parse(`http://${name}`)?.hostname ?? ''),
}
