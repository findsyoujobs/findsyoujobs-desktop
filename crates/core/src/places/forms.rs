//! What a form's list may call a place, and which of its options is the place that the app means
//! (`coding-agent/specs/11-applier.md`, R11.3).

use findsyoujobs_sources::words::{fold, words};

use super::{Index, Located, Spot};

/// What a list writes around a name, as in "Town of Mansfield" and "Auckland Region".
const BEFORE: [&str; 3] = ["town of ", "city of ", "borough of "];
const AFTER: [&str; 3] = [" region", " province", " prefecture"];
const BETWEEN_PARTS: [char; 6] = [',', '(', ')', '/', '|', ';'];

/// A place by every name that the app knows for each of its parts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Names {
    /// What to type in a list.
    pub typed: String,
    /// Those of the city, or of the region or the country of a place with no city.
    own: Vec<String>,
    /// None when the app does not know the region, as for Hong Kong.
    region: Vec<String>,
    /// None when the app does not know the country.
    country: Vec<String>,
    /// Those of the other regions of the country, when the app knows the region.
    others: Vec<String>,
    /// Whether the app may take an option with a part that it does not know, when no other one fits.
    is_loose: bool,
}

impl Names {
    /// Which option is this place, or `None` when none is. Each part of it is the city, the region or the country. So
    /// "Brooklyn Park, Minnesota" is not Brooklyn, and "Manisa, Niger, Nigeria" is not Manisa in Turkey.
    pub(crate) fn among(&self, options: &[String]) -> Option<usize> {
        let parts: Vec<Vec<String>> = options.iter().map(|option| parts_of(option)).collect();
        let is_own = |part: &String| self.own.contains(part);
        let is_known = |part: &String| {
            is_own(part) || self.region.contains(part) || self.country.contains(part)
        };
        let is_it = |parts: &Vec<String>| parts.iter().any(is_own) && parts.iter().all(is_known);
        parts
            .iter()
            .position(is_it)
            .or_else(|| self.only_one(&parts))
    }

    /// The only option with this city in this country, such as "Letterkenny, Donegal, Ireland" for a candidate who wrote
    /// "Letterkenny", or "Hong Kong, Central and Western, Hong Kong S.A.R.". A region that the app knows to be another
    /// one does not fit. Next to the region that the app means, an option may name a smaller area, as in "Puna, Una,
    /// Himachal Pradesh, IND".
    fn only_one(&self, options: &[Vec<String>]) -> Option<usize> {
        let may_be = |parts: &Vec<String>| match &parts[..] {
            [first, between @ .., last] => {
                self.own.contains(first)
                    && (self.country.is_empty() || self.country.contains(last))
                    && (self.is_loose || between.iter().any(|part| self.region.contains(part)))
                    && !between.iter().any(|part| self.others.contains(part))
            }
            _ => false,
        };
        let mut found = (0..options.len()).filter(|at| may_be(&options[*at]));
        let first = found.next()?;
        found
            .all(|at| options[at] == options[first])
            .then_some(first)
    }
}

fn parts_of(option: &str) -> Vec<String> {
    let option = option.replace(" - ", ",");
    let parts = option.split(BETWEEN_PARTS).map(bare);
    parts.filter(|part| !part.is_empty()).collect()
}

/// The words of a name alone, so "Krakow" is "Kraków" and "Auckland Region" is "Auckland".
fn bare(name: &str) -> String {
    let said = words(&fold(name), &[]).join(" ");
    let start = BEFORE.iter().find_map(|before| said.strip_prefix(before));
    let said = start.unwrap_or(&said);
    let end = AFTER.iter().find_map(|after| said.strip_suffix(after));
    end.unwrap_or(said).to_owned()
}

impl Index {
    pub(crate) fn names(&self, place: &Located) -> Names {
        let [city, region, country] = self.spots_of(place);
        let said = place.city.as_deref().or(place.region.as_deref());
        let said = said.unwrap_or(place.country.name);
        let innermost = match (&place.city, &place.region) {
            (Some(_), _) => city,
            (None, Some(_)) => region,
            (None, None) => country,
        };
        let typed = match innermost {
            Some(Spot::City(at)) => self.on_forms(at),
            _ => said,
        };
        let is_beside = |spot: Spot| {
            region.is_some()
                && matches!(spot, Spot::Division(_))
                && country.is_some_and(|country| self.holds(country, spot))
        };
        let mut names = Names {
            typed: typed.to_owned(),
            own: vec![bare(said), bare(typed)],
            is_loose: region.is_none(),
            ..Names::default()
        };
        for (name, spot) in self.names.iter().chain(&self.posted) {
            let spot = Some(*spot);
            if spot == innermost {
                names.own.push(bare(name));
            } else if spot == region {
                names.region.push(bare(name));
            } else if spot == country {
                names.country.push(bare(name));
            } else if spot.is_some_and(is_beside) {
                names.others.push(bare(name));
            }
        }
        names
    }

    /// The place that the candidate answered to a form for a job in `near`, such as "Austin" or "Austin, TX". The app
    /// looks around the job first, and it keeps a name that it does not know as the candidate wrote it.
    pub(crate) fn answered(&self, answer: &str, near: Option<&Located>) -> Names {
        let country = near.map(|near| format!("{answer}, {}", near.country.name));
        let region = near.and_then(|near| {
            let region = near.region.as_ref()?;
            Some(format!("{answer}, {region}, {}", near.country.name))
        });
        let texts = [region, country, Some(answer.to_owned())];
        let known = texts.iter().flatten().find_map(|text| self.home(text));
        let written = answer.split(',').next().unwrap_or_default().trim();
        let place = known.or_else(|| {
            Some(Located {
                city: Some(written.to_owned()),
                region: None,
                country: near?.country,
            })
        });
        let names = place.map_or_else(
            || Names {
                typed: written.to_owned(),
                own: vec![bare(written)],
                ..Names::default()
            },
            |place| self.names(&place),
        );
        Names {
            is_loose: true,
            ..names
        }
    }
}
