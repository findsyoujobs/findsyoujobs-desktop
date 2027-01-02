//! The job boards that the app reads in Chrome, and what 1 result of a search says
//! (`coding-agent/specs/05-discovery.md`, R5.26).

use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use std::sync::LazyLock;

use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use regex::Regex;
use serde::{Deserialize, Serialize};
use time::{Date, Month, OffsetDateTime};
use url::Url;
use url::form_urlencoded::byte_serialize;

use crate::board::{Listing, Rejected, finish, place};
use crate::posting::{JobType, Posting, Workplace};
use crate::salary::Salary;
use crate::text::moment;

const MINUTE: i64 = 60 * 1_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// 1 row of `data/boards.toml`. Each selector is a CSS selector, and those of a card look inside the card. A row with
/// `{site}` in its addresses has a site for each country, and `shipped` makes 1 board of each site.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobBoard {
    pub name: String,
    pub url: String,
    /// What stands for `{site}` in a country where it is not the code of the country in small letters.
    #[serde(default)]
    sites: HashMap<String, String>,
    /// The ISO 3166-1 codes of the countries it serves. A row with none serves every country.
    pub countries: Vec<String>,
    /// Whether the app reads it on the candidate's own account.
    pub needs_sign_in: bool,
    /// Where its apply button leads.
    pub apply: ApplyAt,
    /// The address of 1 page of results, those of the newest jobs, with `{title}`, `{place}` and `{page}` in it, and
    /// `{length}` for how many letters the title has. The results of an address with no `{page}` are 1 page.
    search: String,
    /// The heading that says how many jobs the search found, on a board with such a heading.
    pub total: Option<String>,
    /// What stands in place of the results when the search found no job, on a board with no such heading.
    pub none: Option<String>,
    /// 1 result of a search.
    pub card: String,
    /// What a click opens the job with.
    pub link: String,
    /// How a card names its job when its link leads nowhere a person could return to.
    pub by_id: Option<ById>,
    pub title: String,
    pub company: String,
    /// What stands between the company and the title of a board that writes both in 1 heading.
    between: Option<String>,
    pub place: String,
    /// The short notes on a card, such as the pay and the hours.
    pub facts: String,
    pub posted: Option<String>,
    /// The text of the job, once a click on its link opened it, with `{id}` in it where the card has one.
    pub text: String,
    /// What stands in place of the text when the board has only a link to the job.
    pub elsewhere: Option<String>,
    pub opens: Opens,
    /// The pace of a board that refuses a faster reader.
    pub seconds_a_job: Option<u64>,
    /// The most pages of results that the app loads in any hour. A scan gives such a board 1 try. When the board refuses
    /// it, the app asks nothing of the board for an hour, and Chrome goes on to say the same of itself. Such a board
    /// refuses also with a page of its own in place of the results, such as a sign-in or its front page.
    pub pages_an_hour: Option<u32>,
    /// The button that takes away the box over the results: it refuses the cookies, or declines alerts by mail.
    pub dismiss: Option<String>,
    /// What the board calls a place that it does not find by the app's name for it. A city that comes with its state is
    /// the state here if the row names the state alone. A place that the board can't find has an empty text, so the
    /// search covers the whole country, and the app leaves out the jobs that are elsewhere. The name `*` stands for every
    /// place that the row does not name.
    #[serde(default)]
    places: HashMap<String, String>,
    /// The countries where a search names a city with its state, such as `Arlington, Virginia`, because the board takes
    /// the city's name alone for another place.
    #[serde(default)]
    pub with_state: Vec<String>,
    /// Whether a search names a place with its state and its country, because 1 site serves them all.
    #[serde(default)]
    pub with_country: bool,
    /// What the board calls all of a country, by the country's code, if a search with no place reads other jobs or gives
    /// no text of a job.
    #[serde(default)]
    whole: HashMap<String, String>,
}

/// The attribute of a card or of its link that holds the job's id, and the job's own address with `{id}` in it. The id
/// is what stands after the last colon there, as in `job:42`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ById {
    pub attribute: String,
    pub address: String,
}

/// Where the job of a clicked result opens.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Opens {
    /// In a tab of its own.
    Tab,
    /// Beside the results, until the next job takes its place.
    Beside,
    /// Over the results, with the button that closes it.
    Over(String),
}

/// Where the apply button of a job board leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyAt {
    Employer,
    BoardSignIn,
    /// The page names whom to write to.
    ContactDetails,
    /// The page hides the employer's own form, and the board's form works only on the candidate's account there. So the
    /// candidate applies by hand.
    ByHand,
}

/// What 1 result of a search says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Card {
    /// Empty on a board whose cards need none.
    pub id: String,
    pub link: String,
    pub title: String,
    pub company: String,
    pub place: String,
    pub facts: Vec<String>,
    pub posted: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobBoards {
    /// The countries where the app can't read a board yet, by the board's name.
    pub planned: BTreeMap<String, Vec<String>>,
    #[serde(rename = "board")]
    pub rows: Vec<JobBoard>,
}

/// Why a row says nothing that the app can use.
pub type Unreadable = toml::de::Error;

/// The job boards that the app ships with.
pub fn shipped() -> Result<JobBoards, Unreadable> {
    let JobBoards { planned, rows } = toml::from_str(include_str!("../data/boards.toml"))?;
    let rows = rows.into_iter().flat_map(JobBoard::on_its_sites).collect();
    Ok(JobBoards { planned, rows })
}

/// The job board of 1 row that the table does not hold.
pub fn row(text: &str) -> Result<JobBoard, Unreadable> {
    toml::from_str(text)
}

/// Whether a board of these countries has jobs in this one. A board with no country serves every country.
pub fn serves(countries: &[String], country: &str) -> bool {
    countries.is_empty() || countries.iter().any(|served| served == country)
}

