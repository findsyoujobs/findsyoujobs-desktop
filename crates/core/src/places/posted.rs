//! The places that a posting's own words name (`coding-agent/specs/05-discovery.md`, R5.10 and R5.37).

use std::mem;
use std::ops::{Range, RangeInclusive};
use std::ptr;

use findsyoujobs_sources::place::names_a_place;
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::words::{fold, words};

use super::{Index, PlaceKind, Spot, WantedPlace, exactly};

/// Of the places with 1 name, a posting means the largest, and each other with a tenth of its people or more.
/// So "Melbourne" is not the one in Florida, and "Cambridge" may be either.
const FEWER_PEOPLE: u64 = 10;
/// A name with 2 meanings is sure to be the wanted one when that many times more people live there. So "Hyderabad" is
/// the one in India, and "Cambridge" may be either. A code with 2 meanings is never sure.
const MORE_PEOPLE: u64 = 3;
const LONGEST_CODE: usize = 3;
const LONGEST_NAME: usize = 8;
const BETWEEN_PLACES: [char; 4] = [';', '\n', '\u{2022}', '\u{b7}'];
const BETWEEN_OPTIONS: [char; 7] = ['/', '(', ')', '[', ']', '&', '+'];
const INSIDE_A_WORD: [char; 3] = ['.', '\'', '\u{2019}'];
/// The words that are the code of a place too, when they are in capitals.
const WORDS_AND_CODES: [&str; 4] = ["in", "on", "or", "and"];
/// Right before a name, each makes a name of its own, such as "East Hanover".
const DIRECTIONS: [&str; 4] = ["north", "south", "east", "west"];
const REMOTE_WORDS: [&str; 4] = ["remote", "anywhere", "home", "virtual"];
/// The words that stand for places that the text does not name.
const OTHER_PLACES: [&str; 3] = ["more", "multiple", "various"];
const SHORTEST_POSTCODE: usize = 4;
/// 2 of these signs are the flag of a country.
const FLAG_LETTERS: RangeInclusive<char> = '\u{1f1e6}'..='\u{1f1ff}';

/// How sure the app is that a posting names a wanted place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceMatch {
    /// The app read every word of the text, and no meaning of any name is a wanted place.
    Miss,
    /// The app can't read a word of the text, or a name may be a wanted place and may be another one.
    Unclear,
    /// A name of the text is a wanted place.
    Sure,
}

/// 1 name in a posting's place text, and every place that it can mean.
struct Name {
    spots: Vec<Spot>,
    is_code: bool,
    /// Whether a word that the app can't read stands right beside it, as in "Denmark Dr". So it may be a part of a
    /// longer name.
    is_part: bool,
}

/// The names of 1 text.
struct Named {
    /// The names in each option, such as "US" and "Toronto, Canada" of "US / Toronto, Canada".
    options: Vec<Vec<Name>>,
    /// Whether the app read every word.
    is_whole: bool,
}

/// What the reader read last. A word with a digit, such as a postcode, is part of no name.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Said {
    Name,
    Direction,
    Word,
    Unread,
}

