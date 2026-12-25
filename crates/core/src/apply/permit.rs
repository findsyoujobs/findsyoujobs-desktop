//! Questions about the right to work in a country: which questions those are, the country each asks
//! about, and the yes or no that follows from what the candidate said of that country.

use std::sync::LazyLock;

use super::words::{Said, is_in};
use crate::applicant::RightToWork;
use crate::countries::{COUNTRIES, Country};

/// Words that make a text 1 about a permit, wherever they stand.
const PERMIT: &str = "h 1b|h1b|green card|blue card|permanent resident|permanent residency|\
    leave to remain|right to live|right to remain|right to reside|residence permit|\
    residency permit|settled status|settlement scheme|pgwp|opt or cpt|opt cpt|stem opt|asylee|\
    national of|eu national|foreign national|residency status|residence status|us person|\
    u s person|us citizen|u s citizen|visa status|need a visa|require a visa|legally authorized|\
    legally authorised|live and work|work legally|the papers to|arbeitserlaubnis|\
    arbeitsgenehmigung|aufenthaltstitel|aufenthaltserlaubnis|visum|permis de travail|\
    titre de sejour|parrainage|permiso de trabajo|permiso de residencia|patrocinio|visado";
/// Sponsorship of something other than a person.
const DEALS: &str = "event sponsorship|sponsorship deal|sponsorship deals|brand sponsorship";
/// What a law or an office gives, as in "authorized to work".
const GIVEN: &str = "authorization|authorisation|authority|authorized|authorised|documents|\
    eligibility|eligible|entitled|entitlement|lawfully|legal|legally|papers|permission|permitted|\
    right|rights";
/// The same in German, French and Spanish, and the work it allows.
const GIVEN_ABROAD: &str = "berechtigt|autorise|autorisee|autorizado|autorizada";
const WORK_ABROAD: &str = "arbeiten|travailler|trabajar";
/// Words of a permit question, and of a promise not to use them or a skill as often.
const STATUS: &str = "citizenship|immigration|itar|export controls";
const NO_STATUS: &str =
    "without regard to|regardless of|discriminate|immigration law|experience with";
/// Being able to work asks for a permit when a country follows.
const ABLE: &str =
    "ability|able|allowed|can|could|free|may|qualified|restricted|restrictions|unable";
/// What may stand before [`WORK`].
const TO: &str = "to|for|from|you|i|able|be|live|and|currently|legally|lawfully|accept|begin|start|\
    take|up";
pub(super) const WORK: &str = "work|working|employed|employment|hired";
/// What stands right after [`WORK`], as in "work permit".
const PAPER: &str = "authorization|authorisation|authorized|authorised|eligibility|pass|permit|permits|rights|visa|visas";
const REGIONS: &str = "eu|european union|eea|europe|country";
/// After the name of a country, these say when the work is and not where.
const CLOCK: [&str; 5] = ["time", "timezone", "hours", "business hours", "shift"];
const CARDS: &str = "american express|amex|mastercard|payment|payments|rupay|issuer|issuers";

/// Other names of a country in a question. A bare "us" may be the employer itself.
const OTHER_NAMES: &str =
    "united states of america=US|the us=US|in us=US|u s=US|u s a=US|usa=US|uk=GB|u k=GB|uae=AE";
/// Every name of a country, the longest first, so "South Sudan" is not Sudan.
static NAMES: LazyLock<Vec<(Said, &'static Country)>> = LazyLock::new(|| {
    let others = |country: &'static Country| {
        let named = OTHER_NAMES
            .split('|')
            .filter_map(|pair| pair.split_once('='));
        let own = named.filter(move |(_, code)| *code == country.code);
        let names = own.map(|(name, _)| name).chain([country.name]);
        names.map(move |name| (Said::new(name), country))
    };
    let mut names: Vec<_> = COUNTRIES.iter().flat_map(others).collect();
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.key().len()));
    names
});

/// Longer ways to say a thing, each with words of [`MAY`] and [`NEEDS`]. No form can say `at_home`.
const SAME: &str = "at least 18 years old and=|at least 18 years of age and=|live and work=work|\
    be employed=work|be hired=work|take up employment=work|continue working=work|\
    continue to work=work|working rights=rights|is located=is|is based=is|\
    do you now or will you=will you now or|\
    do you currently need or will you need in the future=will you need in the future|\
    at any time=|obtain or maintain=|in which you are applying=|to which you are applying=|\
    for which you are applying=|where you will be working=|country of=country|\
    location of=country|on a full time basis=full|without restriction=full|\
    without restrictions=full|without company sponsorship=any|without employer sponsorship=any|\
    without visa sponsorship=any|if hired=|can you provide proof of your=do you have the|\
    are you able to provide proof of your=do you have the|to sponsor you for=sponsorship for|\
    in your current location=at_home|in your country of residence=at_home";
/// Every word of a question that asks if the candidate may work in a country. 1 more word, such as
/// "not" or "if", may turn the answer.
const MAY: &str = "are|do|you|have|hold|the|a|legal|legally|lawfully|currently|valid|authorized|\
    authorised|authorization|authorisation|eligible|eligibility|entitled|permitted|allowed|able|\
    right|rights|full|unrestricted|to|work|for|employment|any|employer|in|this|country|where|which|\
    job|role|position|is|here|at_home";
/// Every word of a question that asks if the candidate needs a visa from the employer.
const NEEDS: &str = "will|would|do|you|now|or|in|the|future|currently|require|need|visa|\
    immigration|employment|work|sponsorship|for|from|by|a|an|employer|status|e|g|h|1b|\
    authorization|authorisation|to|your|right|this|country|where|which|job|role|position|is|here|\
    at_home";

