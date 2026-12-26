//! What an extension can import from Flab. Nothing of it is read, or takes memory, before it is
//! imported.

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Error, Exception, Function, Module, Object, Result};

/// A builder leaves imports of these alone. One in Rust fits here too: declare it with
/// `Module::declare_def` in `load`.
const MODULES: [(&str, &str); 1] = [("@forkline/flab-connector", include_str!("connector.js"))];
/// The names of Node's modules, one in each line. A builder leaves these alone too, with `node:` and
/// without. Those that Flab doesn't have say so when something of them is used.
const OF_NODE: &str = include_str!("node/modules.txt");

pub struct Modules;

impl Resolver for Modules {
    /// The names are the names: there are no folders that something could be looked up in.
    fn resolve<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        _: &str,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> Result<String> {
        if MODULES.iter().any(|(it, _)| *it == name) {
            return Ok(name.to_owned());
        }
        let node = name.strip_prefix("node:").unwrap_or(name);
        if OF_NODE.lines().any(|it| it == node) {
            return Ok(format!("node:{node}"));
        }
        let message = format!(
            "Flab has no module `{name}`. An extension can import `@forkline/flab-connector`, modules of Node, \
             its own files, and packages that are built into it."
        );
        Err(Exception::throw_type(ctx, &message))
    }
}

impl Loader for Modules {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> Result<Module<'js, Declared>> {
        if let Some(node) = name.strip_prefix("node:") {
            return Module::declare(ctx.clone(), name, of_node(ctx, node)?);
        }
        let found = MODULES.iter().find(|(it, _)| *it == name);
        let (name, code) = found.ok_or_else(|| Error::new_loading(name))?;
        Module::declare(ctx.clone(), *name, *code)
    }
}

/// A module that exports what `require` gives, as a whole and name by name, as Node does it.
fn of_node(ctx: &Ctx<'_>, name: &str) -> Result<String> {
    let require: Function = ctx.globals().get("__flabRequire")?;
    let module: Object = require.call((name,))?;
    let mut code = format!("const m = globalThis.__flabRequire('{name}')\nexport default m\n");
    let mut names = Vec::new();
    for key in module.keys::<String>() {
        let key = key?;
        let is_name = key
            .chars()
            .all(|it| it.is_ascii_alphanumeric() || it == '_');
        if key != "default" && is_name && !key.starts_with(|it: char| it.is_ascii_digit()) {
            names.push(key);
        }
    }
    for (at, key) in names.iter().enumerate() {
        code += &format!("const _{at} = m.{key}\n");
    }
    let names: Vec<_> = (names.iter().enumerate())
        .map(|(at, key)| format!("_{at} as {key}"))
        .collect();
    code += &format!("export {{ {} }}\n", names.join(", "));
    Ok(code)
}
