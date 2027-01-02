//! `main.ts` and what it imports, as one file, made by rolldown.
//!
//! Every import is answered here. rolldown has its own way to find files, and it would read anything
//! on the disk, so it never gets to use it.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use flab_factory::Problem;
use rolldown::plugin::{
    HookLoadArgs, HookLoadOutput, HookLoadReturn, HookResolveIdArgs, HookResolveIdOutput,
    HookResolveIdReturn, HookUsage, Plugin, PluginContext, SharedLoadPluginContext,
};
use rolldown::{
    Bundler, BundlerOptions, CodeSplittingMode, InputItem, LogLevel, ModuleType, Platform,
    ResolveOptions, SourceMapType, TsConfig,
};
use rolldown_common::ResolvedExternal;
use rolldown_common::side_effects::HookSideEffects;
use rolldown_error::{BuildDiagnostic, EventKind};
use serde_json::{Value, json};

use crate::files::{NotUsed, join, real_file};
use crate::library::Library;
use crate::node::is_in_the_engine;
use crate::{LARGEST_RESULT, LARGEST_SOURCE, MAIN, MB, MOST_FILES, problem};

// What the modules are called. None of these is a real path.
const START: &str = "/start.js";
const TOOL: &str = "/tool/";
const LIBRARY: &str = "/flab/";
/// Stands for a file that can't be used, so that only the real mistake is reported.
const NOTHING: &str = "/nothing.cjs";

const LIBRARY_NAME: &str = "@forkline/flab-tool";
const PANEL: &str = "@forkline/flab-tool/panel";
/// What a connector imports from Flab. It is there where it runs, so it isn't built into it.
const CONNECTOR_NAME: &str = "@forkline/flab-connector";
/// What a tool can import from the library, as its `package.json` has it.
const EXPORTS: [(&str, &str); 12] = [
    (LIBRARY_NAME, "src/index.ts"),
    (PANEL, "src/panel.ts"),
    ("@forkline/flab-tool/answer", "src/answer/draw.ts"),
    ("@forkline/flab-tool/code", "src/blocks/code.ts"),
    ("@forkline/flab-tool/parse-diff", "src/blocks/parse-diff.ts"),
    ("@forkline/flab-tool/protocol", "src/protocol.ts"),
    ("@forkline/flab-tool/syntax", "src/syntax.ts"),
    ("@forkline/flab-tool/theme", "src/theme.ts"),
    ("@forkline/flab-tool/visibly", "src/visibly.ts"),
    ("@forkline/flab-tool/when", "src/when.ts"),
    ("@forkline/flab-tool/writing", "src/writing.ts"),
    ("@forkline/flab-tool/base.css", "base.css"),
];
/// Tried in this order if a file doesn't exist as it is written.
const ENDINGS: [&str; 6] = [".ts", ".js", ".mjs", ".json", "/index.ts", "/index.js"];