/// The places that 1 name or 1 address can mean.
struct Meaning {
    spots: Vec<Spot>,
    is_code: bool,
    /// Whether the name may be a part of a longer one, or a region that the app does not know, as "CT" in
    /// "Barcelona, CT, Spain".
    is_doubtful: bool,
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
    /// How a posting's place fits the wanted ones. A country may be any of its cities. A remote job also fits in
    /// the country of a wanted place when the candidate picked "Remote", and anywhere when they picked no other
    /// place.
    pub fn place_match(&self, wanted: &[WantedPlace], posting: &Posting) -> PlaceMatch {
        let is_open_to_remote = wanted.iter().any(|place| place.kind == PlaceKind::Remote)
            && posting.workplace == Workplace::Remote;
        let text = &posting.location_text;
        if wanted.is_empty() {
            return PlaceMatch::Sure;
        }
        if !names_a_place(text) {
            return match is_open_to_remote {
                true => PlaceMatch::Sure,
                false => PlaceMatch::Unclear,
            };
        }
        let (typed, listed): (Vec<_>, Vec<_>) = wanted
            .iter()
            .filter(|place| place.kind != PlaceKind::Remote)
            .partition(|place| place.kind == PlaceKind::Typed);
        if typed.is_empty() && listed.is_empty() {
            return match is_open_to_remote {
                true => PlaceMatch::Sure,
                false => PlaceMatch::Miss,
            };
        }
        let said = words(&fold(text), &[]);
        let is_said = |place: &&WantedPlace| {
            let typed = words(&fold(&place.label), &[]);
            said.windows(typed.len()).any(|run| run == typed)
        };
        if typed.iter().any(is_said) {
            return PlaceMatch::Sure;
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
        self.read(&wanted, text)
    }

    /// How a posting's place text fits. The app leaves a job out only when it is sure to miss. So a word that the
    /// app can't read keeps the job, and a name with 2 meanings counts as each of them. The best part of the text
    /// decides.
    fn read(&self, wanted: &[Spot], text: &str) -> PlaceMatch {
        let is_remote = says_remote(text);
        let around = |spot: Spot| {
            let country = self.country_of(spot).filter(|_| is_remote);
            country.map_or(spot, Spot::Country)
        };
        let touches = |posted: Spot, wanted: Spot| {
            self.is_around(posted, wanted)
                || self.shares(posted, wanted)
                || self.shares(wanted, posted)
        };
        let is_wanted = |posted: &Spot| {
            let posted = around(*posted);
            let mut wanted = wanted.iter();
            wanted.any(|wanted| {
                self.is_around(*wanted, posted) || is_remote && touches(posted, *wanted)
            })
        };
        let may_be_wanted = |posted: &Spot| {
            let mut wanted = wanted.iter();
            wanted.any(|wanted| touches(*posted, *wanted))
        };
        let fit = |meaning: Meaning| {
            let spots = meaning.spots;
            let wanted = spots.iter().find(|spot| is_wanted(spot));
            let is_close = |one: &Spot, other: &Spot| {
                let is_larger = self.weight(*one) >= self.weight(*other) * MORE_PEOPLE;
                self.holds(around(*one), around(*other))
                    || self.holds(*other, *one)
                    || is_larger && !meaning.is_code
            };
            let is_sure = |wanted: &Spot| {
                let mut others = spots.iter();
                others.all(|other| is_wanted(other) || is_close(wanted, other))
            };
            if wanted.is_some_and(is_sure) && !meaning.is_doubtful {
                PlaceMatch::Sure
            } else if wanted.is_some() || spots.iter().any(may_be_wanted) {
                PlaceMatch::Unclear
            } else {
                PlaceMatch::Miss
            }
        };
        let places = text
            .split(BETWEEN_PLACES)
            .flat_map(|place| place.split(" or "))
            .flat_map(|place| place.split(" Or "))
            .flat_map(|place| place.split(" OR "));
        let fits = places.map(|place| {
            let named = self.options(place);
            let least = match named.is_whole && !place.split('/').any(is_open) {
                true => PlaceMatch::Miss,
                false => PlaceMatch::Unclear,
            };
            let names = named.options.iter();
            let fits = names
                .flat_map(|names| self.meanings(names, wanted))
                .map(fit);
            fits.fold(least, PlaceMatch::max)
        });
        fits.fold(PlaceMatch::Miss, PlaceMatch::max)
    }

    /// Whether 1 place is around another one, or is the same. A city is around its suburbs.
    fn is_around(&self, outer: Spot, inner: Spot) -> bool {
        let is_in_it = |spot: Spot| {
            let city = match spot {
                Spot::City(at) => self.around.get(&at).copied().map(Spot::City),
                _ => None,
            };
            outer == spot || city == Some(outer)
        };
        self.holds(outer, inner)
            || match inner {
                Spot::Area(at) => self.parts(at).all(is_in_it),
                _ => is_in_it(inner),
            }
    }

    /// Whether a part of an area is in another place too, as Asia and APAC share India.
    fn shares(&self, area: Spot, other: Spot) -> bool {
        matches!(area, Spot::Area(at) if self.parts(at).any(|part| self.holds(other, part)))
    }

    fn options(&self, text: &str) -> Named {
        let is_mark = |letter: char| !letter.is_alphanumeric() && !INSIDE_A_WORD.contains(&letter);
        let start = |word: &str| word.as_ptr().addr() - text.as_ptr().addr();
        let said: Vec<Range<usize>> = text
            .split(is_mark)
            .filter(|word| !word.is_empty())
            .map(|word| start(word)..start(word) + word.len())
            .collect();
        let is_space = |gap: &str| !gap.is_empty() && gap.trim().is_empty();
        let (mut options, mut names) = (Vec::new(), Vec::<Name>::new());
        let mut is_whole = true;
        let (mut at, mut read, mut last) = (0, 0, Said::Word);
        while let Some(range) = said.get(at) {
            let (word, before) = (&text[range.clone()], &text[read..range.start]);
            let after = said.get(at + 1);
            let after = after.map_or("", |next| &text[range.end..next.start]);
            let folded = word.to_lowercase();
            let is_and = folded == "and" && is_space(before) && is_space(after);
            let is_a_word = !names_a_place(word);
            let is_a_code =
                WORDS_AND_CODES.contains(&&*folded) && !word.contains(char::is_lowercase);
            let is_in_brackets = before.ends_with('(')
                && text[range.end..].starts_with(')')
                && !word.contains(char::is_lowercase);
            if before.contains(BETWEEN_OPTIONS) && !is_in_brackets {
                options.push(mem::take(&mut names));
            }
            let ends = (at + 1..=said.len().min(at + LONGEST_NAME)).rev();
            let mut known =
                ends.map(|end| (end, self.named_by(&text[range.start..said[end - 1].end])));
            let longest = known.find_map(|(end, name)| name.map(|name| (end, name)));
            let (end, now) = match longest {
                Some((end, mut name)) if end > at + 1 || !is_a_word || is_a_code && !is_and => {
                    let is_beside = matches!(last, Said::Unread | Said::Direction);
                    name.is_part = is_beside && is_space(before);
                    names.push(name);
                    let is_direction = end == at + 1 && DIRECTIONS.contains(&&*folded);
                    match is_direction {
                        true => (end, Said::Direction),
                        false => (end, Said::Name),
                    }
                }
                _ if is_and => {
                    options.push(mem::take(&mut names));
                    (at + 1, Said::Word)
                }
                _ if is_a_word => (at + 1, Said::Word),
                _ if word.contains(|letter: char| letter.is_ascii_digit()) => {
                    is_whole = false;
                    (at + 1, Said::Word)
                }
                _ => (at + 1, Said::Unread),
            };
            if now == Said::Unread {
                is_whole = false;
                let beside = names
                    .last_mut()
                    .filter(|_| last == Said::Name && is_space(before));
                beside.into_iter().for_each(|name| name.is_part = true);
            }
            let bracket = usize::from(is_in_brackets);
            (at, read, last) = (end, said[end - 1].end + bracket, now);
        }
        options.push(names);
        Named { options, is_whole }
    }

    /// What the names of 1 option can mean. They are 1 address when each other name is around the innermost, as in
    /// "Dublin, CA" and "IN-KA-Bangalore". Any other names are a list, and each counts on its own. So does a code
    /// that is a state and a country, when it is the innermost. A name that is a state of the address is no region,
    /// so "NCR" in "Taguig, NCR" is not Delhi NCR. A country beside a name that may be a region decides, so "NCR" in
    /// "NCR, Philippines" is not Delhi NCR.
    fn meanings(&self, names: &[Name], wanted: &[Spot]) -> Vec<Meaning> {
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
        let is_list = readings.iter().all(may_be_a_country);
        let has_area = names.iter().any(|name| name.spots.iter().all(is_area));
        let is_sure = !has_area && readings.iter().any(|reading| reading.is_in_a_state);
        let mut address = Meaning {
            spots: readings.iter().map(|reading| reading.spot).collect(),
            is_code: readings.iter().any(|reading| reading.name.is_code),
            is_doubtful: readings.iter().any(|reading| reading.name.is_part),
        };
        let is_a_region = |at: usize| {
            let inner = at.checked_sub(1).and_then(|before| names.get(before));
            let holds = |name: &Name, country: &Spot| {
                let mut spots = name.spots.iter();
                spots.any(|spot| self.holds(*country, *spot))
            };
            let is_around = |country: &Spot| {
                matches!(country, Spot::Country(_))
                    && inner.is_some_and(|inner| holds(inner, country))
                    && !holds(&names[at], country)
            };
            let outer = names.get(at + 1);
            names[at].is_code && outer.is_some_and(|outer| outer.spots.iter().any(is_around))
        };
        let is_unknown_there = |at: usize| {
            let is_country = |spot: &Spot| matches!(spot, Spot::Country(_));
            let is_inside = |outer: &Spot| {
                let mut spots = names[at].spots.iter();
                spots.any(|spot| self.holds(*outer, *spot))
            };
            names.get(at + 1).is_some_and(|outer| {
                !names[at].spots.iter().any(is_country)
                    && outer.spots.iter().all(is_country)
                    && !outer.spots.iter().any(is_inside)
            })
        };
        let is_in_a_country = |name: &Name, spot: &Spot| {
            let others = names.iter().filter(|other| !ptr::eq(*other, name));
            let mut outer = others.flat_map(|other| &other.spots);
            outer.any(|outer| matches!(outer, Spot::Country(_)) && self.holds(*outer, *spot))
        };
        let is_elsewhere = |name: &Name, spot: &Spot| {
            name.spots.iter().any(is_area)
                && !is_in_a_country(name, spot)
                && name.spots.iter().any(|other| is_in_a_country(name, other))
        };
        let is_in_a_wanted_state = |spot: &Spot| {
            let mut states = wanted
                .iter()
                .filter(|spot| matches!(spot, Spot::Division(_)));
            names.len() == 1 && states.any(|state| self.holds(*state, *spot))
        };
        let innermost = |name: &Name| readings.iter().any(|reading| ptr::eq(reading.name, name));
        let first_innermost = names.iter().position(innermost).unwrap_or_default();
        let mut meanings = Vec::new();
        for (at, name) in names.iter().enumerate() {
            let is_innermost = innermost(name);
            let is_asked = is_list || is_innermost && !is_sure;
            let is_a_state = !is_list && !is_innermost && !name.spots.iter().all(is_area);
            let is_outside_in = is_a_state && at < first_innermost;
            let is_meant = |spot: &&Spot| {
                is_area(spot) && !is_a_state
                    || is_list && self.may_mean(name, **spot)
                    || is_asked && (wanted.contains(spot) || is_in_a_wanted_state(spot))
                    || is_outside_in && matches!(spot, Spot::City(_)) && wanted.contains(spot)
            };
            let is_meant = |spot: &&Spot| is_meant(spot) && !is_elsewhere(name, spot);
            let spots = name.spots.iter().copied().filter(|spot| is_meant(&spot));
            if is_innermost {
                address.spots.extend(spots);
            } else {
                meanings.push(Meaning {
                    spots: spots.collect(),
                    is_code: name.is_code,
                    is_doubtful: name.is_part
                        || is_a_region(at)
                        || is_unknown_there(at)
                        || is_outside_in,
                });
            }
        }
        meanings.push(address);
        meanings
    }

    fn may_mean(&self, name: &Name, spot: Spot) -> bool {
        let people = name.spots.iter().map(|spot| self.weight(*spot)).max();
        name.is_code || self.weight(spot) >= people.unwrap_or_default() / FEWER_PEOPLE
    }

    fn named_by(&self, text: &str) -> Option<Name> {
        let spots = self.called(text);
        (!spots.is_empty()).then_some(Name {
            spots,
            is_part: false,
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
            .map(|name| self.named(name).iter().chain(exactly(&self.posted, name)))
            .map(|named| named.map(|(_, spot)| *spot).collect())
            .find(|spots: &Vec<Spot>| !spots.is_empty())
            .unwrap_or_default()
    }
}

fn says_remote(text: &str) -> bool {
    let is_it = |word: &String| REMOTE_WORDS.contains(&word.as_str());
    words(text, &[]).iter().any(is_it)
}

/// Whether an option stands for places that the app can't name: "Remote" alone, "multiple locations", a postcode
/// alone and a flag.
fn is_open(option: &str) -> bool {
    let is_postcode = |word: &String| {
        word.len() >= SHORTEST_POSTCODE && word.chars().all(|sign| sign.is_ascii_digit())
    };
    let said = words(option, &[]);
    let is_bare = says_remote(option) || said.iter().any(is_postcode);
    is_bare && !names_a_place(option)
        || said
            .iter()
            .any(|word| OTHER_PLACES.contains(&word.as_str()))
        || option.contains(|sign| FLAG_LETTERS.contains(&sign))
}
