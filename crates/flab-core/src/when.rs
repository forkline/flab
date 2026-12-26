//! A day, or a moment on a day.

use std::fmt;
use std::str::FromStr;

use jiff::civil::{Date, Time};
use jiff::fmt::temporal::{DateTimeParser, Pieces};
use jiff::tz::{AmbiguousOffset, Disambiguation, OffsetConflict, TimeZone};
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::{Error, Result};

/// When to look at something. As text, it is `2026-12-24` or
/// `2026-12-24T10:00:00+01:00[Europe/Madrid]`.
///
/// A day has no time zone. It begins at midnight wherever the person is by then. A moment keeps the
/// zone it was meant in, so it stays at 10:00 there if someone changes the rules of that zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    Day(Date),
    Moment(Zoned),
}

impl When {
    /// A time on a day. Fails with the reason if clocks change just then, because that time doesn't
    /// exist or comes twice.
    pub fn at(date: Date, time: Time, zone: &TimeZone) -> std::result::Result<Self, String> {
        let ambiguous = zone.to_ambiguous_zoned(date.to_datetime(time));
        let problem = match ambiguous.offset() {
            AmbiguousOffset::Unambiguous { .. } => None,
            AmbiguousOffset::Gap { .. } => Some("doesn't exist"),
            AmbiguousOffset::Fold { .. } => Some("comes twice"),
        };
        if let Some(problem) = problem {
            let time = time.strftime("%H:%M");
            return Err(format!(
                "the clocks change on {date}, and {time} {problem} that day"
            ));
        }
        let zoned = ambiguous.unambiguous().map_err(|error| error.to_string())?;
        Ok(Self::Moment(zoned))
    }

    /// Whether the day has begun or the moment is there, for someone in the time zone of `now`.
    pub fn has_come(&self, now: &Zoned) -> bool {
        match self {
            Self::Day(day) => *day <= now.date(),
            Self::Moment(moment) => moment.timestamp() <= now.timestamp(),
        }
    }

    /// Whether it comes before the day of `now` ends.
    pub fn comes_today(&self, now: &Zoned) -> bool {
        self.day_in(now.time_zone()) <= now.date()
    }

    fn day_in(&self, zone: &TimeZone) -> Date {
        match self {
            Self::Day(day) => *day,
            Self::Moment(moment) => moment.with_time_zone(zone.clone()).date(),
        }
    }

    /// To sort by. A day counts from its beginning in this time zone.
    pub fn start(&self, zone: &TimeZone) -> Timestamp {
        match self {
            // Out of range only in the year 9999.
            Self::Day(day) => day
                .to_zoned(zone.clone())
                .map_or(Timestamp::MAX, |start| start.timestamp()),
            Self::Moment(moment) => moment.timestamp(),
        }
    }
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Day(day) => day.fmt(f),
            Self::Moment(moment) => moment.fmt(f),
        }
    }
}

impl FromStr for When {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        const STRICT: DateTimeParser = DateTimeParser::new()
            .offset_conflict(OffsetConflict::PreferOffset)
            .disambiguation(Disambiguation::Reject);
        /// For a moment that was fine when it was written down, before the rules of its zone changed.
        const KEEP_THE_CLOCK: DateTimeParser =
            DateTimeParser::new().offset_conflict(OffsetConflict::PreferOffset);
        if text.len() == "2026-12-24".len()
            && let Ok(day) = text.parse()
        {
            return Ok(Self::Day(day));
        }
        let has_offset = || Pieces::parse(text).is_ok_and(|pieces| pieces.offset().is_some());
        let moment = STRICT.parse_zoned(text).or_else(|error| {
            if has_offset() {
                KEEP_THE_CLOCK.parse_zoned(text)
            } else {
                Err(error)
            }
        });
        moment.map(Self::Moment).map_err(|error| {
            Error::Invalid(format!(
                "{text:?} isn't a date. Write it like 2026-12-24, or with a time like \
                 2026-12-24T10:00[Europe/Madrid] ({error})"
            ))
        })
    }
}

impl Serialize for When {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for When {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(de::Error::custom)
    }
}

/// Now, for someone in the time zone with this name, or in the one of this computer.
pub fn now(zone: Option<&str>) -> Result<Zoned> {
    Ok(Zoned::now().with_time_zone(time_zone(zone)?))
}

