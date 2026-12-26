//! What the query of a panel means: which rows match, how they are grouped, and what isn't known.
//! See `docs/decisions/0015-three-ways-to-make-a-tool.md#a-panel-is-one-query-with-eight-fields`.
//!
//! `ui/tool/src/query.ts` has the same rules for what a command prints. Both have to pass
//! `tests/query-cases.json`, so change all three together.

mod sources;

use std::cmp::Ordering;
use std::collections::BTreeSet;

use flab_factory::{
    Group, MOST_ROWS, Measure, Query, Since, SinceSaid, Step, fields_of, same_repository,
    since_field,
};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};
use serde::Serialize;
use serde_json::{Map, Number, Value, json};

use crate::error::{Error, Result};
use crate::model::Ref;
use crate::when;

pub use sources::{AboutTickets, by_ticket, comparable, run_fields, ticket_facts, ticket_of};

/// The field of Flab's own kinds with the addresses of their repositories.
const REPOSITORY: &str = "repository";

/// How many rows an answer has if the query doesn't say it. Days and weeks have [`MOST_ROWS`].
const ROWS: usize = 100;

/// What a query looks at, or a part of its answer.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    /// What the row stands for, if that is one thing.
    #[serde(rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<Ref>,
    /// In a result, the group and the measured value. What isn't known is null.
    pub data: Value,
    /// How many things of a result had no known value to measure.
    #[serde(skip_serializing_if = "is_zero")]
    pub unknown: usize,
}

fn is_zero(number: &usize) -> bool {
    *number == 0
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Answer {
    pub rows: Vec<Row>,
    /// How many rows there are besides these.
    pub more: usize,
    /// Fields in the query that nothing has, probably because of a typo.
    pub missing: Vec<String>,
}

/// When somebody asks, and where they are.
#[derive(Clone, Debug)]
pub struct Moment {
    pub now: Timestamp,
    pub zone: TimeZone,
}

impl Moment {
    /// Now, for someone in the time zone with this name, or in the one of this computer.
    pub fn now(time_zone: Option<&str>) -> Result<Self> {
        Ok(Self {
            now: Timestamp::now(),
            zone: when::time_zone(time_zone)?,
        })
    }

    fn today(&self) -> Date {
        self.zone.to_datetime(self.now).date()
    }

    /// The first day of a window, for days and weeks.
    fn start(&self, since: Since) -> Date {
        let today = self.today();
        match since {
            Since::Hours(hours) => self.zone.to_datetime(self.hours_ago(hours)).date(),
            Since::Days(days) => plus(today, 1 - i64::from(days)),
            Since::Weeks(weeks) => plus(monday(today), 7 - 7 * i64::from(weeks)),
        }
    }

    fn hours_ago(&self, hours: u32) -> Timestamp {
        let span = Span::new().hours(i64::from(hours));
        self.now.checked_sub(span).unwrap_or(Timestamp::MIN)
    }

    fn day_of(&self, time: Time) -> Date {
        match time {
            Time::Day(day) => day,
            Time::At(at) => self.zone.to_datetime(at).date(),
        }
    }

    fn is_since(&self, time: Time, since: Since) -> bool {
        match (since, time) {
            (Since::Hours(hours), Time::At(at)) => at >= self.hours_ago(hours),
            _ => self.day_of(time) >= self.start(since),
        }
    }
}

/// Answers a query about these rows. An error is a message for people.
pub fn answer(query: &Query, rows: Vec<Row>, moment: &Moment) -> Result<Answer> {
    let missing = missing(query, &rows);
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|row| matches(query, &row.data, moment))
        .collect();
    let mut rows = if query.has_results() {
        results(query, &rows, moment)?
    } else {
        rows
    };
    sort(query, &mut rows);
    let steps = query.group.as_ref().and_then(Group::step);
    let usual = if steps.is_some() { MOST_ROWS } else { ROWS };
    let limit = query.limit.unwrap_or(usual);
    let more = rows.len().saturating_sub(limit);
    rows.truncate(limit);
    Ok(Answer {
        rows,
        more,
        missing,
    })
}

