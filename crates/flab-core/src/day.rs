//! The person's own file of a day, which Flab only ever reads. See
//! `docs/decisions/0019-today.md#the-daily-file`.
//!
//! It is private. So nothing here is kept, and there are two answers: [`Day`] for tools, with the
//! few lines that Flab understands and no path, and [`DayFile`] for the person, about the file itself.

use std::env;
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use jiff::civil::{Date, Time};
use jiff::{ToSpan, Zoned};
use serde::{Deserialize, Serialize};

use crate::model::Ref;
use crate::tickets::clean;
use crate::{Core, Result, When};

pub const KIND: &str = "flab/day";
/// Nobody writes more than this by hand in a day.
const LARGEST: u64 = 1024 * 1024;
const MOST_ENTRIES: usize = 200;
const MOST_TASKS: usize = 500;
const LONGEST_LINE: usize = 300;
/// A file that changed this recently is probably still being written.
const SETTLED: Duration = Duration::from_millis(50);
const TRIES: usize = 5;

/// `daily_file` in `settings.json`. One line is enough.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum DailyFile {
    Path(String),
    /// For someone who uses other words as headings.
    Named(Named),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Named {
    path: String,
    #[serde(default = "agenda")]
    agenda: String,
    #[serde(default = "tasks")]
    tasks: String,
}

impl DailyFile {
    /// The path, with `{year}` and the like in it.
    pub(crate) fn pattern(&self) -> &str {
        match self {
            Self::Path(path) => path,
            Self::Named(named) => &named.path,
        }
    }
}

fn agenda() -> String {
    "Agenda".to_owned()
}

fn tasks() -> String {
    "Tasks".to_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// The setting isn't there.
    Unset,
    /// There is no file for this day.
    Missing,
    /// There is one, and Flab can't use it. `problem` says why.
    Unreadable,
    Ready,
}

/// What a tool gets. It never says where the file is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Day {
    #[serde(rename = "ref")]
    reference: Ref,
    date: Date,
    state: State,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<&'static str>,
    #[serde(flatten)]
    lines: Lines,
}

/// The lines that Flab understands.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct Lines {
    /// By their time.
    agenda: Vec<Entry>,
    /// In the order of the file.
    tasks: Vec<Task>,
    /// Whether the file has a heading for each of the two.
    has_agenda: bool,
    has_tasks: bool,
    /// How many are missing here, because there are too many.
    left_out: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Entry {
    title: String,
    start: When,
    #[serde(skip_serializing_if = "Option::is_none")]
    end: Option<When>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct Task {
    /// The same one as long as the day and the words are the same.
    #[serde(rename = "ref")]
    reference: Ref,
    title: String,
    done: bool,
}

/// What only the person sees.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DayFile {
    date: Date,
    state: State,
    /// Where to write the setting.
    settings: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    /// Where the file really is, if a link leads there.
    #[serde(skip_serializing_if = "Option::is_none")]
    leads_to: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
}

/// One look at the file.
struct Look {
    path: Option<PathBuf>,
    leads_to: Option<PathBuf>,
    text: std::result::Result<String, Trouble>,
}

struct Trouble {
    state: State,
    /// Without a path, because tools get it too.
    problem: Option<&'static str>,
    /// Only for the person.
    more: Option<String>,
}

impl Trouble {
    fn unreadable(problem: &'static str) -> Self {
        Self {
            state: State::Unreadable,
            problem: Some(problem),
            more: None,
        }
    }

    fn missing(more: Option<String>) -> Self {
        Self {
            state: State::Missing,
            problem: None,
            more,
        }
    }
}

impl Core {
    /// What Flab understands of the person's file for today, where today is that of `now`.
    pub fn day(&self, now: &Zoned) -> Day {
        let (setting, look) = self.look_at_day(now);
        let (state, problem, lines) = match look.text {
            Ok(text) => (State::Ready, None, read_lines(&text, &setting, now)),
            Err(trouble) => (trouble.state, trouble.problem, Lines::default()),
        };
        Day {
            reference: Ref::local(KIND, now.date().to_string()),
            date: now.date(),
            state,
            problem,
            lines,
        }
    }

