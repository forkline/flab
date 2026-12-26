// `Blob`, `File` and `FormData`, from two packages.
const Blob = require('../fetch-blob/index.js')
const File = require('../fetch-blob/file.js')
flab.hide(Blob)
module.exports = { Blob, File }
