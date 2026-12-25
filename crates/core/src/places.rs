//! The places the user can pick, and which place holds which
//! (`coding-agent/specs/04-onboarding.md`, section 5.3). Every answer comes from data inside the app.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::LazyLock;

use findsyoujobs_sources::filters::Places;
use findsyoujobs_sources::words::{fold, words};
use findsyoujobs_store::settings;
use flate2::read::GzDecoder;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::countries::{COUNTRIES, Country};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const CITIES: &[u8] = include_bytes!("../data/cities.tsv.gz");
const DIVISIONS: &[u8] = include_bytes!("../data/admin1.tsv.gz");
const ALIASES: &[u8] = include_bytes!("../data/aliases.tsv.gz");
const AREAS: &str = include_str!("../data/areas.tsv");
const NAMES: &str = include_str!("../data/names.tsv");
const COUNTRY_NAMES: &str = include_str!("../data/country_names.tsv");

const MOST: usize = 8;
const LEAST_LETTERS: usize = 2;
/// A shorter prefix finds a city by its own name alone, so "can" does not find Guangzhou by "Canton".
const LEAST_ALIAS_LETTERS: usize = 4;
/// How much an exact name, and a place in the user's country, count over population.
const CLOSER: u64 = 10;
const REMOTE_WEIGHT: u64 = 30_000_000_000;
const AREA_WEIGHT: u64 = 2_000_000;
const COUNTRY_WEIGHT: u64 = 1_000_000;
const REMOTE: &str = "Remote";
/// Words of a posting's place that say how the work is done, and not where.
const MODES: [&str; 5] = ["remote", "hybrid", "on-site", "onsite", "in-office"];

/// What a place is. An `area` is a metro such as "Bay Area", or several countries, such as "EMEA".
/// The app does not know a `typed` one, and matches it by its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum PlaceKind {
    Remote,
    Area,
    Country,
    Region,
    City,
    Typed,
}

/// 1 place the user wants to work in.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(
    feature = "schema",
    derive(JsonSchema),
    schemars(extend("required" = ["geonames_id", "label", "kind"]))
)]
#[serde(deny_unknown_fields)]
pub struct WantedPlace {
    /// Null for a place that GeoNames does not list: remote work, an area and a typed place.
    pub geonames_id: Option<u32>,
    pub label: String,
    pub kind: PlaceKind,
}

/// The input of `places.suggest` and `titles.suggest`: what the user typed so far.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Typed {
    pub text: String,
}

/// The output of `places.suggest`: up to 8 places, the best first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SuggestedPlaces {
    pub places: Vec<WantedPlace>,
}

/// 1 place, by its parts.
#[derive(Clone)]
pub(crate) struct Located {
    pub city: Option<String>,
    pub region: Option<String>,
    pub country: &'static Country,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Spot {
    Country(u16),
    Division(u16),
    Area(u16),
    City(u32),
}

struct Division {
    key: Box<str>,
    name: Box<str>,
    id: u32,
    country: u16,
    population: u64,
}

struct City {
    name: Box<str>,
    id: u32,
    country: u16,
    division: Option<u16>,
    county: Box<str>,
    population: u32,
}

struct Area {
    name: &'static str,
    countries: Vec<u16>,
    cities: Vec<u32>,
}

/// Every place the app knows, by name and by id.
pub struct Index {
    countries: Vec<(&'static Country, u64)>,
    divisions: Vec<Division>,
    areas: Vec<Area>,
    cities: Vec<City>,
    by_id: HashMap<u32, Spot>,
    /// Sorted, so a prefix is a range.
    names: Vec<(Box<str>, Spot)>,
}

static INDEX: LazyLock<Result<Index, String>> = LazyLock::new(Index::load);

/// The index. The first call loads it, which takes a moment.
pub async fn index() -> Result<&'static Index, CoreError> {
    let broken = |detail: String| CoreError::new(ErrorCode::ActionPanicked, detail);
    tokio::task::spawn_blocking(|| INDEX.as_ref())
        .await
        .map_err(|stopped| broken(stopped.to_string()))?
        .map_err(|error| broken(format!("the place data is broken: {error}")))
}

pub async fn suggest(ctx: Ctx, input: Typed) -> Result<SuggestedPlaces, CoreError> {
    let home = ctx.store.read(settings::get).await?.country;
    let places = index().await?.suggest(&input.text, home.as_deref());
    Ok(SuggestedPlaces { places })
}

