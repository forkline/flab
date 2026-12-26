//! The parts of Node and of browsers that an extension can use: Flab's own files in `node/`, and
//! packages from npm in `vendor/npm/`, see there. All of it is JavaScript that calculates, so none
//! of it can do more than the code of an extension itself.
//!
//! They are in the program as text, and each is read by the engine when it's used for the first time.

use rquickjs::context::EvalOptions;
use rquickjs::{Ctx, Exception, Function, Result};

/// The name of this processor, as Node says it.
pub const ARCH: &str = if cfg!(target_arch = "aarch64") {
    "arm64"
} else {
    "x64"
};

macro_rules! flab {
    ($name:literal) => {
        (
            concat!("flab/", $name, ".js"),
            include_str!(concat!("node/", $name, ".js")),
        )
    };
}
macro_rules! npm {
    ($path:literal) => {
        (
            $path,
            include_str!(concat!("../../../../vendor/npm/", $path)),
        )
    };
}

#[rustfmt::skip]
const FILES: &[(&str, &str)] = &[
    flab!("blob"),
    flab!("body"),
    flab!("buffer"),
    flab!("crypto"),
    flab!("event"),
    flab!("fetch"),
    flab!("formdata"),
    flab!("names"),
    flab!("os"),
    flab!("process"),
    flab!("querystring"),
    flab!("require"),
    flab!("streams"),
    flab!("url"),
    flab!("util"),
    npm!("assert/build/assert.js"),
    npm!("assert/build/internal/assert/assertion_error.js"),
    npm!("assert/build/internal/errors.js"),
    npm!("assert/build/internal/util/comparisons.js"),
    npm!("base64-js/index.js"),
    npm!("buffer/index.js"),
    npm!("events/events.js"),
    npm!("fetch-blob/file.js"),
    npm!("fetch-blob/index.js"),
    npm!("formdata-polyfill/esm.min.js"),
    npm!("ieee754/index.js"),
    npm!("path-browserify/index.js"),
    npm!("punycode/punycode.js"),
    npm!("readable-stream/lib/internal/shims/process.js"),
    npm!("readable-stream/lib/internal/streams/add-abort-signal.js"),
    npm!("readable-stream/lib/internal/streams/buffer_list.js"),
    npm!("readable-stream/lib/internal/streams/compose.js"),
    npm!("readable-stream/lib/internal/streams/destroy.js"),
    npm!("readable-stream/lib/internal/streams/duplex.js"),
    npm!("readable-stream/lib/internal/streams/duplexify.js"),
    npm!("readable-stream/lib/internal/streams/end-of-stream.js"),
    npm!("readable-stream/lib/internal/streams/from.js"),
    npm!("readable-stream/lib/internal/streams/legacy.js"),
    npm!("readable-stream/lib/internal/streams/operators.js"),
    npm!("readable-stream/lib/internal/streams/passthrough.js"),
    npm!("readable-stream/lib/internal/streams/pipeline.js"),
    npm!("readable-stream/lib/internal/streams/readable.js"),
    npm!("readable-stream/lib/internal/streams/state.js"),
    npm!("readable-stream/lib/internal/streams/transform.js"),
    npm!("readable-stream/lib/internal/streams/utils.js"),
    npm!("readable-stream/lib/internal/streams/writable.js"),
    npm!("readable-stream/lib/internal/validators.js"),
    npm!("readable-stream/lib/ours/browser.js"),
    npm!("readable-stream/lib/ours/errors.js"),
    npm!("readable-stream/lib/ours/primordials.js"),
    npm!("readable-stream/lib/ours/util.js"),
    npm!("readable-stream/lib/ours/util/inspect.js"),
    npm!("readable-stream/lib/stream.js"),
    npm!("readable-stream/lib/stream/promises.js"),
    npm!("string_decoder/string_decoder.js"),
    npm!("url/url.js"),
    npm!("web-streams-polyfill/ponyfill.js"),
];

/// A file, as the function that runs it, the way Node runs one of its modules.
pub fn source(ctx: Ctx<'_>, file: String) -> Result<Function<'_>> {
    let Some((name, text)) = FILES.iter().find(|(name, _)| *name == file) else {
        let message = format!("Flab has no file `{file}`.");
        return Err(Exception::throw_message(&ctx, &message));
    };
    // The first line stays the first, so that the lines of an error are those of the file.
    let code = format!("(function(module, exports, require, flab) {{ {text}\n}})");
    let mut options = EvalOptions::default();
    options.strict = false;
    options.filename = Some((*name).to_owned());
    ctx.eval_with_options(code, options)
}