    /// Where that file is and what is wrong with it, for the person.
    pub fn day_file(&self, now: &Zoned) -> DayFile {
        let (_, look) = self.look_at_day(now);
        let (state, problem) = match look.text {
            Ok(_) => (State::Ready, None),
            Err(trouble) => {
                let problem = trouble.more.or(trouble.problem.map(str::to_owned));
                (trouble.state, problem)
            }
        };
        DayFile {
            date: now.date(),
            state,
            settings: self.data().join("settings.json"),
            path: look.path,
            leads_to: look.leads_to,
            problem,
        }
    }

    fn look_at_day(&self, now: &Zoned) -> (Named, Look) {
        let nothing = |trouble| {
            let look = Look {
                path: None,
                leads_to: None,
                text: Err(trouble),
            };
            let none = Named {
                path: String::new(),
                agenda: agenda(),
                tasks: tasks(),
            };
            (none, look)
        };
        let settings = match self.settings() {
            Ok(settings) => settings,
            Err(error) => {
                let mut trouble = Trouble::unreadable("Flab can't read its settings");
                trouble.more = Some(error.to_string());
                return nothing(trouble);
            }
        };
        let setting = match settings.daily_file {
            Some(DailyFile::Named(setting)) => setting,
            Some(DailyFile::Path(path)) => Named {
                path,
                agenda: agenda(),
                tasks: tasks(),
            },
            None => {
                return nothing(Trouble {
                    state: State::Unset,
                    problem: None,
                    more: None,
                });
            }
        };
        let home = env::var_os("HOME").map(PathBuf::from);
        let look = match path_of(&setting.path, now.date(), home.as_deref()) {
            Ok(path) => look_at(path, &setting.path),
            Err(message) => {
                let mut trouble =
                    Trouble::unreadable("the setting `daily_file` isn't a usable path");
                trouble.more = Some(message);
                Look {
                    path: None,
                    leads_to: None,
                    text: Err(trouble),
                }
            }
        };
        (setting, look)
    }
}

/// The path of a day. It is a full one, and says itself where it goes.
pub(crate) fn path_of(
    pattern: &str,
    date: Date,
    home: Option<&Path>,
) -> std::result::Result<PathBuf, String> {
    let example = "Write it like `~/notes/{year}/{month}/{day}.md`";
    let filled = pattern
        .replace("{year}", &format!("{:04}", date.year()))
        .replace("{month}", &format!("{:02}", date.month()))
        .replace("{day}", &format!("{:02}", date.day()));
    if filled.contains(['{', '}']) {
        return Err(format!(
            "`daily_file` can have {{year}}, {{month}} and {{day}}, and nothing else in braces. \
             {example}"
        ));
    }
    let path = match (filled.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => {
            // Only links below the home folder are worth a word.
            let home = home.canonicalize().unwrap_or_else(|_| home.to_owned());
            home.join(rest)
        }
        _ => PathBuf::from(filled),
    };
    if !path.is_absolute() {
        return Err(format!(
            "`daily_file` has to begin with `/` or `~/`. {example}"
        ));
    }
    let goes_up = |part: Component| matches!(part, Component::ParentDir);
    if path.components().any(goes_up) {
        return Err(format!(
            "`daily_file` can't have `..`, so that it says itself where it goes. {example}"
        ));
    }
    Ok(path)
}

fn look_at(path: PathBuf, pattern: &str) -> Look {
    let real = path.canonicalize();
    let text = match &real {
        Ok(real) => read_settled(real, &mut || ()),
        Err(error) => Err(why_not(error, &path, pattern)),
    };
    let leads_to = real.ok().filter(|real| *real != path);
    Look {
        path: Some(path),
        leads_to,
        text,
    }
}

fn why_not(error: &io::Error, path: &Path, pattern: &str) -> Trouble {
    match error.kind() {
        io::ErrorKind::NotFound if fs::symlink_metadata(path).is_ok() => {
            Trouble::unreadable("it is a link to something that isn't there")
        }
        io::ErrorKind::NotFound => {
            // The folder that is the same every day. If it's gone, no file will ever be there.
            let changing = pattern.split('/').skip_while(|part| !part.contains('{'));
            let folder = path.ancestors().nth(changing.count().max(1));
            let gone = folder.filter(|folder| !folder.exists());
            Trouble::missing(gone.map(|gone| format!("there is no folder {}", gone.display())))
        }
        io::ErrorKind::PermissionDenied => Trouble::unreadable("Flab isn't allowed to read it"),
        _ => Trouble::unreadable("it can't be read"),
    }
}

