//! The process that runs a component of WebAssembly. It gets two functions, `say` and `hear`, and
//! nothing of WASI: no files, network, environment, clock or random numbers. See
//! `docs/decisions/0075-where-typescript-runs.md#webassembly-two-locks-and-no-cache`.
//!
//! The compiler gets the file of a stranger too. So the process is locked before it reads it, and
//! nothing that was compiled before is ever loaded.

use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use wasmtime::component::types::ComponentItem;
use wasmtime::component::{Component, InstancePre, Linker, Type, WasmStr};
use wasmtime::{Config, Engine, ResourceLimiter, Store, StoreContextMut, bail};

use crate::contract::{Cause, Ended, LOCKED, LONGEST_LINE, Load, Said, line_of, read};

use super::input::Input;
use super::lock::{Busy, Compiling, lock_compiling};
use super::{NOT_ONE_LINE, finish, load_of, write_or_end};

/// What a module of WebAssembly starts with, which isn't a component.
const MODULE: &[u8] = b"\0asm\x01\0\0\0";
const STACK: usize = 1 << 20;
/// How many of these a component can be made of. Rust makes a few.
const MOST_PARTS: usize = 100;
/// What one entry of a table takes, about.
const ENTRY: usize = 16;
/// The imports of the interface. `run` is its export.
const IMPORTS: [&str; 2] = ["say", "hear"];
const EXPORT: &str = "run";

/// Runs one component: reads its code and its question from the input, and ends this process.
pub fn run_wasm_here() -> ! {
    let end = match prepare() {
        Ok((engine, lock)) => {
            // Flab sends nothing before this.
            write_or_end(&line_of(&BTreeMap::from([(LOCKED, true)])));
            talk(&engine, lock).err()
        }
        Err(why) => Some(Ended {
            why: Cause::Unlocked,
            message: why,
            ..Ended::default()
        }),
    };
    finish(end)
}

/// Everything that needs the system, and then the first lock.
fn prepare() -> Result<(Engine, Compiling), String> {
    let mut config = Config::new();
    // The lock has no signals for the engine to catch, so it looks at every access itself.
    config.signals_based_traps(false);
    config.memory_guard_size(0);
    config.memory_reservation(0);
    config.memory_reservation_for_growth(16 << 20);
    // It would need a file in memory.
    config.memory_init_cow(false);
    config.max_wasm_stack(STACK);
    // Fewer parts of the compiler that a stranger can get to.
    config.wasm_relaxed_simd(false);
    config.wasm_memory64(false);
    config.wasm_tail_call(false);
    config.wasm_multi_memory(false);
    let engine = Engine::new(&config);
    let engine = engine.map_err(|error| format!("the engine doesn’t start ({error})"))?;
    let lock = lock_compiling()?;
    Ok((engine, lock))
}

/// All that the process holds while the code runs.
struct State {
    input: Input,
    busy: Busy,
    longest: Duration,
    memory: Memory,
}

/// The memory of all parts of a component together, with their tables.
struct Memory {
    left: usize,
    is_over: bool,
}

impl Memory {
    fn take(&mut self, bytes: usize) -> wasmtime::Result<bool> {
        match self.left.checked_sub(bytes) {
            Some(left) => {
                self.left = left;
                Ok(true)
            }
            // Ends the code. Else it would only be told that there is no more, and go on.
            None => {
                self.is_over = true;
                bail!("out of memory")
            }
        }
    }
}

impl ResourceLimiter for Memory {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.take(desired.saturating_sub(current))
    }

    fn table_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        self.take(desired.saturating_sub(current).saturating_mul(ENTRY))
    }

    fn instances(&self) -> usize {
        MOST_PARTS
    }

    fn tables(&self) -> usize {
        MOST_PARTS
    }

    fn memories(&self) -> usize {
        MOST_PARTS
    }
}

/// The error is why the code ended before its time. Nothing if it gave all there is.
fn talk(engine: &Engine, lock: Compiling) -> Result<(), Ended> {
    let mut input = Input::default();
    let Some(load) = input.line() else {
        std::process::exit(1);
    };
    let load = load_of(&load)?;
    let code = BASE64.decode(&load.code);
    let code = code.map_err(|_| refused("Flab said something that this process doesn’t know"))?;
    let component = compile(engine, &code)?;
    if load.only_compile {
        return fit(engine, &component).map(drop);
    }
    // Before any of the code of the stranger runs, also what starts by itself.
    let busy = match lock.close() {
        Ok(busy) => busy,
        Err(why) => {
            eprintln!("The process couldn't be locked: {why}.");
            std::process::exit(1);
        }
    };
    run(engine, &component, input, busy, &load)
}

fn refused(message: impl Into<String>) -> Ended {
    Ended {
        why: Cause::Threw,
        message: message.into(),
        ..Ended::default()
    }
}

