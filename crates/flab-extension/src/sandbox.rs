//! The processes that run the code of an extension, one for TypeScript and one for WebAssembly. Here
//! is the one for TypeScript; [`wasm`] is the other. They have no files, no network and no secrets:
//! it can only ask Flab, over its input and output. See `docs/decisions/0075-where-typescript-runs.md`.
//!
//! The JavaScript engine is written in C, and holes in it are to be expected. So the process is
//! locked before it sees any of the code. What gets out of the engine is then still in here.

mod address;
mod crypto;
mod input;
mod lock;
mod modules;
mod node;
mod wasm;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::rc::Rc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use rquickjs::context::intrinsic;
use rquickjs::promise::PromiseState;
use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Persistent,
    Promise, Runtime, TypedArray, Value,
};
use serde::Serialize;

use crate::contract::{CODE, Cause, ENDED, Ended, LOCKED, Load, cut, line_of};
use crate::host::MAIN;
use input::Input;
pub use lock::{Compiling, lock, lock_compiling};
use modules::Modules;
pub use wasm::run_wasm_here;

/// What code from the web expects, and what gives a wrong answer without `Intl`.
const WEB: &str = include_str!("sandbox/web.js");
const STACK: usize = 1 << 20;
const MOST_TIMERS: usize = 10_000;
/// Of what a mistake says, in characters.
const LONGEST_WORDS: usize = 10_000;
/// All the room that a locked process can take, with the program itself. The limit that people see
/// is the one of the code, which is lower.
pub const PROCESS_MEMORY: u64 = 512 << 20;

const NOT_ONE_LINE: &str = "This isn’t one line of JSON.";

#[cfg(target_os = "linux")]
fn fill_with_random(bytes: &mut [u8]) -> bool {
    use rustix::rand::{GetRandomFlags, getrandom};

    let length = bytes.len();
    getrandom(bytes, GetRandomFlags::empty()).is_ok_and(|filled| filled == length)
}

/// No code gets here, because there is no lock.
#[cfg(not(target_os = "linux"))]
fn fill_with_random(_: &mut [u8]) -> bool {
    false
}
/// So much of a random number at once, as in the web.
const MOST_RANDOM: usize = 65_536;

/// Everything of the engine but what holds things weakly: many of its holes were there, and nothing
/// that an extension does needs it.
type Parts = (
    intrinsic::Date,
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Json,
    intrinsic::Proxy,
    intrinsic::MapSet,
    intrinsic::TypedArrays,
    intrinsic::Promise,
    intrinsic::Performance,
    intrinsic::DOMException,
);

/// Runs one extension: reads its code and its question from the input, and ends this process.
pub fn run_here() -> ! {
    let end = match prepare() {
        Ok((runtime, context)) => {
            // Flab sends nothing before this.
            write_or_end(&line_of(&BTreeMap::from([(LOCKED, true)])));
            talk(&runtime, &context)
        }
        Err(why) => Some(Ended {
            why: Cause::Unlocked,
            message: why,
            ..Ended::default()
        }),
    };
    finish(end)
}

fn finish(end: Option<Ended>) -> ! {
    let Some(end) = end else {
        std::process::exit(0);
    };
    // Flab looks at no more of it, and a line can't be so long.
    let end = Ended {
        why: end.why,
        name: cut(&end.name, LONGEST_WORDS),
        message: cut(&end.message, LONGEST_WORDS),
        stack: cut(&end.stack, LONGEST_WORDS),
    };
    let _ = write(&line_of(&BTreeMap::from([(ENDED, end)])));
    std::process::exit(1)
}

/// Everything that needs the system, and then the lock.
fn prepare() -> Result<(Runtime, Context), String> {
    let wrong = |error: rquickjs::Error| format!("the engine doesn’t start ({error})");
    let runtime = Runtime::new().map_err(wrong)?;
    let context = Context::custom::<Parts>(&runtime).map_err(wrong)?;
    // The time zone comes from a file, which is read once, and here.
    let zone = context.with(|ctx| ctx.eval::<i32, _>("new Date().getTimezoneOffset()"));
    zone.map_err(wrong)?;
    lock()?;
    Ok((runtime, context))
}

