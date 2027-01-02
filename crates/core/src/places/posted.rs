//! The places that a posting's own words name (`coding-agent/specs/05-discovery.md`, R5.10 and R5.37).

use std::mem;
use std::ops::{Range, RangeInclusive};
use std::ptr;

use findsyoujobs_sources::place::names_a_place;
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::words::{fold, words};

use super::{Index, Located, PlaceKind, Spot, WantedPlace, exactly};

/// Of the places with 1 name, a posting means the largest, and each other with a tenth of its people or more.
/// So "Melbourne" is not the one in Florida, and "Cambridge" may be either.
const FEWER_PEOPLE: u64 = 10;
/// A name with 2 meanings is sure to be the wanted one when that many times more people live there. So "Hyderabad" is
/// the one in India, and "Cambridge" may be either. A code with 2 meanings is never sure.
const MORE_PEOPLE: u64 = 3;
const LONGEST_CODE: usize = 3;
const LONGEST_NAME: usize = 8;
const BETWEEN_PLACES: [char; 4] = [';', '\n', '\u{2022}', '\u{b7}'];
const OR: [&str; 3] = [" or ", " Or ", " OR "];
const BRACKETS: [char; 4] = ['(', '[', ')', ']'];
const OPENING: [char; 2] = ['(', '['];
const BETWEEN_OPTIONS: [char; 7] = ['/', '(', ')', '[', ']', '&', '+'];
const INSIDE_A_WORD: [char; 3] = ['.', '\'', '\u{2019}'];
/// The words that are the code of a place too, when they are in capitals.
const WORDS_AND_CODES: [&str; 4] = ["in", "on", "or", "and"];
/// The words that are the code of a place too, or its name. They name it only when they are in capitals, so "St" in
/// "1 India St" is no code of São Tomé.
const PLAIN_WORDS: [&str; 5] = ["at", "by", "de", "st", "to"];
/// A town in Turkey too, which no posting means. The app reads "City of London", and not "Bank of India".
const OF: &str = "of";
/// A text with 1 of them may deny the places that it names.
const DENIALS: [&str; 10] = [
    "not",
    "non",
    "no",
    "except",
    "excluding",
    "excluded",
    "outside",
    "ex",
    "but",
    "without",
];
/// Beside a place, each says something else than where the job is, as in "Manila - US time zone".
const ASIDES: [&str; 4] = ["hours", "time", "travel", "zone"];
/// Right before a name, each makes a name of its own, such as "East Hanover".
const DIRECTIONS: [&str; 4] = ["north", "south", "east", "west"];
/// The middle of a country, as in "Central - United States".
const CENTRAL: &str = "central";
const REMOTE_WORDS: [&str; 4] = ["remote", "anywhere", "home", "virtual"];
/// The words that stand for places that the text does not name.
const OTHER_PLACES: [&str; 3] = ["more", "multiple", "various"];
/// Workday writes it after a number, as in "2 Locations".
const LOCATIONS: &str = "locations";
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
    /// Those that the app's own list gives for the name, so a posting can mean them whatever their people.
    posted: Vec<Spot>,
    /// The cities that have this very name.
    own: Vec<Spot>,
    is_code: bool,
    /// Whether a word that the app can't read stands right beside it, as in "Denmark Dr". So it may be a part of a
    /// longer name.
    is_part: bool,
    /// Whether only a space stands between it and the name before it.
    is_joined: bool,
    /// Whether only a hyphen stands between it and the name before it.
    is_hyphened: bool,
    /// Whether the text calls a city by another name than its own, as "Milano" does.
    is_other_name: bool,
    /// Whether no address ends with the name. "London", "New York" and "Singapore" can be a city, and "East" is no place.
    /// "Texas" and "Mexico" can end one.
    ends_no_address: bool,
}

/// 1 option of a text, such as "US" or "Toronto, Canada" of "US / Toronto, Canada".
struct Choice {
    names: Vec<Name>,
    /// The option that the brackets around this one stand behind.
    outside: Option<usize>,
}

