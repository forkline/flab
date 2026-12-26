//! Finds the date in a line such as "Fix the rounding tomorrow at 10". See `docs/experiments/0015`.
//!
//! It looks only where a date is likely to be about the work and not a part of it: at the end, or at
//! the start with a comma or a colon after it. If the words can mean two things, there is no date,
//! only the reason. English only.

use jiff::civil::{Date, Time, Weekday};
use jiff::{ToSpan, Unit, Zoned, ZonedRound};
use serde::Serialize;

use crate::when::{self, When};
use crate::{Core, Result};

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
const NUMBERS: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];
/// Before a date, these tie it to the work: "the report for Monday", "move it to Friday".
const TIES: [&str; 35] = [
    "a", "about", "after", "and", "are", "at", "before", "between", "by", "due", "each", "every",
    "for", "from", "in", "is", "last", "like", "my", "next", "of", "or", "our", "past", "since",
    "than", "the", "this", "till", "to", "until", "versus", "vs", "was", "with",
];
/// They start a part of the sentence that the date may belong to: "fix what broke on Monday".
const CLAUSES: [&str; 10] = [
    "that", "what", "when", "where", "which", "who", "whose", "why", "if", "because",
];
/// A date without a year means the next one, unless that is further away than this.
const FAR: i32 = 183;

/// What Flab made of a line. Whoever wrote it can correct each part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Understood {
    /// The line without the words for the date. Empty if there was nothing else.
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look_again: Option<When>,
    /// The words that were taken for the date. If they weren't clear, they are still in the text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_words: Option<String>,
    /// Why there is no date, although some words look like one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unclear: Option<String>,
}

impl Core {
    /// Finds the date in a line such as "Fix the rounding tomorrow at 10", for someone in this time
    /// zone. Changes nothing: whoever asks shows it, and then creates the item with the result.
    pub fn read_line(&self, line: &str, time_zone: Option<&str>) -> Result<Understood> {
        Ok(read(line, &when::now(time_zone)?))
    }
}

type Found<T> = std::result::Result<T, String>;

/// `now` also says in which time zone the person is. Only the first line can have a date.
pub fn read(text: &str, now: &Zoned) -> Understood {
    let text = text.trim();
    let line = text.lines().next().unwrap_or_default();
    let words = split(line);
    let as_it_is = |date_words: Option<&str>, unclear: Option<String>| Understood {
        text: text.to_owned(),
        look_again: None,
        date_words: date_words.map(str::to_owned),
        unclear,
    };

    let at_end = at_end(&words, now);
    let is_all = at_end.as_ref().is_some_and(|part| part.from == 0);
    let at_start = at_start(&words, now).filter(|_| !is_all);
    let found = match (at_start, at_end) {
        (None, None) => {
            // Something that looks like a date, in a place or a form that says too little.
            let known = (0..words.len()).find(|index| is_date_word(&words, *index));
            return match known {
                Some(index) => as_it_is(
                    Some(bare(words[index].1)),
                    Some(
                        "Flab only reads a date at the end, like \"tomorrow at 10:00\", or at the \
                         start with a colon after it"
                            .to_owned(),
                    ),
                ),
                None => as_it_is(None, None),
            };
        }
        (Some(_), Some(_)) => {
            return as_it_is(None, Some("there is more than one date".to_owned()));
        }
        (Some(found), None) | (None, Some(found)) => found,
    };

    let Part { from, to, when } = found;
    let start = words[from].0;
    let end = words[to - 1].0 + words[to - 1].1.len();
    let date_words = line[start..end].trim_end_matches([',', ':', '.', '!']);
    let others = (0..words.len()).filter(|index| !(from..to).contains(index));
    let when = if others.into_iter().any(|index| is_date_word(&words, index)) {
        Err("there is more than one date".to_owned())
    } else {
        when
    };
    match when {
        Err(reason) => as_it_is(Some(date_words), Some(reason)),
        Ok(when) => {
            let before = line[..start].trim_end_matches([' ', '\t', ',', ':', '-', '–']);
            let rest = format!("{before}{}{}", line[end..].trim(), &text[line.len()..]);
            Understood {
                text: rest.trim().to_owned(),
                look_again: Some(when),
                date_words: Some(date_words.to_owned()),
                unclear: None,
            }
        }
    }
}