/// Whether 1 of `first` stands before 1 of `last`, with nothing but `between` in the middle.
fn joins(said: &Said, first: &str, between: &str, last: &str) -> bool {
    let words: Vec<&str> = said.each().collect();
    words.iter().enumerate().any(|(at, word)| {
        let mut rest = words[at + 1..].iter();
        let next = rest.find(|word| is_in(last, word) || !is_in(between, word));
        is_in(first, word) && next.is_some_and(|word| is_in(last, word))
    })
}

/// A text as words, where "US" in capitals is the country and "us" is the employer.
fn said(text: &str) -> Said {
    if !text.contains(char::is_lowercase) {
        return Said::new(text);
    }
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.map(|word| if word == "US" { "United States" } else { word });
    Said::new(&words.collect::<Vec<_>>().join(" "))
}

/// The countries that a text names, and the text without them.
fn split(said: &Said) -> (Vec<&'static Country>, Said) {
    let mut found: Vec<&'static Country> = Vec::new();
    let mut rest = said.clone();
    for (name, country) in NAMES.iter() {
        if rest.has(name.key()) {
            let is_clock = |word| rest.has(&format!("{} {word}", name.key()));
            if !CLOCK.into_iter().any(is_clock) && !found.iter().any(|one| one.code == country.code)
            {
                found.push(country);
            }
            rest = rest.saying(name, "");
        }
    }
    (found, rest)
}

/// The countries that a text names, with the name of the employer `company` left out.
pub(super) fn countries_in(text: &str, company: &str) -> Vec<&'static Country> {
    split(&said(text).saying(&said(company), "")).0
}

/// Whether a text is about the right to work, and not a skill or the `company` that shares its words.
pub(super) fn is_permit(text: &str, company: &str) -> bool {
    let own = Said::new(company);
    let is_own =
        |word: &&str| word.starts_with(char::is_uppercase) && own.has(Said::new(word).key());
    let words = text.split(|c: char| !c.is_alphanumeric());
    let unnamed: Vec<&str> = words.filter(|word| !is_own(word)).collect();
    let unnamed = Said::new(&unnamed.join(" "));
    let said = said(text);
    let names_place = || said.has_one(REGIONS) || !countries_in(text, company).is_empty();
    said.has_one(PERMIT)
        || said.has("sponsorship") && !said.has_one(DEALS)
        || joins(&said, GIVEN, TO, WORK)
        || joins(&said, WORK, "", PAPER)
        || said.has_one(GIVEN_ABROAD) && said.has_one(WORK_ABROAD)
        || unnamed.has_one("visa|visas") && !said.has_one(CARDS)
        || unnamed.has_one("citizen|citizens") && !said.has("senior citizens")
        || said.has_one(STATUS) && !said.has_one(NO_STATUS)
        || said.has_one("sponsor|sponsored")
            && said.has_one("need|require|sponsor you|to work|visa")
        || joins(&said, ABLE, TO, WORK) && names_place()
}

/// A question about the right to work whose every word the app knows.
pub(super) struct Permit {
    pub country: &'static Country,
    /// It names the country itself.
    pub is_named: bool,
    /// It asks if they need a visa from the employer, and not if they may work there.
    asks_need: bool,
    /// It asks of the future too, or if they may work for any employer.
    is_wide: bool,
}

impl Permit {
    /// Reads a question, or gives `None` when the app does not know each of its words or its country.
    /// Georgia is a state too, unless the `job` is in the country.
    pub fn read(
        text: &str,
        company: &str,
        job: Option<&'static Country>,
        home: Option<&'static Country>,
    ) -> Option<Self> {
        let (whole, employer) = (said(text), said(company));
        let is_country = split(&employer).1.key().is_empty();
        if is_country && whole.has(employer.key()) {
            return None;
        }
        let (named, rest) = split(&whole.saying(&employer, ""));
        let same = SAME.split('|').filter_map(|pair| pair.split_once('='));
        let plain = same.fold(rest, |said, (long, short)| {
            said.saying(&Said::new(long), short)
        });
        let at_home = plain.has("at_home");
        let country = match named[..] {
            [] if at_home => home?,
            [] => job?,
            [Country { code: "GE", .. }] if job.is_none_or(|job| job.code != "GE") => return None,
            [country] if !at_home => country,
            _ => return None,
        };
        if plain.each().filter(|word| *word == "you").count() != 1 || plain.has("your country") {
            return None;
        }
        let may = "are you|do you have|do you currently have|do you hold|do you currently hold";
        let asks_may = plain.has_one(may) && plain.holds_only(MAY);
        let is_need = plain.has("sponsorship") && plain.has_one("require|need");
        let asks_need = is_need && plain.holds_only(NEEDS);
        let wide = if asks_need {
            "future"
        } else {
            "any|full|unrestricted"
        };
        (asks_may || asks_need).then_some(Self {
            country,
            is_named: !named.is_empty(),
            asks_need,
            is_wide: plain.has_one(wide),
        })
    }

    /// The yes or no of a candidate with this right, or `None` when the right does not settle it.
    pub fn answer(&self, right: RightToWork) -> Option<bool> {
        match right {
            RightToWork::Unrestricted => Some(!self.asks_need),
            RightToWork::SponsorshipLater => (self.is_wide == self.asks_need).then_some(true),
            RightToWork::SponsorshipNow => Some(self.asks_need),
        }
    }
}