/// Reads a file that an editor may be writing at the same time. `between` runs after each reading,
/// for the tests.
fn read_settled(path: &Path, between: &mut dyn FnMut()) -> std::result::Result<String, Trouble> {
    let failed = |error: io::Error| why_not(&error, path, "");
    let stamp = |about: &Metadata| (about.len(), about.modified().ok());
    for _ in 0..TRIES {
        let before = fs::metadata(path).map_err(failed)?;
        // Opening something else, such as a pipe, could wait for ever.
        if !before.is_file() {
            return Err(Trouble::unreadable("it isn't a file"));
        }
        if before.len() > LARGEST {
            return Err(Trouble::unreadable("it is larger than 1 MB"));
        }
        let age = before.modified().ok();
        let age = age.and_then(|changed| SystemTime::now().duration_since(changed).ok());
        if let Some(left) = age.and_then(|age| SETTLED.checked_sub(age)) {
            sleep(left);
        }
        let mut bytes = Vec::new();
        let file = File::open(path).map_err(failed)?;
        let mut part = file.take(LARGEST + 1);
        part.read_to_end(&mut bytes).map_err(failed)?;
        between();
        let after = fs::metadata(path).map_err(failed)?;
        if stamp(&before) != stamp(&after) || bytes.len() as u64 != after.len() {
            continue;
        }
        return String::from_utf8(bytes).map_err(|_| Trouble::unreadable("it isn't text in UTF-8"));
    }
    Err(Trouble::unreadable("something keeps writing it"))
}

/// Only what is below the two headings, and there only lines that begin with a time or a checkbox.
fn read_lines(text: &str, names: &Named, now: &Zoned) -> Lines {
    #[derive(Clone, Copy)]
    enum Section {
        Agenda,
        Tasks,
    }
    let mut lines = Lines::default();
    let mut section: Option<(Section, usize)> = None;
    let mut fence: Option<&str> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if let Some(mark) = fence {
            if line.starts_with(mark) {
                fence = None;
            }
            continue;
        }
        fence = ["```", "~~~"]
            .into_iter()
            .find(|mark| line.starts_with(mark));
        if let Some((level, name)) = heading(line) {
            if same(name, &names.agenda) {
                section = Some((Section::Agenda, level));
                lines.has_agenda = true;
            } else if same(name, &names.tasks) {
                section = Some((Section::Tasks, level));
                lines.has_tasks = true;
            } else if section.is_some_and(|(_, above)| level <= above) {
                section = None;
            }
            continue;
        }
        match section {
            Some((Section::Agenda, _)) => {
                let Some(entry) = entry(line, now) else {
                    continue;
                };
                if lines.agenda.len() < MOST_ENTRIES {
                    lines.agenda.push(entry);
                } else {
                    lines.left_out += 1;
                }
            }
            Some((Section::Tasks, _)) => {
                let Some((done, title)) = item(line).and_then(checkbox) else {
                    continue;
                };
                let title = short(title);
                if title.is_empty() {
                    continue;
                }
                if lines.tasks.len() < MOST_TASKS {
                    let id = format!("{}/{title}", now.date());
                    let reference = Ref::local(KIND, id);
                    lines.tasks.push(Task {
                        reference,
                        title,
                        done,
                    });
                } else {
                    lines.left_out += 1;
                }
            }
            None => {}
        }
    }
    let zone = now.time_zone();
    lines.agenda.sort_by_key(|entry| entry.start.start(zone));
    lines
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.bytes().take_while(|byte| *byte == b'#').count();
    let name = line.get(level..)?;
    ((1..=6).contains(&level) && name.starts_with([' ', '\t']))
        .then(|| (level, name.trim().trim_end_matches('#').trim()))
}