pub fn time_zone(name: Option<&str>) -> Result<TimeZone> {
    let Some(name) = name else {
        return Ok(TimeZone::system());
    };
    TimeZone::get(name).map_err(|_| {
        Error::Invalid(format!(
            "there is no time zone {name:?}. Write it like Europe/Madrid"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn when(text: &str) -> When {
        text.parse().unwrap()
    }

    fn now(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    #[test]
    fn a_day_begins_at_midnight_wherever_the_person_is() {
        let day = when("2026-12-24");
        for (at, come) in [
            ("2026-12-23T23:59:59[Europe/Madrid]", false),
            ("2026-12-24T00:00[Europe/Madrid]", true),
            // The same instant, elsewhere.
            ("2026-12-23T18:00[America/New_York]", false),
            ("2026-12-24T08:00[Asia/Tokyo]", true),
            ("2027-01-01T00:00[Asia/Tokyo]", true),
        ] {
            assert_eq!(day.has_come(&now(at)), come, "{at}");
            assert_eq!(day.comes_today(&now(at)), come, "{at}");
        }
    }

    #[test]
    fn a_moment_is_the_same_everywhere_but_its_day_is_not() {
        let moment = when("2026-12-24T01:30[Europe/Madrid]");
        for (at, come, today) in [
            ("2026-12-24T01:29:59[Europe/Madrid]", false, true),
            ("2026-12-24T01:30[Europe/Madrid]", true, true),
            ("2026-12-23T23:59[Europe/Madrid]", false, false),
            // There it is still the evening before.
            ("2026-12-23T19:29[America/New_York]", false, true),
            ("2026-12-23T19:30[America/New_York]", true, true),
            ("2026-12-23T00:00[America/New_York]", false, true),
        ] {
            assert_eq!(moment.has_come(&now(at)), come, "{at}");
            assert_eq!(moment.comes_today(&now(at)), today, "{at}");
        }
    }

    #[test]
    fn when_the_clocks_change() {
        // This day has 23 hours, and the next one 24 again.
        let day = when("2026-03-30");
        assert!(!day.has_come(&now("2026-03-29T23:59[Europe/Madrid]")));
        assert!(day.has_come(&now("2026-03-30T00:00[Europe/Madrid]")));
        // In Santiago, this day begins at 1:00.
        let day = when("2026-09-06");
        let start = day.start(&time_zone(Some("America/Santiago")).unwrap());
        assert_eq!(start.to_string(), "2026-09-06T04:00:00Z");
        assert!(day.has_come(&now("2026-09-06T01:00[America/Santiago]")));
        assert!(!day.has_come(&now("2026-09-05T23:59[America/Santiago]")));

        // 2:30 doesn't exist on one day, and comes twice on another. Which one has to be said.
        assert!("2026-03-29T02:30[Europe/Madrid]".parse::<When>().is_err());
        assert!("2026-10-25T02:30[Europe/Madrid]".parse::<When>().is_err());
        let first = when("2026-10-25T02:30+02:00[Europe/Madrid]");
        let second = when("2026-10-25T02:30+01:00[Europe/Madrid]");
        let between = now("2026-10-25T02:45+02:00[Europe/Madrid]");
        assert!(first.has_come(&between) && !second.has_come(&between));

        let zone = time_zone(Some("Europe/Madrid")).unwrap();
        for (date, reason) in [
            ("2026-03-29", "doesn't exist"),
            ("2026-10-25", "comes twice"),
        ] {
            let time = Time::constant(2, 30, 0, 0);
            let error = When::at(date.parse().unwrap(), time, &zone).unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }

    #[test]
    fn it_is_written_as_it_is_read() {
        for text in ["2026-12-24", "2026-12-24T10:00:00+01:00[Europe/Madrid]"] {
            assert_eq!(when(text).to_string(), text);
        }
        assert_eq!(
            when("2026-07-01T10:00[Europe/Madrid]").to_string(),
            "2026-07-01T10:00:00+02:00[Europe/Madrid]"
        );
        // What JavaScript writes, with the zone after it.
        assert_eq!(
            when("2026-12-24T09:00:00.000Z[Europe/Madrid]").to_string(),
            "2026-12-24T10:00:00+01:00[Europe/Madrid]"
        );
        // Written before a zone changed its rules: 10:00 there stays 10:00.
        assert_eq!(
            when("2026-07-01T10:00:00+01:00[Europe/Madrid]").to_string(),
            "2026-07-01T10:00:00+02:00[Europe/Madrid]"
        );
        for text in [
            "",
            "tomorrow",
            "2026-02-30",
            "2026-12-24T10:00",
            "2026-12-24T10:00Z",
            "2026-12-24T10:00[Nowhere/City]",
        ] {
            assert!(text.parse::<When>().is_err(), "{text}");
        }
        assert!(time_zone(Some("Nowhere/City")).is_err());
    }
}
