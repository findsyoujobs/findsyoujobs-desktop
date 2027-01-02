use std::sync::LazyLock;

use regex::Regex;

/// The time a stated amount pays for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl Period {
    fn times_a_year(self) -> f64 {
        match self {
            Period::Hour => 2080.0,
            Period::Day => 260.0,
            Period::Week => 52.0,
            Period::Month => 12.0,
            Period::Year => 1.0,
        }
    }

    pub(crate) fn named(text: &str) -> Option<Period> {
        let text = text.to_lowercase();
        let known = [
            ("hour", Period::Hour),
            ("day", Period::Day),
            ("dai", Period::Day),
            ("week", Period::Week),
            ("month", Period::Month),
            ("year", Period::Year),
            ("ann", Period::Year),
        ];
        known
            .iter()
            .find(|(word, _)| text.contains(word))
            .map(|(_, period)| *period)
    }
}

/// Stated pay in whole units a year. An end the posting leaves open is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Salary {
    pub min: Option<i64>,
    pub max: Option<i64>,
    pub currency: Option<String>,
}

const MARKS: &[(&str, &str)] = &[
    ("US$", "USD"),
    ("CA$", "CAD"),
    ("AU$", "AUD"),
    ("NZ$", "NZD"),
    ("HK$", "HKD"),
    ("MX$", "MXN"),
    ("C$", "CAD"),
    ("A$", "AUD"),
    ("S$", "SGD"),
    ("R$", "BRL"),
    ("$", "USD"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("₹", "INR"),
    ("¥", "JPY"),
    ("₪", "ILS"),
    ("₩", "KRW"),
    ("zł", "PLN"),
];
const CODES: &[&str] = &[
    "USD", "EUR", "GBP", "INR", "CAD", "AUD", "NZD", "SGD", "HKD", "CHF", "JPY", "SEK", "NOK",
    "DKK", "PLN", "CZK", "ILS", "AED", "BRL", "MXN", "ZAR", "KRW",
];
const MOST: f64 = 1e12;
const UNSCALED: f64 = 1000.0;
const LAKH: f64 = 1e5;

static CODE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"(?i)(?:^|[^a-z])({}|Rs|LPA|lakhs?|lacs?)(?:[^a-z]|$)",
        CODES.join("|")
    ))
});
static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?ix)
        (?<digits> \d{1,3} (?:[\x20\x{a0}\x{202f}'’]\d{3})+ (?:[.,]\d{1,2})? | \d+ (?:[.,]\d+)* )
        (?: \s? (?<scale> k | m | lakhs? | lacs? | lpa | l | crores? | cr ) )? \b",
    )
});
static PERIOD: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?ix)
        (?: /\s* | \b(?:per|an?)\s+ ) (hour|hr|day|week|month|mo|year|yr|annum) \b
        | \b (hourly|daily|weekly|monthly|yearly|annual|annually|p\.?a) \b",
    )
});
static JOIN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)^[\s+]*(?:-|–|—|to)\s*[^\d\s]{0,3}\s*$"));
static FROM: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\b(?:from|starting at|at least|min)\b\.?\s*[^\d\s]{0,3}\s*$"));
static UP_TO: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)\b(?:up to|max)\b\.?\s*[^\d\s]{0,3}\s*$"));

#[expect(
    clippy::unwrap_used,
    reason = "each pattern is a constant, and the tests run every one"
)]
pub(crate) fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