/// Some words of the line that are about a date.
struct Part {
    from: usize,
    to: usize,
    when: Found<When>,
}

fn at_end(words: &[(usize, &str)], now: &Zoned) -> Option<Part> {
    let to = words.len();
    // The longest one: "10:00 on Friday", and not "Friday".
    let (from, mut when) =
        (0..to).find_map(|from| Some((from, phrase(&plain(&words[from..]), now)?)))?;
    if from > 0 {
        let first = plain(&words[from..=from]).remove(0);
        let last = plain(&words[from - 1..from]).remove(0);
        // "Today" and "Tomorrow" in the middle of a sentence are names.
        if is_name(&words[from..=from]) {
            return None;
        }
        if TIES.contains(&last.as_str()) {
            when = Err(format!(
                "\"{last} {first}\" may be a part of the work, and not when to look again"
            ));
        } else if let Some(clause) = plain(&words[..from])
            .iter()
            .find(|word| CLAUSES.contains(&word.as_str()))
        {
            when = Err(format!(
                "the date may belong to what comes after \"{clause}\""
            ));
        } else if first == "in" && is_duration_of_clock(&plain(&words[from..])) {
            when = Err(
                "it may be how long something takes. If it is when to look again, put it first, \
                 with a colon after it"
                    .to_owned(),
            );
        }
    }
    Some(Part { from, to, when })
}

/// Only with something after it that separates it from the rest, because "Monday deploy fails" is
/// about a deploy.
fn at_start(words: &[(usize, &str)], now: &Zoned) -> Option<Part> {
    // With everything, it is the end.
    (1..words.len()).rev().find_map(|to| {
        let last = words[to - 1].1;
        if !last.ends_with([',', ':']) {
            return None;
        }
        let when = phrase(&plain(&words[..to]), now)?;
        Some(Part { from: 0, to, when })
    })
}

/// The words and where they start.
fn split(line: &str) -> Vec<(usize, &str)> {
    let start = |word: &str| word.as_ptr() as usize - line.as_ptr() as usize;
    line.split_whitespace()
        .map(|word| (start(word), word))
        .collect()
}

fn bare(word: &str) -> &str {
    word.trim_end_matches([',', ':', '.', '!', '?', ';'])
}

/// In small letters, without the marks that can follow a date. A question mark stays: "Is it out on
/// Friday?" asks about the date.
fn plain(words: &[(usize, &str)]) -> Vec<String> {
    let words = words.iter();
    words
        .map(|(_, word)| word.trim_end_matches([',', ':', '.', '!']).to_lowercase())
        .collect()
}

/// Whether this word alone makes one think of a date.
fn is_date_word(words: &[(usize, &str)], index: usize) -> bool {
    let word = bare(words[index].1);
    if index > 0 && is_name(&words[index..=index]) {
        return false;
    }
    let small = word.to_lowercase();
    ["today", "tomorrow", "tonight"].contains(&small.as_str())
        || weekday(&small).is_some()
        || iso_date(&small).is_some()
}

fn is_name(word: &[(usize, &str)]) -> bool {
    matches!(bare(word[0].1), "Today" | "Tomorrow" | "Tonight")
}

/// Reads these words as a date, if all of them together look like one.
fn phrase(words: &[String], now: &Zoned) -> Option<Found<When>> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let words = words.as_slice();
    if is_duration_of_clock(words) {
        let [_, count, unit] = words else {
            return None;
        };
        let count = number(count)?;
        let span = if unit.starts_with("hour") {
            count.hours()
        } else {
            count.minutes()
        };
        let to_the_minute = ZonedRound::new()
            .smallest(Unit::Minute)
            .mode(jiff::RoundMode::Trunc);
        let moment = now
            .checked_add(span)
            .and_then(|moment| moment.round(to_the_minute));
        return Some(moment.map(When::Moment).map_err(|error| error.to_string()));
    }
    let (date, time) = if let Some((used, date)) = day(words, now) {
        match &words[used..] {
            [] => (date, None),
            rest => (date, Some(whole_clock(rest)?)),
        }
    } else {
        // "At 10 on Friday", with a time of one to three words.
        (1..=words.len().min(3)).rev().find_map(|used| {
            let time = whole_clock(&words[..used])?;
            match &words[used..] {
                [] => {
                    let reason = "it doesn't say which day";
                    Some((Err(reason.to_owned()), Some(time)))
                }
                rest => {
                    let (used, date) = day(rest, now)?;
                    (used == rest.len()).then_some((date, Some(time)))
                }
            }
        })?
    };
    Some(combine(date, time, now))
}

