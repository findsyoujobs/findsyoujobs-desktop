//! The places the user can pick, and which place holds which
//! (`coding-agent/specs/04-onboarding.md`, section 5.3). Every answer comes from data inside the app.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::LazyLock;

use findsyoujobs_sources::words::fold;
use findsyoujobs_store::settings;
use flate2::read::GzDecoder;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::countries::{COUNTRIES, Country};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

mod forms;
mod posted;
pub(crate) use forms::Names;
pub use posted::PlaceMatch;

const CITIES: &[u8] = include_bytes!("../data/cities.tsv.gz");
const DIVISIONS: &[u8] = include_bytes!("../data/admin1.tsv.gz");
const ALIASES: &[u8] = include_bytes!("../data/aliases.tsv.gz");
const AREAS: &str = include_str!("../data/areas.tsv");
const NAMES: &str = include_str!("../data/names.tsv");
const POSTED_NAMES: &str = include_str!("../data/posted.tsv");
const POSTED_CODES: &str = include_str!("../data/codes.tsv");
const FORM_NAMES: &str = include_str!("../data/form_names.tsv");
const SUBURBS: &str = include_str!("../data/suburbs.tsv");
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
/// What stands between 2 places that the user types in 1 go, beside a comma.
const BETWEEN_TYPED: [&str; 6] = [" or ", " and ", " & ", ";", "/", "|"];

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
    /// The names that only a posting uses, such as "korea, republic of" and "banglore". Sorted. The picker never
    /// offers a place by 1 of them.
    posted: Vec<(Box<str>, Spot)>,
    /// The city around each borough and suburb, both by their place in `cities`.
    around: HashMap<u32, u32>,
    /// What forms call a city, where it is not the name in `cities`, by the city's place there.
    form_names: HashMap<u32, &'static str>,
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

/// The index, for a test that waits for nothing.
#[cfg(test)]
pub(crate) fn loaded() -> &'static Index {
    match &*INDEX {
        Ok(index) => index,
        Err(error) => unreachable!("the place data is broken: {error}"),
    }
}

