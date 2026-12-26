use std::sync::LazyLock;

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::Serialize;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// Every country, sorted by its code. A test reads each line, so none is left out.
pub(crate) static COUNTRIES: LazyLock<Vec<Country>> = LazyLock::new(|| {
    include_str!("../data/countries.tsv")
        .lines()
        .filter_map(country)
        .collect()
});

#[derive(Debug)]
pub(crate) struct Country {
    /// ISO 3166-1 alpha-2.
    pub code: &'static str,
    /// ISO 3166-1 alpha-3.
    pub iso3: &'static str,
    /// In English.
    pub name: &'static str,
    /// ISO 4217.
    pub currency: &'static str,
    pub geonames_id: u32,
}

fn country(line: &'static str) -> Option<Country> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [code, iso3, name, currency, _continent, id] = fields[..] else {
        return None;
    };
    Some(Country {
        code,
        iso3,
        name,
        currency,
        geonames_id: id.parse().ok()?,
    })
}

/// The country with this code, or `invalid_input`.
pub(crate) fn find(code: &str) -> Result<&'static Country, CoreError> {
    COUNTRIES
        .binary_search_by_key(&code, |country| country.code)
        .map(|at| &COUNTRIES[at])
        .map_err(|_| {
            let detail = format!("no country has the code {code}");
            CoreError::new(ErrorCode::InvalidInput, detail)
        })
}

/// The output of `countries.list`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Countries {
    pub countries: Vec<ListedCountry>,
}

/// 1 country. The UI names it in the user's language.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ListedCountry {
    /// ISO 3166-1 alpha-2.
    pub code: &'static str,
    /// The currency people are paid in there, by ISO 4217.
    pub currency: &'static str,
}

pub async fn list(_ctx: Ctx, _input: NoInput) -> Result<Countries, CoreError> {
    let countries = COUNTRIES
        .iter()
        .map(|country| ListedCountry {
            code: country.code,
            currency: country.currency,
        })
        .collect();
    Ok(Countries { countries })
}