/// Writes whole lines. If Flab is gone, there is nobody to work for.
fn write(line: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(line)?;
    out.flush()
}

fn write_or_end(line: &[u8]) {
    if write(line).is_err() {
        std::process::exit(1);
    }
}

/// When the code last got the word, and how long it may keep it.
struct Turn {
    since: Cell<Instant>,
    longest: Cell<Duration>,
}

impl Turn {
    fn begin(&self) {
        self.since.set(Instant::now());
    }
}

/// Promises that failed while nobody listened, with their reasons.
type Lost = Rc<RefCell<Vec<(Persistent<Value<'static>>, Persistent<Value<'static>>)>>>;

/// What the code waits for.
#[derive(Default)]
struct Waiting {
    /// Questions without an answer.
    questions: Cell<usize>,
    timers: RefCell<BTreeMap<u32, Instant>>,
}

impl Waiting {
    /// The timer that is due first.
    fn next(&self) -> Option<(u32, Instant)> {
        let timers = self.timers.borrow();
        let next = timers.iter().min_by_key(|(id, due)| (**due, **id));
        next.map(|(id, due)| (*id, *due))
    }

    fn is_empty(&self) -> bool {
        self.questions.get() == 0 && self.timers.borrow().is_empty()
    }
}

/// The line with the code.
fn load_of(line: &str) -> Result<Load, Ended> {
    let load = serde_json::from_str::<BTreeMap<String, Load>>(line);
    let load = load.ok().and_then(|mut load| load.remove(CODE));
    load.ok_or_else(|| Ended {
        message: "Flab said something that this process doesn’t know".to_owned(),
        ..Ended::default()
    })
}

/// `None` if it gave all there is.
fn talk(runtime: &Runtime, context: &Context) -> Option<Ended> {
    let mut input = Input::default();
    let (Some(load), Some(first)) = (input.line(), input.line()) else {
        std::process::exit(1);
    };
    let load = match load_of(&load) {
        Ok(load) => load,
        Err(ended) => return Some(ended),
    };
    runtime.set_memory_limit(load.memory);
    runtime.set_max_stack_size(STACK);
    runtime.set_loader(Modules, Modules);
    let turn = Rc::new(Turn {
        since: Cell::new(Instant::now()),
        longest: Cell::new(Duration::from_millis(load.busy_ms)),
    });
    let on = turn.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        if on.since.get().elapsed() > on.longest.get() {
            // Code can catch the error that the engine would throw, and then go on for ever.
            finish(Some(Ended {
                why: Cause::Busy,
                ..Ended::default()
            }));
        }
        false
    })));
    let lost = Lost::default();
    let into = lost.clone();
    runtime.set_host_promise_rejection_tracker(Some(Box::new(
        move |ctx, promise, reason, is_handled| {
            let mut lost = into.borrow_mut();
            if is_handled {
                let is_it = |one: &Persistent<Value<'static>>| {
                    one.clone().restore(&ctx).is_ok_and(|one| one == promise)
                };
                if let Some(at) = lost.iter().rposition(|(one, _)| is_it(one)) {
                    lost.swap_remove(at);
                }
            } else {
                lost.push((
                    Persistent::save(&ctx, promise),
                    Persistent::save(&ctx, reason),
                ));
            }
        },
    )));
    context.with(|ctx| {
        let talk = Talk {
            input,
            turn,
            waiting: Rc::default(),
            lost,
        };
        match talk.all(&ctx, &load.code, &first).catch(&ctx) {
            Ok(end) => end,
            Err(error) => Some(explain(error)),
        }
    })
}

struct Talk {
    input: Input,
    turn: Rc<Turn>,
    waiting: Rc<Waiting>,
    lost: Lost,
}