/// The files of the page, by name.
pub type Page = Vec<(&'static str, Vec<u8>)>;

/// Builds the `main.ts` in `folder`. Without a library, only looks for mistakes. A `panel` has no such
/// file: Flab writes what would be in it. A `connector` names the file of one, which becomes one module
/// without a page.
pub async fn bundle(
    folder: &Path,
    title: &str,
    panel: Option<Value>,
    library: Option<Library>,
    connector: Option<&str>,
) -> Result<Page, Vec<Problem>> {
    let root = folder.canonicalize().map_err(|error| {
        let message = format!("The tool's folder can't be read: {error}.");
        vec![problem(MAIN, None, message, "Check that you may read it.")]
    })?;
    let shared = Arc::new(Shared {
        root,
        panel,
        library: library.filter(|_| connector.is_none()),
        connector: connector.map(|entry| format!("{TOOL}{entry}")),
        used: Mutex::default(),
    });
    let entry = shared.connector.clone();
    let options = BundlerOptions {
        input: Some(vec![InputItem {
            name: Some("main".to_owned()),
            import: entry.unwrap_or_else(|| START.to_owned()),
        }]),
        cwd: Some("/".into()),
        platform: Some(Platform::Browser),
        sourcemap: Some(SourceMapType::File),
        // One file, also with `import()`.
        code_splitting: Some(CodeSplittingMode::Bool(false)),
        // It would look for settings in every folder above.
        tsconfig: Some(TsConfig::Auto(false)),
        // Stdout is for the result.
        log_level: Some(LogLevel::Silent),
        ..BundlerOptions::default()
    };
    let options = match shared.connector {
        None => options,
        // As for every extension. See `docs/experiments/0052-parts-of-node-in-the-engine.md`.
        Some(_) => BundlerOptions {
            define: Some(
                [(
                    "process.env.NODE_ENV".to_owned(),
                    "\"production\"".to_owned(),
                )]
                .into_iter()
                .collect(),
            ),
            resolve: Some(ResolveOptions {
                condition_names: Some(vec!["worker".to_owned(), "browser".to_owned()]),
                ..ResolveOptions::default()
            }),
            ..options
        },
    };
    let plugins = vec![Plugin::new_shared(Answers(shared.clone()))];
    let built = match Bundler::with_plugins(options, plugins) {
        Ok(mut bundler) => bundler.generate().await,
        Err(error) => Err(error),
    };
    let used = std::mem::take(&mut *shared.used());
    let mut problems = used.problems;
    let output = match built {
        Ok(output) if problems.is_empty() => output,
        Ok(_) => return Err(sorted(problems)),
        Err(error) => {
            // After the first mistake, a file is misread, and what else it says is of no use.
            let mut misread = Vec::new();
            for told in error.into_vec() {
                let problem = explain(&told);
                if matches!(told.kind(), EventKind::ParseError) {
                    if misread.contains(&problem.file) {
                        continue;
                    }
                    misread.push(problem.file.clone());
                }
                problems.push(problem);
            }
            return Err(sorted(problems));
        }
    };
    let (mut code, mut map) = (None, None);
    for file in &output.assets {
        let bytes = file.content_as_bytes().to_vec();
        if file.filename().ends_with(".map") {
            map = Some(with_real_names(&bytes));
        } else {
            code = Some(bytes);
        }
    }
    let code = code.unwrap_or_default();
    if code.len() as u64 > LARGEST_RESULT {
        return Err(vec![problem(
            MAIN,
            None,
            format!(
                "The built tool has {} MB, and Flab takes at most {}.",
                code.len() as u64 / MB,
                LARGEST_RESULT / MB
            ),
            "Leave out large files.",
        )]);
    }
    let mut files = vec![("main.js", code)];
    if connector.is_none() {
        files.push(("index.html", page(title).into_bytes()));
    }
    files.extend(map.map(|map| ("main.js.map", map)));
    Ok(files)
}

fn page(title: &str) -> String {
    let title = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<!doctype html>\n<html lang=\"en\">\n  <head>\n    <meta charset=\"utf-8\" />\n    \
         <title>{title}</title>\n    \
         <!-- The panel has no padding of its own. The tool's own style wins over this. -->\n    \
         <style>body {{ padding: var(--flab-space-frame) }}</style>\n    <script type=\"module\" src=\"./main.js\"></script>\n  \
         </head>\n  <body></body>\n</html>\n"
    )
}

/// Names each source as the person knows it: `table.ts`, or `@forkline/flab-tool/src/index.ts`.
fn with_real_names(map: &[u8]) -> Vec<u8> {
    let Ok(mut map) = serde_json::from_slice::<Value>(map) else {
        return map.to_vec();
    };
    for source in map["sources"].as_array_mut().into_iter().flatten() {
        *source = real_name(source.as_str().unwrap_or_default()).into();
    }
    map.to_string().into_bytes()
}

/// The name of a module as the person knows it. rolldown writes it as a path from somewhere else.
fn real_name(id: &str) -> String {
    let path = id.trim_start_matches("../").trim_start_matches('/');
    match path.strip_prefix(&LIBRARY[1..]) {
        Some(own) => format!("{LIBRARY_NAME}/{own}"),
        None => path.strip_prefix(&TOOL[1..]).unwrap_or(path).to_owned(),
    }
}

fn sorted(mut problems: Vec<Problem>) -> Vec<Problem> {
    problems.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    problems.dedup();
    problems
}