impl Salary {
    /// Pay from a source's own fields, or `None` when they can't be a real salary.
    ///
    /// An amount too small for a year's pay in its currency is a typing mistake or a placeholder, so it states
    /// nothing.
    pub fn yearly(
        min: Option<f64>,
        max: Option<f64>,
        currency: Option<&str>,
        period: Period,
    ) -> Option<Salary> {
        let currency = currency
            .map(|code| code.trim().to_uppercase())
            .filter(|code| code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_uppercase()));
        let least = least(currency.as_deref());
        let year = |amount: Option<f64>| {
            let year = amount? * period.times_a_year();
            (least..MOST).contains(&year).then(|| year.round() as i64)
        };
        let (min, max) = match (year(min), year(max)) {
            (None, None) => return None,
            (Some(min), Some(max)) => (Some(min.min(max)), Some(min.max(max))),
            open => open,
        };
        Some(Salary { min, max, currency })
    }

    /// Pay from the words of a posting's pay field, or `None` when they don't state it for sure.
    ///
    /// The text is a pay field and never a whole description, so every amount in it counts as pay. The result is
    /// the first range the text states, with its maximum raised to the largest amount in the text. So a pay
    /// floor hides a job only when nothing the job states reaches the floor. A minimum and a maximum stated apart,
    /// as in "from 120k, up to 150k", are 1 range. A foreign pay in lakhs is rounded to a whole lakh, so its range is
    /// the widest that the words can mean.
    pub fn from_text(text: &str) -> Option<Salary> {
        let currency = currency(text);
        let amounts = amounts(text);
        let heading = period(amounts.first()?.before).unwrap_or(Period::Year);
        let is_rounded = is_rounded(currency, &amounts);
        let mut ranges = Vec::new();
        let mut rest = amounts.as_slice();
        while let [one, after @ ..] = rest {
            let end = after
                .first()
                .filter(|_| JOIN.is_match(&PERIOD.replace_all(one.after, "")));
            let low = one.a_year(end, heading);
            let (low, high) = match end {
                Some(end) => (Some(low), Some(end.a_year(Some(one), heading))),
                None if one.after.starts_with('+') || FROM.is_match(one.before) => {
                    (Some(low), None)
                }
                None if UP_TO.is_match(one.before) => (None, Some(low)),
                None => (Some(low), Some(low)),
            };
            let (low, high) = match is_rounded {
                true => (
                    low.map(least_rounded_to),
                    high.map(|high| high + LAKH / 2.0),
                ),
                false => (low, high),
            };
            rest = &after[usize::from(end.is_some())..];
            let Some(next) = Salary::yearly(low, high, currency, Period::Year) else {
                continue;
            };
            let last: Option<Salary> = ranges.pop();
            match last.as_ref().and_then(|last| last.closed_by(&next)) {
                Some(whole) => ranges.push(whole),
                None => ranges.extend(last.into_iter().chain([next])),
            }
        }
        Salary::widest(ranges)
    }

    /// The pay in the text of a job whose pay field holds a foreign pay in lakhs, from the lowest to the highest amount
    /// that a site would write as `field` does. `None` when the text states none, or not each end of it.
    pub fn in_text(text: &str, field: &str) -> Option<Salary> {
        let (code, ends) = (currency(field)?, amounts(field));
        if !is_rounded(Some(code), &ends) {
            return None;
        }
        let (low, high) = span(ends.iter().map(Amount::worth))?;
        let amounts = amounts(text);
        let ranges = amounts.chunk_by(|amount, _| JOIN.is_match(amount.after));
        let stated = ranges.filter(|range| range.iter().any(|amount| amount.is_in(code)));
        let pay = stated.flatten().map(Amount::worth);
        let (min, max) = span(pay.filter(|pay| (low..=high).contains(&rounded(*pay))))?;
        ((rounded(min), rounded(max)) == (low, high))
            .then(|| Salary::yearly(Some(min), Some(max), Some(code), Period::Year))?
    }

    pub(crate) fn widest(ranges: Vec<Salary>) -> Option<Salary> {
        let max = ranges
            .iter()
            .map(|range| range.max)
            .reduce(|most, max| Some(most?.max(max?)))?;
        ranges
            .into_iter()
            .next()
            .map(|first| Salary { max, ..first })
            .filter(|pay| pay.min.or(pay.max).is_some())
    }

    fn closed_by(&self, next: &Salary) -> Option<Salary> {
        let (min, max) = match (self.min, self.max, next.min, next.max) {
            (Some(min), None, None, Some(max)) | (None, Some(max), Some(min), None) => (min, max),
            _ => return None,
        };
        (min <= max).then(|| Salary {
            min: Some(min),
            max: Some(max),
            currency: self.currency.clone(),
        })
    }
}

struct Amount<'a> {
    number: f64,
    scale: Option<f64>,
    before: &'a str,
    after: &'a str,
}

