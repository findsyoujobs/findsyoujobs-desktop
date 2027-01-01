//! What the user looks for (`coding-agent/specs/04-onboarding.md`). The scan applies it.

use std::collections::HashSet;

use findsyoujobs_sources::filters::{Floor, Preferences, WantedTitle};
use findsyoujobs_sources::posting::{JobType as PostedType, Workplace as PostedWorkplace};
use findsyoujobs_sources::title::title_words;
use findsyoujobs_sources::words::fold;
use findsyoujobs_store::prefs::{self, Preferences as Row};
use findsyoujobs_store::{Connection, onboarding, settings};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::app::NoInput;
use crate::countries::{self, COUNTRIES};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::onboarding::{Step, no_title};
use crate::places::{self, Index, PlaceKind, WantedPlace};
use crate::schedule::ScanEvery;
use crate::search;
use crate::settings::{known, named, stored};
use crate::titles::{FromResume, TitlesCall, last_call};

/// The most items in 1 list.
const MOST: usize = 100;
/// The most characters in 1 item.
pub(crate) const LONGEST: usize = 100;
/// How many job types there are.
const TYPES: usize = 8;
const MOST_PAY: u32 = 2_000_000_000;
const FRESHNESS: [Option<u16>; 6] = [None, Some(1), Some(3), Some(7), Some(14), Some(30)];

/// Where the work happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum WantedWorkplace {
    Remote,
    Hybrid,
    Onsite,
}

/// How the work is hired.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum JobType {
    FullTime,
    PartTime,
    Contract,
    Temporary,
    Internship,
    Volunteer,
    PerDiem,
    Other,
}

/// A pay a year: the least that the user accepts, or what their job pays now. The amount keeps the
/// currency they typed it in.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PayFloor {
    /// In whole units of the currency. 0 is the pay of a candidate with no job, and never the least
    /// that they accept.
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST_PAY)))]
    pub amount: u32,
    /// ISO 4217.
    pub currency: String,
}

/// The output of `prefs.get` and `prefs.save`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Prefs {
    /// A job passes when its title names 1 of these, in any of its spellings.
    pub titles: Vec<String>,
    /// The user's country until they pick a place, and empty when any place will do.
    pub places: Vec<WantedPlace>,
    pub workplaces: Vec<WantedWorkplace>,
    pub job_types: Vec<JobType>,
    /// Null when any pay will do.
    pub pay_floor: Option<PayFloor>,
    /// How many days old a posting may be, or null for any age.
    #[cfg_attr(feature = "schema", schemars(schema_with = "freshness"))]
    pub freshness_days: Option<u16>,
    pub exclude_companies: Vec<String>,
    pub exclude_keywords: Vec<String>,
    pub scan_every: ScanEvery,
    /// The currency of the user's country, or null until they pick a country.
    pub default_currency: Option<&'static str>,
    /// What a model suggested from the resume, or null before the first time.
    pub suggested: Option<FromResume>,
    /// The call for those titles, or null while the app has made none for the kept resume.
    pub titles_call: Option<TitlesCall>,
}

/// The input of `prefs.save`. A field it leaves out stays as it is.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PrefsPatch {
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub titles: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<WantedPlace>"))]
    pub places: Option<Vec<WantedPlace>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<WantedWorkplace>"))]
    pub workplaces: Option<Vec<WantedWorkplace>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<JobType>"))]
    pub job_types: Option<Vec<JobType>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Option<PayFloor>"))]
    pub pay_floor: Option<Option<PayFloor>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(schema_with = "freshness"))]
    pub freshness_days: Option<Option<u16>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub exclude_companies: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<String>"))]
    pub exclude_keywords: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "named",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "schema", schemars(with = "ScanEvery"))]
    pub scan_every: Option<ScanEvery>,
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<Prefs, CoreError> {
    ctx.store.read(|db| Ok(read(db))).await?
}