fn combine(date: Found<Date>, time: Option<Found<Time>>, now: &Zoned) -> Found<When> {
    let date = date?;
    if date < now.date() {
        return Err(format!("{date} has passed"));
    }
    let Some(time) = time else {
        return Ok(When::Day(date));
    };
    let when = When::at(date, time?, now.time_zone())?;
    if when.has_come(now) {
        return Err("that time has passed".to_owned());
    }
    Ok(when)
}

/// A day at the start of these words, and how many of them it takes.
fn day(words: &[&str], now: &Zoned) -> Option<(usize, Found<Date>)> {
    let today = now.date();
    let on = usize::from(words.first() == Some(&"on"));
    let words = &words[on..];
    let found = |used: usize, date: Found<Date>| Some((on + used, date));
    let later = |span| today.checked_add(span).map_err(|error| error.to_string());
    let first = *words.first()?;
    let second = words.get(1).copied().unwrap_or_default();

    if on == 0 {
        match first {
            "today" => return found(1, Ok(today)),
            "tomorrow" => return found(1, later(1.day())),
            "tonight" => return found(1, Err("`tonight` isn't an exact time".to_owned())),
            "next" | "this" if is_period(second) => {
                let reason = format!("\"{first} {second}\" can mean different days");
                return found(2, Err(reason));
            }
            "in" => {
                let count = number(second)?;
                let span = match *words.get(2)? {
                    "day" | "days" => count.days(),
                    "week" | "weeks" => count.weeks(),
                    "month" | "months" => count.months(),
                    _ => return None,
                };
                return found(3, later(span));
            }
            _ => {}
        }
    }
    if let Some(weekday) = weekday(first) {
        let days = today.weekday().until(weekday);
        return found(
            1,
            match days {
                0 => Err("that is today's weekday, so it can be today or in a week".to_owned()),
                days => later(i64::from(days).days()),
            },
        );
    }
    if let Some(date) = iso_date(first) {
        return found(1, date);
    }
    if is_numeric_date(first, on > 0) {
        let reason = "days and months in numbers can be read in two ways. Write it like 24 \
                      December or 2026-12-24";
        return found(1, Err(reason.to_owned()));
    }
    let (day, month) = match (day_number(first), month(second)) {
        (Some(day), Some(month)) => (day, month),
        _ => (day_number(second)?, month(first)?),
    };
    let year = words.get(2).filter(|year| year.len() == 4);
    match year.and_then(|year| year.parse::<i16>().ok()) {
        Some(year) => found(3, exact(year, month, day)),
        None => found(2, next_time(today, month, day)),
    }
}

fn next_time(today: Date, month: i8, day: i8) -> Found<Date> {
    let this_year = exact(today.year(), month, day);
    if this_year.as_ref().is_ok_and(|date| *date < today) {
        let next = exact(today.year() + 1, month, day)?;
        if (next - today).get_days() > FAR {
            return Err(
                "that day has passed this year. If you mean another year, add it".to_owned(),
            );
        }
        return Ok(next);
    }
    this_year
}

fn exact(year: i16, month: i8, day: i8) -> Found<Date> {
    Date::new(year, month, day).map_err(|_| {
        let name = MONTHS[usize::from(month.unsigned_abs()) - 1];
        let (first, rest) = name.split_at(1);
        format!("there is no {day} {}{rest} in {year}", first.to_uppercase())
    })
}

