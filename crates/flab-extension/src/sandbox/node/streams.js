// The streams of the web, from a package.
const all = require('../web-streams-polyfill/ponyfill.js')
flab.hide(all.ReadableStream, all.WritableStream, all.TransformStream)
module.exports = { ...all }