/// The lines of a data file, each cut at its tabs.
pub(crate) fn unpacked(packed: &[u8]) -> Result<String, String> {
    let mut text = String::new();
    GzDecoder::new(packed)
        .read_to_string(&mut text)
        .map_err(|error| error.to_string())?;
    Ok(text)
}

pub(crate) fn fields<const N: usize>(line: &str) -> Result<[&str; N], String> {
    let fields: Vec<&str> = line.split('\t').collect();
    fields
        .try_into()
        .map_err(|_| format!("a line has another number of fields: {line}"))
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("a number is broken: {text}"))
}

impl Index {
    fn load() -> Result<Self, String> {
        let mut index = Self {
            countries: COUNTRIES.iter().map(|country| (country, 0)).collect(),
            divisions: Vec::new(),
            areas: Vec::new(),
            cities: Vec::new(),
            by_id: HashMap::new(),
            names: Vec::new(),
        };
        for (at, country) in COUNTRIES.iter().enumerate() {
            let spot = Spot::Country(at as u16);
            index.by_id.insert(country.geonames_id, spot);
            for name in [country.code, country.iso3, country.name] {
                index.name(name, spot);
            }
        }
        let mut divisions = HashMap::new();
        for line in unpacked(DIVISIONS)?.lines() {
            let [key, name, plain, id] = fields(line)?;
            let (country, code) = key.split_once('.').ok_or("a division has no country")?;
            let at = index.divisions.len() as u16;
            let spot = Spot::Division(at);
            divisions.insert(key.to_owned(), at);
            index.divisions.push(Division {
                key: key.into(),
                name: name.into(),
                id: number(id)?,
                country: index.country(country)?,
                population: 0,
            });
            index.by_id.insert(number(id)?, spot);
            index.name(name, spot);
            index.name(plain, spot);
            if code.chars().all(char::is_alphabetic) {
                index.name(code, spot);
            }
        }
        for line in unpacked(CITIES)?.lines() {
            let [id, name, division, country, population, county] = fields(line)?;
            let division = divisions.get(&format!("{country}.{division}")).copied();
            let city = City {
                name: name.into(),
                id: number(id)?,
                country: index.country(country)?,
                division,
                county: county.into(),
                population: number(population)?,
            };
            index.countries[usize::from(city.country)].1 += u64::from(city.population);
            if let Some(division) = division {
                index.divisions[usize::from(division)].population += u64::from(city.population);
            }
            let spot = Spot::City(index.cities.len() as u32);
            index.by_id.insert(city.id, spot);
            index.name(name, spot);
            index.cities.push(city);
        }
        for line in unpacked(ALIASES)?.lines() {
            let [name, id] = fields(line)?;
            let spot = index.id(id)?;
            index.names.push((name.into(), spot));
        }
        for line in COUNTRY_NAMES.lines() {
            let [name, code] = fields(line)?;
            let spot = Spot::Country(index.country(code)?);
            index.name(name, spot);
        }
        for line in NAMES.lines() {
            let [name, place] = fields(line)?;
            let spot = match place.strip_prefix('#') {
                Some(id) => index.id(id)?,
                None => match divisions.get(place) {
                    Some(at) => Spot::Division(*at),
                    None => Spot::Country(index.country(place)?),
                },
            };
            index.name(name, spot);
        }
        for line in AREAS.lines() {
            let [name, others, parts] = fields(line)?;
            let area = index.area(name, parts)?;
            let spot = Spot::Area(index.areas.len() as u16);
            index.areas.push(area);
            index.name(name, spot);
            for other in others.split('|').filter(|other| !other.is_empty()) {
                index.name(other, spot);
            }
        }
        index.names.sort_unstable();
        index.names.dedup();
        index.names.shrink_to_fit();
        Ok(index)
    }

    fn name(&mut self, name: &str, spot: Spot) {
        self.names.push((fold(name).into(), spot));
    }

    fn country(&self, code: &str) -> Result<u16, String> {
        self.countries
            .binary_search_by_key(&code, |(country, _)| country.code)
            .map(|at| at as u16)
            .map_err(|_| format!("no country has the code {code}"))
    }

    fn id(&self, id: &str) -> Result<Spot, String> {
        self.by_id
            .get(&number(id)?)
            .copied()
            .ok_or_else(|| format!("no place has the id {id}"))
    }

