//! Which jobs fit what the user looks for (`coding-agent/specs/05-discovery.md`, R5.10). A scan asks it where a
//! new job goes. A change of the search asks it again about every job a scan found.

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::time::UNIX_EPOCH;
use std::{env, fmt, io};

use findsyoujobs_sources::filters::{Filter, Preferences, WantedTitle, hidden_by};
use findsyoujobs_sources::job_boards::JobBoard;
use findsyoujobs_sources::posting::{Posting, Workplace as PostedWorkplace};
use findsyoujobs_sources::salary::Salary;
use findsyoujobs_store::jobs::{self, FoundJob};
use findsyoujobs_store::{Connection, Store, StoreError, prefs as rows, settings};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::countries;
use crate::error::{CoreError, ErrorCode};
use crate::jobs::Workplace;
use crate::places::{self, Index, Located, PlaceMatch, WantedPlace};
use crate::prefs;
use crate::settings::{known, stored};

/// How many jobs a check holds in memory with their texts.
const JOBS_A_READ: i64 = 20;

/// The part of the user's search that a job misses. The app keeps a posting that misses any part but the title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SearchPart {
    Title,
    Place,
    Workplace,
    JobType,
    Pay,
    Company,
    Keyword,
    Age,
}

impl fmt::Display for SearchPart {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

impl From<Filter> for SearchPart {
    fn from(filter: Filter) -> Self {
        match filter {
            Filter::Title => Self::Title,
            Filter::Place => Self::Place,
            Filter::Workplace => Self::Workplace,
            Filter::JobType => Self::JobType,
            Filter::Salary => Self::Pay,
            Filter::Company => Self::Company,
            Filter::Keyword => Self::Keyword,
            Filter::Age => Self::Age,
        }
    }
}

/// How a posting fits the user's search.
#[derive(Clone, Copy)]
pub(crate) struct Fits {
    /// The first part of the search that the posting misses.
    pub misses: Option<SearchPart>,
    /// Whether the posting misses nothing and its place may be another one than a wanted one.
    pub is_place_unclear: bool,
}

/// What the user looked for at 1 moment, and how many new jobs a scan has kept for it.
pub(crate) struct Search {
    preferences: Preferences,
    pub places: Vec<WantedPlace>,
    /// The code of the user's country, once they picked it.
    country: Option<String>,
    pub index: &'static Index,
    /// The moment that a posting's age counts to.
    pub now: i64,
    /// The new jobs of every board, those still being read too, so the live count is that of the list.
    pub found: AtomicU32,
    /// A board holds it for each write of its scan.
    pub writing: Mutex<()>,
}

impl Search {
    pub fn read(db: &Connection, index: &'static Index, now: i64) -> Result<Self, CoreError> {
        let prefs = prefs::read(db)?;
        Ok(Self {
            preferences: prefs.filters(),
            places: prefs.places,
            country: settings::get(db)?.country,
            index,
            now,
            found: AtomicU32::new(0),
            writing: Mutex::default(),
        })
    }

    pub fn titles(&self) -> &[WantedTitle] {
        &self.preferences.titles
    }

    /// The wanted places that the app can locate, which leaves out one such as "Remote".
    fn located(&self) -> Vec<Located> {
        let wanted = self.places.iter();
        wanted
            .filter_map(|place| self.index.locate_wanted(place))
            .collect()
    }

    /// The code of each country with a wanted place, or of the user's own if the app can locate no wanted place.
    pub fn countries(&self) -> Vec<&str> {
        let mut codes: Vec<&str> = Vec::new();
        for place in self.located() {
            if !codes.contains(&place.country.code) {
                codes.push(place.country.code);
            }
        }
        if codes.is_empty() {
            codes.extend(self.country.as_deref());
        }
        codes
    }