/// Each country, region and city of the index, as the picker stores it.
#[cfg(test)]
pub(crate) fn every_place(index: &Index) -> impl Iterator<Item = WantedPlace> {
    index.by_id.values().map(|spot| index.place(*spot))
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
            posted: Vec::new(),
            around: HashMap::new(),
            form_names: HashMap::new(),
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
            let spot = index.written(place, &divisions)?;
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
        index.read_posted(&divisions)?;
        Ok(index)
    }

    fn read_posted(&mut self, divisions: &HashMap<String, u16>) -> Result<(), String> {
        for line in POSTED_NAMES.lines() {
            let [name, place] = fields(line)?;
            let spot = self.written(place, divisions)?;
            self.posted.push((fold(name).into(), spot));
        }
        for line in POSTED_CODES.lines() {
            let [key, codes] = fields(line)?;
            let country = Spot::Country(self.country(key)?);
            let known = self.names.iter().filter(|(_, spot)| *spot == country);
            let known: Vec<String> = known.map(|(name, _)| name.to_string()).collect();
            for code in codes.split(' ') {
                let (code, division) = code.split_once('=').ok_or("a code has no division")?;
                let spot = self.written(&format!("{key}.{division}"), divisions)?;
                let code = fold(code);
                let names = known
                    .iter()
                    .map(|name| (format!("{code}, {name}").into(), spot));
                self.posted.extend(names);
            }
        }
        self.posted.sort_unstable();
        for line in FORM_NAMES.lines() {
            let [city, name] = fields(line)?;
            let Spot::City(city) = self.written(city, divisions)? else {
                return Err(format!("{name} is not a city"));
            };
            self.form_names.insert(city, name);
        }
        for line in SUBURBS.lines() {
            let [name, city, parts] = fields(line)?;
            let Spot::City(city) = self.written(city, divisions)? else {
                return Err(format!("{name} is not a city"));
            };
            let suburbs = self.area(name, parts)?.cities.into_iter();
            let suburbs = suburbs.filter(|suburb| *suburb != city);
            self.around.extend(suburbs.map(|suburb| (suburb, city)));
        }
        Ok(())
    }

    /// A place in a data file: `#1277333` by its id, `US.DC` for a division, `US` for a country, and an area by its
    /// name.
    fn written(&self, place: &str, divisions: &HashMap<String, u16>) -> Result<Spot, String> {
        if let Some(id) = place.strip_prefix('#') {
            return self.id(id);
        }
        if let Some(at) = divisions.get(place) {
            return Ok(Spot::Division(*at));
        }
        match self.areas.iter().position(|area| area.name == place) {
            Some(at) => Ok(Spot::Area(at as u16)),
            None => self.country(place).map(Spot::Country),
        }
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
            return self.parts(at).all(|part| self.holds(outer, part));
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

    fn parts(&self, area: u16) -> impl Iterator<Item = Spot> {
        let area = &self.areas[usize::from(area)];
        let countries = area.countries.iter().map(|at| Spot::Country(*at));
        countries.chain(area.cities.iter().map(|at| Spot::City(*at)))
    }

    fn named(&self, name: &str) -> &[(Box<str>, Spot)] {
        exactly(&self.names, name)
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

    /// Up to 8 places for what the user typed, the best first. More people live in a better one, and an
    /// exact name and a place in `home` count 10 times.
    pub fn suggest(&self, text: &str, home: Option<&str>) -> Vec<WantedPlace> {
        let typed = fold(&text.replace(',', " "));
        if typed.chars().count() < LEAST_LETTERS {
            return Vec::new();
        }
        let home = home.and_then(|code| self.country(code).ok());
        let closer = |is: bool| if is { CLOSER } else { 1 };
        let mut found: HashMap<Spot, u64> = HashMap::new();
        for (name, spot) in self.starting(&typed) {
            let is_exact = **name == *typed;
            if is_exact || self.is_likely(name, *spot, &typed) {
                let weight = self.weight_as(name, *spot) * closer(is_exact);
                let best = found.entry(*spot).or_default();
                *best = weight.max(*best);
            }
        }
        if found.is_empty() {
            found.extend(self.qualified(&typed));
        }
        let mut ranked: Vec<(u64, WantedPlace)> = found
            .into_iter()
            .map(|(spot, weight)| {
                let is_home = home.is_some() && self.country_of(spot) == home;
                (weight * closer(is_home), self.place(spot))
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

    /// The cities of "london ontario" and "san jose ca", each with its weight: a name, then the start of what is around
    /// it.
    fn qualified(&self, typed: &str) -> Vec<(Spot, u64)> {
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
            let cities: Vec<(Spot, u64)> = self
                .named(city)
                .iter()
                .map(|(_, spot)| *spot)
                .filter(|spot| matches!(spot, Spot::City(_)) && is_around(spot))
                .map(|spot| (spot, self.weight_as(city, spot) * CLOSER))
                .collect();
            if !cities.is_empty() {
                return cities;
            }
        }
        Vec::new()
    }

    /// The other names of the largest city with this name, such as "bengaluru" for "bangalore".
    pub(crate) fn other_names(&self, name: &str) -> Vec<String> {
        let cities = self.named(name).iter().filter_map(|(_, spot)| match spot {
            Spot::City(at) => Some(*at),
            _ => None,
        });
        let Some(at) = cities.max_by_key(|at| self.weight(Spot::City(*at))) else {
            return Vec::new();
        };
        let is_it = |(other, spot): &&(Box<str>, Spot)| {
            *spot == Spot::City(at) && other.chars().count() >= LEAST_ALIAS_LETTERS
        };
        let names = self.names.iter().filter(is_it);
        let names = names.map(|(other, _)| other.to_string());
        names
            .chain([self.cities[at as usize].name.to_lowercase()])
            .collect()
    }

    fn weight(&self, spot: Spot) -> u64 {
        match spot {
            Spot::Country(at) => self.countries[usize::from(at)].1.max(COUNTRY_WEIGHT),
            Spot::Division(at) => self.divisions[usize::from(at)].population,
            Spot::Area(_) => AREA_WEIGHT,
            Spot::City(at) => u64::from(self.cities[at as usize].population),
        }
    }

    /// The weight of a place by 1 of its names. GeoNames gives the name of some cities to a larger one of the same state
    /// too, such as "Visakhapatnam" to Rasapūdipalem, a part of it. By that name, the larger one weighs less than the
    /// city itself.
    fn weight_as(&self, name: &str, spot: Spot) -> u64 {
        let weight = self.weight(spot);
        let Spot::City(at) = spot else {
            return weight;
        };
        let city = &self.cities[at as usize];
        let is_own = |city: &City| fold(&city.name) == name;
        if is_own(city) {
            return weight;
        }
        let owners = self
            .named(name)
            .iter()
            .filter_map(|(_, other)| match other {
                Spot::City(at) => Some(&self.cities[*at as usize]),
                _ => None,
            });
        let in_its_state = |other: &&City| {
            is_own(other) && (other.country, other.division) == (city.country, city.division)
        };
        let owner = owners
            .filter(in_its_state)
            .map(|owner| owner.population)
            .max();
        owner.map_or(weight, |owner| {
            weight.min(u64::from(owner).saturating_sub(1))
        })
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

    /// What forms call a city. Greenhouse's list of cities finds nothing for some names of the index.
    fn on_forms(&self, city: u32) -> &str {
        let own = &self.cities[city as usize].name;
        self.form_names.get(&city).copied().unwrap_or(own)
    }

    /// The smallest region or country around an area, such as California for "Bay Area". An area of several
    /// countries has none, and any other place is itself.
    fn around(&self, spot: Spot) -> Option<Spot> {
        let Spot::Area(at) = spot else {
            return Some(spot);
        };
        let part = self.parts(at).next()?;
        let division = match part {
            Spot::City(at) => self.cities[at as usize].division,
            _ => None,
        };
        let country = self.country_of(part).map(Spot::Country);
        let around = [division.map(Spot::Division), country];
        let mut around = around.into_iter().flatten();
        around.find(|outer| self.holds(*outer, spot))
    }

    /// The city, the region and the country of a place in the index, by their names. There is no city for a name that
    /// the index does not know, or that 2 cities of about the same size have.
    fn spots_of(&self, place: &Located) -> [Option<Spot>; 3] {
        let country = self.by_id.get(&place.country.geonames_id).copied();
        let called = |text: &str, is_kind: fn(&Spot) -> bool| -> Vec<Spot> {
            let is_there = |spot: &Spot| country.is_some_and(|country| self.holds(country, *spot));
            let mut spots = self.meant(text);
            spots.retain(|spot| is_kind(spot) && is_there(spot));
            spots.sort_unstable_by_key(|spot| self.weight(*spot));
            spots
        };
        let region = place.region.as_deref();
        let city = place.city.as_deref().and_then(|city| {
            let city = region.map_or(city.to_owned(), |region| format!("{city}, {region}"));
            let mut cities = called(&city, |spot| matches!(spot, Spot::City(_)));
            let largest = cities.pop()?;
            let is_sure = !cities.iter().any(|city| self.is_rival(*city, largest));
            is_sure.then_some(largest)
        });
        let named = region.and_then(|region| {
            let mut regions = called(region, |spot| matches!(spot, Spot::Division(_)));
            regions.pop()
        });
        let around = match city {
            Some(Spot::City(at)) => self.cities[at as usize].division.map(Spot::Division),
            _ => None,
        };
        [city, named.or(around), country]
    }

    fn located(&self, spot: Spot) -> Option<Located> {
        let spot = self.around(spot)?;
        let division = match spot {
            Spot::Division(at) => Some(at),
            Spot::City(at) => self.cities[at as usize].division,
            _ => None,
        };
        Some(Located {
            city: match spot {
                Spot::City(at) => Some(self.on_forms(at).to_owned()),
                _ => None,
            },
            region: division.map(|at| self.divisions[usize::from(at)].name.to_string()),
            country: self.countries[usize::from(self.country_of(spot)?)].0,
        })
    }

    /// Where the place is in the index, or `None` for remote work, a typed place and one that is not in it.
    fn spot(&self, place: &WantedPlace) -> Option<Spot> {
        match (place.kind, place.geonames_id) {
            (PlaceKind::Area, None) => {
                let is_it = |area: &Area| area.name == place.label;
                let at = self.areas.iter().position(is_it)?;
                Some(Spot::Area(at as u16))
            }
            (_, Some(id)) => self.by_id.get(&id).copied(),
            _ => None,
        }
    }

    /// Where a wanted place is. The app reads its label only if it is not in the index, because a label can mean another
    /// place too: "Georgia" is a country and a state.
    pub(crate) fn locate_wanted(&self, place: &WantedPlace) -> Option<Located> {
        match self.spot(place) {
            Some(spot) => self.located(spot),
            None => self.locate(&place.label),
        }
    }

    /// The place as the index names it, or `None` for one that is not in the index.
    pub(crate) fn known(&self, place: &WantedPlace) -> Option<WantedPlace> {
        match place.kind {
            PlaceKind::Remote => place.geonames_id.is_none().then(WantedPlace::remote),
            _ => self.spot(place).map(|spot| self.place(spot)),
        }
    }

    /// The places of a text that the user typed. "Pune or Mumbai" is 2 places, and another name of a place in
    /// `kept` is that place. Any other text is 1 place, which the app matches by its words.
    pub(crate) fn typed(&self, label: String, kept: &[WantedPlace]) -> Vec<WantedPlace> {
        let best = |text: &str| {
            if fold(text) == fold(REMOTE) {
                return Some(WantedPlace::remote());
            }
            let first = |text: &str| fold(text.split(',').next().unwrap_or_default());
            let named = self.meant(text).into_iter().map(|spot| {
                let place = self.place(spot);
                let closer = if first(&place.label) == first(text) {
                    CLOSER
                } else {
                    1
                };
                (self.weight_as(&first(text), spot) * closer, place)
            });
            let best = named.max_by_key(|(weight, _)| *weight);
            best.map(|(_, place)| place)
        };
        let own = best(&label);
        if let Some(own) = &own
            && kept.contains(own)
        {
            return vec![own.clone()];
        }
        let texts = BETWEEN_TYPED.iter().fold(vec![&*label], |texts, mark| {
            texts.iter().flat_map(|text| text.split(mark)).collect()
        });
        let texts = texts.iter().flat_map(|text| match best(text) {
            Some(_) => vec![*text],
            None => text.split(',').collect(),
        });
        let named: Option<Vec<WantedPlace>> = texts.map(best).collect();
        match named {
            Some(named) if own.is_none() => {
                let spots: Vec<Spot> = named.iter().filter_map(|place| self.spot(place)).collect();
                let is_around = |spot: Spot| {
                    spots
                        .iter()
                        .any(|inner| *inner != spot && self.holds(spot, *inner))
                };
                let mut named = named;
                named.retain(|place| !self.spot(place).is_some_and(is_around));
                named
            }
            _ => vec![WantedPlace {
                geonames_id: None,
                label,
                kind: PlaceKind::Typed,
            }],
        }
    }
}

/// The places with this name in a sorted list.
fn exactly<'a>(names: &'a [(Box<str>, Spot)], name: &str) -> &'a [(Box<str>, Spot)] {
    let start = names.partition_point(|(known, _)| **known < *name);
    let end = names.partition_point(|(known, _)| **known <= *name);
    &names[start..end]
}

impl WantedPlace {
    fn remote() -> Self {
        Self {
            geonames_id: None,
            label: REMOTE.to_owned(),
            kind: PlaceKind::Remote,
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