    /// An area is written as country codes, `US.DC` for a whole division, `US.CA.001` for a county,
    /// and `#5128581` for 1 city.
    fn area(&self, name: &'static str, parts: &str) -> Result<Area, String> {
        let mut area = Area {
            name,
            countries: Vec::new(),
            cities: Vec::new(),
        };
        let mut counties = Vec::new();
        for part in parts.split(' ') {
            match part.strip_prefix('#').map(|id| self.id(id)) {
                Some(Ok(Spot::City(at))) => area.cities.push(at),
                Some(_) => return Err(format!("no city has the id {part}")),
                None if part.contains('.') => counties.push(part),
                None => area.countries.push(self.country(part)?),
            }
        }
        for (at, city) in self.cities.iter().enumerate() {
            let Some(division) = city.division else {
                continue;
            };
            let division = &self.divisions[usize::from(division)].key;
            let is_in = |part: &&str| {
                part.strip_prefix(&**division).is_some_and(|county| {
                    county.is_empty() || county.strip_prefix('.') == Some(&*city.county)
                })
            };
            if counties.iter().any(is_in) {
                area.cities.push(at as u32);
            }
        }
        area.cities.sort_unstable();
        Ok(area)
    }

    fn country_of(&self, spot: Spot) -> Option<u16> {
        match spot {
            Spot::Country(at) => Some(at),
            Spot::Division(at) => Some(self.divisions[usize::from(at)].country),
            Spot::City(at) => Some(self.cities[at as usize].country),
            Spot::Area(_) => None,
        }
    }

    fn holds(&self, outer: Spot, inner: Spot) -> bool {
        if outer == inner {
            return true;
        }
        if let Spot::Area(at) = inner {
            let area = &self.areas[usize::from(at)];
            let countries = area.countries.iter().map(|at| Spot::Country(*at));
            let mut parts = countries.chain(area.cities.iter().map(|at| Spot::City(*at)));
            return parts.all(|part| self.holds(outer, part));
        }
        match (outer, inner) {
            (Spot::Country(at), _) => self.country_of(inner) == Some(at),
            (Spot::Division(at), Spot::City(city)) => {
                self.cities[city as usize].division == Some(at)
            }
            (Spot::Area(at), _) => {
                let area = &self.areas[usize::from(at)];
                let is_listed =
                    matches!(inner, Spot::City(city) if area.cities.binary_search(&city).is_ok());
                is_listed
                    || self
                        .country_of(inner)
                        .is_some_and(|country| area.countries.contains(&country))
            }
            _ => false,
        }
    }

    fn named(&self, name: &str) -> &[(Box<str>, Spot)] {
        let start = self.names.partition_point(|(known, _)| **known < *name);
        let end = self.names.partition_point(|(known, _)| **known <= *name);
        &self.names[start..end]
    }

    fn starting(&self, start: &str) -> &[(Box<str>, Spot)] {
        let from = self.names.partition_point(|(known, _)| **known < *start);
        let rest = &self.names[from..];
        &rest[..rest.partition_point(|(known, _)| known.starts_with(start))]
    }

    /// The places that a posting's words can mean: "Cambridge, MA" means 1, and "Cambridge" several.
    fn meant(&self, text: &str) -> Vec<Spot> {
        let mut parts = text.split(',').map(fold);
        let first = parts.next().unwrap_or_default();
        let mut spots: Vec<Spot> = self.named(&first).iter().map(|(_, spot)| *spot).collect();
        for part in parts {
            let around = self.named(&part);
            spots.retain(|spot| around.iter().any(|(_, outer)| self.holds(*outer, *spot)));
        }
        spots
    }

    /// The places that `text` means, where `text` is a [`WantedPlace::key`] or the words of a posting.
    fn read(&self, text: &str) -> Vec<Spot> {
        match text.strip_prefix('#') {
            Some(id) => self.id(id).into_iter().collect(),
            None => self.meant(text),
        }
    }