/// Flab's own kinds always have their fields, also if there is nothing in one.
fn missing(query: &Query, rows: &[Row]) -> Vec<String> {
    if rows.is_empty() || fields_of(&query.from).is_some() {
        return Vec::new();
    }
    let group = query.group.as_ref().map(Group::field);
    let measured = match &query.measure {
        None | Some(Measure::Count) => None,
        Some(measure) => Some(measure.name()),
    };
    let sort = query.sort.as_deref().filter(|_| !query.has_results());
    let sort = sort.map(|sort| sort.strip_prefix('-').unwrap_or(sort));
    let named = query.only.fields();
    let mut missing: Vec<String> = Vec::new();
    for field in named.chain(group).chain(measured).chain(sort) {
        let is_new = missing.iter().all(|other| other != field);
        if is_new && !rows.iter().any(|row| lookup(&row.data, field).is_some()) {
            missing.push(field.to_owned());
        }
    }
    missing
}

fn matches(query: &Query, data: &Value, moment: &Moment) -> bool {
    let fits = query.only.iter().all(|(field, allowed)| {
        let value = lookup(data, field);
        let is = match field.as_str() {
            REPOSITORY if fields_of(&query.from).is_some() => is_repository,
            _ => equals,
        };
        value.is_some_and(|value| allowed.iter().any(|text| is(value, text)))
    });
    let is_old = query.only.older_than.iter().all(|(field, age)| {
        let time = lookup(data, field).and_then(time_of);
        time.is_some_and(|time| !moment.is_since(time, *age))
    });
    fits && is_old
        && query
            .since
            .as_ref()
            .and_then(SinceSaid::time)
            .is_none_or(|since| {
                let field = since_field(&query.from).unwrap_or("created");
                let time = lookup(data, field).and_then(time_of);
                time.is_some_and(|time| moment.is_since(time, since))
            })
}

/// One of the addresses of a thing, however the one that is asked for is written.
fn is_repository(value: &Value, text: &str) -> bool {
    let all = value.as_array().into_iter().flatten();
    let mut all = all.filter_map(Value::as_str);
    all.any(|one| same_repository(one, text))
}

/// Reads `status.phase`, or `containers.0.image`. A name with dots in it works too.
fn lookup<'a>(data: &'a Value, path: &str) -> Option<&'a Value> {
    let step = |name: &str| match data {
        Value::Object(fields) => fields.get(name),
        Value::Array(items) => {
            let is_index = name.bytes().all(|byte| byte.is_ascii_digit());
            name.parse::<usize>()
                .ok()
                .filter(|_| is_index)
                .and_then(|index| items.get(index))
        }
        _ => None,
    };
    if let Some(value) = step(path) {
        return Some(value);
    }
    let (name, rest) = path.split_once('.')?;
    lookup(step(name)?, rest)
}