/// The names of 1 text.
struct Named {
    options: Vec<Choice>,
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
    /// Whether 1 of them is no part of a longer name, as "India" in "India Bengaluru Helios Business Park".
    is_confirmed: bool,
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
        self.read(&wanted, text, posting.workplace == Workplace::Remote)
    }

    /// How a posting's place text fits. The app leaves a job out only when it is sure to miss. So a word that the
    /// app can't read keeps the job, and a name with 2 meanings counts as each of them. The best part of the text
    /// decides.
    fn read(&self, wanted: &[Spot], text: &str, is_marked_remote: bool) -> PlaceMatch {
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
                self.is_around(*wanted, posted)
                    || (is_remote || is_marked_remote) && touches(posted, *wanted)
            })
        };
        let may_be_wanted = |posted: &Spot| {
            let country = self.country_of(*posted).filter(|_| is_marked_remote);
            let posted = country.map_or(*posted, Spot::Country);
            let mut wanted = wanted.iter();
            wanted.any(|wanted| touches(posted, *wanted))
        };
        let fit = |meaning: Meaning, named: &Named| {
            let spots = meaning.spots;
            let is_wanted = |spot: &Spot| is_wanted(spot) && !self.says_where(*spot, named);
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
        let may_be_a_list = |names: &[Name]| {
            let is_alone = |spot: &Spot| is_wanted(spot) || may_be_wanted(spot);
            let mut spots = names.iter().flat_map(|name| self.likely(name));
            names.len() > 1 && !names.iter().any(|name| name.is_code) && spots.any(is_alone)
        };
        let places = text.split(BETWEEN_PLACES).flat_map(|places| {
            let places: Vec<&str> = OR.iter().fold(vec![places], |places, or| {
                places.iter().flat_map(|place| place.split(or)).collect()
            });
            let next = places.clone().into_iter().skip(1).map(Some).chain([None]);
            places.into_iter().zip(next).collect::<Vec<_>>()
        });
        let fits = places.map(|(place, next)| {
            let named = self.options(place);
            let is_open = place.split('/').any(is_open)
                || next.is_some_and(|next| !next.contains(','))
                    && named
                        .options
                        .iter()
                        .any(|option| may_be_a_list(&option.names));
            let least = match named.is_whole && !is_open {
                true => PlaceMatch::Miss,
                false => PlaceMatch::Unclear,
            };
            let meanings = named.options.iter().flat_map(|option| {
                let outside = option.outside.and_then(|at| named.options.get(at));
                let is_aside =
                    outside.is_some_and(|outside| self.are_apart(&outside.names, &option.names));
                let mut meanings = self.meanings(&option.names, wanted);
                meanings
                    .iter_mut()
                    .for_each(|meaning| meaning.is_doubtful |= is_aside);
                meanings
            });
            let fits: Vec<PlaceMatch> = meanings
                .filter(|meaning| !meaning.spots.is_empty())
                .map(|meaning| fit(meaning, &named))
                .collect();
            let is_elsewhere = fits.contains(&PlaceMatch::Miss);
            let most = match is_elsewhere && says(place, &ASIDES) {
                true => PlaceMatch::Unclear,
                false => PlaceMatch::Sure,
            };
            fits.into_iter().fold(least, PlaceMatch::max).min(most)
        });
        let most = match says(text, &DENIALS) {
            true => PlaceMatch::Unclear,
            false => PlaceMatch::Sure,
        };
        fits.fold(PlaceMatch::Miss, PlaceMatch::max).min(most)
    }

    /// The place that a posting's words name first, as exact as they name it, so "India (Pune)" is the city, and
    /// "Bay Area" the region around it.
    pub(crate) fn locate(&self, text: &str) -> Option<Located> {
        self.located(self.first_in(text)?)
    }

    /// Whether 2 texts say the same place. The app is sure when their words are the same, or when it reads every word of
    /// both and each names 1 place.
    pub(crate) fn is_same_place(&self, one: &str, other: &str) -> bool {
        let said = |text: &str| words(&fold(text), &[]);
        names_a_place(one)
            && (said(one) == said(other)
                || (self.only_in(one)).is_some_and(|place| self.only_in(other) == Some(place)))
    }

    /// The place of a text whose every other name is a larger place around it, as "Karnataka" and "India" are around
    /// "Bengaluru".
    fn only_in(&self, text: &str) -> Option<Spot> {
        let place = self.first_in(text)?;
        let named = self.options(text);
        let is_around = |spot: &Spot| self.holds(*spot, place);
        let mut names = named.options.iter().flat_map(|option| &option.names);
        let is_only = names.all(|name| name.spots.iter().any(is_around));
        let says_more =
            says(text, &DENIALS) || says(text, &OTHER_PLACES) || says(text, &[LOCATIONS]);
        (named.is_whole && is_only && !says_more).then_some(place)
    }

    /// Whether the posting's words name a place that the app can't tell: 1 that it does not know, or 1 that may be another
    /// one, such as "Cambridge". An area of several countries is no place.
    pub(crate) fn is_unclear(&self, text: &str) -> bool {
        let is_a_place = |name: &Name| name.spots.iter().all(|spot| self.around(*spot).is_some());
        let is_named = |named: Named| {
            let mut names = named.options.iter().flat_map(|option| &option.names);
            !named.is_whole || names.any(is_a_place)
        };
        names_a_place(text)
            && self.first_in(text).is_none()
            && text
                .split(BETWEEN_PLACES)
                .any(|text| is_named(self.options(text)))
    }

    /// Whether the posting's words name no city, and the place that they name first is around `home`.
    pub(crate) fn names_only_around(&self, text: &str, home: &Located) -> bool {
        let place = self.first_in(text);
        let place = place.filter(|place| !matches!(place, Spot::City(_)));
        let home = self.spots_of(home).into_iter().flatten().next();
        place.is_some_and(|place| home.is_some_and(|home| self.holds(place, home)))
    }

    /// The first place of a text that is in 1 country. A later place inside it makes it exact, so "US - Remote; New York
    /// City" is the city.
    fn first_in(&self, text: &str) -> Option<Spot> {
        let text = OR
            .iter()
            .fold(text.to_owned(), |text, or| text.replace(or, OR[0]));
        let options = text
            .split(BETWEEN_PLACES)
            .flat_map(|place| self.options(place).options);
        let spots: Vec<Spot> = options
            .flat_map(|option| self.innermost(&option.names))
            .collect();
        (0..spots.len()).find_map(|first| {
            let inner = spots[first..].iter().copied();
            let place = inner.reduce(|outer, spot| match self.holds(outer, spot) {
                true => spot,
                false => outer,
            })?;
            self.around(place).map(|_| place)
        })
    }

    /// The city that a contact line of a resume says the person lives in. The app reads each of its words, or the line
    /// names the region or the country around the city too. So a "Mobile developer" does not live in Alabama.
    pub(crate) fn home(&self, line: &str) -> Option<Located> {
        line.split([':', '(', ')']).find_map(|text| {
            let named = self.options(text);
            named.options.iter().find_map(|option| {
                let city = *self.innermost(&option.names).first()?;
                let is_around = |spot: &Spot| *spot != city && self.holds(*spot, city);
                let mut around = option.names.iter().flat_map(|name| &name.spots);
                let is_sure = named.is_whole || around.any(is_around);
                let is_home = is_sure && matches!(city, Spot::City(_));
                is_home.then(|| self.located(city))?
            })
        })
    }

    /// The places that the names of 1 option mean: the innermost of an address, or each of a list. Of 2 places with 1
    /// name it is the one that the app's own list gives, or else the one where more people live, but a code with 2
    /// meanings is none. If a city elsewhere has about as many people, it is only the country of both. A region or a
    /// country with a large city of its own name is that city, and one with an area in it is that area. An area that
    /// stands before an address elsewhere is a place of its own, so "Bay Area, New York" names the area first.
    fn innermost(&self, names: &[Name]) -> Vec<Spot> {
        let Some(address) = self.meanings(names, &[]).pop() else {
            return Vec::new();
        };
        let named = names.iter().flat_map(|name| &name.spots).copied();
        let is_in_it = |area: &Spot| {
            let mut spots = address.spots.iter();
            matches!(area, Spot::Area(_))
                && spots.any(|spot| spot != area && self.holds(*spot, *area))
        };
        if let Some(area) = named.into_iter().find(is_in_it) {
            return vec![area];
        }
        let places = address.spots.iter().copied();
        let is_listed = |spot: Spot| names.iter().any(|name| name.posted.contains(&spot));
        let places = match places.max_by_key(|spot| (is_listed(*spot), self.weight(*spot))) {
            Some(largest) => {
                let is_sure = address.spots.iter().all(|spot| self.holds(largest, *spot));
                let own = names.iter().flat_map(|name| &name.own);
                let mut rivals = own
                    .filter(|city| address.spots.contains(city) && self.is_rival(**city, largest));
                let place = match rivals.next() {
                    Some(rival) if !is_listed(largest) => {
                        let country = self.country_of(largest).map(Spot::Country);
                        country.filter(|country| self.holds(*country, *rival))
                    }
                    _ => (is_sure || !address.is_code).then_some(largest),
                };
                let area = self.first_area(names, place);
                area.into_iter().chain(place).collect()
            }
            None => self.listed(names),
        };
        let cities = names.iter().flat_map(|name| &name.own).copied();
        let exact = |place: Spot| {
            let cities = cities.clone().filter(|city| {
                self.holds(place, *city) && self.weight(*city) >= self.weight(place) / FEWER_PEOPLE
            });
            cities
                .max_by_key(|city| self.weight(*city))
                .unwrap_or(place)
        };
        places.into_iter().map(exact).collect()
    }

    /// The area that 1 option names before `place`, which lies elsewhere. A name before the area is around it.
    fn first_area(&self, names: &[Name], place: Option<Spot>) -> Option<Spot> {
        let is_area = |spot: &Spot| matches!(spot, Spot::Area(_));
        names.iter().enumerate().find_map(|(at, name)| {
            let area = *name.spots.first()?;
            let is_around = |outer: &Name| outer.spots.iter().any(|spot| self.holds(*spot, area));
            let is_first = name.spots.iter().all(is_area)
                && !name.is_part
                && names[..at].iter().all(is_around)
                && !place.is_some_and(|place| self.holds(area, place));
            is_first.then_some(area)
        })
    }

    /// Whether a name may as well mean `city` as the larger `other`, which is in another region.
    pub(super) fn is_rival(&self, city: Spot, other: Spot) -> bool {
        match (city, other) {
            (Spot::City(one), Spot::City(two)) => {
                self.cities[one as usize].division != self.cities[two as usize].division
                    && self.weight(city) * MORE_PEOPLE > self.weight(other)
            }
            _ => false,
        }
    }

    /// The places of a list. The region after a name is around it, so "Plymouth, MI" names no city in England. After the
    /// first place a code with 2 meanings is none, so "US, MX, CA" does not name California.
    fn listed(&self, names: &[Name]) -> Vec<Spot> {
        let is_area = |spot: &Spot| matches!(spot, Spot::Area(_));
        let holds = |outer: &Name, spot: &Spot| {
            let mut outer = outer.spots.iter().filter(|outer| !is_area(outer));
            outer.any(|outer| self.holds(*outer, *spot))
        };
        let mut places = Vec::new();
        for (at, name) in names.iter().enumerate() {
            let next = names.get(at + 1);
            let next = next.filter(|next| next.is_joined || !next.ends_no_address);
            let has_2_meanings = !places.is_empty() && name.spots.len() > 1;
            let is_doubtful =
                name.is_part || name.is_code && (has_2_meanings || name.spots.iter().any(is_area));
            let is_meant = |spot: &&Spot| match spot {
                _ if is_doubtful => false,
                Spot::Area(_) | Spot::Country(_) => true,
                _ => {
                    (!name.ends_no_address || name.own.contains(spot))
                        && next.is_none_or(|next| holds(next, spot))
                }
            };
            let is_held = |spot: &Spot| {
                let mut others = names.iter().filter(|other| !ptr::eq(*other, name));
                others.any(|other| holds(other, spot))
            };
            let spots = self.likely(name).filter(is_meant);
            let place = spots.max_by_key(|spot| (is_held(spot), self.weight(**spot)));
            places.extend(place);
        }
        places
    }

    /// Whether a region only says where another place of the text is, as "EMEA" in "Remote, Germany, EMEA".
    fn says_where(&self, region: Spot, named: &Named) -> bool {
        let names = named.options.iter().flat_map(|option| &option.names);
        let others = names.filter(|name| !name.spots.contains(&region));
        let mut spots = others.flat_map(|name| self.likely(name));
        matches!(region, Spot::Area(_)) && spots.any(|spot| self.holds(region, *spot))
    }

    /// Whether the names of 2 options have no country in common, as in "Berlin (London)".
    fn are_apart(&self, some: &[Name], others: &[Name]) -> bool {
        let countries = |names: &[Name]| -> Vec<u16> {
            let spots = names.iter().flat_map(|name| self.likely(name));
            spots.filter_map(|spot| self.country_of(*spot)).collect()
        };
        let (some, others) = (countries(some), countries(others));
        !some.is_empty()
            && !others.is_empty()
            && !some.iter().any(|country| others.contains(country))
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
        let mut outside = None;
        let mut is_run = false;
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
                let names = mem::take(&mut names);
                options.push(Choice { names, outside });
                if let Some(bracket) = before.rfind(BRACKETS) {
                    let opens = before[bracket..].starts_with(OPENING);
                    outside = opens.then(|| options.len() - 1);
                }
            }
            let ends = (at + 1..=said.len().min(at + LONGEST_NAME)).rev();
            let is_plain = folded == OF
                || PLAIN_WORDS.contains(&&*folded) && word.contains(char::is_lowercase);
            let mut known = ends
                .filter(|end| *end > at + 1 || !is_plain)
                .map(|end| (end, self.named_by(&text[range.start..said[end - 1].end])));
            let longest = known.find_map(|(end, name)| name.map(|name| (end, name)));
            let (end, now) = match longest {
                Some((end, mut name)) if end > at + 1 || !is_a_word || is_a_code && !is_and => {
                    let is_beside = matches!(last, Said::Unread | Said::Direction);
                    name.is_part = is_beside && is_space(before);
                    name.is_joined = last == Said::Name && is_space(before);
                    name.is_hyphened = last == Said::Name && before == "-";
                    names.push(name);
                    let is_direction = end == at + 1 && DIRECTIONS.contains(&&*folded);
                    match is_direction {
                        true => (end, Said::Direction),
                        false => (end, Said::Name),
                    }
                }
                _ if is_and => {
                    let names = mem::take(&mut names);
                    options.push(Choice { names, outside });
                    (at + 1, Said::Word)
                }
                _ if is_a_word || folded == OF && last == Said::Word => (at + 1, Said::Word),
                _ if word.contains(|letter: char| letter.is_ascii_digit()) => {
                    is_whole = false;
                    (at + 1, Said::Word)
                }
                _ => (at + 1, Said::Unread),
            };
            is_run = (at == 0 || is_space(before)) && is_run;
            if now == Said::Unread {
                is_whole = false;
                let mut is_part = is_run;
                for name in names.iter_mut().rev() {
                    name.is_part |= is_part;
                    is_part &= name.is_hyphened;
                }
            }
            is_run = now == Said::Name || now == Said::Word && is_run;
            let bracket = usize::from(is_in_brackets);
            (at, read, last) = (end, said[end - 1].end + bracket, now);
        }
        options.push(Choice { names, outside });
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
                    is_confirmed: others
                        .clone()
                        .zip(&around)
                        .any(|(other, spots)| !other.is_part && spots.iter().any(is_larger)),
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
            is_doubtful: readings
                .iter()
                .any(|reading| reading.name.is_part && !reading.is_confirmed),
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
        let is_city = |spot: &Spot| matches!(spot, Spot::City(_));
        let is_country = |spot: &Spot| matches!(spot, Spot::Country(_));
        let is_larger = |spot: &Spot| is_country(spot) || matches!(spot, Spot::Division(_));
        let meant = |at: usize| self.likely(&names[at]);
        let holds = |outer: usize, inner: usize| {
            meant(outer).any(|outer| meant(inner).any(|inner| self.holds(*outer, *inner)))
        };
        let is_unknown_in = |outer: usize, inner: usize| {
            meant(inner).any(is_city)
                && !names[inner].is_code
                && !names[inner].spots.iter().any(is_country)
                && meant(outer).all(is_larger)
                && !holds(outer, inner)
        };
        let is_run_on = |first: usize, second: usize| {
            names[second].is_joined
                && !names[first].is_code
                && !names[second].is_code
                && !holds(first, second)
                && !holds(second, first)
        };
        let is_plain_list = names.len() > 2
            && !(0..names.len())
                .any(|outer| (0..names.len()).any(|inner| outer != inner && holds(outer, inner)));
        let is_near = |spot: &&Spot| {
            let country = self.country_of(**spot);
            wanted.iter().any(|wanted| {
                self.holds(*wanted, **spot)
                    || country.is_some_and(|at| self.country_of(*wanted) == Some(at))
            })
        };
        let is_foreign = |outer: usize, inner: usize| {
            let has_larger = meant(outer).any(is_larger);
            let is_apart = |spot: &Spot| {
                let country = self.country_of(*spot);
                let is_apart =
                    |outer: &Spot| self.country_of(*outer) != country && !self.holds(*outer, *spot);
                let mut larger = meant(outer).filter(|spot| !has_larger || !is_city(spot));
                larger.all(is_apart)
            };
            let is_state_or_country = match meant(inner).any(is_country) {
                true => !meant(outer).any(is_country),
                false => has_larger,
            };
            !(names[inner].is_code && names[inner].spots.iter().any(is_larger))
                && is_state_or_country
                && meant(inner).any(|spot| is_near(&spot))
                && meant(inner).filter(is_near).all(is_apart)
        };
        let is_state_elsewhere = |at: usize, beside: usize| {
            names[beside].is_other_name
                && names[at].is_code
                && !names[at].spots.iter().any(is_country)
                && self.are_apart(&names[beside..=beside], &names[at..=at])
        };
        let is_misplaced = |at: usize| {
            let next = Some(at + 1).filter(|next| *next < names.len());
            let last = at.checked_sub(1);
            let outer = match names.len() {
                2 => next.or(last).filter(|other| !names[*other].ends_no_address),
                _ => next,
            };
            let is_outside = |outer: usize| {
                (names[outer].is_code || !is_plain_list)
                    && (is_unknown_in(outer, at) || is_foreign(outer, at))
            };
            outer.is_some_and(is_outside)
                || next.is_some_and(|next| is_run_on(at, next))
                || last.is_some_and(|last| is_run_on(last, at))
                || [last, next]
                    .into_iter()
                    .flatten()
                    .any(|beside| is_state_elsewhere(at, beside))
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
        let is_in_a_wanted_place = |spot: &Spot| {
            let mut wanted = wanted
                .iter()
                .filter(|spot| matches!(spot, Spot::Division(_) | Spot::City(_)));
            names.len() == 1 && wanted.any(|wanted| self.is_around(*wanted, *spot))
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
                    || is_asked && (wanted.contains(spot) || is_in_a_wanted_place(spot))
                    || is_outside_in && matches!(spot, Spot::City(_)) && wanted.contains(spot)
            };
            let is_meant = |spot: &&Spot| is_meant(spot) && !is_elsewhere(name, spot);
            let spots = name.spots.iter().copied().filter(|spot| is_meant(&spot));
            if is_innermost {
                let spots: Vec<Spot> = spots.collect();
                let is_apart = |spot: &Spot| !is_area(spot) && !address.spots.contains(spot);
                address.is_doubtful |= names.len() > 1 && spots.iter().any(is_apart);
                address.spots.extend(spots);
            } else {
                meanings.push(Meaning {
                    spots: spots.collect(),
                    is_code: name.is_code,
                    is_doubtful: name.is_part
                        || is_a_region(at)
                        || is_misplaced(at)
                        || is_outside_in,
                });
            }
        }
        meanings.push(address);
        meanings
    }

    /// The places that a name means, without those that have far fewer people than another one of that name.
    fn likely<'a>(&self, name: &'a Name) -> impl Iterator<Item = &'a Spot> {
        name.spots.iter().filter(|spot| self.may_mean(name, **spot))
    }

    fn may_mean(&self, name: &Name, spot: Spot) -> bool {
        let people = name.spots.iter().map(|spot| self.weight(*spot)).max();
        name.is_code
            || name.posted.contains(&spot)
            || self.weight(spot) >= people.unwrap_or_default() / FEWER_PEOPLE
    }

    fn named_by(&self, text: &str) -> Option<Name> {
        let spots = self.called(text);
        let is_named_else = |spot: &Spot| match spot {
            Spot::City(at) => fold(&self.cities[*at as usize].name) != fold(text),
            _ => false,
        };
        let is_own = |spot: &&Spot| match spot {
            Spot::City(at) => !is_named_else(spot) || fold(self.on_forms(*at)) == fold(text),
            _ => false,
        };
        let mut name = Name {
            posted: exactly(&self.posted, &fold(text))
                .iter()
                .map(|(_, spot)| *spot)
                .collect(),
            own: spots.iter().filter(is_own).copied().collect(),
            is_part: false,
            is_joined: false,
            is_hyphened: false,
            is_other_name: spots.iter().all(is_named_else),
            is_code: text.len() <= LONGEST_CODE && text.is_ascii(),
            ends_no_address: false,
            spots,
        };
        let is_beside = |larger: &Spot, city: &Spot| match larger {
            Spot::City(_) | Spot::Area(_) => true,
            Spot::Country(_) => self.holds(*larger, *city) && !is_named_else(city),
            Spot::Division(_) => {
                self.holds(*larger, *city)
                    || self.may_mean(&name, *city)
                        && self.country_of(*larger) == self.country_of(*city)
            }
        };
        let is_its_own = |city: &Spot| self.likely(&name).all(|larger| is_beside(larger, city));
        let mut cities = name
            .spots
            .iter()
            .filter(|spot| matches!(spot, Spot::City(_)));
        let is_a_city = cities.any(is_its_own);
        let folded = fold(text);
        name.ends_no_address =
            is_a_city || folded == CENTRAL || DIRECTIONS.contains(&folded.as_str());
        (!name.spots.is_empty()).then_some(name)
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
    says(text, &REMOTE_WORDS)
}