impl Amount<'_> {
    fn worth(&self) -> f64 {
        self.number * self.scale.unwrap_or(1.0)
    }

    /// Whether the currency stands right before or behind the amount.
    fn is_in(&self, code: &str) -> bool {
        let before = self.before.split_whitespace().next_back();
        let mut beside = before
            .into_iter()
            .chain(self.after.split_whitespace().next());
        beside.any(|word| currency(word) == Some(code))
    }

    fn a_year(&self, other: Option<&Amount>, heading: Period) -> f64 {
        let shared = other
            .filter(|_| self.number < UNSCALED)
            .and_then(|other| other.scale);
        let scale = self.scale.or(shared).unwrap_or(1.0);
        let period = period(self.after)
            .or_else(|| period(other?.after))
            .unwrap_or(heading);
        self.number * scale * period.times_a_year()
    }
}

fn amounts(text: &str) -> Vec<Amount<'_>> {
    let mut amounts: Vec<Amount> = Vec::new();
    for found in AMOUNT.captures_iter(text) {
        let (all, digits) = (found.get_match(), &found["digits"]);
        let scale = found.name("scale").map(|word| word.as_str().to_lowercase());
        if matches!((digits, scale.as_deref()), ("401", Some("k"))) {
            continue;
        }
        let start = amounts
            .last()
            .map_or(0, |last| text.len() - last.after.len());
        if let Some(last) = amounts.last_mut() {
            last.after = &text[start..all.start()];
        }
        amounts.push(Amount {
            number: number(digits, scale.is_some()),
            scale: scale.map(|word| times(&word)),
            before: &text[start..all.start()],
            after: &text[all.end()..],
        });
    }
    amounts
}

fn times(scale: &str) -> f64 {
    match scale {
        "k" => 1e3,
        "m" => 1e6,
        "cr" | "crore" | "crores" => 1e7,
        _ => LAKH,
    }
}

/// Whether a site rounded this pay to lakhs, as Glassdoor does for a reader in India.
fn is_rounded(currency: Option<&str>, amounts: &[Amount]) -> bool {
    currency.is_some_and(|code| code != "INR")
        && amounts.iter().any(|amount| amount.scale == Some(LAKH))
}

/// What such a site writes for this pay.
fn rounded(pay: f64) -> f64 {
    let thousands = (pay / 1e3).round() * 1e3;
    match thousands < LAKH {
        true => thousands,
        false => (pay / LAKH).round() * LAKH,
    }
}

fn span(amounts: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let ends = amounts.map(|amount| (amount, amount));
    ends.reduce(|(low, high), (amount, _)| (low.min(amount), high.max(amount)))
}

/// The least pay that a site writes as this one. It writes a pay under 1 lakh in thousands.
fn least_rounded_to(pay: f64) -> f64 {
    pay.min((pay - LAKH / 2.0).max(LAKH))
}

fn number(text: &str, is_scaled: bool) -> f64 {
    let digits = text.chars().filter_map(|sign| sign.to_digit(10));
    digits.fold(0.0, |sum, digit| sum * 10.0 + f64::from(digit))
        / 10_f64.powi(decimals(text, is_scaled))
}

fn decimals(text: &str, is_scaled: bool) -> i32 {
    let marks: Vec<(usize, &str)> = text.match_indices(['.', ',']).collect();
    let Some((last, mark)) = marks.last() else {
        return 0;
    };
    let after = text.len() - last - 1;
    let mixed = marks.iter().any(|(_, other)| other != mark);
    let parts_thousands = after == 3 && !(is_scaled && *mark == ".");
    if mixed || (marks.len() == 1 && !parts_thousands) {
        after as i32
    } else {
        0
    }
}

fn period(text: &str) -> Option<Period> {
    let found = PERIOD.captures(text)?;
    let word = found
        .iter()
        .skip(1)
        .flatten()
        .next()?
        .as_str()
        .to_lowercase();
    Some(match word.as_bytes() {
        [b'h', ..] => Period::Hour,
        [b'd', ..] => Period::Day,
        [b'w', ..] => Period::Week,
        [b'm', ..] => Period::Month,
        _ => Period::Year,
    })
}

fn currency(text: &str) -> Option<&'static str> {
    if let Some(code) = CODE.captures(text) {
        let code = code[1].to_uppercase();
        return CODES
            .iter()
            .copied()
            .find(|known| *known == code)
            .or(Some("INR"));
    }
    MARKS
        .iter()
        .find(|(mark, _)| text.contains(mark))
        .map(|(_, code)| *code)
}

fn least(currency: Option<&str>) -> f64 {
    match currency {
        Some("INR") => LAKH,
        Some("JPY") => 1e6,
        Some("KRW") => 1e7,
        _ => 1e4,
    }
}
