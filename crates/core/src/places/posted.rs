//! The places that a posting's own words name (`coding-agent/specs/05-discovery.md`, R5.10 and R5.37).

use std::ops::Range;
use std::ptr;

use findsyoujobs_sources::place::names_a_place;
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::words::{fold, words};

use super::{Index, PlaceKind, Spot, WantedPlace};

/// Of the places with 1 name, a posting means the largest, and each other with a tenth of its people or more.
/// So "Melbourne" is not the one in Florida, and "Cambridge" may be either.
const FEWER_PEOPLE: u64 = 10;
const LONGEST_CODE: usize = 3;
const LONGEST_NAME: usize = 8;
const BETWEEN_PLACES: [char; 4] = [';', '\n', '\u{2022}', '\u{b7}'];
const BETWEEN_OPTIONS: [char; 7] = ['/', '(', ')', '[', ']', '&', '+'];
const INSIDE_A_WORD: [char; 3] = ['.', '\'', '\u{2019}'];
/// The words that are the code of a place too, when they are in capitals.
const WORDS_AND_CODES: [&str; 4] = ["in", "on", "or", "and"];
/// The time zones of the United States that are the code of a country too.
const TIME_ZONES: [&str; 3] = ["ET", "PT", "EST"];

/// 1 name in a posting's place text, and every place that it can mean.
struct Name {
    spots: Vec<Spot>,
    is_code: bool,
}

/// A place that can be the innermost of an address.
struct Reading<'a> {
    name: &'a Name,
    spot: Spot,
    /// How many of the other names are a larger place around it.
    depth: usize,
    is_in_a_state: bool,
}

impl Index {
    /// Whether a posting names its places and none of them may be a wanted one. A country may be any of its
    /// cities. A remote job also passes in the country of a wanted place when the candidate picked "Remote", and
    /// anywhere when they picked no other place.
    pub fn is_elsewhere(&self, wanted: &[WantedPlace], posting: &Posting) -> bool {
        let is_open_to_remote = wanted.iter().any(|place| place.kind == PlaceKind::Remote)
            && posting.workplace == Workplace::Remote;
        let text = &posting.location_text;
        if wanted.is_empty() || !names_a_place(text) {
            return false;
        }
        let (typed, listed): (Vec<_>, Vec<_>) = wanted
            .iter()
            .filter(|place| place.kind != PlaceKind::Remote)
            .partition(|place| place.kind == PlaceKind::Typed);
        if typed.is_empty() && listed.is_empty() {
            return !is_open_to_remote;
        }
        let said = words(&fold(text), &[]);
        let is_said = |place: &&WantedPlace| {
            let typed = words(&fold(&place.label), &[]);
            said.windows(typed.len()).any(|run| run == typed)
        };
        if typed.iter().any(is_said) {
            return false;
        }
        let around = |spot: Spot| {
            let country = self.country_of(spot).filter(|_| is_open_to_remote);
            country.map_or(spot, Spot::Country)
        };
        let wanted: Vec<Spot> = listed
            .into_iter()
            .filter_map(|place| self.spot(place))
            .map(around)
            .collect();
        self.is_sure_to_miss(&wanted, text)
    }

    /// Whether a posting's place text is sure to name no wanted place. The app hides a job only then. So a word
    /// that it can't read keeps the job, and a name with 2 meanings counts as each of them.
    fn is_sure_to_miss(&self, wanted: &[Spot], text: &str) -> bool {
        let is_remote = says_remote(text);
        let around = |spot: Spot| {
            let country = self.country_of(spot).filter(|_| is_remote);
            country.map_or(spot, Spot::Country)
        };
        let is_wanted = |posted: Spot| {
            let mut wanted = wanted.iter();
            wanted.any(|wanted| self.holds(*wanted, posted) || self.holds(posted, *wanted))
        };
        let mut places = text
            .split(BETWEEN_PLACES)
            .flat_map(|place| place.split(" or "))
            .flat_map(|place| place.split(" Or "))
            .flat_map(|place| place.split(" OR "));
        places.all(|place| {
            let is_anywhere = says_remote(place) && !names_a_place(place);
            let options = self.options(place, is_remote).filter(|_| !is_anywhere);
            options.is_some_and(|options| {
                let mut spots = options
                    .iter()
                    .flat_map(|names| self.meanings(names, wanted));
                !spots.any(|spot| is_wanted(around(spot)))
            })
        })
    }