    /// Whether the first place holds the second, or `None` when the index does not know 1 of them.
    pub fn contains(&self, outer: &str, inner: &str) -> Option<bool> {
        if let Some((typed, other)) = outer
            .strip_prefix('=')
            .map(|typed| (typed, inner))
            .or_else(|| inner.strip_prefix('=').map(|typed| (typed, outer)))
        {
            let (typed, other) = (words(&fold(typed), &[]), words(&fold(other), &[]));
            return Some(!typed.is_empty() && other.windows(typed.len()).any(|run| run == typed));
        }
        let (outer, inner) = (self.read(outer), self.read(inner));
        if outer.is_empty() || inner.is_empty() {
            return None;
        }
        let holds_1 = |outer: &Spot| inner.iter().any(|inner| self.holds(*outer, *inner));
        Some(outer.iter().any(holds_1))
    }

    /// The place that a posting's or a resume's words name first. Of 2 places with 1 name it takes the
    /// one where more people live.
    pub(crate) fn locate(&self, text: &str) -> Option<Located> {
        let texts = text.split([';', '|', '/', '\n', '(', ')']);
        let texts = texts.flat_map(|text| text.split(" or ")).flat_map(|text| {
            let (first, last) = text.split_once(" - ").unwrap_or((text, ""));
            [text, first, last]
        });
        for text in texts {
            let spots = self.meant(text).into_iter();
            let known = spots.filter(|spot| !matches!(spot, Spot::Area(_)));
            let Some(spot) = known.max_by_key(|spot| self.weight(*spot)) else {
                continue;
            };
            let division = match spot {
                Spot::Division(at) => Some(at),
                Spot::City(at) => self.cities[at as usize].division,
                _ => None,
            };
            return Some(Located {
                city: match spot {
                    Spot::City(at) => Some(self.cities[at as usize].name.to_string()),
                    _ => None,
                },
                region: division.map(|at| self.divisions[usize::from(at)].name.to_string()),
                country: self.countries[usize::from(self.country_of(spot)?)].0,
            });
        }
        None
    }