fn same(name: &str, wanted: &str) -> bool {
    let plain = |text: &str| {
        let text = text.trim().trim_start_matches('#').trim();
        text.trim_end_matches(':').to_lowercase()
    };
    plain(name) == plain(wanted)
}

/// What comes after the sign of a list.
fn item(line: &str) -> Option<&str> {
    let after = line.strip_prefix(['-', '*', '+']).or_else(|| {
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        let after = line.get(digits..)?;
        (digits > 0)
            .then(|| after.strip_prefix(['.', ')']))
            .flatten()
    })?;
    after.starts_with([' ', '\t']).then(|| after.trim_start())
}

/// Signs that Flab doesn't know, such as `[>]`, mean something to the person, so nothing is guessed.
fn checkbox(text: &str) -> Option<(bool, &str)> {
    let done = match text.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let title = text.get(3..)?;
    title.starts_with([' ', '\t']).then(|| (done, title.trim()))
}

/// `10:00 Standup`, `- 9:30-10:15 Review` or `4:30 pm: Call Kim`.
fn entry(line: &str, now: &Zoned) -> Option<Entry> {
    let text = item(line).unwrap_or(line);
    let text = checkbox(text).map_or(text, |(_, text)| text);
    let text = text.trim_start_matches(['*', '_', '`']);
    let (start, text) = time(text)?;
    let after = text.trim_start();
    let until = ["-", "–", "—", "to ", "until "]
        .into_iter()
        .find_map(|sign| time(after.strip_prefix(sign)?.trim_start()));
    let (end, text) = until.map_or((None, text), |(end, text)| (Some(end), text));
    if text.starts_with(char::is_alphanumeric) {
        return None;
    }
    let between = |c: char| c.is_whitespace() || "*_`:-–—|,".contains(c);
    let title = short(text.trim_start_matches(between));
    if title.is_empty() {
        return None;
    }
    let on = |date: Date, time: Time| {
        let zone = now.time_zone().clone();
        // A time that the change of the clocks skips is an hour later, as calendars do it.
        date.to_datetime(time).to_zoned(zone).ok().map(When::Moment)
    };
    let today = now.date();
    let end = end.and_then(|end| {
        let day = if end < start {
            today.checked_add(1.day()).ok()?
        } else {
            today
        };
        on(day, end)
    });
    Some(Entry {
        title,
        start: on(today, start)?,
        end,
    })
}

/// A time at the beginning, and what comes after it.
fn time(text: &str) -> Option<(Time, &str)> {
    let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
    let hours = digits(text);
    let after = text.get(hours..)?.strip_prefix(':')?;
    if !(1..=2).contains(&hours) || digits(after) != 2 {
        return None;
    }
    let mut hour: i8 = text[..hours].parse().ok()?;
    let minute: i8 = after[..2].parse().ok()?;
    let mut rest = &after[2..];
    let word = rest.trim_start();
    let half = word.get(..2).map(str::to_lowercase);
    if let Some(half) = half.filter(|half| half == "am" || half == "pm")
        && !word[2..].starts_with(char::is_alphanumeric)
    {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if half == "pm" { 12 } else { 0 };
        rest = &word[2..];
    }
    Some((Time::new(hour, minute, 0, 0).ok()?, rest))
}