/// What rolldown says, in the form of all of Flab's problems.
fn explain(told: &BuildDiagnostic) -> Problem {
    let place = told.to_diagnostic().get_primary_location();
    let (id, line) = match place {
        Some((file, line, ..)) => (Some(file), Some(line)),
        None => (told.id(), None),
    };
    let file = id.map(|id| real_name(&id));
    let file = file.filter(|file| !file.is_empty() && format!("/{file}") != START);
    let from_root = rolldown_error::DiagnosticOptions { cwd: "/".into() };
    // It puts the names of modules in quotes.
    let message = told.to_message_with(&from_root);
    let words = message.split_inclusive(['"', '\'', '`', ' ']);
    let mut message: String = words
        .map(
            |word| match word.starts_with(&TOOL[1..]) || word.starts_with(&LIBRARY[1..]) {
                true => real_name(word),
                false => word.to_owned(),
            },
        )
        .collect();
    message.truncate(message.trim_end().len());
    if !message.ends_with(['.', '!', '?', '`']) {
        message.push('.');
    }
    // The place is said already.
    if let Some((what, _)) = message.split_once(" at line ") {
        message = format!("{what}.");
    }
    let name = message.split('"').nth(1);
    if let (EventKind::MissingExportError, Some(name), Some(other)) =
        (told.kind(), name, told.exporter())
    {
        let other = match real_name(&other).as_str() {
            "@forkline/flab-tool/src/index.ts" => LIBRARY_NAME.to_owned(),
            other => other.to_owned(),
        };
        message = format!("`{other}` has no export called `{name}`.");
    }
    let fix = match told.kind() {
        EventKind::MissingExportError => "Check its name, and that it is exported there.",
        EventKind::ParseError | EventKind::JsonParseError => "Repair what is written there.",
        _ => "Change the code there.",
    };
    problem(file.as_deref().unwrap_or(MAIN), line, message, fix)
}

#[derive(Debug)]
struct Shared {
    /// The real place of the tool's folder.
    root: PathBuf,
    panel: Option<Value>,
    library: Option<Library>,
    /// The module of a connector that is built, instead of a tool.
    connector: Option<String>,
    used: Mutex<Used>,
}

/// What this build has read, and what was wrong with it.
#[derive(Debug, Default)]
struct Used {
    problems: Vec<Problem>,
    files: usize,
    bytes: u64,
}

/// Answers which file each import means, and what is in it.
#[derive(Debug)]
struct Answers(Arc<Shared>);

impl Plugin for Answers {
    fn name(&self) -> Cow<'static, str> {
        "flab".into()
    }

    fn register_hook_usage(&self) -> HookUsage {
        HookUsage::ResolveId | HookUsage::Load
    }

    async fn resolve_id(
        &self,
        _: &PluginContext,
        args: &HookResolveIdArgs<'_>,
    ) -> HookResolveIdReturn {
        let importer = args.importer.unwrap_or(START);
        let id = self.0.resolve(importer, args.specifier);
        // Modules of Node that the engine answers for, only in a connector.
        let is_flabs = id == LIBRARY_NAME || id == CONNECTOR_NAME || is_in_the_engine(&id);
        let external = is_flabs.then_some(ResolvedExternal::Bool(true));
        // Always an answer. Without one, rolldown would look for the file by itself.
        Ok(Some(HookResolveIdOutput {
            external,
            ..HookResolveIdOutput::from_id(id)
        }))
    }

    async fn load(&self, _: SharedLoadPluginContext, args: &HookLoadArgs<'_>) -> HookLoadReturn {
        let (code, kind, side_effects) = self.0.load(args.id);
        Ok(Some(HookLoadOutput {
            code: code.into(),
            module_type: Some(kind),
            side_effects: Some(side_effects),
            ..HookLoadOutput::default()
        }))
    }
}

impl Shared {
    fn used(&self) -> std::sync::MutexGuard<'_, Used> {
        self.used
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn report(&self, problem: Problem) {
        self.used().problems.push(problem);
    }