fn equals(value: &Value, text: &str) -> bool {
    match value {
        Value::String(value) => value == text,
        Value::Bool(value) => text == if *value { "true" } else { "false" },
        Value::Number(value) => {
            // JSON allows spaces around a number.
            let is_plain = !text.contains(|c: char| c.is_ascii_whitespace());
            let wanted = serde_json::from_str::<Number>(text).ok();
            let wanted = wanted
                .filter(|_| is_plain)
                .and_then(|wanted| wanted.as_f64());
            wanted.is_some() && wanted == value.as_f64()
        }
        // One of them is enough, such as a label of a ticket.
        Value::Array(items) => items
            .iter()
            .any(|item| !item.is_array() && equals(item, text)),
        Value::Null | Value::Object(_) => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Time {
    Day(Date),
    At(Timestamp),
}

/// Only what is surely a time: `2026-12-23`, or that with a time and an offset.
fn time_of(value: &Value) -> Option<Time> {
    let text = value.as_str()?;
    let bytes = text.as_bytes();
    let digits = |from: usize, to: usize| {
        bytes
            .get(from..to)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    let sign = |at: usize, sign: u8| bytes.get(at) == Some(&sign);
    // Years with fewer digits only make trouble, such as 26 for 1926.
    if bytes.first() == Some(&b'0') {
        return None;
    }
    if !(digits(0, 4) && sign(4, b'-') && digits(5, 7) && sign(7, b'-') && digits(8, 10)) {
        return None;
    }
    let number = |from: usize| text[from..from + 2].parse::<i8>().ok();
    let date = Date::new(text[..4].parse().ok()?, number(5)?, number(8)?).ok()?;
    if bytes.len() == 10 {
        return Some(Time::Day(date));
    }
    let clock = sign(10, b'T')
        && digits(11, 13)
        && sign(13, b':')
        && digits(14, 16)
        && sign(16, b':')
        && digits(17, 19);
    if !clock {
        return None;
    }
    let mut end = 19;
    if sign(19, b'.') {
        end = 20;
        while digits(end, end + 1) {
            end += 1;
        }
        if end == 20 {
            return None;
        }
    }
    let millis = text[19..end].trim_start_matches('.');
    let millis: i64 = format!("{millis:0<3}")[..3].parse().ok()?;
    let offset = match bytes.get(end)? {
        b'Z' if bytes.len() == end + 1 => 0,
        plus_or_minus @ (b'+' | b'-')
            if bytes.len() == end + 6
                && digits(end + 1, end + 3)
                && sign(end + 3, b':')
                && digits(end + 4, end + 6) =>
        {
            let (hours, minutes) = (number(end + 1)?, number(end + 4)?);
            if hours > 23 || minutes > 59 {
                return None;
            }
            let minutes = i64::from(hours) * 60 + i64::from(minutes);
            if *plus_or_minus == b'-' {
                -minutes
            } else {
                minutes
            }
        }
        _ => return None,
    };
    let (hours, minutes, seconds) = (number(11)?, number(14)?, number(17)?);
    if hours > 23 || minutes > 59 || seconds > 59 {
        return None;
    }
    let days = day_number(date);
    let minutes = (days * 24 + i64::from(hours)) * 60 + i64::from(minutes) - offset;
    let at = (minutes * 60 + i64::from(seconds)) * 1000 + millis;
    Timestamp::from_millisecond(at).ok().map(Time::At)
}

/// Days since 1970.
fn day_number(date: Date) -> i64 {
    let midnight = date.at(0, 0, 0, 0).to_zoned(TimeZone::UTC);
    midnight.map_or(0, |midnight| midnight.timestamp().as_second() / 86_400)
}

fn plus(date: Date, days: i64) -> Date {
    date.checked_add(Span::new().days(days)).unwrap_or(date)
}

fn monday(date: Date) -> Date {
    plus(date, -i64::from(date.weekday().to_monday_zero_offset()))
}

/// A number, or an amount of money.
#[derive(Clone, Debug)]
struct Amount {
    number: f64,
    currency: Option<String>,
}

fn amount_of(value: &Value) -> Option<Amount> {
    match value {
        Value::Number(number) => Some(Amount {
            number: number.as_f64()?,
            currency: None,
        }),
        Value::Object(fields) => Some(Amount {
            number: fields.get("amount")?.as_f64()?,
            currency: Some(fields.get("currency")?.as_str()?.to_owned()),
        }),
        _ => None,
    }
}

/// The same number in both languages: without a `.0`.
fn number(number: f64) -> Value {
    if number.fract() == 0.0 && number.abs() < 9e15 {
        return json!(number as i64);
    }
    json!(number)
}

/// What a group is called. Nothing for what isn't known.
fn key_of(value: Option<&Value>) -> Value {
    match value {
        Some(Value::Number(value)) => value.as_f64().map_or(Value::Null, number),
        Some(value @ (Value::String(_) | Value::Bool(_))) => value.clone(),
        _ => Value::Null,
    }
}

struct Found<'a> {
    key: Value,
    rows: Vec<&'a Value>,
}

fn results(query: &Query, rows: &[Row], moment: &Moment) -> Result<Vec<Row>> {
    let groups = match &query.group {
        None => vec![Found {
            key: Value::Null,
            rows: rows.iter().map(|row| &row.data).collect(),
        }],
        Some(Group::By(field)) => {
            let mut groups: Vec<Found> = Vec::new();
            let mut places = std::collections::HashMap::new();
            for row in rows {
                let key = key_of(lookup(&row.data, field));
                let place = *places.entry(key.to_string()).or_insert_with(|| {
                    groups.push(Found {
                        key,
                        rows: Vec::new(),
                    });
                    groups.len() - 1
                });
                groups[place].rows.push(&row.data);
            }
            groups
        }
        Some(group @ Group::Time(_)) => {
            let step = group.step().unwrap_or(Step::Day);
            by_time(query, group.field(), step, rows, moment)?
        }
    };
    let measure = query.measure.as_ref().unwrap_or(&Measure::Count);
    let measured: Vec<_> = groups
        .iter()
        .map(|group| work_out(measure, &group.rows))
        .collect();
    let currency = one_currency(query, measure, &measured)?;
    let thing = query.group.as_ref().and_then(|group| match group {
        Group::By(field) => thing_of(&query.from, field),
        Group::Time(_) => None,
    });
    let rows = groups.into_iter().zip(measured).map(|(group, measured)| {
        let value = match (measured.value, &currency) {
            (None, _) => Value::Null,
            (Some(amount), Some(currency)) => {
                json!({"amount": number(amount), "currency": currency})
            }
            (Some(amount), None) => number(amount),
        };
        let reference = thing.zip(group.key.as_str());
        let mut data = Map::new();
        if let Some(by) = &query.group {
            data.insert(by.field().to_owned(), group.key.clone());
        }
        data.insert(measure.name().to_owned(), value);
        Row {
            reference: reference.map(|(kind, id)| Ref::local(kind, id.to_owned())),
            data: Value::Object(data),
            unknown: measured.unknown,
        }
    });
    Ok(rows.collect())
}

fn thing_of(kind: &str, field: &str) -> Option<&'static str> {
    let (_, holds) = fields_of(kind)?.iter().find(|(name, _)| *name == field)?;
    match holds {
        flab_factory::Holds::Thing(kind) => Some(kind),
        _ => None,
    }
}

/// One group for each day or week, also for those without anything.
fn by_time<'a>(
    query: &Query,
    field: &str,
    step: Step,
    rows: &'a [Row],
    moment: &Moment,
) -> Result<Vec<Found<'a>>> {
    let first_day = |date: Date| match step {
        Step::Day => date,
        Step::Week => monday(date),
    };
    let mut unknown = Vec::new();
    let mut known = Vec::new();
    for row in rows {
        match lookup(&row.data, field).and_then(time_of) {
            Some(time) => known.push((first_day(moment.day_of(time)), &row.data)),
            None => unknown.push(&row.data),
        }
    }
    let days = known.iter().map(|(day, _)| *day);
    let (mut from, mut to) = (days.clone().min(), days.max());
    if let Some(since) = query.since.as_ref().and_then(SinceSaid::time) {
        let start = first_day(moment.start(since));
        let today = first_day(moment.today());
        from = Some(from.map_or(start, |from| from.min(start)));
        to = Some(to.map_or(today, |to| to.max(today)));
    }
    let mut groups = Vec::new();
    if let (Some(from), Some(to)) = (from, to) {
        let (length, name) = match step {
            Step::Day => (1, "days"),
            Step::Week => (7, "weeks"),
        };
        let place = |day: Date| ((day_number(day) - day_number(from)) / length) as usize;
        if place(to) >= MOST_ROWS {
            return Err(Error::Invalid(format!(
                "`{field}` goes from {from} to {to}, which is more than {MOST_ROWS} {name}"
            )));
        }
        groups.extend((0..=place(to)).map(|place| Found {
            key: plus(from, place as i64 * length).to_string().into(),
            rows: Vec::new(),
        }));
        for (day, data) in known {
            groups[place(day)].rows.push(data);
        }
    }
    if !unknown.is_empty() {
        groups.push(Found {
            key: Value::Null,
            rows: unknown,
        });
    }
    Ok(groups)
}