    /// The names in each option of a text, such as "US" and "Toronto, Canada" of "US / Toronto, Canada". `None`
    /// when the app can't read a word of it.
    fn options(&self, text: &str, is_remote: bool) -> Option<Vec<Vec<Name>>> {
        let is_mark = |letter: char| !letter.is_alphanumeric() && !INSIDE_A_WORD.contains(&letter);
        let start = |word: &str| word.as_ptr().addr() - text.as_ptr().addr();
        let said: Vec<Range<usize>> = text
            .split(is_mark)
            .filter(|word| !word.is_empty())
            .map(|word| start(word)..start(word) + word.len())
            .collect();
        let is_space = |gap: &str| !gap.is_empty() && gap.trim().is_empty();
        let mut options = vec![Vec::new()];
        let (mut at, mut read) = (0, 0);
        while let Some(range) = said.get(at) {
            let (word, before) = (&text[range.clone()], &text[read..range.start]);
            let after = said.get(at + 1);
            let after = after.map_or("", |next| &text[range.end..next.start]);
            let folded = word.to_lowercase();
            let is_and = folded == "and" && is_space(before) && is_space(after);
            let is_a_word = !names_a_place(word);
            let is_a_code =
                WORDS_AND_CODES.contains(&&*folded) && !word.contains(char::is_lowercase);
            if before.contains(BETWEEN_OPTIONS) {
                options.push(Vec::new());
            }
            let ends = (at + 1..=said.len().min(at + LONGEST_NAME)).rev();
            let mut names =
                ends.map(|end| (end, self.named_by(&text[range.start..said[end - 1].end])));
            let longest = names.find_map(|(end, name)| name.map(|name| (end, name)));
            at = match longest {
                _ if is_remote && TIME_ZONES.contains(&word) => return None,
                Some((end, name)) if end > at + 1 || !is_a_word || is_a_code && !is_and => {
                    options.last_mut()?.push(name);
                    end
                }
                _ if is_and => {
                    options.push(Vec::new());
                    at + 1
                }
                _ if is_a_word => at + 1,
                _ => return None,
            };
            read = said[at - 1].end;
        }
        Some(options)
    }

    /// The places that the names of 1 option can mean. They are 1 address when each other name is around the
    /// innermost, as in "Dublin, CA" and "IN-KA-Bangalore". Any other names are a list, and each counts. So does
    /// a code that is a state and a country, when it is the innermost.
    fn meanings(&self, names: &[Name], wanted: &[Spot]) -> Vec<Spot> {
        let is_area = |spot: &Spot| matches!(spot, Spot::Area(_));
        let mut readings: Vec<Reading> = Vec::new();
        for name in names {
            let others = names.iter().filter(|other| !ptr::eq(*other, name));
            let others = others.filter(|other| !other.spots.iter().all(is_area));
            for spot in name.spots.iter().filter(|spot| !is_area(spot)) {
                let around = |other: &Name| -> Vec<Spot> {
                    let is_around = |outer: &Spot| !is_area(outer) && self.holds(*outer, *spot);
                    other.spots.iter().copied().filter(is_around).collect()
                };
                let around: Vec<Vec<Spot>> = others.clone().map(around).collect();
                if around.iter().any(Vec::is_empty) {
                    continue;
                }
                let is_larger = |outer: &Spot| outer != spot;
                let is_state =
                    |outer: &Spot| is_larger(outer) && matches!(outer, Spot::Division(_));
                readings.push(Reading {
                    name,
                    spot: *spot,
                    depth: around
                        .iter()
                        .filter(|spots| spots.iter().any(is_larger))
                        .count(),
                    is_in_a_state: around.iter().flatten().any(is_state),
                });
            }
        }
        let deepest = readings.iter().map(|reading| reading.depth).max();
        readings.retain(|reading| {
            let is_sure = reading.is_in_a_state || !matches!(reading.spot, Spot::City(_));
            Some(reading.depth) == deepest && (is_sure || self.may_mean(reading.name, reading.spot))
        });
        let may_be_a_country = |reading: &Reading| {
            let is_country = |spot: &Spot| matches!(spot, Spot::Country(_));
            matches!(reading.spot, Spot::Division(_)) && reading.name.spots.iter().any(is_country)
        };
        let is_list = readings.is_empty() || readings.iter().any(may_be_a_country);
        let has_area = names.iter().any(|name| name.spots.iter().all(is_area));
        let is_sure = !has_area && readings.iter().any(|reading| reading.is_in_a_state);
        let mut spots: Vec<Spot> = readings.iter().map(|reading| reading.spot).collect();
        for name in names {
            let is_innermost = readings.iter().any(|reading| ptr::eq(reading.name, name));
            let is_asked = is_list || is_innermost && !is_sure;
            let is_meant = |spot: &&Spot| {
                is_area(spot)
                    || is_list && self.may_mean(name, **spot)
                    || is_asked && wanted.contains(spot)
            };
            spots.extend(name.spots.iter().filter(is_meant));
        }
        spots
    }

    fn may_mean(&self, name: &Name, spot: Spot) -> bool {
        let people = name.spots.iter().map(|spot| self.weight(*spot)).max();
        name.is_code || self.weight(spot) >= people.unwrap_or_default() / FEWER_PEOPLE
    }

    fn named_by(&self, text: &str) -> Option<Name> {
        let spots = self.called(text);
        (!spots.is_empty()).then_some(Name {
            spots,
            is_code: text.len() <= LONGEST_CODE && text.is_ascii(),
        })
    }

    fn called(&self, name: &str) -> Vec<Spot> {
        let name = fold(name);
        let is_mark = |letter: char| !letter.is_alphanumeric();
        let bare = name.trim_matches(is_mark);
        [&name, bare, &bare.replace('-', " ")]
            .into_iter()
            .filter(|name| name.len() > 1)
            .map(|name| self.named(name).iter().map(|(_, spot)| *spot).collect())
            .find(|spots: &Vec<Spot>| !spots.is_empty())
            .unwrap_or_default()
    }
}

fn says_remote(text: &str) -> bool {
    words(text, &[]).iter().any(|word| word == "remote")
}
