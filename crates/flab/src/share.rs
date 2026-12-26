//! `flab share`: a folder of your own tools and connectors to give away, after you saw what would be
//! public. See `docs/decisions/0072-what-an-extension-is-made-of.md#sharing`.

use std::fmt::Write as _;
use std::io::{self, IsTerminal as _, Write as _};
use std::path::PathBuf;
use std::process::ExitCode;

use flab_core::Core;
use flab_core::tools::{Author, Licence, ShareAnswer, ShareQuestion, ShareRequest};
use flab_runner::asker::Asker;

use crate::added::{known, said_yes, visibly};
use crate::output::{print, print_json};

/// Make a folder of your own tools and connectors to give away. Flab sends nothing anywhere
#[derive(clap::Args)]
pub struct Args {
    /// Such as tools/board, connectors/forge or workspaces/mine. None lists what there is
    what: Vec<String>,
    /// A new or empty folder. The usual one is next to your Flab repository
    #[arg(long)]
    to: Option<PathBuf>,
    /// Who the one commit is by, such as "Ada <ada@example.com>". The usual one is what Git says
    #[arg(long)]
    author: Option<String>,
    /// The name of the licence that you choose, such as MIT
    #[arg(long)]
    licence: Option<String>,
    /// A file with the whole text of that licence
    #[arg(long, requires = "licence")]
    licence_file: Option<PathBuf>,
    /// Print the result as JSON, without the texts of the files. Nothing is written
    #[arg(long)]
    json: bool,
}

pub async fn run(core: &Core, args: Args) -> anyhow::Result<ExitCode> {
    let tools = known(core)?;
    let by = Asker::command();
    if args.what.is_empty() {
        let listed = tools.can_share(&by).await?;
        if args.json {
            print_json(&listed)?;
        } else {
            let mut text = String::new();
            for one in &listed.can {
                let _ = writeln!(text, "{:<28} {}", one.what, one.title);
            }
            print(&format!(
                "{text}\nShare with: flab share <name>...\n{}\n",
                listed.not_yet
            ))?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    let author = args.author.as_deref().map(read_author).transpose()?;
    let licence = match args.licence {
        Some(name) => Some(Licence {
            name,
            text: args.licence_file.map(std::fs::read_to_string).transpose()?,
        }),
        None => None,
    };
    let to = args.to.map(std::path::absolute).transpose()?;
    let mut request = ShareRequest {
        what: args.what,
        to: to.map(|to| to.to_string_lossy().into_owned()),
        licence,
        author,
        agree: None,
    };
    loop {
        match tools.give_away(request, &by).await? {
            ShareAnswer::Broken { problems } => {
                if args.json {
                    print_json(&serde_json::json!({"result": "broken", "problems": problems}))?;
                } else {
                    let text: String = problems.iter().map(|one| format!("{one}\n")).collect();
                    print(&format!("{}\nNothing is written.\n", visibly(&text)))?;
                }
                return Ok(ExitCode::FAILURE);
            }
            ShareAnswer::Done {
                folder,
                commit,
                push,
            } => {
                let commands: String = push.iter().map(|one| format!("  {one}\n")).collect();
                print(&format!(
                    "Made {} with one commit, {}.\nFlab sent nothing. To make it public:\n{commands}",
                    folder.display(),
                    &commit[..12]
                ))?;
                return Ok(ExitCode::SUCCESS);
            }
            ShareAnswer::Asks { question } => {
                if args.json {
                    let mut value = serde_json::to_value(&question)?;
                    let files = value["files"].as_array_mut();
                    for file in files.into_iter().flatten() {
                        file.as_object_mut().map(|file| file.remove("text"));
                    }
                    print_json(&serde_json::json!({"result": "asks", "question": value}))?;
                    return Ok(ExitCode::FAILURE);
                }
                print(&visibly(&shown(&question)))?;
                if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                    print("Nothing is written. Run this in a terminal, where you can answer.\n")?;
                    return Ok(ExitCode::FAILURE);
                }
                let looked = match question.places.len() {
                    0 => String::new(),
                    places => format!("Did you look at each of the {places} places above? "),
                };
                print(&format!("{looked}Make the folder? [y/N] "))?;
                io::stdout().flush()?;
                if !said_yes().await? {
                    print("Nothing is written.\n")?;
                    return Ok(ExitCode::FAILURE);
                }
                // If something is different by now, this asks again.
                request = serde_json::from_value(question.again.clone())?;
            }
        }
    }
}

fn read_author(text: &str) -> anyhow::Result<Author> {
    let read = text.trim().strip_suffix('>');
    let read = read.and_then(|text| text.split_once('<'));
    let (name, email) = read.ok_or_else(|| {
        anyhow::anyhow!("write the author as \"Name <name@example.com>\", with both")
    })?;
    Ok(Author {
        name: name.trim().to_owned(),
        email: email.trim().to_owned(),
    })
}

/// Everything but the texts of the files, which are the person's own.
fn shown(question: &ShareQuestion) -> String {
    let mut text = "These files become public:\n".to_owned();
    for file in &question.files {
        let _ = writeln!(text, "  {} ({} bytes)", file.path, file.size);
    }
    for (path, why) in &question.left_out {
        let _ = writeln!(text, "Left out: {path}, because it {why}.");
    }
    if question.places.is_empty() {
        text += "\nThe search found nothing to look at.\n";
    } else {
        text += "\nLook at each of these:\n";
        for place in &question.places {
            let line = place.line.map_or(String::new(), |line| format!(":{line}"));
            let _ = writeln!(text, "  {}{line} {}", place.file, place.why);
        }
    }
    let _ = writeln!(text, "{}\n", question.search);
    for says in &question.says {
        let _ = writeln!(text, "{says}");
    }
    let _ = writeln!(text, "\nThe folder: {}", question.to.display());
    text
}
