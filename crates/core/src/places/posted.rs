//! The places that a posting's own words name (`coding-agent/specs/05-discovery.md`, R5.10 and R5.37).

use std::ptr;

use findsyoujobs_sources::place::{names_a_place, place_words};
use findsyoujobs_sources::posting::{Posting, Workplace};
use findsyoujobs_sources::words::{fold, words};

use super::{Index, PlaceKind, Spot, WantedPlace};

/// Of the places with 1 name, a posting means the largest, and each other with a tenth of its people or more.
/// So "Melbourne" is not the one in Florida, and "Cambridge" may be either.
const FEWER_PEOPLE: u64 = 10;
const LONGEST_CODE: usize = 3;
const BETWEEN_PIECES: [char; 8] = [',', '|', '/', ':', '(', ')', '[', ']'];

const BETWEEN_OPTIONS: [char; 4] = [';', '\n', '\u{2022}', '\u{b7}'];
/// The marks inside a piece that is no name, in the order that the app cuts at them.
const INSIDE_A_PIECE: [&str; 7] = ["\u{2013}", "\u{2014}", " -", "- ", "-", " and ", " & "];

/// 1 name in a posting's place text, and every place that it can mean.
struct Named {
    spots: Vec<Spot>,
    is_code: bool,
    /// It is a part of a longer text, as "Denmark" is of "3627 Denmark Drive".
    is_part: bool,
    /// Its piece of the text says "remote", as "US Remote" does.
    is_remote: bool,
    /// Another name is around it or inside it.
    is_backed: bool,
    /// The piece before it names a town, or a place that the index lacks, and does not say "remote".
    is_after_town: bool,
    piece: usize,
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
        let posted = self.posted(text);
        let is_wanted = |posted: &Spot| {
            let mut wanted = wanted.iter();
            wanted.any(|wanted| self.holds(*wanted, *posted) || self.holds(*posted, *wanted))
        };
        !posted.is_empty() && !posted.iter().any(is_wanted)
    }

    /// The places that a posting's place text can mean, or none when the index knows no name in it.
    fn posted(&self, text: &str) -> Vec<Spot> {
        text.split(BETWEEN_OPTIONS)
            .flat_map(|text| text.split(" or "))
            .flat_map(|text| text.split(" Or "))
            .flat_map(|text| text.split(" OR "))
            .flat_map(|option| self.option(option))
            .collect()
    }

    /// The places of 1 option. Its names explain each other: "Dublin, CA" is not in Ireland, and "India | Pune"
    /// is Pune. When each name can be a country and 1 of them explains no other, the option is a list of
    /// countries, such as "US / Canada".
    fn option(&self, option: &str) -> Vec<Spot> {
        let is_region = |name: &Named| !name.spots.iter().any(|spot| matches!(spot, Spot::City(_)));
        let mut named: Vec<Named> = Vec::new();
        let mut is_after_town = false;
        let mut has_unknown = false;
        for (piece, text) in option.split(BETWEEN_PIECES).enumerate() {
            let names = self.names_in(text, false);
            if names.is_empty() && !names_a_place(text) {
                continue;
            }
            let is_remote = says_remote(text);
            let is_town = !is_remote && !names.last().is_some_and(is_region);
            has_unknown |= names.is_empty();
            named.extend(names.into_iter().map(|name| Named {
                piece,
                is_remote,
                is_after_town,
                ..name
            }));
            is_after_town = is_town;
        }
        let lands: Vec<Vec<Spot>> = named.iter().map(lands).collect();
        for at in 0..named.len() {
            self.keep_likely(at, &mut named);
        }
        let is_whole_land =
            |(name, lands): (&Named, &Vec<Spot>)| !name.is_part && !lands.is_empty();
        let is_list_of_lands = !has_unknown
            && named.iter().any(|name| !name.is_backed)
            && named.iter().zip(&lands).all(is_whole_land);
        if is_list_of_lands {
            let likely = named.into_iter().flat_map(|name| name.spots);
            return lands.into_iter().flatten().chain(likely).collect();
        }
        let has_backed = named.iter().any(|name| name.is_backed);
        let has_whole = named.iter().any(|name| !name.is_part);
        let is_whole_region = |name: &Named| !name.is_part && !name.is_code && is_region(name);
        let last_region = named.iter().rposition(is_whole_region);
        let mut at = 0..;
        named.retain(|name| {
            let is_in_a_region = at.next() < last_region;
            let is_chance = name.is_part && (has_backed || has_whole && !name.is_code);
            let is_local_code =
                name.is_code && name.is_after_town && (has_backed || is_in_a_region);
            name.is_backed || !is_chance && !is_local_code
        });
        let is_explained = |name: &Named, spot: Spot| {
            let is_inside = |inner: &Spot| *inner != spot && self.holds(spot, *inner);
            let may_be_all_of_it = !matches!(spot, Spot::Division(_)) || says_remote(option);
            let others = named
                .iter()
                .filter(|other| !(may_be_all_of_it && ptr::eq(*other, name)));
            others
                .filter(|other| other.piece == name.piece || !name.is_remote)
                .any(|other| other.spots.iter().any(is_inside))
        };
        named
            .iter()
            .flat_map(|name| name.spots.iter().map(move |spot| (name, *spot)))
            .filter(|(name, spot)| !is_explained(name, *spot))
            .map(|(_, spot)| spot)
            .collect()
    }

    /// Leaves the likeliest places of 1 name: those that most other names are around or inside, then for a code
    /// those in the country of most other names, then the largest. The code of an area explains no city, so
    /// "SEA, San Francisco" is not the San Francisco of Southeast Asia.
    fn keep_likely(&self, at: usize, named: &mut [Named]) {
        let is_area_code = |name: &Named, spot: Spot, inner: Spot| {
            name.is_code && matches!((spot, inner), (Spot::Area(_), Spot::City(_)))
        };
        let count = |spot: Spot, is_near: &dyn Fn(Spot) -> bool| {
            let others = named.iter().enumerate().filter(|(other, _)| *other != at);
            others
                .filter(|(_, other)| {
                    let is_backing = |near: &Spot| {
                        is_near(*near)
                            && !is_area_code(other, *near, spot)
                            && !is_area_code(&named[at], spot, *near)
                    };
                    other.spots.iter().any(is_backing)
                })
                .count()
        };
        let rank = |spot: Spot| {
            let around =
                |other| other != spot && (self.holds(other, spot) || self.holds(spot, other));
            let country = self.country_of(spot);
            let beside = |other| named[at].is_code && self.country_of(other) == country;
            (count(spot, &around), count(spot, &beside))
        };
        let ranks: Vec<_> = named[at].spots.iter().map(|spot| rank(*spot)).collect();
        let most = ranks.iter().copied().max().unwrap_or_default();
        let name = &mut named[at];
        let mut ranks = ranks.into_iter();
        name.spots.retain(|_| ranks.next() == Some(most));
        let people = name.spots.iter().map(|spot| self.weight(*spot)).max();
        let least = people.unwrap_or_default() / FEWER_PEOPLE;
        name.spots.retain(|spot| self.weight(*spot) >= least);
        name.is_backed = most.0 > 0;
    }

    /// The names in 1 piece of the text. A piece that is no name, such as "US-CA-Menlo Park" or "UAE Abu Dhabi",
    /// has names as its parts. There a code must be in capitals, so the "de" of "Val-de-Marne" is not Germany.
    fn names_in(&self, text: &str, is_part: bool) -> Vec<Named> {
        let bare = place_words(text);
        for name in [text.trim(), &bare] {
            if let Some(whole) = self.named_by(name, is_part) {
                return vec![whole];
            }
        }
        if let Some(mark) = INSIDE_A_PIECE.iter().find(|mark| text.contains(**mark)) {
            let parts = text.split(mark);
            let mut named = parts.clone().filter(|part| names_a_place(part)).peekable();
            let is_land = |part: &str| {
                let name = self.named_by(part.trim(), true);
                name.is_some_and(|name| !lands(&name).is_empty())
            };
            let is_lands = named.peek().is_some() && named.all(is_land);
            let is_part = is_part || *mark == "-" && !is_lands;
            return parts
                .flat_map(|part| self.names_in(part, is_part))
                .collect();
        }
        let said: Vec<&str> = bare.split_whitespace().collect();
        let mut names = Vec::new();
        let mut at = 0;
        while at < said.len() {
            let ends = (at + 1..=said.len()).rev();
            let mut longest = ends.map(|end| (end, self.named_by(&said[at..end].join(" "), true)));
            at = match longest.find_map(|(end, name)| name.map(|name| (end, name))) {
                Some((end, name)) => {
                    names.push(name);
                    end
                }
                None => at + 1,
            };
        }
        names
    }

    fn named_by(&self, text: &str, is_part: bool) -> Option<Named> {
        let is_code = text.len() <= LONGEST_CODE && text.is_ascii();
        let spots = self.called(text);
        let is_word = is_part && is_code && text.contains(char::is_lowercase);
        (!spots.is_empty() && !is_word).then_some(Named {
            spots,
            is_code,
            is_part,
            is_remote: false,
            is_backed: false,
            is_after_town: false,
            piece: 0,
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

/// The countries, and the areas such as "EMEA", that a name can mean.
fn lands(name: &Named) -> Vec<Spot> {
    let is_land = |spot: &Spot| matches!(spot, Spot::Country(_) | Spot::Area(_));
    name.spots.iter().copied().filter(is_land).collect()
}

fn says_remote(text: &str) -> bool {
    words(text, &[]).iter().any(|word| word == "remote")
}