    /// The module that an import means. Reports it if there is none.
    fn resolve(&self, importer: &str, specifier: &str) -> String {
        // The first module is Flab's own, or the one of a connector.
        if self.connector.as_deref() == Some(specifier) {
            return specifier.to_owned();
        }
        if importer == START {
            return match specifier {
                START | "/tool/main.ts" => specifier.to_owned(),
                other => self.in_library(other).unwrap_or(NOTHING.to_owned()),
            };
        }
        if let (Some(from), Some(library)) = (importer.strip_prefix(LIBRARY), &self.library) {
            let found = library.resolve(from, specifier);
            return found.map_or(NOTHING.to_owned(), |file| format!("{LIBRARY}{file}"));
        }
        let from = importer.strip_prefix(TOOL).unwrap_or(MAIN);
        match self.in_tool(from, specifier) {
            Ok(id) => id,
            Err((message, fix)) => {
                let line = self.line_of(from, specifier);
                self.report(problem(from, line, message, fix));
                NOTHING.to_owned()
            }
        }
    }

    fn in_library(&self, specifier: &str) -> Option<String> {
        let (_, file) = EXPORTS.iter().find(|(name, _)| *name == specifier)?;
        Some(match self.library {
            Some(_) => format!("{LIBRARY}{file}"),
            None => LIBRARY_NAME.to_owned(),
        })
    }

    /// The module that an import in a file of the tool means, or what is wrong with it.
    fn in_tool(&self, from: &str, specifier: &str) -> Result<String, (String, String)> {
        let wrong = |message: String, fix: &str| Err((message, fix.to_owned()));
        let kind = self.kind();
        if self.connector.is_some() {
            // The engine answers for these where the connector runs.
            if specifier == CONNECTOR_NAME || is_in_the_engine(specifier) {
                return Ok(specifier.to_owned());
            }
            if specifier == LIBRARY_NAME || specifier.starts_with("@forkline/flab-tool/") {
                return wrong(
                    format!("`{specifier}` is for a page, and a connector has none."),
                    "Import what you need from `@forkline/flab-connector`.",
                );
            }
        }
        if specifier == LIBRARY_NAME || specifier.starts_with("@forkline/flab-tool/") {
            return self.in_library(specifier).ok_or_else(|| {
                (
                    format!("There is no `{specifier}`."),
                    "Import it from `@forkline/flab-tool`.".to_owned(),
                )
            });
        }
        if specifier.contains(':') || specifier.starts_with("//") {
            return wrong(
                format!(
                    "`{specifier}` isn't a file of this {kind}. A {kind} can't load code from elsewhere."
                ),
                "Put the code in a file next to it, and import that with `./`.",
            );
        }
        if specifier.starts_with('/') {
            return wrong(
                format!(
                    "`{specifier}` is a full path, and a {kind} can only use files in its own folder."
                ),
                "Write the path from this file, beginning with `./`.",
            );
        }
        let relative = ["./", "../"]
            .iter()
            .any(|start| specifier.starts_with(start));
        if !relative && !matches!(specifier, "." | "..") {
            return wrong(
                format!("`{specifier}` is a package, and Flab doesn't install packages."),
                if self.connector.is_some() {
                    "For a file of this connector, begin with `./`. For a package, bundle it \
                     yourself into `dist/main.js`, leave `@forkline/flab-connector` out of the bundle, and name \
                     that file in `provides`."
                } else {
                    "For a file of this tool, begin with `./`. For a tool that needs packages, build \
                     it yourself into `dist/` and move `main.ts` to `src/main.ts`."
                },
            );
        }
        let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
        let Some(path) = join(folder, specifier) else {
            return wrong(
                format!("`{specifier}` is outside the {kind}'s folder."),
                &format!("Copy the file into the {kind}'s folder."),
            );
        };
        for candidate in candidates(&path) {
            match real_file(&self.root, &candidate) {
                Ok(_) => return Ok(format!("{TOOL}{candidate}")),
                Err(NotUsed::Missing) => {}
                Err(NotUsed::Hidden) => {
                    return wrong(
                        format!(
                            "`{specifier}` is hidden, because a name in its path begins with a dot."
                        ),
                        &format!("Flab never puts hidden files into a {kind}. Use another file."),
                    );
                }
                Err(NotUsed::LeadsOut) => {
                    return wrong(
                        format!("`{specifier}` is a link that leads out of the {kind}'s folder."),
                        &format!("Copy the file into the {kind}'s folder."),
                    );
                }
                Err(NotUsed::Unreadable(error)) => {
                    return wrong(
                        format!("`{specifier}` can't be read: {error}."),
                        "Check that you may read it.",
                    );
                }
            }
        }
        wrong(
            format!("There is no file `{specifier}`."),
            &format!("Check its name, and that it is in the {kind}'s folder."),
        )
    }