fn short(text: &str) -> String {
    let text = clean(text.trim(), false);
    match text.char_indices().nth(LONGEST_LINE) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// `today` is the only day there is, so that nobody reads the others.
pub fn check_id(id: &str, now: &Zoned) -> Result<()> {
    if id == "today" || id == now.date().to_string() {
        return Ok(());
    }
    Err(crate::Error::NotFound(
        "Flab only reads the file of today".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    fn now(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    fn morning() -> Zoned {
        now("2026-12-24T08:00[Europe/Madrid]")
    }

    fn names() -> Named {
        serde_json::from_str(r#"{ "path": "~/x" }"#).unwrap()
    }

    fn agenda_of(text: &str) -> Vec<String> {
        let lines = read_lines(&format!("# Agenda\n{text}"), &names(), &morning());
        let clock = |when: &When| match when {
            When::Moment(at) => at.strftime("%d %H:%M").to_string(),
            When::Day(_) => unreachable!(),
        };
        let words = |entry: &Entry| {
            let end = entry.end.as_ref().map(|end| format!("-{}", clock(end)));
            format!(
                "{}{} {}",
                clock(&entry.start),
                end.unwrap_or_default(),
                entry.title
            )
        };
        lines.agenda.iter().map(words).collect()
    }

    #[test]
    fn it_reads_two_sections_in_any_order_and_nothing_else() {
        let text = "\u{feff}Private: 09:00 I feel tired\n- [ ] Not a task for Flab\n\
            ## TASKS:\r\n- [ ] Fix the **rounding**\r\n  * [x] Call Kim\r\n1. [X] Renew\r\n- [>] Moved\r\n- plain\r\n\
            ### Later\n- [ ] Still a task\n\
            ## Diary\n10:32 Talked with Ana\n- [ ] Secret\n\
            # Agenda\n10:00 Standup\n```\n11:00 In some code\n# Tasks\n```\nWhatever\n9:30 Before it\n";
        let lines = read_lines(text, &names(), &morning());
        let tasks: Vec<_> = lines
            .tasks
            .iter()
            .map(|t| (t.title.as_str(), t.done))
            .collect();
        assert_eq!(
            tasks,
            [
                ("Fix the **rounding**", false),
                ("Call Kim", true),
                ("Renew", true),
                ("Still a task", false)
            ]
        );
        assert_eq!(lines.tasks[1].reference.id, "2026-12-24/Call Kim");
        let agenda: Vec<_> = lines.agenda.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(agenda, ["Before it", "Standup"]);
        assert!(lines.has_agenda && lines.has_tasks);
        assert_eq!(read_lines("", &names(), &morning()), Lines::default());
    }

    #[test]
    fn the_headings_can_have_other_names() {
        let json = r###"{ "path": "/x", "agenda": "## Termine", "tasks": "Aufgaben" }"###;
        let DailyFile::Named(names) = serde_json::from_str(json).unwrap() else {
            panic!("it has names")
        };
        let text = "# termine\n10:00 Zahnarzt\n# Tasks\n- [ ] No\n# Aufgaben\n- [ ] Ja\n";
        let lines = read_lines(text, &names, &morning());
        assert_eq!(lines.agenda[0].title, "Zahnarzt");
        assert_eq!(lines.tasks.len(), 1);
        assert_eq!(lines.tasks[0].title, "Ja");
    }

    #[test]
    fn times_are_times_and_not_texts() {
        let found = agenda_of(
            "14:00 Third\n- 9:30 - 10:15 Review\n* **10:00** Standup\n4:30 pm: Call Kim\n\
             23:30–00:15 Release\n- [ ] 12:00 am Midnight\n12:00-13:00 Lunch",
        );
        assert_eq!(
            found,
            [
                "24 00:00 Midnight",
                "24 09:30-24 10:15 Review",
                "24 10:00 Standup",
                "24 12:00-24 13:00 Lunch",
                "24 14:00 Third",
                "24 16:30 Call Kim",
                "24 23:30-25 00:15 Release",
            ]
        );
        for line in [
            "25:00 No",
            "10:75 No",
            "10:0 No",
            "100:00 No",
            "10:00",
            "13:00 pm No",
            "10:000 No",
            "10:00th No",
            "Standup 10:00",
            "é10:00 No",
            "10",
            "",
        ] {
            assert_eq!(agenda_of(line), [""; 0], "{line}");
        }
    }

    #[test]
    fn a_time_is_one_where_the_person_is() {
        let text = "# Agenda\n02:30 In the gap\n03:00 After it\n";
        let start = |at: &str| {
            let lines = read_lines(text, &names(), &now(at));
            lines.agenda[0].start.to_string()
        };
        // On this day, the clocks go from 2:00 to 3:00.
        assert_eq!(
            start("2026-03-29T08:00[Europe/Madrid]"),
            "2026-03-29T03:00:00+02:00[Europe/Madrid]"
        );
        assert_eq!(
            start("2026-03-29T08:00[Asia/Tokyo]"),
            "2026-03-29T02:30:00+09:00[Asia/Tokyo]"
        );
    }

    #[test]
    fn a_day_has_its_own_path() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path().canonicalize().unwrap();
        let path = |pattern: &str| path_of(pattern, "2026-01-05".parse().unwrap(), Some(&home));
        assert_eq!(
            path("~/notes/{year}/{month}/{day}.md").unwrap(),
            home.join("notes/2026/01/05.md")
        );
        let full = path("/n/{year}-{month}-{day} {year}.md").unwrap();
        assert_eq!(full, Path::new("/n/2026-01-05 2026.md"));
        for (pattern, why) in [
            ("notes/{day}.md", "has to begin with"),
            ("~someone/{day}.md", "has to begin with"),
            ("~/notes/../.ssh/{day}", "can't have `..`"),
            ("~/{week}.md", "nothing else in braces"),
            ("", "has to begin with"),
        ] {
            assert!(path(pattern).unwrap_err().contains(why), "{pattern}");
        }
    }

    #[test]
    fn files_that_cannot_be_used_say_why() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path().canonicalize().unwrap();
        let look =
            |name: &str| look_at(folder.join(name), &format!("{}/{{day}}", folder.display()));
        let problem = |name: &str| look(name).text.err().and_then(|trouble| trouble.problem);

        assert!(
            look("none")
                .text
                .is_err_and(|trouble| trouble.state == State::Missing && trouble.more.is_none())
        );
        let gone = look_at(folder.join("a/b/24.md"), "/x/a/{year}/{day}.md");
        let gone = gone.text.unwrap_err().more.unwrap();
        assert!(gone.ends_with("/a"), "{gone}");

        fs::write(folder.join("latin"), b"# Agenda\n10:00 Caf\xe9\n").unwrap();
        assert_eq!(problem("latin"), Some("it isn't text in UTF-8"));
        fs::write(folder.join("huge"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
        assert_eq!(problem("huge"), Some("it is larger than 1 MB"));
        fs::create_dir(folder.join("folder")).unwrap();
        assert_eq!(problem("folder"), Some("it isn't a file"));
        symlink(folder.join("nowhere"), folder.join("broken")).unwrap();
        assert_eq!(
            problem("broken"),
            Some("it is a link to something that isn't there")
        );

        // A link is followed, and said.
        fs::write(folder.join("real"), "# Agenda\n").unwrap();
        symlink(folder.join("real"), folder.join("link")).unwrap();
        let link = look("link");
        assert_eq!(link.text.ok().as_deref(), Some("# Agenda\n"));
        assert_eq!(link.leads_to, Some(folder.join("real")));
        assert_eq!(look("real").leads_to, None);
    }

    #[test]
    fn a_file_that_changes_while_it_is_read_is_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("day.md");
        fs::write(&path, "half").unwrap();
        let mut times = 0;
        let text = read_settled(&path, &mut || {
            times += 1;
            if times == 1 {
                fs::write(&path, "all of it").unwrap();
            }
        });
        assert_eq!(text.ok().as_deref(), Some("all of it"));
        assert_eq!(times, 2);

        let mut times = 0;
        let never = read_settled(&path, &mut || {
            times += 1;
            fs::write(&path, "x".repeat(times)).unwrap();
        });
        let problem = never.err().and_then(|trouble| trouble.problem);
        assert_eq!(problem, Some("something keeps writing it"));
    }

    #[test]
    fn thousands_of_lines_are_cut_and_counted() {
        let mut text = String::from("# Tasks\n");
        for n in 0..3_000 {
            text += &format!("- [ ] Task {n} {}\n", "x".repeat(1_000));
        }
        text += "# Agenda\n";
        text += &"10:00 Again\n".repeat(300);
        let lines = read_lines(&text, &names(), &morning());
        assert_eq!((lines.tasks.len(), lines.agenda.len()), (500, 200));
        assert_eq!(lines.left_out, 2_600);
        assert_eq!(lines.tasks[0].title.chars().count(), 301);
        let hostile = read_lines("# Tasks\n- [ ] a\u{202e}b\u{7}c\n", &names(), &morning());
        assert_eq!(hostile.tasks[0].title, "a\u{fffd}b\u{fffd}c");
    }
}