struct Measured {
    value: Option<f64>,
    unknown: usize,
    /// Of all amounts but zero, which is the same in each. Nothing stands for a plain number.
    currencies: BTreeSet<Option<String>>,
}

fn work_out(measure: &Measure, rows: &[&Value]) -> Measured {
    let field = match measure {
        Measure::Count => {
            return Measured {
                value: Some(rows.len() as f64),
                unknown: 0,
                currencies: BTreeSet::new(),
            };
        }
        measure => measure.name(),
    };
    let amounts = rows
        .iter()
        .filter_map(|row| lookup(row, field).and_then(amount_of));
    let amounts: Vec<_> = amounts.collect();
    let unknown = rows.len() - amounts.len();
    let numbers = amounts.iter().map(|amount| amount.number);
    let sum = numbers.clone().fold(0.0, |sum, number| sum + number);
    let value = match measure {
        // Without anything to add up it's zero, but not if nobody knows what there is.
        Measure::Sum(_) => (rows.is_empty() || !amounts.is_empty()).then_some(sum),
        Measure::Average(_) => (!amounts.is_empty()).then(|| sum / amounts.len() as f64),
        Measure::Min(_) => numbers.reduce(f64::min),
        _ => numbers.reduce(f64::max),
    };
    let currencies = amounts.into_iter().filter(|amount| amount.number != 0.0);
    Measured {
        value,
        unknown,
        currencies: currencies.map(|amount| amount.currency).collect(),
    }
}

