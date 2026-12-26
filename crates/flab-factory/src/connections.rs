//! The connectors and connections of a Flab repository, together with the connectors inside Flab.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    added::is_added_name,
    command::Command,
    connector::{Connection, Connector, Setting, Side, check_connection_name},
    fields::read_file,
    problem::{Problem, Reporter},
    tool::{TOOL_FILE, check_tool_name},
};

macro_rules! inside {
    ($name:literal, $($file:literal),*) => {
        Inside {
            name: $name,
            about: include_str!(concat!("../../../connectors/", $name, "/extension.yaml")),
            files: &[$(($file, include_str!(concat!("../../../connectors/", $name, "/", $file)))),*],
        }
    };
}

struct Inside {
    name: &'static str,
    /// Its `extension.yaml`.
    about: &'static str,
    files: &'static [(&'static str, &'static str)],
}

/// Of one connector in TypeScript.
const MOST_FILES: usize = 500;
const LARGEST_CODE: u64 = 16_000_000;

/// Those that come with Flab.
const INSIDE: [Inside; 3] = [
    inside!("forgejo", "extension.yaml", "forgejo.ts", "main.ts"),
    inside!(
        "forkline",
        "extension.yaml",
        "about.ts",
        "change.ts",
        "forkline.ts",
        "routines.ts",
        "main.ts"
    ),
    inside!(
        "github",
        "extension.yaml",
        "github.ts",
        "main.ts",
        "pulls.graphql",
        "statuses.graphql",
        "tickets.graphql"
    ),
];

/// A connector and where it's from.
#[derive(Clone, Debug)]
pub struct Found {
    /// Nothing for one that is inside Flab.
    pub folder: Option<PathBuf>,
    pub connector: Result<Connector, Vec<Problem>>,
    /// The settings that are a file with a token in Flab's own connector of this name.
    pub tokens_inside: Vec<String>,
    /// Of an extension of somebody else: which one, and where it comes from.
    pub added: Option<String>,
}

/// A connector of an extension that a person added.
#[derive(Clone, Debug)]
pub struct AddedConnector {
    /// Such as `acme/tasks.forge`, which no folder in the Flab repository can have.
    pub name: String,
    pub folder: PathBuf,
    /// The name of the extension, which is put behind the title so that nobody takes it for Flab's.
    pub extension: String,
    /// The address, or the folder.
    pub from: String,
}

/// The same as [`connectors`], with those of others that the person added. None of them can take the
/// place of one of Flab's or of the person's.
pub fn connectors_with(flab: Option<&Path>, added: &[AddedConnector]) -> BTreeMap<String, Found> {
    let mut found = connectors(flab);
    for one in added.iter().filter(|one| is_added_name(&one.name)) {
        let mut connector = Connector::load(&one.folder);
        if let Ok(connector) = &mut connector {
            connector.title = format!("{} · {}", connector.title, one.extension);
        }
        found.insert(
            one.name.clone(),
            Found {
                folder: Some(one.folder.clone()),
                connector,
                tokens_inside: Vec::new(),
                added: Some(format!("{}, from {}", one.extension, one.from)),
            },
        );
    }
    found
}

/// The connectors by name. One in the Flab repository goes before the one inside Flab.
pub fn connectors(flab: Option<&Path>) -> BTreeMap<String, Found> {
    let mut found = BTreeMap::new();
    for Inside { name, about, files } in INSIDE {
        let names: Vec<_> = files.iter().map(|(name, _)| *name).collect();
        let file = Path::new("connectors").join(name).join(TOOL_FILE);
        let one = Found {
            folder: None,
            connector: Connector::parse(about, &file, &names),
            tokens_inside: Vec::new(),
            added: None,
        };
        found.insert(name.to_owned(), one);
    }
    let folder = flab.map(|flab| flab.join("connectors"));
    for path in folder.as_deref().map(entries).unwrap_or_default() {
        let name = name_of(&path);
        if !path.is_dir() {
            continue;
        }
        let mut connector = match check_tool_name(&name, &path) {
            Some(problem) => Err(vec![problem]),
            None => Connector::load(&path),
        };
        let inside = found
            .get(&name)
            .and_then(|one: &Found| one.connector.as_ref().ok());
        let mut tokens_inside = Vec::new();
        for (name, setting) in inside.into_iter().flat_map(|one| &one.settings) {
            if setting.secret.is_some() {
                tokens_inside.push(name.clone());
            }
            // What is about the person in Flab's own stays so in one that takes its place.
            let taken = connector.as_mut().ok().into_iter();
            for (_, other) in taken
                .flat_map(|one| &mut one.settings)
                .filter(|(other, _)| other == name)
            {
                other.yours |= setting.is_yours(name);
            }
        }
        let one = Found {
            folder: Some(path),
            connector,
            tokens_inside,
            added: None,
        };
        found.insert(name, one);
    }
    found
}