    /// Where to search on a job board: each wanted place in a country that the board serves, by the board's own name,
    /// and an empty text for a whole country. If the app can locate no wanted place, it searches the boards of the
    /// user's country.
    pub fn places_on(&self, board: &JobBoard) -> Vec<String> {
        let located = self.located();
        if located.is_empty() {
            let home = self.country.as_deref();
            let home = home.filter(|country| board.serves(country));
            let whole = |country| match board.with_country {
                true => countries::find(country).map(|country| country.name),
                false => Ok(""),
            };
            return (home.into_iter().flat_map(whole))
                .map(str::to_owned)
                .collect();
        }
        let mut places: Vec<String> = Vec::new();
        for place in located {
            let code = place.country.code;
            let name = match (place.city, place.region) {
                (city, region) if board.with_country => {
                    let country = Some(place.country.name.to_owned());
                    let parts = [city, region, country].into_iter().flatten();
                    parts.collect::<Vec<_>>().join(", ")
                }
                (Some(city), Some(state)) if board.with_state.iter().any(|with| with == code) => {
                    format!("{city}, {state}")
                }
                (city, region) => city.or(region).unwrap_or_default(),
            };
            let name = board.place(&name);
            if board.serves(code) && !places.contains(&name) {
                places.push(name);
            }
        }
        places
    }

    pub fn fits(&self, posting: &Posting) -> Fits {
        self.fits_with(posting, self.place_match(posting))
    }

    fn fits_with(&self, posting: &Posting, place: PlaceMatch) -> Fits {
        let is_elsewhere = |_: &Posting| place == PlaceMatch::Miss;
        let misses =
            hidden_by(posting, &self.preferences, is_elsewhere, self.now).map(SearchPart::from);
        Fits {
            misses,
            is_place_unclear: misses.is_none() && place == PlaceMatch::Unclear,
        }
    }

    fn place_match(&self, posting: &Posting) -> PlaceMatch {
        self.index.place_match(&self.places, posting)
    }
}

/// Keeps what the user looks for, and marks the jobs that miss it.
pub(crate) fn set(
    db: &Connection,
    index: &'static Index,
    preferences: &rows::Preferences,
) -> Result<Result<(), CoreError>, StoreError> {
    rows::set(db, preferences)?;
    Ok(check(db, index))
}

/// Checks every stored job when another build of the app checked them last, because this one may read a place or a
/// title in another way. So the list is right from the first start after an update.
pub(crate) async fn check_after_update(store: &Store) -> Result<(), CoreError> {
    let build = this_build().map_err(|error| {
        let detail = format!("the app did not read its own file: {error}");
        CoreError::new(ErrorCode::StoreFailed, detail)
    })?;
    if store.read(rows::checked_by).await?.as_ref() == Some(&build) {
        return Ok(());
    }
    let index = places::index().await?;
    let checked = store.write(move |db| match check(db, index) {
        Ok(()) => Ok(Ok(rows::set_checked_by(db, &build)?)),
        failed => Ok(failed),
    });
    checked.await?
}

/// The size and the time of the app's own file, which each build writes anew.
fn this_build() -> io::Result<String> {
    let file = env::current_exe()?.metadata()?;
    let written = file.modified()?.duration_since(UNIX_EPOCH);
    let written = written.map_err(io::Error::other)?.as_millis();
    Ok(format!("{written} {}", file.len()))
}

/// What the user looks for at 1 moment. Many jobs share 1 place text, and it reads each text 1 time.
struct Judge {
    search: Search,
    places: HashMap<(String, PostedWorkplace), PlaceMatch>,
}

impl Judge {
    fn read(db: &Connection, index: &'static Index) -> Result<Self, CoreError> {
        Ok(Self {
            search: Search::read(db, index, 0)?,
            places: HashMap::new(),
        })
    }