fn one_currency(query: &Query, measure: &Measure, all: &[Measured]) -> Result<Option<String>> {
    let found = all.iter().flat_map(|measured| &measured.currencies);
    let found: BTreeSet<_> = found.collect();
    let named: Vec<_> = found
        .iter()
        .filter_map(|currency| currency.as_ref())
        .collect();
    let field = if fields_of(&query.from).is_some() {
        "currency".to_owned()
    } else {
        format!("{}.currency", measure.name())
    };
    match named.as_slice() {
        [] => Ok(None),
        [only] if found.len() == 1 => Ok(Some((*only).clone())),
        [_] => Err(Error::Invalid(format!(
            "some values of `{}` have a currency and some don't, so they can't be put together",
            measure.name()
        ))),
        [first, ..] => {
            let names: Vec<_> = named.iter().map(|name| name.as_str()).collect();
            Err(Error::Invalid(format!(
                "the amounts are in {}, and can't be put together. Choose one with `where: {{ \
                 {field}: {first} }}`",
                names.join(" and ")
            )))
        }
    }
}

fn sort(query: &Query, rows: &mut [Row]) {
    if let Some(sort) = &query.sort {
        let (field, down) = match sort.strip_prefix('-') {
            Some(field) => (field, true),
            None => (sort.as_str(), false),
        };
        // A thing can be in several repositories, and the first one gives it its place.
        let of = |row: &Row| {
            let value = lookup(&row.data, field)?;
            let first = value.as_array().filter(|_| field == REPOSITORY);
            first.map_or(Some(value), |all| all.first()).cloned()
        };
        return rows.sort_by(|a, b| compare(of(a).as_ref(), of(b).as_ref(), down));
    }
    let Some(Group::By(group)) = &query.group else {
        // The order of the source, or that of the calendar.
        return;
    };
    let measured = query.measure.as_ref().map_or("count", Measure::name);
    let value = |row: &Row, field: &str| row.data.get(field).cloned();
    rows.sort_by(|a, b| {
        let largest = compare(
            value(a, measured).as_ref(),
            value(b, measured).as_ref(),
            true,
        );
        largest.then_with(|| compare(value(a, group).as_ref(), value(b, group).as_ref(), false))
    });
}

/// Something that has an order: numbers, then times, then texts.
enum Place<'a> {
    Number(f64),
    Time(i64),
    Text(&'a str),
}