fn says(text: &str, any: &[&str]) -> bool {
    let is_it = |word: &String| any.contains(&word.as_str());
    words(text, &[]).iter().any(is_it)
}

/// Whether an option stands for places that the app can't name: "Remote" alone, "multiple locations", "2 Locations", a
/// postcode alone and a flag.
fn is_open(option: &str) -> bool {
    let is_postcode = |word: &String| {
        word.len() >= SHORTEST_POSTCODE && word.chars().all(|sign| sign.is_ascii_digit())
    };
    let said = words(option, &[]);
    let is_count = said.iter().any(|word| word == LOCATIONS);
    let is_bare = is_count || says_remote(option) || said.iter().any(is_postcode);
    is_bare && !names_a_place(option)
        || said
            .iter()
            .any(|word| OTHER_PLACES.contains(&word.as_str()))
        || option.contains(|sign| FLAG_LETTERS.contains(&sign))
}

#[cfg(test)]
mod tests {
    use crate::countries::COUNTRIES;

    use super::*;

    fn told(place: Option<Located>) -> String {
        let place = place.map(|place| {
            let parts = [
                place.city,
                place.region,
                Some(place.country.name.to_owned()),
            ];
            parts.map(Option::unwrap_or_default).join(" | ")
        });
        place.unwrap_or_default()
    }