/// A time that takes all of these words.
fn whole_clock(words: &[&str]) -> Option<Found<Time>> {
    let (at, words) = match words {
        ["at", rest @ ..] => (true, rest),
        rest => (false, rest),
    };
    let not_exact = |word: &str| Some(Err(format!("\"{word}\" isn't an exact time")));
    let joined;
    let word = match words {
        ["noon"] => return Some(Ok(Time::constant(12, 0, 0, 0))),
        ["midnight"] => {
            let reason = "midnight can be the start or the end of a day";
            return Some(Err(reason.to_owned()));
        }
        [part @ ("morning" | "afternoon" | "evening" | "night")] => return not_exact(part),
        ["in", "the", part @ ("morning" | "afternoon" | "evening")] => return not_exact(part),
        [word] => *word,
        [number, half @ ("am" | "pm" | "a.m" | "p.m")] => {
            joined = format!("{number}{half}");
            &joined
        }
        _ => return None,
    };

    let word = word.replace("a.m", "am").replace("p.m", "pm");
    let (digits, half) = match (word.strip_suffix("am"), word.strip_suffix("pm")) {
        (Some(digits), _) => (digits, Some(0)),
        (_, Some(digits)) => (digits, Some(12)),
        _ => (word.as_str(), None),
    };
    let (hour_digits, minute_digits) = match digits.split_once(':') {
        Some((hour, minute)) if minute.len() == 2 => (hour, Some(minute)),
        Some(_) => return None,
        // A number alone can be anything.
        None if at || half.is_some() => (digits, None),
        None => return None,
    };
    if hour_digits.len() > 2 {
        return None;
    }
    let hour = natural(hour_digits)?;
    let minute = minute_digits.map_or(Some(0), natural)?;
    let hour = match half {
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(0) if hour == 12 => {
            let reason = "midnight can be the start or the end of a day";
            return Some(Err(reason.to_owned()));
        }
        Some(half) => hour % 12 + half,
        // Nobody writes 03:00 for the afternoon, but 3 can be either.
        None if (1..=6).contains(&hour) && !hour_digits.starts_with('0') => {
            let afternoon = hour + 12;
            return Some(Err(format!(
                "{hour} can be at night or in the afternoon. Write {hour} am or {afternoon}:00"
            )));
        }
        None if minute_digits.is_none() && hour == 0 => return None,
        None => hour,
    };
    Time::new(hour, minute, 0, 0).ok().map(Ok)
}

/// "In 30 minutes" or "in an hour".
fn is_duration_of_clock<T: AsRef<str>>(words: &[T]) -> bool {
    let [first, count, unit] = words else {
        return false;
    };
    first.as_ref() == "in"
        && number(count.as_ref()).is_some()
        && ["minute", "minutes", "hour", "hours"].contains(&unit.as_ref())
}

/// "3", "three", "a" or "an".
fn number(word: &str) -> Option<i64> {
    if word == "a" || word == "an" {
        return Some(1);
    }
    if let Some(index) = NUMBERS.iter().position(|number| *number == word) {
        return Some(index as i64 + 1);
    }
    let is_short = word.len() <= 3 && word.bytes().all(|byte| byte.is_ascii_digit());
    word.parse().ok().filter(|count| is_short && *count > 0)
}

/// One or two digits.
fn natural(digits: &str) -> Option<i8> {
    let is_natural = (1..=2).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    digits.parse().ok().filter(|_| is_natural)
}

/// "24" or "24th".
fn day_number(word: &str) -> Option<i8> {
    let endings = ["st", "nd", "rd", "th"];
    let digits = endings.iter().find_map(|ending| word.strip_suffix(ending));
    natural(digits.unwrap_or(word)).filter(|day| (1..=31).contains(day))
}

/// The whole name, or its first three letters.
fn month(word: &str) -> Option<i8> {
    let is_month = |month: &str| month == word || &month[..3] == word;
    let index = MONTHS.iter().position(|month| is_month(month))?;
    i8::try_from(index + 1).ok()
}

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "monday" => Weekday::Monday,
        "tuesday" => Weekday::Tuesday,
        "wednesday" => Weekday::Wednesday,
        "thursday" => Weekday::Thursday,
        "friday" => Weekday::Friday,
        "saturday" => Weekday::Saturday,
        "sunday" => Weekday::Sunday,
        _ => return None,
    })
}

fn is_period(word: &str) -> bool {
    weekday(word).is_some() || ["week", "weekend", "month", "year"].contains(&word)
}

/// "2026-12-24". An impossible one is still meant as a date.
fn iso_date(word: &str) -> Option<Found<Date>> {
    let parts: Vec<_> = word.split('-').collect();
    let [year, month, day] = parts[..] else {
        return None;
    };
    let is_date = year.len() == 4
        && month.len() == 2
        && day.len() == 2
        && word.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    let date = || word.parse().map_err(|_| format!("there is no day {word}"));
    is_date.then(date)
}

