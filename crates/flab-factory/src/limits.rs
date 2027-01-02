use std::{fmt, path::Path, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{
    fields::{Fields, text},
    problem::Reporter,
    yaml::{Entry, Node, Value},
};

/// An exact amount of money, such as `10 USD`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Money {
    /// Millionths of the currency's unit, so 1 USD is 1,000,000.
    pub micros: u64,
    /// Three capital letters, such as `USD`.
    pub currency: String,
}

impl Money {
    const MICROS: u64 = 1_000_000;

    fn parse(text: &str) -> Option<Self> {
        let (amount, currency) = text.split_once(' ')?;
        let (whole, fraction) = amount.split_once('.').unwrap_or((amount, "0"));
        if currency.len() != 3
            || !currency.bytes().all(|b| b.is_ascii_uppercase())
            || !(1..=6).contains(&fraction.len())
        {
            return None;
        }
        let micros = digits(whole)?
            .checked_mul(Self::MICROS)?
            .checked_add(digits(&format!("{fraction:0<6}"))?)?;
        Some(Self {
            micros,
            currency: currency.to_owned(),
        })
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.micros / Self::MICROS)?;
        let fraction = self.micros % Self::MICROS;
        if fraction > 0 {
            let fraction = format!("{fraction:06}");
            write!(f, ".{:0<2}", fraction.trim_end_matches('0'))?;
        }
        write!(f, " {}", self.currency)
    }
}

/// How often each stage may run when the factory doesn't say.
pub const DEFAULT_VISITS: u64 = 3;

/// What a run may use before Flab pauses it and asks. `None` means no limit was set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    pub cost: Option<Money>,
    pub tokens: Option<u64>,
    pub time: Option<Duration>,
    /// How often each stage may run. `None` means [`DEFAULT_VISITS`].
    pub visits: Option<u64>,
}

impl Limits {
    /// How often each stage may run.
    pub fn visits(&self) -> u64 {
        self.visits.unwrap_or(DEFAULT_VISITS)
    }
}

/// Limits as other programs read them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShownLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<Amount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u64>,
    /// How often each stage may run.
    pub visits: u64,
}

impl Default for ShownLimits {
    fn default() -> Self {
        Limits::default().shown()
    }
}

/// Money in the unit of its currency.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Amount {
    pub amount: f64,
    pub currency: String,
}

impl Money {
    #[expect(clippy::cast_precision_loss)]
    pub fn shown(&self) -> Amount {
        Amount {
            amount: self.micros as f64 / Self::MICROS as f64,
            currency: self.currency.clone(),
        }
    }
}

impl Limits {
    pub fn shown(&self) -> ShownLimits {
        ShownLimits {
            cost: self.cost.as_ref().map(Money::shown),
            tokens: self.tokens,
            seconds: self.time.map(|time| time.as_secs()),
            visits: self.visits(),
        }
    }
}

/// Reads limits that don't come from a file, with the same words as in one: `cost`, `tokens`, `time`
/// and `visits`. The error says what is wrong with them.
pub fn parse_limits(given: &[(&str, String)]) -> Result<Limits, String> {
    let entry = |(name, value): &(&str, String)| Entry {
        key: (*name).to_owned(),
        line: 1,
        value: Node {
            line: 1,
            value: Value::Text(value.clone()),
        },
    };
    let node = Node {
        line: 1,
        value: Value::Map(given.iter().map(entry).collect()),
    };
    let mut report = Reporter::new(Path::new(""));
    let limits = read_limits(node, &mut report);
    let problems = report.finish();
    if problems.is_empty() {
        return Ok(limits);
    }
    let said = problems
        .iter()
        .map(|one| format!("{} {}", one.message, one.fix));
    Err(said.collect::<Vec<_>>().join(" "))
}

/// The limits of one foreman stage.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForemanLimits {
    /// The usual limits, for this stage and the workers it starts.
    pub stage: Limits,
    /// How many workers it may start in total.
    pub workers: Option<u64>,
    /// How many workers may run at the same time.
    pub parallel: Option<u64>,
}

pub(crate) fn read_limits(node: Node, report: &mut Reporter) -> Limits {
    let line = node.line;
    let known = ["cost", "tokens", "time", "visits"];
    Fields::read(node, line, "`limits`", &known, report)
        .map(|mut fields| common_limits(&mut fields, report))
        .unwrap_or_default()
}