pub(crate) fn read(db: &Connection) -> Result<Prefs, CoreError> {
    let (row, settings) = (prefs::get(db)?, settings::get(db)?);
    let (suggested, call) = (prefs::suggested(db)?, last_call(db)?);
    let country = settings
        .country
        .as_deref()
        .map(countries::find)
        .transpose()?;
    let (workplaces, job_types) = (workplaces(&row), stored("job_types", row.job_types)?);
    let titles: Vec<String> = stored("titles", row.titles)?;
    let suggested = suggested
        .map(|row| FromResume::read(row, &titles))
        .transpose()?;
    Ok(Prefs {
        titles,
        places: match row.places {
            Some(picked) => stored("places", picked)?,
            None => country.map(WantedPlace::from).into_iter().collect(),
        },
        workplaces,
        job_types,
        pay_floor: row
            .floor
            .map(|(amount, currency)| PayFloor { amount, currency }),
        freshness_days: row.freshness_days,
        exclude_companies: stored("exclude_companies", row.exclude_companies)?,
        exclude_keywords: stored("exclude_keywords", row.exclude_keywords)?,
        scan_every: known("scan_every", &row.scan_every)?,
        default_currency: country.map(|country| country.currency),
        suggested,
        titles_call: call.map(TitlesCall::try_from).transpose()?,
    })
}

fn workplaces(row: &Row) -> Vec<WantedWorkplace> {
    [
        (row.remote, WantedWorkplace::Remote),
        (row.hybrid, WantedWorkplace::Hybrid),
        (row.onsite, WantedWorkplace::Onsite),
    ]
    .into_iter()
    .filter_map(|(is_wanted, workplace)| is_wanted.then_some(workplace))
    .collect()
}

pub async fn save(ctx: Ctx, patch: PrefsPatch) -> Result<Prefs, CoreError> {
    let titles = patch
        .titles
        .map(|titles| listed("titles", titles, spelled_out));
    let companies = patch
        .exclude_companies
        .map(|names| listed("exclude_companies", names, str::to_lowercase));
    let keywords = patch
        .exclude_keywords
        .map(|words| listed("exclude_keywords", words, str::to_lowercase));
    let (titles, companies, keywords) = (
        titles.transpose()?,
        companies.transpose()?,
        keywords.transpose()?,
    );
    let index = places::index().await?;
    let places = patch.places.map(|places| known_places(index, places));
    let places = places.transpose()?;
    if patch.workplaces.as_ref().is_some_and(Vec::is_empty) {
        return Err(refused("a search needs at least 1 workplace"));
    }
    if patch.job_types.as_ref().is_some_and(Vec::is_empty) {
        return Err(refused("a search needs at least 1 job type"));
    }
    if let Some(Some(floor)) = &patch.pay_floor {
        let is_known = COUNTRIES
            .iter()
            .any(|country| country.currency == floor.currency);
        if !is_known || floor.amount == 0 || floor.amount > MOST_PAY {
            let PayFloor { amount, currency } = floor;
            return Err(refused(&format!("no pay is {amount} {currency}")));
        }
    }
    if let Some(days) = patch.freshness_days
        && !FRESHNESS.contains(&days)
    {
        let offered = json!(FRESHNESS);
        return Err(refused(&format!("freshness_days must be one of {offered}")));
    }
    if titles.as_ref().is_some_and(Vec::is_empty) {
        let step = ctx.store.read(onboarding::step).await?;
        if known::<Step>("step", &step)? > Step::Wanted {
            return Err(no_title());
        }
    }
    let write = move |db: &Connection| {
        let mut row = prefs::get(db)?;
        if let Some(titles) = titles {
            row.titles = json!(titles);
        }
        if let Some(places) = places {
            row.places = Some(json!(places));
        }
        if let Some(workplaces) = patch.workplaces {
            row.remote = workplaces.contains(&WantedWorkplace::Remote);
            row.hybrid = workplaces.contains(&WantedWorkplace::Hybrid);
            row.onsite = workplaces.contains(&WantedWorkplace::Onsite);
        }
        if let Some(job_types) = patch.job_types {
            row.job_types = json!(job_types);
        }
        if let Some(floor) = patch.pay_floor {
            row.floor = floor.map(|floor| (floor.amount, floor.currency));
        }
        if let Some(days) = patch.freshness_days {
            row.freshness_days = days;
        }
        if let Some(companies) = companies {
            row.exclude_companies = json!(companies);
        }
        if let Some(keywords) = keywords {
            row.exclude_keywords = json!(keywords);
        }
        if let Some(every) = patch.scan_every {
            row.scan_every = every.to_string();
        }
        search::set(db, index, &row)
    };
    ctx.store.write(write).await??;
    ctx.schedule.changed.notify_one();
    get(ctx, NoInput {}).await
}