impl Talk {
    fn all(mut self, ctx: &Ctx, code: &str, first: &str) -> rquickjs::Result<Option<Ended>> {
        self.turn.begin();
        let make: Function = ctx.eval(WEB)?;
        let flab: Object = make.call((self.own(ctx)?,))?;
        let (module, ready) = Module::declare(ctx.clone(), MAIN, code)?.eval()?;
        if let Some(end) = self.until(ctx, &flab, &ready)? {
            return Ok(Some(end));
        }
        let main = module.namespace()?.get::<_, Value>("default")?;
        let start: Function = flab.get("start")?;
        let done: Promise = start.call((main, first))?;
        self.until(ctx, &flab, &done)
    }

    /// The few things that JavaScript can't do here by itself.
    fn own<'js>(&self, ctx: &Ctx<'js>) -> rquickjs::Result<Object<'js>> {
        let own = Object::new(ctx.clone())?;
        let waiting = self.waiting.clone();
        let ask = move |ctx: Ctx, line: String| {
            say(&ctx, line)?;
            waiting.questions.set(waiting.questions.get() + 1);
            Ok::<_, rquickjs::Error>(())
        };
        own.set("ask", Function::new(ctx.clone(), ask)?)?;
        own.set(
            "say",
            Function::new(ctx.clone(), |ctx: Ctx, line: String| say(&ctx, line))?,
        )?;
        own.set(
            "log",
            Function::new(ctx.clone(), |line: String| {
                // The end of a log that nobody reads isn't worth an error.
                let _ = writeln!(io::stderr(), "{line}");
            })?,
        )?;
        let waiting = self.waiting.clone();
        let wait = move |ctx: Ctx, id: u32, ms: f64| {
            let mut timers = waiting.timers.borrow_mut();
            if timers.len() >= MOST_TIMERS {
                let message = format!("There are more than {MOST_TIMERS} timers.");
                return Err(Exception::throw_range(&ctx, &message));
            }
            // As in the web, one that is too long is none. A number that isn't one is 0.
            let ms = if ms > f64::from(i32::MAX) {
                0.0
            } else {
                ms.max(0.0)
            };
            timers.insert(id, Instant::now() + Duration::from_secs_f64(ms / 1_000.0));
            Ok(())
        };
        own.set("wait", Function::new(ctx.clone(), wait)?)?;
        let waiting = self.waiting.clone();
        let forget = move |id: u32| {
            waiting.timers.borrow_mut().remove(&id);
        };
        own.set("forget", Function::new(ctx.clone(), forget)?)?;
        own.set("address", Function::new(ctx.clone(), address::address)?)?;
        own.set("source", Function::new(ctx.clone(), node::source)?)?;
        own.set("crypto", crypto::own(ctx)?)?;
        own.set("arch", node::ARCH)?;
        own.set(
            "write",
            Function::new(ctx.clone(), |ctx, text: rquickjs::String<'js>| {
                // A copy that the engine makes counts for its limit. One that it takes over doesn't.
                TypedArray::<u8>::new_copy(ctx, text.to_string_lossy()?.as_bytes())
            })?,
        )?;
        own.set(
            "read",
            // Looking into an array of the engine would need `unsafe`.
            Function::new(ctx.clone(), |packed: String, is_strict: bool| {
                let bytes = BASE64.decode(packed).ok()?;
                match String::from_utf8(bytes) {
                    Ok(text) => Some(text),
                    Err(_) if is_strict => None,
                    Err(wrong) => Some(String::from_utf8_lossy(wrong.as_bytes()).into_owned()),
                }
            })?,
        )?;
        own.set(
            "random",
            Function::new(ctx.clone(), |ctx: Ctx<'js>, count: usize| {
                let mut bytes = vec![0_u8; count.min(MOST_RANDOM)];
                if fill_with_random(&mut bytes) {
                    TypedArray::<u8>::new_copy(ctx, &bytes)
                } else {
                    Err(Exception::throw_message(
                        &ctx,
                        "There are no random numbers.",
                    ))
                }
            })?,
        )?;
        Ok(own)
    }

    /// Goes on until the promise is kept. `None` if it was.
    fn until<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        flab: &Object<'js>,
        promise: &Promise<'js>,
    ) -> rquickjs::Result<Option<Ended>> {
        let (hear, ring): (Function, Function) = (flab.get("hear")?, flab.get("ring")?);
        loop {
            self.turn.begin();
            if let Err(error) = ctx.drain_jobs() {
                return Err(ctx.throw(error.into_value(ctx)?));
            }
            // Its own failure says more than one that was lost on the way.
            if promise.state() == PromiseState::Rejected {
                promise.finish::<Value>()?;
            }
            // Nobody will ever hear of it, and what it was for is missing.
            let lost = self.lost.borrow().first().map(|(_, reason)| reason.clone());
            if let Some(reason) = lost {
                return Err(ctx.throw(reason.restore(ctx)?));
            }
            if promise.state() == PromiseState::Resolved {
                return Ok(None);
            }
            if self.waiting.is_empty() {
                return Ok(Some(Ended {
                    why: Cause::Stuck,
                    ..Ended::default()
                }));
            }
            let timer = self.waiting.next();
            if let Some(line) = self.input.line_until(timer.map(|(_, due)| due)) {
                self.turn.begin();
                if hear.call((line,))? {
                    let questions = &self.waiting.questions;
                    questions.set(questions.get().saturating_sub(1));
                }
            } else if let Some((id, _)) = timer {
                self.waiting.timers.borrow_mut().remove(&id);
                self.turn.begin();
                ring.call::<_, ()>((id,))?;
            }
        }
    }
}