/// Reads a foreman's limits. `run` are the limits of the whole run, which these can't exceed.
pub(crate) fn read_foreman_limits(
    node: Node,
    run: &Limits,
    report: &mut Reporter,
) -> ForemanLimits {
    let line = node.line;
    let known = ["cost", "tokens", "time", "visits", "workers", "parallel"];
    let Some(mut fields) = Fields::read(node, line, "a foreman's `limits`", &known, report) else {
        return ForemanLimits::default();
    };
    let limits = ForemanLimits {
        workers: count(&mut fields, "workers", report),
        parallel: count(&mut fields, "parallel", report),
        stage: common_limits(&mut fields, report),
    };

    if let (Some(stage), Some(run)) = (&limits.stage.cost, &run.cost) {
        if stage.currency != run.currency {
            report.add(
                fields.line_of("cost"),
                format!(
                    "This stage's cost is in {}, but the run's is in {}.",
                    stage.currency, run.currency
                ),
                "Use one currency in the whole factory.",
            );
        } else if stage.micros > run.micros {
            too_high("cost", stage, run, &fields, report);
        }
    }
    if let (Some(stage), Some(run)) = (limits.stage.tokens, run.tokens)
        && stage > run
    {
        too_high("tokens", stage, run, &fields, report);
    }
    if let (Some(stage), Some(run)) = (limits.stage.time, run.time)
        && stage > run
    {
        too_high("time", show(stage), show(run), &fields, report);
    }
    if let (Some(workers), Some(parallel)) = (limits.workers, limits.parallel)
        && parallel > workers
    {
        report.add(
            fields.line_of("parallel"),
            format!("{parallel} workers can't run in parallel when only {workers} may be started."),
            "Lower `parallel` or raise `workers`.",
        );
    }
    limits
}

fn too_high(
    field: &str,
    stage: impl fmt::Display,
    run: impl fmt::Display,
    fields: &Fields,
    report: &mut Reporter,
) {
    report.add(
        fields.line_of(field),
        format!(
            "This stage's `{field}` limit ({stage}) is above the limit of the whole run ({run})."
        ),
        "Lower this one, or raise the one in the factory's `limits`.",
    );
}

fn common_limits(fields: &mut Fields, report: &mut Reporter) -> Limits {
    Limits {
        cost: limit(
            fields,
            "cost",
            "an amount and a currency, such as `10 USD`",
            report,
            |text| Money::parse(text).filter(|money| money.micros > 0),
        ),
        tokens: count(fields, "tokens", report),
        time: limit(
            fields,
            "time",
            "a whole number followed by `s`, `m`, `h` or `d`, such as `90m`",
            report,
            |text| duration(text).filter(|time| !time.is_zero()),
        ),
        visits: count(fields, "visits", report),
    }
}

fn count(fields: &mut Fields, name: &str, report: &mut Reporter) -> Option<u64> {
    let format = "a whole number, such as `3`";
    limit(fields, name, format, report, |text| {
        digits(text).filter(|count| *count > 0)
    })
}

/// Reads one limit. `parse` returns `None` for zero too, since such a run could never start.
fn limit<T>(
    fields: &mut Fields,
    name: &str,
    format: &str,
    report: &mut Reporter,
    parse: impl Fn(&str) -> Option<T>,
) -> Option<T> {
    let node = fields.take(name)?;
    let line = node.line;
    let text = text(node, &format!("`{name}`"), report)?;
    let value = parse(&text);
    if value.is_none() {
        report.add(
            line,
            format!("`{text}` isn't a valid `{name}` limit."),
            format!("Write {format}. It has to be more than zero."),
        );
    }
    value
}

pub(crate) fn duration(text: &str) -> Option<Duration> {
    let (number, unit) = text.split_at_checked(text.len().checked_sub(1)?)?;
    let seconds = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 60 * 60,
        "d" => 24 * 60 * 60,
        _ => return None,
    };
    Some(Duration::from_secs(
        digits(number.trim_end())?.checked_mul(seconds)?,
    ))
}

fn show(time: Duration) -> String {
    match time.as_secs() {
        seconds if seconds % 3600 == 0 => format!("{}h", seconds / 3600),
        seconds if seconds % 60 == 0 => format!("{}m", seconds / 60),
        seconds => format!("{seconds}s"),
    }
}

/// Parses plain digits. `str::parse` would also accept a leading `+`.
fn digits(text: &str) -> Option<u64> {
    text.bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| text.parse().ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_exact() {
        for (text, micros, shown) in [
            ("10 USD", 10_000_000, "10 USD"),
            ("0.5 EUR", 500_000, "0.50 EUR"),
            ("1.000001 USD", 1_000_001, "1.000001 USD"),
        ] {
            let money = Money::parse(text).unwrap();
            assert_eq!(money.micros, micros);
            assert_eq!(money.to_string(), shown);
        }
        for text in [
            "10",
            "$10",
            "10 usd",
            "10USD",
            "-1 USD",
            "+1 USD",
            "1. USD",
            ".5 USD",
            "1e3 USD",
            "0.0000001 USD",
            "99999999999999999999 USD",
            "10  USD",
            "",
        ] {
            assert_eq!(Money::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_stage_may_run_three_times_unless_the_factory_says_otherwise() {
        let limits = |visits| Limits {
            visits,
            ..Limits::default()
        };
        assert_eq!(limits(None).visits(), 3);
        assert_eq!(limits(Some(1)).visits(), 1);
    }

    #[test]
    fn durations_have_one_unit() {
        for (text, seconds) in [("30s", 30), ("90m", 5400), ("2h", 7200), ("1 d", 86400)] {
            assert_eq!(duration(text), Some(Duration::from_secs(seconds)));
        }
        for text in [
            "",
            "2",
            "h",
            "1h30m",
            "2 hours",
            "-1h",
            "1.5h",
            "2é",
            "99999999999999999999h",
        ] {
            assert_eq!(duration(text), None, "{text}");
        }
    }
}