    /// Marks a job with the part of the search that it misses, or with none, and with whether its place is unclear.
    /// A job's age counts to the moment a scan found it, so 1 that only grew old misses nothing.
    fn mark(&mut self, db: &Connection, job: FoundJob) -> Result<(), CoreError> {
        let Self { search, places } = self;
        let (id, was) = (job.id.clone(), (job.misses.clone(), job.is_place_unclear));
        search.now = job.ingested_at;
        let posting = posting(job)?;
        let text = (posting.location_text.clone(), posting.workplace);
        let place = *places
            .entry(text)
            .or_insert_with(|| search.place_match(&posting));
        let fits = search.fits_with(&posting, place);
        let misses = fits.misses.map(|part| part.to_string());
        if (misses.as_deref(), fits.is_place_unclear) != (was.0.as_deref(), was.1) {
            jobs::set_fit(db, &id, misses.as_deref(), fits.is_place_unclear)?;
        }
        Ok(())
    }
}

/// Marks 1 job by what the user looks for now.
pub(crate) fn check_job(db: &Connection, index: &'static Index, id: &str) -> Result<(), CoreError> {
    match jobs::found(db, id)? {
        Some(job) => Judge::read(db, index)?.mark(db, job),
        None => Ok(()),
    }
}

/// Marks every job that a scan found by what the user looks for now.
pub(crate) fn check(db: &Connection, index: &'static Index) -> Result<(), CoreError> {
    check_after(db, index, "", || true).map(drop)
}

/// Marks the jobs after the id `last`, in the order of their ids, while it `goes_on`. Returns the id of the last job
/// that it marked, or none once it marked every job.
pub(crate) fn check_after(
    db: &Connection,
    index: &'static Index,
    last: &str,
    goes_on: impl Fn() -> bool,
) -> Result<Option<String>, CoreError> {
    let (mut judge, mut last) = (Judge::read(db, index)?, last.to_owned());
    loop {
        let some = jobs::found_after(db, &last, JOBS_A_READ)?;
        if some.is_empty() {
            return Ok(None);
        }
        for job in some {
            last.clone_from(&job.id);
            judge.mark(db, job)?;
            if !goes_on() {
                return Ok(Some(last));
            }
        }
    }
}

/// The job as its board listed it. It names no source.
pub(crate) fn posting(job: FoundJob) -> Result<Posting, CoreError> {
    Ok(Posting {
        url: job.canonical_url,
        board_url: job.board_url,
        job_types: stored("job_types", job.job_types)?,
        posted_at: job.posted_at,
        salary_text: job.pay.text,
        title: job.title,
        company: job.company,
        location_text: job.location_text,
        workplace: match known("workplace", &job.workplace)? {
            Workplace::Remote => PostedWorkplace::Remote,
            Workplace::Hybrid => PostedWorkplace::Hybrid,
            Workplace::Onsite => PostedWorkplace::Onsite,
            Workplace::Unknown => PostedWorkplace::Unknown,
        },
        description: job.description,
        salary: Some(Salary {
            min: job.pay.min,
            max: job.pay.max,
            currency: job.pay.currency,
        }),
        ..Posting::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::{PlaceKind, every_place, loaded};

    /// What forms and job boards call 4 of the cities.
    const OTHER_NAMES: [(&str, &str); 4] = [
        ("Frankfurt am Main", "Frankfurt"),
        ("Köln", "Cologne"),
        ("New York City", "New York"),
        ("Århus", "Aarhus"),
    ];

    /// The index writes 2 equal parts in a row 1 time, so the city of Delhi is "Delhi, India".
    fn written(parts: &str) -> String {
        let mut parts: Vec<&str> = parts.split(", ").collect();
        parts.dedup();
        parts.join(", ")
    }

    /// The name to search for and the parts around it, as the label of the wanted place gives them.
    fn named(wanted: &WantedPlace) -> (PlaceKind, String) {
        let label = &wanted.label;
        let (own, around) = label.split_once(", ").unwrap_or((label, ""));
        let other = OTHER_NAMES.iter().find(|(name, _)| *name == own);
        let label = other.map_or(label.clone(), |(_, other)| format!("{other}, {around}"));
        (wanted.kind, written(&label))
    }

    fn searched(place: Located) -> (PlaceKind, String) {
        let kind = match (&place.city, &place.region) {
            (Some(_), _) => PlaceKind::City,
            (None, Some(_)) => PlaceKind::Region,
            (None, None) => PlaceKind::Country,
        };
        let country = Some(place.country.name.to_owned());
        let parts = [place.city, place.region, country];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        (kind, written(&parts.join(", ")))
    }

    #[test]
    fn r5_37_each_place_of_the_index_is_searched_by_its_own_name() {
        let index = loaded();
        let mut count = 0;
        let mut wrong = Vec::new();
        for wanted in every_place(index) {
            let own = named(&wanted);
            let search = Search {
                preferences: Preferences::default(),
                places: vec![wanted],
                country: None,
                index,
                now: 0,
                found: AtomicU32::new(0),
                writing: Mutex::default(),
            };
            let searches: Vec<_> = search.located().into_iter().map(searched).collect();
            count += 1;
            if searches != [own.clone()] {
                wrong.push((own, searches));
            }
        }
        assert_eq!(count, 38_266);
        assert!(
            wrong.is_empty(),
            "{} places, such as {:#?}",
            wrong.len(),
            &wrong[..wrong.len().min(5)]
        );
    }
}