    /// The 1 country of all the places that a posting's words name, or `None` when 1 of them may be in
    /// another country or is not known.
    pub(crate) fn only_country(&self, text: &str) -> Option<&'static Country> {
        let texts = text.split([';', '|', '/', '\n', '(', ')']);
        let texts = texts.flat_map(|text| text.split(" or "));
        let mut found = None;
        for text in texts.flat_map(|text| text.split(" - ")) {
            let parts = text.split(',').map(|part| {
                let words = part.split_whitespace();
                let words = words.filter(|word| !MODES.contains(&&*fold(word)));
                words.collect::<Vec<_>>().join(" ")
            });
            let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
            let Some(last) = parts.last() else {
                continue;
            };
            let known = |part: &String| self.named(&fold(part));
            let first = parts.iter().position(|part| !known(part).is_empty())?;
            let is_country = |(_, spot): &(_, Spot)| matches!(spot, Spot::Country(_));
            if first > 0 && !known(last).iter().any(is_country) {
                return None;
            }
            let country = self.country_of_all(&self.meant(&parts[first..].join(",")), last)?;
            if *found.get_or_insert(country) != country {
                return None;
            }
        }
        found.map(|at| self.countries[usize::from(at)].0)
    }

    /// The country of the places that `name` can mean, when no place in another country is a likely
    /// one too. A code of 2 letters is never sure: "IN" is India and Indiana.
    fn country_of_all(&self, spots: &[Spot], name: &str) -> Option<u16> {
        let mut weights: HashMap<u16, u64> = HashMap::new();
        for spot in spots {
            let within = match spot {
                Spot::Area(at) => {
                    let area = &self.areas[usize::from(*at)];
                    let cities = area
                        .cities
                        .iter()
                        .map(|at| self.cities[*at as usize].country);
                    cities.chain(area.countries.iter().copied()).collect()
                }
                _ => Vec::from_iter(self.country_of(*spot)),
            };
            for country in within {
                let weight = weights.entry(country).or_default();
                *weight = self.weight(*spot).max(*weight);
            }
        }
        let (best, most) = weights.iter().max_by_key(|(_, weight)| **weight)?;
        let is_code = name.chars().count() <= 2;
        let is_rival = |(country, weight): (&u16, &u64)| {
            country != best && (is_code || weight * CLOSER > *most)
        };
        (!weights.iter().any(is_rival)).then_some(*best)
    }

    /// Whether a text names a state, a country or an area, and no city.
    pub fn is_region(&self, text: &str) -> bool {
        let spots = self.meant(text);
        !spots.is_empty() && !spots.iter().any(|spot| matches!(spot, Spot::City(_)))
    }

    /// Up to 8 places for what the user typed, the best first. More people live in a better one, and an
    /// exact name and a place in `home` count 10 times.
    pub fn suggest(&self, text: &str, home: Option<&str>) -> Vec<WantedPlace> {
        let typed = fold(&text.replace(',', " "));
        if typed.chars().count() < LEAST_LETTERS {
            return Vec::new();
        }
        let home = home.and_then(|code| self.country(code).ok());
        let mut found: HashMap<Spot, bool> = HashMap::new();
        for (name, spot) in self.starting(&typed) {
            let is_exact = **name == *typed;
            if is_exact || self.is_likely(name, *spot, &typed) {
                *found.entry(*spot).or_default() |= is_exact;
            }
        }
        if found.is_empty() {
            found.extend(self.qualified(&typed).into_iter().map(|spot| (spot, true)));
        }
        let mut ranked: Vec<(u64, WantedPlace)> = found
            .into_iter()
            .map(|(spot, is_exact)| {
                let is_home = home.is_some() && self.country_of(spot) == home;
                let closer = |is: bool| if is { CLOSER } else { 1 };
                let weight = self.weight(spot) * closer(is_exact) * closer(is_home);
                (weight, self.place(spot))
            })
            .collect();
        if fold(REMOTE).starts_with(&typed) {
            ranked.push((REMOTE_WEIGHT, WantedPlace::remote()));
        }
        ranked.sort_unstable_by(|(one, first), (other, second)| {
            let by_name = || first.label.cmp(&second.label);
            let by_size = || first.kind.cmp(&second.kind);
            other.cmp(one).then_with(by_name).then_with(by_size)
        });
        let mut labels = HashSet::new();
        ranked
            .into_iter()
            .map(|(_, place)| place)
            .filter(|place| labels.insert(place.label.clone()))
            .take(MOST)
            .collect()
    }

    /// Whether a longer name is one that the user may be typing. A country's or a state's code is not,
    /// and a city's other name is only when it is 1 word.
    fn is_likely(&self, name: &str, spot: Spot, typed: &str) -> bool {
        match spot {
            Spot::City(at) => {
                fold(&self.cities[at as usize].name).starts_with(typed)
                    || (!name.contains(' ') && typed.chars().count() >= LEAST_ALIAS_LETTERS)
            }
            _ => name.chars().count() > 3,
        }
    }

    /// The cities of "london ontario" and "san jose ca": a name, then the start of what is around it.
    fn qualified(&self, typed: &str) -> Vec<Spot> {
        let gaps = typed.match_indices(' ').map(|(at, _)| at);
        for gap in gaps.rev() {
            let (city, around) = (&typed[..gap], &typed[gap + 1..]);
            let is_around = |spot: &Spot| {
                let label = fold(&self.place(*spot).label.replace(',', " "));
                let rest = label.split_once(' ').map_or("", |(_, rest)| rest);
                rest.contains(around)
                    || self
                        .named(around)
                        .iter()
                        .any(|(_, outer)| self.holds(*outer, *spot))
            };
            let cities: Vec<Spot> = self
                .named(city)
                .iter()
                .map(|(_, spot)| *spot)
                .filter(|spot| matches!(spot, Spot::City(_)) && is_around(spot))
                .collect();
            if !cities.is_empty() {
                return cities;
            }
        }
        Vec::new()
    }

    fn weight(&self, spot: Spot) -> u64 {
        match spot {
            Spot::Country(at) => self.countries[usize::from(at)].1.max(COUNTRY_WEIGHT),
            Spot::Division(at) => self.divisions[usize::from(at)].population,
            Spot::Area(_) => AREA_WEIGHT,
            Spot::City(at) => u64::from(self.cities[at as usize].population),
        }
    }

    fn place(&self, spot: Spot) -> WantedPlace {
        let country = |at: u16| self.countries[usize::from(at)].0;
        let (geonames_id, kind, mut parts) = match spot {
            Spot::Country(at) => (
                Some(country(at).geonames_id),
                PlaceKind::Country,
                vec![country(at).name],
            ),
            Spot::Division(at) => {
                let division = &self.divisions[usize::from(at)];
                let parts = vec![&*division.name, country(division.country).name];
                (Some(division.id), PlaceKind::Region, parts)
            }
            Spot::Area(at) => (
                None,
                PlaceKind::Area,
                vec![self.areas[usize::from(at)].name],
            ),
            Spot::City(at) => {
                let city = &self.cities[at as usize];
                let division = city
                    .division
                    .map(|at| &*self.divisions[usize::from(at)].name);
                let parts = [
                    Some(&*city.name),
                    division,
                    Some(country(city.country).name),
                ];
                (
                    Some(city.id),
                    PlaceKind::City,
                    parts.into_iter().flatten().collect(),
                )
            }
        };
        parts.dedup();
        WantedPlace {
            geonames_id,
            label: parts.join(", "),
            kind,
        }
    }

    /// The place as the index names it, or `None` for one that is not in the index.
    pub(crate) fn known(&self, place: &WantedPlace) -> Option<WantedPlace> {
        match (place.kind, place.geonames_id) {
            (PlaceKind::Remote, None) => Some(WantedPlace::remote()),
            (PlaceKind::Area, None) => {
                let is_it = |area: &Area| area.name == place.label;
                let at = self.areas.iter().position(is_it)?;
                Some(self.place(Spot::Area(at as u16)))
            }
            (PlaceKind::Typed, None) => Some(place.clone()),
            (_, Some(id)) => self.by_id.get(&id).map(|spot| self.place(*spot)),
            _ => None,
        }
    }

    /// Asks a job filter's questions of this index.
    pub fn with_filter<T>(&self, ask: impl FnOnce(&Places) -> T) -> T {
        ask(&Places {
            contains: &|outer, inner| self.contains(outer, inner),
            is_region: &|text| self.is_region(text),
        })
    }
}