/// The files that a command of the connector with this name uses. An error is a message for people.
pub fn files_of(
    name: &str,
    folder: Option<&Path>,
    command: &Command,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let read = |file: &String| {
        let bytes = match folder {
            Some(folder) => fs::read(folder.join(file)).map_err(|error| error.to_string()),
            None => INSIDE
                .iter()
                .find(|inside| inside.name == name)
                .and_then(|inside| inside.files.iter().find(|(known, _)| known == file))
                .map(|(_, text)| text.as_bytes().to_vec())
                .ok_or_else(|| "it isn't inside Flab".to_owned()),
        };
        let bytes = bytes.map_err(|why| format!("{file} can't be read: {why}"));
        Ok((file.clone(), bytes?))
    };
    command.files.iter().map(read).collect()
}

/// All files of a connector in TypeScript, by name, without hidden ones and `node_modules`. They are
/// what a person sees before allowing it, and what is built and run. An error is a message for people.
pub fn code_files(name: &str, folder: Option<&Path>) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let Some(folder) = folder else {
        let inside = INSIDE.iter().find(|inside| inside.name == name);
        let files = inside.map(|inside| inside.files).unwrap_or_default();
        let files = files
            .iter()
            .map(|(file, text)| ((*file).to_owned(), text.as_bytes().to_vec()));
        return Ok(files.collect());
    };
    let root = folder
        .canonicalize()
        .map_err(|error| format!("The folder can't be read: {error}."))?;
    let mut files = BTreeMap::new();
    let (mut size, mut folders) = (0, vec![String::new()]);
    while let Some(within) = folders.pop() {
        let unreadable = |error| format!("{within} can't be read: {error}.");
        for entry in fs::read_dir(root.join(&within)).map_err(unreadable)? {
            let entry = entry.map_err(unreadable)?;
            let Some(file) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if file.starts_with('.') || file == "node_modules" {
                continue;
            }
            let file = match within.as_str() {
                "" => file,
                within => format!("{within}/{file}"),
            };
            // Not following a link, so a folder can't lead anywhere else or go round in circles.
            if entry.file_type().map_err(unreadable)?.is_dir() {
                folders.push(file);
                continue;
            }
            let real = root.join(&file).canonicalize();
            let real = real.map_err(|error| format!("{file} can't be read: {error}."))?;
            if !real.starts_with(&root) {
                return Err(format!("{file} is a link that leads out of the folder."));
            }
            // A pipe or a device would never end.
            if !real.is_file() {
                continue;
            }
            let bytes = fs::metadata(&real).map(|about| about.len());
            size += bytes.map_err(|error| format!("{file} can't be read: {error}."))?;
            if files.len() >= MOST_FILES || size > LARGEST_CODE {
                return Err(format!(
                    "The folder has more than {MOST_FILES} files or {} MB.",
                    LARGEST_CODE / 1_000_000
                ));
            }
            let bytes = fs::read(&real);
            let bytes = bytes.map_err(|error| format!("{file} can't be read: {error}."))?;
            files.insert(file, bytes);
        }
    }
    Ok(files)
}

/// Where a connection is written: in the Flab repository, or in the data folder for one's own side.
pub fn connection_file(folder: &Path, name: &str) -> PathBuf {
    folder.join("connections").join(format!("{name}.yaml"))
}

/// A connection by its two files.
#[derive(Clone, Debug)]
pub struct FoundConnection {
    /// What the shared file says, if there is one and it can be read.
    pub shared: Option<Side>,
    /// What the person's own file says, if there is one and it can be read.
    pub yours: Option<Side>,
    /// Both put together. A mistake in either file is one of the connection.
    pub merged: Result<Merged, Vec<Problem>>,
}

/// Both files of a connection, put together.
#[derive(Clone, Debug)]
pub struct Merged {
    /// Each value is the person's, otherwise the shared one, otherwise the usual one.
    pub connection: Connection,
    /// The person turned the shared one off for themselves.
    pub off: bool,
    /// Yours was laid over a shared one that isn't there any more, so it doesn't stand alone.
    pub gone: bool,
    /// Yours was made for another connector than the shared one uses now, so it isn't laid over.
    pub other: bool,
    /// Some value of the person's own is in it.
    pub own: bool,
    /// There is a shared file, which others can change.
    pub shared: bool,
    /// Values of the person's own that are a token's file for Flab, and that this connector would
    /// get as plain text. It isn't asked with them.
    pub made_plain: Vec<String>,
}