/// What a card writes after its city: how far it is, or how many more places the job has.
static AFTER_CITY: LazyLock<Regex> =
    LazyLock::new(|| crate::salary::pattern(r"\s*(\(\d+ km\)|\+ \d+ \S+)$"));

impl JobBoard {
    fn on_its_sites(self) -> Vec<Self> {
        if !self.url.contains("{site}") {
            return vec![self];
        }
        let at = |country: &String| {
            let site = self.sites.get(country).cloned();
            let site = site.unwrap_or_else(|| country.to_lowercase());
            let on_site = |address: &str| address.replace("{site}", &site);
            Self {
                url: on_site(&self.url),
                search: on_site(&self.search),
                by_id: self.by_id.as_ref().map(|by_id| ById {
                    attribute: by_id.attribute.clone(),
                    address: on_site(&by_id.address),
                }),
                countries: vec![country.clone()],
                ..self.clone()
            }
        };
        self.countries.iter().map(at).collect()
    }

    /// Whether a board that gives a number of pages an hour shows this page in place of its results and its jobs.
    pub fn is_wall(&self, url: &str) -> bool {
        let path = |url: &str| {
            let url = Url::parse(url).ok().filter(Url::has_host)?;
            Some(url.path().trim_end_matches('/').to_owned())
        };
        let Some(shown) = path(url).filter(|_| self.pages_an_hour.is_some()) else {
            return false;
        };
        let of_a_job = |by_id: &ById| path(&by_id.address.replace("{id}", ""));
        let job = self.by_id.as_ref().and_then(of_a_job);
        let is_job = job.is_some_and(|job| shown.starts_with(&job));
        !is_job && path(&self.results("", "", 1)).is_some_and(|results| shown != results)
    }

    /// Whether the candidate applies by hand to the job at this link, whatever board or mail named it.
    pub fn applies_by_hand(&self, link: &str) -> bool {
        let host = |link: &str| Some(Url::parse(link).ok()?.host_str()?.to_owned());
        let (Some(own), Some(host)) = (host(&self.url), host(link)) else {
            return false;
        };
        let own = own.trim_start_matches("www.");
        let is_own =
            (host.strip_suffix(own)).is_some_and(|sub| sub.is_empty() || sub.ends_with('.'));
        is_own && self.apply == ApplyAt::ByHand
    }

    pub fn serves(&self, country: &str) -> bool {
        serves(&self.countries, country)
    }

    /// The board's name for a place that the app calls `name`. The app writes the long vowels of an Indian name, as in
    /// "Thāne", and no board does.
    pub fn place(&self, name: &str) -> String {
        let letters = DecomposingNormalizerBorrowed::new_nfd().normalize(name);
        let plain = letters.replace('\u{304}', "");
        let plain = ComposingNormalizerBorrowed::new_nfc().normalize(&plain);
        let state = plain.rsplit_once(", ").map(|(_, state)| state);
        let known = (self.places.get(&*plain))
            .or_else(|| self.places.get(state?))
            .or_else(|| self.places.get("*"));
        known.cloned().unwrap_or_else(|| plain.into_owned())
    }

    pub fn is_paged(&self) -> bool {
        self.search.contains("{page}")
    }

    /// The address of a page of results, from 1 on. An empty place is every place that the board serves. A `+` is a space
    /// only behind the `?`.
    pub fn results(&self, title: &str, place: &str, page: usize) -> String {
        let mut countries = self.countries.iter();
        let whole = countries.find_map(|country| self.whole.get(country));
        let place = match (place, whole) {
            ("", Some(whole)) => whole,
            _ => place,
        };
        let filled = |part: &str, space: &str| {
            let encoded = |text: &str| {
                let encoded: String = byte_serialize(text.as_bytes()).collect();
                encoded.replace('+', space)
            };
            part.replace("{length}", &title.chars().count().to_string())
                .replace("{title}", &encoded(title))
                .replace("{place}", &encoded(place))
                .replace("{page}", &page.to_string())
        };
        let (path, query) = self.search.split_once('?').unwrap_or((&self.search, ""));
        format!("{}?{}", filled(path, "%20"), filled(query, "+"))
    }

    /// Adds the jobs of a page of results that the listing does not have. `country` is the name of the only country that
    /// the board serves, for a card that names none. `now` is the moment, in milliseconds since 1970, that the ages on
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
        let named = city.rsplit(", ").next().unwrap_or_default();
        let country = country.filter(|country| !named.is_empty() && named != *country);
        let (company, title) = (self.between.as_ref())
            .and_then(|between| card.title.split_once(between))
            .map(|(company, title)| (company.to_owned(), title.to_owned()))
            .unwrap_or((card.company, card.title));
        let notes = card.facts.join(", ");
        let pay = card.facts.iter().find_map(|fact| {
            let salary = Salary::from_text(fact).filter(|salary| salary.currency.is_some())?;
            Some((fact.clone(), salary))
        });
        let (salary_text, salary) = pay.unzip();
        let posting = Posting {
            url: Some(card.link),
            title,
            company,
            location_text: place(Some(city), None, country.map(str::to_owned)),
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

/// When a card says its job went up: an ISO moment, "30.12.2026", "21 December", "Yesterday", "6 days ago", "a month
/// ago" or "24h". A day with no year is the last such day.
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
            return Some(now - count.parse().unwrap_or(1) * unit);
        }
        [age, ..]
            if age.ends_with(['h', 'd']) && age.starts_with(|sign: char| sign.is_ascii_digit()) =>
        {
            let (count, unit) = age.split_at(age.len() - 1);
            let unit = if unit == "h" { 60 * MINUTE } else { DAY };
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