fn refused(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::InvalidInput, detail)
}

/// A job title in 1 spelling, so "Back-End Engineer" is the same title as "Backend Engineer".
pub(crate) fn spelled_out(title: &str) -> String {
    title_words(title).join(" ")
}

/// The texts of a list with 1 space between words and none empty. Of 2 texts with the same `key`, it keeps the
/// first.
pub(crate) fn distinct(
    texts: impl Iterator<Item = String>,
    key: fn(&str) -> String,
) -> Vec<String> {
    let mut seen = HashSet::new();
    texts
        .map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|text| !text.is_empty() && seen.insert(key(text)))
        .collect()
}

fn listed(
    field: &str,
    texts: Vec<String>,
    key: fn(&str) -> String,
) -> Result<Vec<String>, CoreError> {
    let texts = distinct(texts.into_iter(), key);
    if texts.len() > MOST {
        let count = texts.len();
        return Err(refused(&format!("{field} has {count} items, over {MOST}")));
    }
    if texts.iter().any(|text| text.chars().count() > LONGEST) {
        return Err(refused(&format!(
            "an item of {field} is over {LONGEST} characters"
        )));
    }
    Ok(texts)
}

fn known_places(index: &Index, places: Vec<WantedPlace>) -> Result<Vec<WantedPlace>, CoreError> {
    let mut known: Vec<WantedPlace> = Vec::new();
    for place in places {
        let places = if place.kind == PlaceKind::Typed {
            let label = listed("places", vec![place.label], str::to_lowercase)?.pop();
            let label = label
                .filter(|label| fold(label).contains(char::is_alphanumeric))
                .ok_or_else(|| refused("a place has no name"))?;
            index.typed(label, &known)
        } else {
            let known = index.known(&place);
            vec![known.ok_or_else(|| refused(&format!("the app knows no place {}", place.label)))?]
        };
        for place in places {
            if !known.contains(&place) {
                known.push(place);
            }
        }
    }
    if known.len() > MOST {
        return Err(refused(&format!("places has over {MOST} items")));
    }
    Ok(known)
}

impl Prefs {
    /// The preferences in the form that the filter reads. The places stand apart, because the index judges them.
    pub(crate) fn filters(&self) -> Preferences {
        Preferences {
            titles: self.titles.iter().cloned().map(WantedTitle::new).collect(),
            workplaces: self.workplaces.iter().copied().map(Into::into).collect(),
            job_types: self.job_types.iter().copied().map(Into::into).collect(),
            floor: self.pay_floor.as_ref().map(|floor| Floor {
                amount: floor.amount.into(),
                currency: floor.currency.clone(),
            }),
            max_age_days: self.freshness_days.map(Into::into),
            excluded_companies: self.exclude_companies.clone(),
            excluded_keywords: self.exclude_keywords.clone(),
        }
    }
}

impl From<WantedWorkplace> for PostedWorkplace {
    fn from(workplace: WantedWorkplace) -> Self {
        match workplace {
            WantedWorkplace::Remote => Self::Remote,
            WantedWorkplace::Hybrid => Self::Hybrid,
            WantedWorkplace::Onsite => Self::Onsite,
        }
    }
}

impl Prefs {
    /// The job types the user picked, or none while every type will do.
    pub(crate) fn narrowed_types(&self) -> Vec<PostedType> {
        let types = self.job_types.iter().copied().map(Into::into);
        types.filter(|_| self.job_types.len() < TYPES).collect()
    }
}

impl From<JobType> for PostedType {
    fn from(job_type: JobType) -> Self {
        match job_type {
            JobType::FullTime => Self::FullTime,
            JobType::PartTime => Self::PartTime,
            JobType::Contract => Self::Contract,
            JobType::Temporary => Self::Temporary,
            JobType::Internship => Self::Internship,
            JobType::Volunteer => Self::Volunteer,
            JobType::PerDiem => Self::PerDiem,
            JobType::Other => Self::Other,
        }
    }
}

#[cfg(feature = "schema")]
fn freshness(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "enum": FRESHNESS })
}