/// The connections of a Flab repository and of a data folder by name, each with its mistakes if it
/// has any.
pub fn connections(
    flab: Option<&Path>,
    data: Option<&Path>,
    connectors: &BTreeMap<String, Found>,
) -> BTreeMap<String, FoundConnection> {
    let names = |folder: Option<&Path>| {
        let folder = folder.map(|folder| folder.join("connections"));
        let files = folder.as_deref().map(entries).unwrap_or_default();
        let names = files.iter().filter_map(|file| {
            let name = name_of(file);
            name.strip_suffix(".yaml").map(str::to_owned)
        });
        names.collect::<Vec<_>>()
    };
    let mut all = names(flab);
    all.extend(names(data));
    all.sort();
    all.dedup();
    let known: Vec<_> = connectors.keys().map(String::as_str).collect();
    let find = |name: &str| connectors.get(name)?.connector.clone().ok();
    let found = all.into_iter().map(|name| {
        let file = |folder: Option<&Path>| {
            let file = connection_file(folder?, &name);
            file.symlink_metadata().is_ok().then_some(file)
        };
        let files = [file(flab), file(data)];
        let named = files.iter().flatten().next();
        let named = named.and_then(|file| check_connection_name(&name, file));
        let mut problems: Vec<_> = named.into_iter().collect();
        let [shared, yours] = [false, true].map(|is_yours| {
            let file = files[usize::from(is_yours)].as_deref()?;
            let mut report = Reporter::new(file);
            let read = match read_file(file, &mut report) {
                Some(text) => Side::parse(&text, file, is_yours, &known, find),
                None => Err(report.finish()),
            };
            match read {
                Ok((side, _)) => Some(side),
                Err(more) => {
                    problems.extend(more);
                    None
                }
            }
        });
        let merged = match problems.is_empty() {
            false => Err(problems),
            true => merge(&name, shared.as_ref(), yours.as_ref(), connectors).ok_or_else(Vec::new),
        };
        let one = FoundConnection {
            shared,
            yours,
            merged,
        };
        (name, one)
    });
    found.collect()
}

/// Nothing if there is neither, or if the connector can't be used.
pub fn merge(
    name: &str,
    shared: Option<&Side>,
    yours: Option<&Side>,
    connectors: &BTreeMap<String, Found>,
) -> Option<Merged> {
    let other = shared
        .zip(yours)
        .is_some_and(|(shared, yours)| shared.uses != yours.uses);
    // It holds whatever the shared file says by now.
    let off = shared.is_some() && yours.is_some_and(|one| one.off);
    // An account or a token's file for one tracker never reaches another.
    let yours = yours.filter(|_| !other);
    let uses = &shared.or(yours)?.uses;
    let found = connectors.get(uses)?;
    let connector = found.connector.as_ref().ok()?;
    let own = yours.map(|one| &one.settings);
    let made_plain = found.tokens_inside.iter().filter(|name| {
        let is_token = |(known, one): &(String, Setting)| known == *name && one.secret.is_some();
        own.is_some_and(|own| own.get(*name).is_some_and(|value| !value.is_empty()))
            && !connector.settings.iter().any(is_token)
    });
    let mut given = shared.map(|one| one.settings.clone()).unwrap_or_default();
    given.extend(yours.into_iter().flat_map(|one| one.settings.clone()));
    let title = yours.and_then(|one| one.title.clone());
    let title = title.or_else(|| shared.and_then(|one| one.title.clone()));
    let gone = shared.is_none() && title.is_none();
    let title = title.unwrap_or_else(|| name.to_owned());
    Some(Merged {
        connection: Connection::of(uses.clone(), title, &given, connector),
        off,
        gone,
        other,
        own: own.is_some_and(|own| !own.is_empty()),
        shared: shared.is_some(),
        made_plain: made_plain.cloned().collect(),
    })
}

/// Reads the text of a connection. `file` is only for messages.
pub fn parse_connection(
    text: &str,
    file: &Path,
    connectors: &BTreeMap<String, Found>,
) -> Result<Connection, Vec<Problem>> {
    let known: Vec<_> = connectors.keys().map(String::as_str).collect();
    Connection::parse(text, file, &known, |name| {
        connectors.get(name)?.connector.clone().ok()
    })
}

/// What is in a folder, sorted and without what is hidden.
fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut paths: Vec<_> = entries
        .map(|entry| entry.path())
        .filter(|path| !name_of(path).starts_with('.'))
        .collect();
    paths.sort();
    paths
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