fn place_of(value: &Value) -> Option<Place<'_>> {
    if let Some(amount) = amount_of(value) {
        return Some(Place::Number(amount.number));
    }
    match (time_of(value), value) {
        (Some(Time::Day(day)), _) => Some(Place::Time(day_number(day) * 86_400_000)),
        (Some(Time::At(at)), _) => Some(Place::Time(at.as_millisecond())),
        (None, Value::String(text)) => Some(Place::Text(text)),
        (None, Value::Bool(true)) => Some(Place::Text("true")),
        (None, Value::Bool(false)) => Some(Place::Text("false")),
        _ => None,
    }
}

/// What isn't known comes last, also with the largest first.
fn compare(a: Option<&Value>, b: Option<&Value>, down: bool) -> Ordering {
    let (a, b) = (a.and_then(place_of), b.and_then(place_of));
    let (a, b) = match (a, b) {
        (None, None) => return Ordering::Equal,
        (None, Some(_)) => return Ordering::Greater,
        (Some(_), None) => return Ordering::Less,
        (Some(a), Some(b)) => (a, b),
    };
    let order = match (&a, &b) {
        (Place::Number(a), Place::Number(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
        (Place::Time(a), Place::Time(b)) => a.cmp(b),
        (Place::Text(a), Place::Text(b)) => {
            let small = |text: &str| text.to_ascii_lowercase();
            small(a).cmp(&small(b)).then_with(|| a.cmp(b))
        }
        _ => rank(&a).cmp(&rank(&b)),
    };
    if down { order.reverse() } else { order }
}

fn rank(place: &Place) -> u8 {
    match place {
        Place::Number(_) => 0,
        Place::Time(_) => 1,
        Place::Text(_) => 2,
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Case {
        name: String,
        /// The data of each row.
        rows: Vec<Value>,
        query: Value,
        #[serde(default = "noon")]
        now: Timestamp,
        #[serde(default = "madrid")]
        time_zone: String,
        #[serde(default)]
        answer: Option<Value>,
        #[serde(default)]
        error: Option<String>,
    }

    fn noon() -> Timestamp {
        "2026-12-23T12:00:00Z".parse().unwrap()
    }

    fn madrid() -> String {
        "Europe/Madrid".to_owned()
    }

    /// The page runs the same ones, in `ui/tests/query.spec.ts`.
    #[test]
    fn all_cases() {
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../tests/query-cases.json")).unwrap();
        assert!(cases.len() > 30);
        for case in cases {
            let rows = case.rows.into_iter().map(|data| Row {
                reference: None,
                data,
                unknown: 0,
            });
            let query = Query::from_json(case.query);
            let query = query.unwrap_or_else(|error| panic!("{}: {error}", case.name));
            let moment = Moment {
                now: case.now,
                zone: TimeZone::get(&case.time_zone).unwrap(),
            };
            match (answer(&query, rows.collect(), &moment), case.error) {
                (Ok(answer), None) => {
                    let mut said = json!(answer);
                    // The page doesn't know what the core's own things are.
                    for row in said["rows"].as_array_mut().unwrap() {
                        row.as_object_mut().unwrap().remove("ref");
                    }
                    assert_eq!(said, case.answer.unwrap(), "{}", case.name);
                }
                (Err(Error::Invalid(said)), Some(error)) => {
                    assert_eq!(said, error, "{}", case.name)
                }
                (said, error) => panic!("{}: {said:?}, not {error:?}", case.name),
            }
        }
    }

    #[test]
    fn a_group_of_things_can_be_followed() {
        let query = json!({"from": "flab/run", "group": "product"});
        let query = Query::from_json(query).unwrap();
        let rows = [json!({"product": "shop"}), json!({})].map(|data| Row {
            reference: None,
            data,
            unknown: 0,
        });
        let moment = Moment {
            now: noon(),
            zone: TimeZone::UTC,
        };
        let answer = answer(&query, rows.into(), &moment).unwrap();
        let refs = answer.rows.into_iter().map(|row| row.reference);
        let shop = Ref::local("flab/product", "shop".to_owned());
        assert_eq!(refs.collect::<Vec<_>>(), [Some(shop), None]);
    }
}