    #[test]
    fn a_posting_gives_its_first_place_as_exact_as_it_names_it() -> Result<(), String> {
        let index = Index::load()?;
        let wrong: Vec<String> = [
            ("Remote - India", " |  | India"),
            ("India, Remote", " |  | India"),
            ("Remote, USA", " |  | United States"),
            ("Remote - California", " | California | United States"),
            ("Pune, India", "Pune | Maharashtra | India"),
            ("India - Pune", "Pune | Maharashtra | India"),
            ("India | Pune", "Pune | Maharashtra | India"),
            ("India (Bengaluru)", "Bengaluru | Karnataka | India"),
            (
                "India, Bengaluru, Karnataka",
                "Bengaluru | Karnataka | India",
            ),
            (
                "India - Bangalore; India - Hyderabad",
                "Bengaluru | Karnataka | India",
            ),
            (
                "US-CA-Menlo Park; US-WA-Bellevue",
                "Menlo Park | California | United States",
            ),
            ("USA (Phoenix)", "Phoenix | Arizona | United States"),
            (
                "US - Remote; New York City; San Francisco",
                "New York | New York | United States",
            ),
            ("New York, NY", "New York | New York | United States"),
            ("New York City", "New York | New York | United States"),
            ("Berlin, Germany", "Berlin | State of Berlin | Germany"),
            ("Frankfurt, Germany", "Frankfurt | Hesse | Germany"),
            ("Singapore", "Singapore |  | Singapore"),
            ("Mexico", " |  | Mexico"),
            ("Oklahoma", " | Oklahoma | United States"),
            ("Quebec, Canada", " | Quebec | Canada"),
            (
                "Shanghai, Hong Kong or Singapore",
                "Shanghai | Shanghai | China",
            ),
            (
                "Chicago OR New York OR Austin",
                "Chicago | Illinois | United States",
            ),
            (
                "Santa Clara or Mountain View, CA",
                "Santa Clara | California | United States",
            ),
            ("Plymouth, MI, United States", " | Michigan | United States"),
            (
                "North Sydney, Australia",
                "Sydney | New South Wales | Australia",
            ),
            ("Central Singapore, Singapore", "Singapore |  | Singapore"),
            (
                "Remote-Friendly, United States; San Francisco, CA | New York City, NY | Washington, DC",
                "San Francisco | California | United States",
            ),
            (
                "United States, San Francisco, New York City",
                "San Francisco | California | United States",
            ),
            (
                "Canada (Remote); San Francisco, United States; Toronto, Canada",
                "Toronto | Ontario | Canada",
            ),
            (
                "Crystal City, Virginia, USA; Santa Clara, California, USA",
                " | Virginia | United States",
            ),
            ("US, MX, CA", " |  | United States"),
            (
                "San Francisco Bay Area; New York Metropolitan Area",
                " | California | United States",
            ),
            (
                "San Francisco Bay Area; Montreal",
                " | California | United States",
            ),
            (
                "Bay Area, CA; Seattle, WA",
                " | California | United States",
            ),
            ("Bay Area, Seattle, Boston", " | California | United States"),
            ("Bay Area, New York", " | California | United States"),
            ("Bay Area, then New York", " | California | United States"),
            ("Bay Area, New York, NY", " | California | United States"),
            ("USA, Bay Area, New York", " | California | United States"),
            (
                "Americas, Bay Area, New York",
                " | California | United States",
            ),
            (
                "Texas, Bay Area, Austin",
                "Austin | Texas | United States",
            ),
            (
                "San Francisco Bay Area, California",
                " | California | United States",
            ),
            (
                "Bay Area, Oakland, CA",
                "Oakland | California | United States",
            ),
            (
                "New York, Bay Area",
                "New York | New York | United States",
            ),
            ("DMV, New York", " |  | United States"),
            (
                "Bay Area Blvd, Houston, TX",
                "Houston | Texas | United States",
            ),
            ("EMEA, Berlin", "Berlin | State of Berlin | Germany"),
            (
                "NCR, Philippines",
                " | National Capital Region | Philippines",
            ),
            (
                "San Francisco Bay Area, United States",
                " | California | United States",
            ),
            (
                "Bay Area; Seattle; Oakland, CA",
                "Oakland | California | United States",
            ),
            ("Delhi NCR", " |  | India"),
            ("Europe; Berlin", "Berlin | State of Berlin | Germany"),
            ("EMEA; New York City", "New York | New York | United States"),
            ("Remote - Americas, Europe", ""),
            ("Hub - Toronto", "Toronto | Ontario | Canada"),
            (
                "Buenos Aires, Argentina",
                "Buenos Aires | Buenos Aires F.D. | Argentina",
            ),
            (
                "Buenos Aires, Buenos Aires, Argentina",
                "Buenos Aires | Buenos Aires F.D. | Argentina",
            ),
            (
                "La Plata, Buenos Aires, Argentina",
                "La Plata | Buenos Aires | Argentina",
            ),
            (
                "Santa Clara; Sydney",
                "Santa Clara | California | United States",
            ),
            (
                "Santa Clara, Cuba",
                "Santa Clara | Villa Clara Province | Cuba",
            ),
            ("Bellevue", "Bellevue | Washington | United States"),
            (
                "Visakhapatnam, India",
                "Visakhapatnam | Andhra Pradesh | India",
            ),
            ("Secunderabad", "Secunderabad | Telangana | India"),
            ("Washington", " | Washington | United States"),
            ("Home Based - APAC", ""),
            ("Remote", ""),
            ("", ""),
        ]
        .into_iter()
        .map(|(text, place)| (text, place, told(index.locate(text))))
        .filter(|(_, place, read)| place != read)
        .map(|(text, place, read)| format!("{text}: {read}, not {place}"))
        .collect();
        assert!(wrong.is_empty(), "{wrong:#?}");
        Ok(())
    }