fn compile(engine: &Engine, code: &[u8]) -> Result<Component, Ended> {
    if code.starts_with(MODULE) {
        return Err(refused(
            "This is a module of WebAssembly, and Flab runs components. Make one of it, such as \
             with `wasm-tools component new`.",
        ));
    }
    let component = Component::new(engine, code).map_err(|error| {
        refused(format!(
            "This isn’t a component that Flab can run: {error:#}"
        ))
    })?;
    // Only for words that say what is wrong: nothing but these two is defined, whatever it asks for.
    let imports = component.component_type();
    let more: Vec<_> = imports
        .imports(engine)
        .map(|(name, _)| name)
        .filter(|name| !IMPORTS.contains(name))
        .collect();
    if !more.is_empty() {
        return Err(refused(format!(
            "This component asks for `{}`, which Flab doesn’t give. It gives `say` and `hear`, and \
             nothing else: nothing of WASI, and no other version of Flab’s interface.",
            more.join("`, `")
        )));
    }
    let ty = component.component_type();
    let run = ty.get_export(engine, EXPORT);
    if !run.is_some_and(|run| is_run(&run.ty)) {
        return Err(refused(
            "This component has no `run` that takes nothing and gives `result`, so it isn’t one \
             of Flab’s.",
        ));
    }
    Ok(component)
}

/// Whether it is `func() -> result`.
fn is_run(item: &ComponentItem) -> bool {
    let ComponentItem::ComponentFunc(run) = item else {
        return false;
    };
    let mut results = run.results();
    run.params().len() == 0
        && matches!((results.next(), results.next()), (Some(Type::Result(it)), None)
            if it.ok().is_none() && it.err().is_none())
}

fn unfit(error: wasmtime::Error) -> Ended {
    refused(format!(
        "This component doesn’t fit Flab’s interface: {error:#}"
    ))
}

/// The two functions, and whether the component takes them as they are.
fn fit(engine: &Engine, component: &Component) -> Result<InstancePre<State>, Ended> {
    let mut linker = Linker::<State>::new(engine);
    let mut root = linker.root();
    root.func_wrap("say", say).map_err(unfit)?;
    root.func_wrap("hear", hear).map_err(unfit)?;
    linker.instantiate_pre(component).map_err(unfit)
}

fn run(
    engine: &Engine,
    component: &Component,
    input: Input,
    busy: Busy,
    load: &Load,
) -> Result<(), Ended> {
    let before = fit(engine, component)?;
    let state = State {
        input,
        busy,
        longest: Duration::from_millis(load.busy_ms),
        memory: Memory {
            left: load.memory,
            is_over: false,
        },
    };
    let mut store = Store::new(engine, state);
    store.limiter(|state| &mut state.memory);
    let state = store.data_mut();
    state.busy.begin(state.longest);
    let instance = before.instantiate(&mut store);
    let instance = instance.map_err(|error| ended(&store, &error))?;
    let main = instance.get_typed_func::<(), (Result<(), ()>,)>(&mut store, EXPORT);
    let main = main.map_err(unfit)?;
    let done = main.call(&mut store, ());
    store.data_mut().busy.pause();
    match done.map_err(|error| ended(&store, &error))? {
        (Ok(()),) => Ok(()),
        // What another exit code than 0 is for a program. Flab says that it didn't say why.
        (Err(()),) => std::process::exit(1),
    }
}

/// Why the engine stopped the code.
fn ended(store: &Store<State>, error: &wasmtime::Error) -> Ended {
    // For the author, with where it was. A component without names says only numbers there.
    let whole = format!("{error:?}");
    if whole.contains("<unknown>!") {
        eprintln!("{}", error.root_cause());
    } else {
        eprintln!("{whole}");
    }
    if store.data().memory.is_over {
        return Ended {
            why: Cause::Memory,
            ..Ended::default()
        };
    }
    refused(error.root_cause().to_string())
}

fn say(store: StoreContextMut<'_, State>, (line,): (WasmStr,)) -> wasmtime::Result<()> {
    let line = line.to_str(&store)?;
    // It would be two lines, and the second one could be anything.
    if line.contains('\n') {
        bail!(NOT_ONE_LINE);
    }
    // Its lines go where those of this process go. So it mustn't say what only the process says,
    // as the library refuses it in TypeScript.
    let private = |line: &str| {
        let said = read(line.as_bytes(), true, false);
        matches!(said, Said::Locked | Said::Ended(_))
    };
    if line.len() <= LONGEST_LINE && private(&line) {
        bail!("The component wrote something that only Flab could.");
    }
    // How long it can be, and how many there can be, Flab watches.
    write_or_end(line.as_bytes());
    write_or_end(b"\n");
    Ok(())
}

fn hear(mut store: StoreContextMut<'_, State>, (): ()) -> wasmtime::Result<(Option<String>,)> {
    let state = store.data_mut();
    // Waiting isn't calculating.
    state.busy.pause();
    // Without one, Flab is gone, and there is nobody to work for.
    let Some(line) = state.input.line() else {
        std::process::exit(1);
    };
    // From here on the code calculates, also while it takes the line.
    state.busy.begin(state.longest);
    Ok((Some(line),))
}
