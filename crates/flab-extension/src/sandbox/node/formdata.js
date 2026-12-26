const { FormData, formDataToBlob } = require('../formdata-polyfill/esm.min.js')
flab.hide(FormData)
module.exports = { FormData, formDataToBlob }