    fn kind(&self) -> &'static str {
        if self.connector.is_some() {
            "connector"
        } else {
            "tool"
        }
    }

    /// Where a file imports something. rolldown knows, but doesn't say it here.
    fn line_of(&self, file: &str, specifier: &str) -> Option<usize> {
        let text = fs::read_to_string(real_file(&self.root, file).ok()?).ok()?;
        let written = ['"', '\'', '`'].map(|quote| format!("{quote}{specifier}{quote}"));
        let has = |line: &str| written.iter().any(|written| line.contains(written));
        let imports = |line: &str| {
            ["import", "from", "require"]
                .iter()
                .any(|word| line.contains(word))
        };
        let lines: Vec<_> = (1..)
            .zip(text.lines())
            .filter(|(_, line)| has(line))
            .collect();
        let first = lines
            .iter()
            .find(|(_, line)| imports(line))
            .or(lines.first());
        first.map(|(number, _)| *number)
    }

    fn load(&self, id: &str) -> (String, ModuleType, HookSideEffects) {
        use HookSideEffects::{False, True};
        if id == START {
            let library = "import '@forkline/flab-tool/base.css'\nimport '@forkline/flab-tool'\n";
            let library = self.library.as_ref().map_or("", |_| library);
            let code = match &self.panel {
                None => "import '/tool/main.ts'\n".to_owned(),
                // As a text, because a name such as `__proto__` means something else in code.
                Some(panel) => format!(
                    "import {{ panel }} from '{PANEL}'\npanel(JSON.parse({}))\n",
                    json!(panel.to_string())
                ),
            };
            return (format!("{library}{code}"), ModuleType::Js, True);
        }
        if let (Some(file), Some(library)) = (id.strip_prefix(LIBRARY), &self.library) {
            let text = library.read(file).unwrap_or_else(|error| {
                self.report(problem(
                    MAIN,
                    None,
                    format!("Flab can't read its own library: {file}: {error}."),
                    "Install Flab again. In Flab's source, run `pnpm install` in `ui/`.",
                ));
                String::new()
            });
            // The same as `sideEffects` in its `package.json`. Its first file listens for the shell.
            return match file {
                "src/index.ts" => (text, ModuleType::Ts, True),
                "base.css" => (style(&text), ModuleType::Js, True),
                file if file.ends_with(".ts") => (text, ModuleType::Ts, False),
                _ => (text, ModuleType::Js, False),
            };
        }
        let nothing = ("module.exports = {}".to_owned(), ModuleType::Js, True);
        let Some(file) = id.strip_prefix(TOOL) else {
            return nothing;
        };
        match self.load_file(file) {
            Ok((text, kind)) => (text, kind, True),
            Err(problem) => {
                self.report(problem);
                nothing
            }
        }
    }

    fn load_file(&self, file: &str) -> Result<(String, ModuleType), Problem> {
        let real = real_file(&self.root, file).map_err(|why| {
            let (message, fix) = match why {
                NotUsed::LeadsOut => (
                    "This is a link that leads out of the tool's folder.".to_owned(),
                    "Copy the file instead.",
                ),
                NotUsed::Unreadable(error) => (
                    format!("This file can't be read: {error}."),
                    "Check that you may read it.",
                ),
                NotUsed::Missing | NotUsed::Hidden => (
                    "This file isn't there any more.".to_owned(),
                    "Save it again.",
                ),
            };
            problem(file, None, message, fix)
        })?;
        let unreadable = |error| {
            let message = format!("This file can't be read: {error}.");
            problem(file, None, message, "Check that you may read it.")
        };
        // Before reading it, so that a huge file costs nothing.
        let size = fs::metadata(&real).map_err(unreadable)?.len();
        {
            let mut used = self.used();
            used.files += 1;
            used.bytes += size;
            if used.files > MOST_FILES || used.bytes > LARGEST_SOURCE {
                return Err(problem(
                    file,
                    None,
                    format!(
                        "With this file, the {} is too large. Flab builds at most {MOST_FILES} \
                         files with {} MB together.",
                        self.kind(),
                        LARGEST_SOURCE / MB
                    ),
                    "Leave out large files.",
                ));
            }
        }
        let bytes = fs::read(&real).map_err(unreadable)?;
        let ending = Path::new(file).extension().and_then(|text| text.to_str());
        let image = match ending.unwrap_or_default() {
            "svg" => "image/svg+xml",
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "webp" => "image/webp",
            "avif" => "image/avif",
            "woff2" => "font/woff2",
            _ => "",
        };
        if !image.is_empty() {
            let url = format!("data:{image};base64,{}", BASE64_STANDARD.encode(bytes));
            return Ok((format!("export default {}", json!(url)), ModuleType::Js));
        }
        let text = String::from_utf8(bytes).map_err(|_| {
            problem(
                file,
                None,
                "This file isn't UTF-8 text.",
                "Save it with UTF-8 encoding.",
            )
        })?;
        let kind = match ending.unwrap_or_default() {
            "ts" | "mts" => ModuleType::Ts,
            "js" | "mjs" => ModuleType::Js,
            "json" => ModuleType::Json,
            "txt" | "md" | "csv" | "html" | "yaml" | "yml" => ModuleType::Text,
            "css" if self.connector.is_some() => {
                return Err(problem(
                    file,
                    None,
                    "A connector has no page, so it has no style.",
                    "Remove the import.",
                ));
            }
            "css" => {
                check_style(file, &text)?;
                return Ok((style(&text), ModuleType::Js));
            }
            "tsx" | "jsx" | "svelte" | "vue" => {
                return Err(problem(
                    file,
                    None,
                    "Flab can't build this file, because it needs a framework.",
                    "Build the tool yourself into `dist/`, and move `main.ts` to `src/main.ts`.",
                ));
            }
            _ => {
                return Err(problem(
                    file,
                    None,
                    "Flab doesn't know how to put this kind of file into a tool.",
                    "It can use TypeScript, JavaScript, CSS, JSON, text, images and WOFF2 fonts.",
                ));
            }
        };
        Ok((text, kind))
    }
}

