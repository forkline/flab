//! Components that are written out as text, so that nothing but `say` and `hear` is between a try and
//! Flab.

use serde_json::Value;

use crate::fake::Try;

/// The interface, around a module that has `run`. `more` is what a component has besides.
pub fn component(more: &str, module: &str) -> Vec<u8> {
    let text = format!(
        r#"(component
  (import "say" (func $say (param "line" string)))
  (import "hear" (func $hear (result (option string))))
  {more}
  (core module $libc
    (memory (export "memory") 2)
    (global $next (mut i32) (i32.const 65536))
    (func (export "realloc") (param $old i32) (param $old_size i32) (param i32) (param $size i32)
      (result i32) (local $at i32) (local $end i32)
      (local.set $at (i32.and (i32.add (global.get $next) (i32.const 7)) (i32.const -8)))
      (local.set $end (i32.add (local.get $at) (local.get $size)))
      (block $fits
        (loop $more
          (br_if $fits (i32.le_u (local.get $end) (i32.mul (memory.size) (i32.const 65536))))
          (if (i32.eq (memory.grow (i32.const 16)) (i32.const -1)) (then unreachable))
          (br $more)))
      (memory.copy (local.get $at) (local.get $old) (local.get $old_size))
      (global.set $next (local.get $end))
      (local.get $at)))
  (core instance $libc (instantiate $libc))
  (core func $say (canon lower (func $say) (memory (core memory $libc "memory")) (realloc (core func $libc "realloc"))))
  (core func $hear (canon lower (func $hear) (memory (core memory $libc "memory")) (realloc (core func $libc "realloc"))))
  (core module $main
    (import "flab" "say" (func $say (param i32 i32)))
    (import "flab" "hear" (func $hear (param i32)))
    (import "libc" "memory" (memory 1))
    (import "libc" "realloc" (func $realloc (param i32 i32 i32 i32) (result i32)))
    {module})
  (core instance $main (instantiate $main
    (with "flab" (instance (export "say" (func $say)) (export "hear" (func $hear))))
    (with "libc" (instance $libc))))
  (func $run (result (result)) (canon lift (core func $main "run")))
  (export "run" (func $run)))"#
    );
    wat::parse_str(&text).unwrap_or_else(|error| panic!("{error}\n{text}"))
}

/// Bytes as a text of WAT.
fn bytes(all: &[u8]) -> String {
    all.iter().map(|byte| format!("\\{byte:02x}")).collect()
}

/// `run` with this in it, which gives all there is at its end.
pub fn run(body: &str) -> String {
    format!(r#"(func (export "run") (result i32) {body} (i32.const 0))"#)
}

/// One whose `run` does this.
pub fn does(body: &str) -> Try {
    Try::component(component("", &run(body)))
}

/// One that says these lines, one after another, and then does `after`.
pub fn says(lines: &[&str], after: &str) -> Try {
    let (mut data, mut body, mut at) = (String::new(), String::new(), 1024);
    for line in lines {
        data += &format!(r#"(data (i32.const {at}) "{}")"#, bytes(line.as_bytes()));
        body += &format!("(call $say (i32.const {at}) (i32.const {}))", line.len());
        at += line.len();
    }
    assert!(at < 65536, "they don't fit before what is heard");
    Try::component(component("", &format!("{data}{}", run(&(body + after)))))
}

/// Waits for so many lines.
pub fn hears(count: usize) -> String {
    "(call $hear (i32.const 16))".repeat(count)
}

/// The same as [`Try::raw`]: asks one thing, and gives the answer as it is.
pub fn raw(question: &Value) -> Try {
    let question = question.to_string();
    let prefix = r#"{"note": "#;
    let (ask, before) = (question.len(), prefix.len());
    let out = 200_000;
    let body = format!(
        "{}(call $say (i32.const 1024) (i32.const {ask})) {}
         (drop (memory.grow (i32.const 64)))
         (memory.copy (i32.const {out}) (i32.const 512) (i32.const {before}))
         (memory.copy (i32.const {}) (i32.load (i32.const 20)) (i32.load (i32.const 24)))
         (i32.store8 (i32.add (i32.const {}) (i32.load (i32.const 24))) (i32.const 125))
         (call $say (i32.const {out}) (i32.add (i32.load (i32.const 24)) (i32.const {})))",
        hears(1),
        hears(1),
        out + before,
        out + before,
        before + 1,
    );
    let data = format!(
        r#"(data (i32.const 512) "{}") (data (i32.const 1024) "{}")"#,
        bytes(prefix.as_bytes()),
        bytes(question.as_bytes())
    );
    Try::component(component("", &format!("{data}{}", run(&body))))
}