    #[test]
    fn r5_9_2_texts_say_the_same_place_only_when_the_app_is_sure() -> Result<(), String> {
        let index = Index::load()?;
        let city = "Bengaluru, Karnataka, India";
        for (one, other, is_same) in [
            (city, city, true),
            (city, "Bengaluru", true),
            (city, "Bangalore", true),
            (city, "India - Bangalore", true),
            (city, "India (Bengaluru)", true),
            (city, "Hybrid - Bengaluru", true),
            ("New York, NY", "New York, New York, United States", true),
            ("Berlin", "Berlin, Berlin, Germany", true),
            ("Remote - India", "India", true),
            ("Whitefield Campus", "whitefield campus", true),
            (city, "India", false),
            (city, "Karnataka, India", false),
            (city, "Mumbai, Maharashtra, India", false),
            (city, "Bengaluru, Mumbai", false),
            (city, "Bengaluru; Mumbai", false),
            (city, "Bengaluru or Mumbai", false),
            (city, "Bengaluru / Pune", false),
            (city, "Bengaluru and 2 more", false),
            (city, "Bengaluru, multiple locations", false),
            (city, "Whitefield Campus, Bengaluru", false),
            (city, "India, not Bengaluru", false),
            (
                "Cambridge",
                "Cambridge, Massachusetts, United States",
                false,
            ),
            ("Paris, TX", "Paris, France", false),
            (city, "", false),
            (city, "Remote", false),
            ("", "", false),
            ("Remote", "Remote", false),
        ] {
            assert_eq!(
                index.is_same_place(one, other),
                is_same,
                "{one} and {other}"
            );
            assert_eq!(
                index.is_same_place(other, one),
                is_same,
                "{other} and {one}"
            );
        }
        Ok(())
    }