impl WantedPlace {
    fn remote() -> Self {
        Self {
            geonames_id: None,
            label: REMOTE.to_owned(),
            kind: PlaceKind::Remote,
        }
    }

    /// The place in the form that [`Index::contains`] reads, or `None` for remote work, which is no place.
    pub fn key(&self) -> Option<String> {
        match (self.kind, self.geonames_id) {
            (PlaceKind::Remote, _) => None,
            (PlaceKind::Typed, _) => Some(format!("={}", self.label)),
            (_, Some(id)) => Some(format!("#{id}")),
            (_, None) => Some(self.label.clone()),
        }
    }
}

impl From<&Country> for WantedPlace {
    fn from(country: &Country) -> Self {
        Self {
            geonames_id: Some(country.geonames_id),
            label: country.name.to_owned(),
            kind: PlaceKind::Country,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_posting_is_in_1_country_only_when_its_words_leave_no_doubt() -> Result<(), &'static str> {
        let index = INDEX.as_ref().map_err(String::as_str)?;
        let mut wrong = Vec::new();
        for (text, code) in [
            ("Pune, Maharashtra, India", "IN"),
            ("Bengaluru, India (Hybrid)", "IN"),
            ("Bengaluru / Remote", "IN"),
            ("Pune, IN", "IN"),
            ("Pune; Bengaluru | Mumbai", "IN"),
            ("Remote, US", "US"),
            ("Remote - India", "IN"),
            ("Remote (Germany)", "DE"),
            ("US Remote", "US"),
            ("San Francisco, CA or New York, NY", "US"),
            ("Bay Area", "US"),
            ("Richmond, VA", "US"),
            ("London", "GB"),
            ("Paris, Texas, United States", "US"),
            ("Siegelbach Campus, Germany", "DE"),
            (
                "Phoenix Marketcity Tower, Bengaluru, Karnataka, India",
                "IN",
            ),
            ("Tbilisi, Georgia", "GE"),
            ("Atlanta, Georgia", "US"),
            ("", ""),
            ("Remote", ""),
            ("Hybrid", ""),
            ("Anywhere", ""),
            ("Multiple locations", ""),
            ("EMEA", ""),
            ("Remote - Europe", ""),
            ("Remote - IN", ""),
            ("CA", ""),
            ("Georgia", ""),
            ("Main Campus, Georgia", ""),
            ("Cambridge", ""),
            ("Berlin or London", ""),
            ("Berlin, London", ""),
            ("Berlin HQ, London", ""),
            ("Berlin HQ, London, India", ""),
            ("Berlin office; India", ""),
            ("Lebanon, NH", ""),
            ("Remote - US or Canada", ""),
            ("India | Singapore", ""),
        ] {
            let country = index.only_country(text);
            let found = country.map_or("", |country| country.code);
            if found != code {
                wrong.push(format!("{text}: {found:?}, not {code:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        Ok(())
    }
}