fn say(ctx: &Ctx, line: String) -> rquickjs::Result<()> {
    // It would be two lines, and the second one could be anything.
    if line.contains('\n') {
        return Err(Exception::throw_type(ctx, NOT_ONE_LINE));
    }
    let mut line = line.into_bytes();
    line.push(b'\n');
    write_or_end(&line);
    Ok(())
}

fn explain(error: CaughtError) -> Ended {
    let threw = |name: Option<String>, message: String| Ended {
        why: Cause::Threw,
        name: name.unwrap_or_default(),
        message,
        stack: String::new(),
    };
    match error {
        CaughtError::Exception(error) => {
            let object = error.as_object();
            let text = |name: &str| object.get::<_, Option<String>>(name).ok().flatten();
            let message = error.message().unwrap_or_default();
            if message == "out of memory" {
                return Ended {
                    why: Cause::Memory,
                    ..Ended::default()
                };
            }
            // A `Problem` of the library is no mistake, but the answer.
            if let (Some(problem), Some(todo)) = (text("problem"), text("todo")) {
                #[derive(Serialize)]
                struct Line {
                    problem: String,
                    todo: String,
                }
                write_or_end(&line_of(&Line { problem, todo }));
                std::process::exit(1);
            }
            Ended {
                stack: error.stack().unwrap_or_default(),
                ..threw(text("name"), said_better(message))
            }
        }
        // The engine has no room for the error itself, and then it throws `null`.
        CaughtError::Value(value) if value.is_null() => Ended {
            why: Cause::Memory,
            ..Ended::default()
        },
        CaughtError::Value(value) => {
            let text = value.as_string().and_then(|text| text.to_string().ok());
            let part = |name: &str| value.as_object()?.get::<_, Option<String>>(name).ok()?;
            let message = text.or_else(|| part("message"));
            let message = message.unwrap_or_else(|| "something that isn’t an error".to_owned());
            threw(part("name"), message)
        }
        CaughtError::Error(error) => threw(None, error.to_string()),
    }
}

/// For what people try who know Node or a browser.
fn said_better(message: String) -> String {
    let missing = message.strip_suffix(" is not defined");
    match missing {
        Some("Intl") => {
            format!("{message}. Flab knows no languages: hand over plain dates and numbers")
        }
        Some("module" | "exports" | "__dirname" | "__filename") => {
            format!("{message}. This isn’t Node")
        }
        Some("window" | "document" | "localStorage" | "XMLHttpRequest" | "WebSocket") => {
            format!("{message}. This isn’t a browser")
        }
        _ => message,
    }
}