/// "24/12/2026" or "24.12.2026". Without a year it can be anything, such as "case 1/2", unless "on"
/// comes before it.
fn is_numeric_date(word: &str, after_on: bool) -> bool {
    ['/', '.'].iter().any(|separator| {
        let parts: Vec<_> = word.split(*separator).collect();
        let numbers = parts
            .iter()
            .all(|part| (1..=4).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()));
        numbers && (parts.len() == 3 || parts.len() == 2 && after_on && *separator == '/')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Wednesday.
    const NOW: &str = "2026-12-23T09:00[Europe/Madrid]";

    fn at(now: &str, line: &str) -> Understood {
        read(line, &now.parse().unwrap())
    }

    #[test]
    fn a_date_at_the_end_or_the_start() {
        for (line, text, date) in [
            (
                "Fix the rounding tomorrow at 10",
                "Fix the rounding",
                "2026-12-24T10:00",
            ),
            (
                "Fix the rounding tomorrow",
                "Fix the rounding",
                "2026-12-24",
            ),
            ("Fix the rounding today.", "Fix the rounding", "2026-12-23"),
            ("Call Kim on Friday", "Call Kim", "2026-12-25"),
            ("call kim friday 10:30", "call kim", "2026-12-25T10:30"),
            (
                "Call Kim at 4 pm on Monday!",
                "Call Kim",
                "2026-12-28T16:00",
            ),
            ("Call Kim at 16:00 tomorrow", "Call Kim", "2026-12-24T16:00"),
            ("Call Kim tomorrow at noon", "Call Kim", "2026-12-24T12:00"),
            ("Call Kim tomorrow at 12", "Call Kim", "2026-12-24T12:00"),
            ("Call Kim today at 9:01", "Call Kim", "2026-12-23T09:01"),
            ("Call Kim tomorrow at 3pm", "Call Kim", "2026-12-24T15:00"),
            ("Call Kim tomorrow at 03:00", "Call Kim", "2026-12-24T03:00"),
            ("Ship it 24 December", "Ship it", "2026-12-24"),
            (
                "Ship it on 3 January at 8:30",
                "Ship it",
                "2027-01-03T08:30",
            ),
            ("Ship it - Jan 3rd, 2028", "Ship it", "2028-01-03"),
            ("Ship it 2026-12-31 18:00", "Ship it", "2026-12-31T18:00"),
            (
                "Look at the logs in 3 days",
                "Look at the logs",
                "2026-12-26",
            ),
            (
                "Look at it in two weeks at 9",
                "Look at it",
                "2027-01-06T09:00",
            ),
            ("Look at it in a month", "Look at it", "2027-01-23"),
            ("Tomorrow at 10: fix it", "fix it", "2026-12-24T10:00"),
            ("On Friday, call Kim", "call Kim", "2026-12-25"),
            (
                "In 90 minutes: look at it",
                "look at it",
                "2026-12-23T10:30",
            ),
            (
                "  Fix it tomorrow\nMore words.",
                "Fix it\nMore words.",
                "2026-12-24",
            ),
            ("tomorrow at 10", "", "2026-12-24T10:00"),
            ("in 30 minutes", "", "2026-12-23T09:30"),
        ] {
            let read = at(NOW, line);
            let when = match date.len() {
                10 => date.to_owned(),
                _ => format!("{date}[Europe/Madrid]"),
            };
            assert_eq!(
                read.look_again,
                Some(when.parse().unwrap()),
                "{line}: {read:?}"
            );
            assert_eq!((read.text.as_str(), &read.unclear), (text, &None), "{line}");
            assert!(line.contains(&read.date_words.unwrap()), "{line}");
        }
    }

    #[test]
    fn unclear_words_stay_in_the_text() {
        for (line, reason) in [
            ("Call Kim tomorrow at 3", "in the afternoon"),
            ("Call Kim tomorrow at 3:30", "in the afternoon"),
            ("Call Kim at 10", "which day"),
            ("Call Kim at 10:30", "which day"),
            (
                "Call Kim tomorrow morning",
                "\"morning\" isn't an exact time",
            ),
            ("Call Kim tonight", "isn't an exact time"),
            ("Call Kim tomorrow at midnight", "the start or the end"),
            ("Call Kim today at 8:59", "has passed"),
            ("Call Kim on Wednesday", "today or in a week"),
            ("Call Kim next Friday", "different days"),
            ("Call Kim next week", "different days"),
            ("Call Kim on 5/6", "two ways"),
            ("Call Kim 24.12.2026", "two ways"),
            ("Call Kim 2026-12-22", "has passed"),
            ("Call Kim 24 August", "add it"),
            ("Call Kim 31 June", "no 31 June"),
            ("Call Kim 2026-02-30", "no day 2026-02-30"),
            ("Prepare the report for Monday", "\"for monday\""),
            ("Finish it by Friday", "\"by friday\""),
            ("Compare today and tomorrow", "more than one"),
            ("Rename it to tomorrow", "\"to tomorrow\""),
            ("Move it from Monday to Friday", "more than one"),
            ("Run the backup every Monday", "\"every monday\""),
            ("Look at monday friday", "more than one"),
            ("Tomorrow: move it on Friday", "more than one"),
            ("Fix what broke on Monday", "after \"what\""),
            ("Warn people whose key ends in 3 days", "after \"whose\""),
            ("Make the build finish in 10 minutes", "how long"),
            ("Monday deploy fails", "at the end"),
            ("Call Kim tomorrow about the invoice", "at the end"),
            ("Is it out on Friday?", "at the end"),
            ("Call Kim tomorrow 10", "at the end"),
        ] {
            let read = at(NOW, line);
            assert_eq!(
                (read.text.as_str(), &read.look_again),
                (line, &None),
                "{read:?}"
            );
            let said = read.unclear.unwrap_or_default();
            assert!(said.contains(reason), "{line}: {said}");
        }
    }

    #[test]
    fn words_that_only_look_like_dates() {
        for line in [
            "",
            "Why is it one cent off?",
            "Upgrade the parser to 10.5",
            "Fix bug 1234",
            "Fix error 500",
            "Read chapter 3",
            "Fix case 1/2",
            "You may 5 times retry",
            "Clean up in march",
            "Add a panel to Today",
            "Rename \"tomorrow\"",
            "Fix tomorrow's view",
            "Say `on friday`",
            "Fix the sun icon",
            "Cut it in half",
            "Release 2026-12",
            "Second try",
            "A\nB tomorrow",
            "ñandú mañana",
        ] {
            let read = at(NOW, line);
            let same = Understood {
                text: line.to_owned(),
                look_again: None,
                date_words: None,
                unclear: None,
            };
            assert_eq!(read, same);
        }
    }

    #[test]
    fn it_depends_on_where_and_when_you_are() {
        let date = |now: &str, line: &str| {
            let read = at(now, line);
            read.look_again.ok_or(read.unclear.unwrap_or_default())
        };
        let is = |now: &str, line: &str, expected: &str| {
            assert_eq!(
                date(now, line),
                Ok(expected.parse().unwrap()),
                "{now}: {line}"
            );
        };
        // The same instant on two days.
        let line = "Fix it tomorrow";
        is("2026-12-24T00:30[Europe/Madrid]", line, "2026-12-25");
        is("2026-12-23T18:30[America/New_York]", line, "2026-12-24");
        is("2026-12-31T23:59[Asia/Tokyo]", line, "2027-01-01");

        // The clocks go forward from 2:00 to 3:00.
        let before = "2026-03-28T12:00[Europe/Madrid]";
        let error = date(before, "Look at it tomorrow at 02:30").unwrap_err();
        assert!(error.contains("doesn't exist"), "{error}");
        is(
            before,
            "Look at it tomorrow at 10",
            "2026-03-29T10:00+02:00[Europe/Madrid]",
        );
        is(
            "2026-03-29T01:30[Europe/Madrid]",
            "In 1 hour: look at it",
            "2026-03-29T03:30[Europe/Madrid]",
        );
        // And back from 3:00 to 2:00.
        let before = "2026-10-24T12:00[Europe/Madrid]";
        let error = date(before, "Look at it tomorrow at 02:30").unwrap_err();
        assert!(error.contains("comes twice"), "{error}");
        // On the same day in a place where the clocks don't change.
        is(
            "2026-10-24T12:00[Asia/Tokyo]",
            "Look at it tomorrow at 02:30",
            "2026-10-25T02:30[Asia/Tokyo]",
        );
    }
}
