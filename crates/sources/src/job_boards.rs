//! The job boards that the app reads in Chrome, and what 1 result of a search says
//! (`coding-agent/specs/05-discovery.md`, R5.26).

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use time::{Date, Month, OffsetDateTime};
use url::form_urlencoded::byte_serialize;

use crate::board::{Listing, Rejected, finish, place};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::Salary;
use crate::text::moment;

const MINUTE: i64 = 60 * 1_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// 1 row of `data/boards.toml`. Each selector is a CSS selector, and those of a card look inside the card.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobBoard {
    pub name: String,
    pub url: String,
    /// The ISO 3166-1 codes of the countries it serves. A row with none serves every country.
    pub countries: Vec<String>,
    /// Whether the app reads it on the candidate's own account.
    pub needs_sign_in: bool,
    /// Where its apply button leads.
    pub apply: ApplyAt,
    /// The address of 1 page of results, those of the newest jobs, with `{title}`, `{place}` and `{page}` in it.
    search: String,
    /// The heading that says how many jobs the search found.
    pub total: String,
    /// 1 result of a search.
    pub card: String,
    pub link: String,
    pub title: String,
    pub company: String,
    pub place: String,
    /// The short notes on a card, such as the pay and the hours.
    pub facts: String,
    pub posted: String,
    /// The text of the job, once a click on its link opened it.
    pub text: String,
    /// What stands in place of the text when the board has only a link to the job.
    pub elsewhere: Option<String>,
    /// The button that closes a job that opened over the results. A job of a row with none opens in a tab of its own.
    pub close: Option<String>,
    /// The button that takes away the box over the results: it refuses the cookies, or declines alerts by mail.
    pub dismiss: Option<String>,
    /// What the board calls a place that it does not find by the app's name for it. A place that it can't find has an
    /// empty text, so the search covers the whole country, and the app leaves out the jobs that are elsewhere.
    places: HashMap<String, String>,
}

/// Where the apply button of a job board leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyAt {
    Employer,
    BoardSignIn,
    /// The page names whom to write to.
    ContactDetails,
}

/// What 1 result of a search says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Card {
    pub link: String,
    pub title: String,
    pub company: String,
    pub place: String,
    pub facts: Vec<String>,
    pub posted: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Table {
    board: Vec<JobBoard>,
}

/// The job boards that the app ships with.
pub fn shipped() -> Result<Vec<JobBoard>, toml::de::Error> {
    let table: Table = toml::from_str(include_str!("../data/boards.toml"))?;
    Ok(table.board)
}

/// What a card writes after its city: how far it is, or how many more places the job has.
static AFTER_CITY: LazyLock<Regex> =
    LazyLock::new(|| crate::salary::pattern(r"\s*(\(\d+ km\)|\+ \d+ \S+)$"));

impl JobBoard {
    pub fn serves(&self, country: &str) -> bool {
        self.countries.is_empty() || self.countries.iter().any(|served| served == country)
    }

    /// The board's name for a place that the app calls `name`.
    pub fn place<'a>(&'a self, name: &'a str) -> &'a str {
        self.places.get(name).map_or(name, String::as_str)
    }

    /// The address of a page of results, from 1 on. An empty place is every place that the board serves.
    pub fn results(&self, title: &str, place: &str, page: usize) -> String {
        let in_address = |text: &str| byte_serialize(text.as_bytes()).collect::<String>();
        self.search
            .replace("{title}", &in_address(title))
            .replace("{place}", &in_address(place))
            .replace("{page}", &page.to_string())
    }

    /// Adds the jobs of a page of results that the listing does not have. `country` is the name of the only country that
    /// the board serves, because its cards name none. `now` is the moment, in milliseconds since 1970, that the ages on
    /// the cards count to.
    pub fn add(
        &'static self,
        listing: &mut Listing,
        cards: Vec<Card>,
        country: Option<&str>,
        now: i64,
    ) {
        let postings = cards.into_iter();
        listing.add(postings.map(|card| self.posting(card, country, now)));
    }

    fn posting(
        &'static self,
        card: Card,
        country: Option<&str>,
        now: i64,
    ) -> Result<Posting, Rejected> {
        let city = AFTER_CITY.replace(&card.place, "").into_owned();
        let country = country.map(str::to_owned).filter(|_| !city.is_empty());
        let notes = card.facts.join(", ");
        let pay = card.facts.iter().find_map(|fact| {
            let salary = Salary::from_text(fact).filter(|salary| salary.currency.is_some())?;
            Some((fact.clone(), salary))
        });
        let (salary_text, salary) = pay.unzip();
        let posting = Posting {
            url: Some(card.link),
            title: card.title,
            company: card.company,
            location_text: place(Some(city), None, country),
            workplace: Workplace::from_text(&notes, ""),
            job_types: JobType::from_text(&notes),
            posted_at: posted_at(&card.posted, now),
            posted_text: card.posted,
            salary_text: salary_text.unwrap_or_default(),
            salary,
            ..Posting::default()
        };
        finish(posting, &self.name, &self.url, "")
    }
}

/// When a card says its job went up: an ISO moment, "30.12.2026", "21 December", "Yesterday" or "6 days ago". A day
/// with no year is the last such day.
fn posted_at(text: &str, now: i64) -> Option<i64> {
    if let Some(moment) = moment(text) {
        return Some(moment);
    }
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    (0..words.len()).find_map(|at| moment_of(&words[at..], now))
}

fn moment_of(words: &[&str], now: i64) -> Option<i64> {
    let today = OffsetDateTime::from_unix_timestamp(now / 1_000)
        .ok()?
        .date();
    let day = match words {
        [day, month, year, ..] if month.parse::<u8>().is_ok() => {
            let month = Month::try_from(month.parse::<u8>().ok()?).ok()?;
            Date::from_calendar_date(year.parse().ok()?, month, day.parse().ok()?).ok()?
        }
        [count, unit, ago, ..] if ago.eq_ignore_ascii_case("ago") => {
            let unit = match unit.trim_end_matches('s') {
                "minute" => MINUTE,
                "hour" => 60 * MINUTE,
                "day" => DAY,
                "week" => 7 * DAY,
                "month" => 30 * DAY,
                _ => return None,
            };
            return Some(now - count.parse::<i64>().ok()? * unit);
        }
        [word, ..] if ["today", "now"].contains(&&*word.to_lowercase()) => today,
        [word, ..] if word.eq_ignore_ascii_case("yesterday") => today.previous_day()?,
        [day, month, ..] => {
            let (day, month) = (day.parse().ok()?, Month::from_str(month).ok()?);
            let in_year = |year| Date::from_calendar_date(year, month, day).ok();
            let this_year = in_year(today.year()).filter(|date| *date <= today);
            this_year.or_else(|| in_year(today.year() - 1))?
        }
        _ => return None,
    };
    Some(day.midnight().assume_utc().unix_timestamp() * 1_000)
}