/// The files that `path` can mean, as TypeScript and most bundlers read it.
fn candidates(path: &str) -> Vec<String> {
    let mut found = vec![path.to_owned()];
    // TypeScript lets you write the name that the file has after building.
    found.extend(path.strip_suffix(".js").map(|name| format!("{name}.ts")));
    let folder = path.is_empty();
    let endings = ENDINGS
        .iter()
        .filter(|ending| !folder || ending.starts_with('/'));
    found
        .extend(endings.map(|ending| format!("{path}{ending}").trim_start_matches('/').to_owned()));
    found
}

/// A module that adds a style to the page.
fn style(css: &str) -> String {
    format!(
        "const style = document.createElement('style')\nstyle.textContent = {}\n\
         document.head.append(style)\n",
        json!(css)
    )
}

/// A style can name other files, which wouldn't be there.
fn check_style(file: &str, css: &str) -> Result<(), Problem> {
    for (line, text) in (1..).zip(css.lines()) {
        if text.trim_start().starts_with("@import") {
            return Err(problem(
                file,
                Some(line),
                "`@import` doesn't work in a tool's style.",
                "Import the other style in `main.ts`.",
            ));
        }
        for (_, rest) in text
            .match_indices("url(")
            .map(|(at, _)| text.split_at(at + 4))
        {
            let address = rest.trim_start_matches([' ', '"', '\'']);
            if !address.starts_with("data:") && !address.starts_with('#') {
                return Err(problem(
                    file,
                    Some(line),
                    "`url()` can't name another file here.",
                    "Import the image in `main.ts`, which gives you its address, and set it from \
                     there.",
                ));
            }
        }
    }
    Ok(())
}