    #[test]
    fn a_home_counts_only_when_the_posting_names_no_city_and_a_place_around_it()
    -> Result<(), String> {
        let index = Index::load()?;
        let austin = ["Austin", "Texas", "US"];
        let oakland = ["Oakland", "CA", "US"];
        let los_angeles = ["Los Angeles", "California", "US"];
        let pune = ["Pune", "", "IN"];
        let village = ["Ralegan Siddhi", "Maharashtra", "IN"];
        let new_york = ["New York", "New York", "US"];
        let bonaire = ["", "", "BQ"];
        let sites = "Remote-Friendly, United States; San Francisco, CA | New York City, NY";
        for (home, text, is_around) in [
            (austin, "Remote, USA", true),
            (austin, "Remote - Texas", true),
            (austin, "Remote - California", false),
            (austin, sites, false),
            (
                austin,
                "US - Remote; Miami - Remote; Austin - Remote",
                false,
            ),
            (oakland, "San Francisco Bay Area", true),
            (oakland, "Remote - California", true),
            (los_angeles, "San Francisco Bay Area", false),
            (los_angeles, "Bay Area, CA; Seattle, WA", false),
            (oakland, "Bay Area, New York", true),
            (new_york, "Bay Area, New York", false),
            (los_angeles, "Remote - California", true),
            (pune, "Maharashtra, India", true),
            (pune, "Delhi NCR", false),
            (pune, "Pune, India", false),
            (village, "Maharashtra, India", true),
            (village, "Karnataka, India", false),
            (new_york, "Greater New York", true),
            (bonaire, "Caribbean Netherlands", true),
            (pune, "Remote", false),
        ] {
            let [city, region, code] = home;
            let own = |text: &str| (!text.is_empty()).then(|| text.to_owned());
            let country = COUNTRIES.iter().find(|country| country.code == code);
            let home = Located {
                city: own(city),
                region: own(region),
                country: country.ok_or("no such country")?,
            };
            let read = index.names_only_around(text, &home);
            assert_eq!(read, is_around, "{city} in {text}");
        }
        Ok(())
    }

    #[test]
    fn a_resume_gives_a_home_only_when_a_line_says_a_city() -> Result<(), String> {
        let index = Index::load()?;
        for (line, home) in [
            ("Pune, India", "Pune | Maharashtra | India"),
            (
                "Location: Mumbai (open to relocate)",
                "Mumbai | Maharashtra | India",
            ),
            ("Bengaluru", "Bengaluru | Karnataka | India"),
            (
                "Andheri West, Mumbai, Maharashtra",
                "Mumbai | Maharashtra | India",
            ),
            (
                "1 Main Street, Mountain View, CA 94043",
                "Mountain View | California | United States",
            ),
            ("Springfield, IL", "Springfield | Illinois | United States"),
            ("Springfield", ""),
            ("Springfield, USA", ""),
            ("India", ""),
            ("Mobile developer", ""),
            ("Full-stack, mobile, web", ""),
            ("Reading, travelling and chess", ""),
            ("Backend engineer at Harbour Bank", ""),
            ("Open to work in Germany", ""),
            ("IT Manager", ""),
        ] {
            assert_eq!(told(index.home(line)), home, "{line}");
        }
        Ok(())
    }
}
