//! Reading a question whole: the heading, the label, the help text and the options. The app answers
//! for the candidate only when it knows every word of all 4 in a harmless sense. 1 word that
//! `words.txt` does not hold costs a question to the candidate, and never a lie.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::applicant::RightToWork;
use crate::apply::form::{Control, Field, Offer};
use crate::apply::words::{Level, Said};
use crate::countries::{COUNTRIES, Country};
use crate::places::Located;

use super::ASKS_YES;
use super::resume::{has_word, is_past_work};

#[cfg(test)]
mod reader_test;

/// 1 class of words on each line. `same` and `say` lines give the plain words for longer phrases, and
/// a `say` line counts in a question about the right to work alone.
const WORDS: &str = include_str!("words.txt");
/// Words that say who a person is, or what they may do, in 1 of their senses.
const OF_RIGHTS: [&str; 3] = ["legal", "two", "people"];
/// Those words, and the words of 2 more facts that only the candidate states: pay and crime.
const LOADED: [&str; 5] = ["legal", "two", "people", "money", "crime"];
/// What stands for the name of a country in a text, and for the town and the state of the job.
pub(super) const COUNTRY: &str = "atcountry";
pub(super) const TOWN: &str = "atcity";
/// Every number written in digits.
pub(super) const NUMBERS: &str = "numbers";
/// Other names of a country. A bare "us" may be the employer itself.
const OTHER_NAMES: &str =
    "united states of america=US|the us=US|u s=US|u s a=US|usa=US|uk=GB|u k=GB|uae=AE";
/// After the name of a country, these say when the work is and not where.
const CLOCK: [&str; 6] = ["time", "timezone", "hours", "shift", "shifts", "timings"];
/// What a law or an office gives, and what it is for.
const GIVEN: [&str; 12] = [
    "authorized",
    "authorised",
    "authorization",
    "authorisation",
    "eligible",
    "eligibility",
    "entitled",
    "permitted",
    "allowed",
    "right",
    "rights",
    "legally",
];
const TO_WORK: [&str; 8] = [
    "to work",
    "for work",
    "for employment",
    "work authorization",
    "work authorisation",
    "work eligibility",
    "work rights",
    "employment authorization",
];
/// The currencies that a form may write as "$".
pub(super) const DOLLARS: [&str; 7] = ["USD", "AUD", "CAD", "NZD", "SGD", "HKD", "TWD"];
/// The labels that ask for a country and nothing else.
const LAND: [&str; 3] = ["country", "country territory", "country region"];
const OWN_COMPANY: &str = "this company";
/// Words that end the full name of an employer.
pub(super) const FIRMS: [&str; 8] = [
    "inc",
    "llc",
    "ltd",
    "limited",
    "pvt",
    "private",
    "gmbh",
    "corporation",
];
/// The app reads no more of a field than this, as `form.js` cuts it.
const MOST_AROUND: usize = 4_000;

type Phrases = Vec<(Said, &'static str)>;

static CLASSES: LazyLock<HashMap<&str, HashSet<&str>>> = LazyLock::new(|| {
    let mut classes: HashMap<&str, HashSet<&str>> = HashMap::new();
    for (class, words) in WORDS.lines().filter_map(|line| line.split_once('|')) {
        classes.entry(class).or_default().extend(words.split(' '));
    }
    classes
});
static SAME: LazyLock<Phrases> = LazyLock::new(|| phrases("same|"));
static SAY: LazyLock<Phrases> = LazyLock::new(|| phrases("say|"));
/// Every name of a country, the longest first, so "South Sudan" is not Sudan.
static LANDS: LazyLock<Vec<(Said, &'static Country)>> = LazyLock::new(|| {
    let others = OTHER_NAMES.split('|').filter_map(|pair| {
        let (name, code) = pair.split_once('=')?;
        let country = COUNTRIES.iter().find(|country| country.code == code)?;
        Some((Said::new(name), country))
    });
    let own = COUNTRIES.iter().map(|one| (Said::new(one.name), one));
    let mut lands: Vec<_> = own.chain(others).collect();
    lands.sort_by_key(|(name, _)| std::cmp::Reverse(name.key().len()));
    lands
});

fn phrases(kind: &str) -> Phrases {
    let lines = WORDS.lines().filter_map(|line| line.strip_prefix(kind));
    let mut phrases: Phrases = lines
        .filter_map(|line| line.split_once('='))
        .flat_map(|(short, long)| long.split('|').map(move |long| (Said::new(long), short)))
        .collect();
    phrases.sort_by_key(|(long, _)| std::cmp::Reverse(long.count()));
    phrases
}

/// A text with each longer phrase of `phrases` said in its shorter way.
fn shorter(said: &Said, phrases: &Phrases) -> Said {
    let said = said.clone();
    let shorten = |said: Said, (long, short): &(Said, &str)| said.saying(long, short);
    phrases.iter().fold(said, shorten)
}

pub(super) fn is_in(classes: &[&str], word: &str) -> bool {
    classes.iter().any(|class| match CLASSES.get(class) {
        Some(words) => words.contains(word),
        None => *class == word || *class == NUMBERS && word.chars().all(|c| c.is_ascii_digit()),
    })
}

pub(super) fn is_loaded(word: &str) -> bool {
    is_in(&LOADED, word)
}

/// Whether each number of a text counts time, a share or things, as in "5 days" and "50%". "500 per day"
/// is a price.
fn counts_no_money(said: &Said) -> bool {
    let words: Vec<&str> = said.each().collect();
    let is_number = |word: &str| is_in(&[NUMBERS], word);
    let is_unit = |(at, number): (usize, &&str)| {
        let mut after = words[at..].iter();
        let next = after.find(|word| !is_number(word) && !["to", "or"].contains(word));
        next.is_some_and(|next| {
            is_in(&["unit"], next) || number.len() < 3 && is_in(&["unit"], &format!("{next}s"))
        })
    };
    let mut numbers = words.iter().enumerate().filter(|(_, word)| is_number(word));
    numbers.all(is_unit)
}

/// Proof that the app knows every word of a question. Only [`Question`] makes one.
#[derive(Clone, Copy)]
pub(super) struct Read(());

/// A question that asks for the right to work in 1 country, and nothing else.
pub(super) struct Permit {
    /// The country that it names itself.
    pub named: Option<&'static Country>,
    /// It asks if the candidate needs a visa from the employer, and not if they may work there.
    asks_need: bool,
    /// It asks of the future too, or if they may work for any employer.
    is_wide: bool,
}

impl Permit {
    /// What it asks, whatever words the form uses.
    pub fn key(&self) -> &'static str {
        match (self.asks_need, self.is_wide) {
            (true, true) => "needs sponsorship now or later",
            (true, false) => "needs sponsorship",
            (false, true) => "may work for any employer",
            (false, false) => "may work",
        }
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

/// The names that a form says in the place of "this company" and "this role".
pub(super) struct Names<'a> {
    pub company: &'a str,
    pub title: &'a str,
    pub place: Option<&'a Located>,
}

impl Names<'_> {
    /// A text in the plain words of `words.txt`, and the countries it names.
    pub fn read(&self, text: &str) -> (Said, Vec<&'static Country>) {
        let mut said = plainly(text);
        let company = plainly(self.company);
        let short = company.each().take_while(|word| !FIRMS.contains(word));
        let short = Said::new(&short.collect::<Vec<_>>().join(" "));
        let towns = self.place.into_iter();
        let towns = towns.flat_map(|place| place.city.iter().chain(&place.region));
        let names = [(company, OWN_COMPANY), (short, OWN_COMPANY)].into_iter();
        let names = names.chain([(plainly(self.title), "this role")]);
        for (name, plain) in names.chain(towns.map(|town| (plainly(town), TOWN))) {
            let is_country = LANDS.iter().any(|(land, _)| *land == name);
            if !is_country && name.each().any(|word| !is_loaded(word)) {
                said = said.saying(&name, plain);
            }
        }
        said = shorter(&said, &SAME);
        let mut lands: Vec<&'static Country> = Vec::new();
        for (name, land) in LANDS.iter() {
            if !said.has(name.key()) {
                continue;
            }
            for hours in CLOCK {
                said = said.saying(&Said::new(&format!("{} {hours}", name.key())), hours);
            }
            if said.has(name.key()) {
                lands.push(land);
                said = said.saying(name, COUNTRY);
            }
        }
        (said, lands)
    }

    /// Whether a heading says nothing about the question under it: it names only the job, the employer, the
    /// place of the job or the page, or it is a part of the question. Over a bare "Country" it may also be a
    /// question about past work, because that one ends before the address starts.
    fn is_bare(&self, heading: &str, asked: &str) -> bool {
        let (label, own) = (
            plainly(asked),
            plainly(&[self.title, self.company].join(" ")),
        );
        let words = heading.split_whitespace();
        let words = words.filter(|word| !word.eq_ignore_ascii_case("(required)"));
        let heading = words.collect::<Vec<_>>().join(" ");
        let (said, lands) = self.read(&heading);
        let is_known = |word: &str| {
            let classes = ["glue", "page", "role", COUNTRY, TOWN, NUMBERS];
            is_in(&classes, word) || own.has(word) || label.has(word)
        };
        let is_home = |land: &&Country| {
            let home = self.place.map(|place| place.country.code);
            home == Some(land.code)
        };
        let is_plain = said.each().all(|word| is_known(word) && !is_loaded(word));
        label.has(plainly(&heading).key())
            || is_plain && lands.iter().all(is_home)
            || label.is_any(&LAND) && lands.is_empty() && is_past_work(&heading, &said, &own)
    }
}

/// A text as words, where "US" in capitals is the country and "us" is the employer.
fn plainly(text: &str) -> Said {
    let is_shouted = !text.contains(char::is_lowercase);
    let signs = [
        ('%', " percent "),
        ('$', " dollars "),
        ('\u{20ac}', " eur "),
        ('\u{a3}', " gbp "),
        ('\u{20b9}', " inr "),
    ];
    let text = signs.iter().fold(text.to_owned(), |text, (sign, code)| {
        text.replace(*sign, code)
    });
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.map(|word| match word {
        "US" if !is_shouted => "United States",
        word => word,
    });
    Said::new(&words.collect::<Vec<_>>().join(" "))
}

/// The words of a question: its label, the group of a part of a date, or all that stands around it.
pub(super) fn asked(field: &Field) -> &str {
    let is_part = Said::new(&field.label).is_any(&["month", "day", "year"]);
    match field.label.trim().is_empty() {
        true => &field.about,
        false if is_part && !field.within.is_empty() => &field.within,
        false => &field.label,
    }
}

/// The words around a field that neither its headings, its label nor its options say.
fn help(field: &Field, options: &[String]) -> String {
    let error = field.error.iter().map(|error| &*error.words);
    let long = options.iter().map(String::as_str);
    let long = long.filter(|option| option.len() > 3);
    let joined = options.concat();
    let headings = [&field.section, &field.within].map(|text| text.trim());
    let known = [asked(field), &field.label, &field.format, &joined];
    let known = known.into_iter().chain(headings);
    let known = known
        .chain(field.value.split('\n'))
        .chain(error)
        .chain(long);
    let known = known.filter(|text| !text.is_empty());
    let about = known.fold(field.about.clone(), |about, text| about.replace(text, " "));
    let is_mark = |word: &str| {
        let is_option = options.iter().any(|option| option == word);
        is_option || Said::new(word).is_any(&["required", "optional"])
    };
    let words = about.split_whitespace().filter(|word| !is_mark(word));
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a label asks why or how, or for a story, because "What do you make?" asks for a fact.
fn is_story(label: &Said) -> bool {
    let asks = [
        "how do",
        "how did",
        "how have",
        "how would",
        "when have",
        "what have",
        "want to join",
    ];
    label.has_any(&asks) || label.each().any(|word| is_in(&["frame"], word))
}

/// Whether a field takes a fact of the candidate, and not a text that a model writes. "Do you have
/// experience with Kafka?" takes a yes, and "What is your experience with Kafka?" takes a text.
pub(in crate::apply) fn is_fact(field: &Field, options: &[String]) -> bool {
    let label = Said::new(&field.label);
    let is_count = label.has_any(&["how many", "how long", "number", "years", "id"]);
    let mut words = label.each();
    let is_story = match words.next().is_some_and(|word| ASKS_YES.contains(&word)) {
        true => is_story(&label.saying(&Said::new("experience"), "")),
        false => is_story(&label),
    };
    match field.control {
        Control::LongText | Control::File => false,
        Control::Text => !options.is_empty() || label.count() <= 4 || is_count || !is_story,
        _ => true,
    }
}

/// Whether a label asks for 1 skill, such as "How many years of experience do you have with Postman?".
/// The app knows each word before the skill. The skill may be any word, but no word of the law, no
/// country and no second question.
fn names_skill(label: &Said) -> bool {
    let known = [
        "do you have",
        "have you",
        "you have",
        "this role",
        OWN_COMPANY,
    ];
    let label = label.saying(&Said::new("worked with"), "experience with");
    let label = known
        .iter()
        .fold(label, |said, known| said.saying(&Said::new(known), ""));
    let mut words = label.each();
    let is_skill = |word: &&str| is_in(&["skill"], word);
    let is_known =
        |word: &str| is_in(&["glue", "work", "role", NUMBERS], word) || Level::of(word).is_some();
    let mut before = words.by_ref().take_while(|word| !is_skill(word));
    let is_asked = before.all(is_known);
    let is_other = |word: &str| is_loaded(word) || word == COUNTRY || is_in(&["clause"], word);
    is_asked
        && label.each().any(|word| is_skill(&word))
        && !words.any(is_other)
        && !label.has("degree of")
}

/// 1 field with all that a form says around it.
pub(super) struct Question<'a> {
    pub field: &'a Field,
    pub options: &'a [String],
    pub label: Said,
    around: Said,
    /// The heading and the help text, as far as they say more than a page says of itself.
    heading: String,
    help: String,
    choices: Said,
    /// The countries that the label, the heading and the help text name.
    pub lands: Vec<&'static Country>,
    is_cut: bool,
}

impl<'a> Question<'a> {
    pub fn new(field: &'a Field, offer: &'a Offer, names: &Names) -> Self {
        let options = &offer.options[..];
        let within = match asked(field) == field.within {
            true => "",
            false => &field.within,
        };
        let help = help(field, options);
        let is_bare = |heading: &&str| names.is_bare(heading, asked(field));
        let headings = [&*field.section, within].into_iter();
        let (bare, headings): (Vec<&str>, Vec<&str>) = headings.partition(is_bare);
        let around = [&headings[..], &[&*help]].concat().join(" \n ");
        let turning = |texts: &[&str]| {
            let says_more = |text: &&&str| {
                let said = names.read(text).0;
                !said.each().all(|word| is_in(&["glue", "page"], word))
            };
            let texts: Vec<&str> = texts.iter().filter(says_more).copied().collect();
            texts.join(" ").trim().to_owned()
        };
        let (label, mut lands) = names.read(asked(field));
        let (around, more) = names.read(&around);
        lands.extend(more);
        lands.extend(names.read(&bare.join(" \n ")).1);
        lands.sort_by_key(|land| land.code);
        lands.dedup_by_key(|land| land.code);
        Self {
            choices: names.read(&options.join(" \n ")).0,
            heading: turning(&headings),
            help: turning(&[&*help]),
            is_cut: field.about.len() >= MOST_AROUND,
            field,
            options,
            label,
            around,
            lands,
        }
    }

    /// The proof that every word of the question is in 1 of these `classes`.
    pub fn read(&self, classes: &[&str]) -> Option<Read> {
        self.read_with(classes, &Said::new(""))
    }

    /// The same for a label and options that also hold the words of `names`.
    pub fn read_with(&self, classes: &[&str], names: &Said) -> Option<Read> {
        let label = [&["glue"], classes].concat();
        let choices = [&["glue", "choice", "amount", NUMBERS], classes].concat();
        let is_wish = classes.contains(&"will") || classes.contains(&"able");
        let parts = [&self.label, &self.around, &self.choices];
        let is_read = (!is_wish || parts.into_iter().all(counts_no_money))
            && self
                .label
                .each()
                .all(|word| is_in(&label, word) || names.has(word))
            && self
                .choices
                .each()
                .all(|word| is_in(&choices, word) || names.has(word));
        is_read.then(|| self.read_around(classes))?
    }

    /// The same for a rule that knows the label word for word, and chooses 1 option by its name.
    pub fn read_around(&self, classes: &[&str]) -> Option<Read> {
        let around = [&["glue", "heading", NUMBERS], classes].concat();
        let is_read = !self.is_cut
            && !Said::new(&self.field.format).each().any(is_loaded)
            && self.around.each().all(|word| is_in(&around, word));
        is_read.then_some(Read(()))
    }

    /// The right to work that the question asks for. Its options say yes or no, and nothing more than
    /// the question does.
    pub fn permit(&self) -> Option<Permit> {
        let said = shorter(&self.label, &SAY);
        let is_one = said.each().filter(|word| *word == "you").count() == 1;
        let asks = said.has_any(&["are you", "do you have", "do you hold"]);
        let is_given = said.has_any(&GIVEN) || said.has("able") && said.has(COUNTRY);
        let asks_may = asks && is_given && said.has_any(&TO_WORK);
        let asks_need = said.has("sponsorship") && said.has_any(&["require", "need"]);
        let class = if asks_need { "needs" } else { "may" };
        let named = match self.lands[..] {
            [] => None,
            [country] => Some(country),
            _ => return None,
        };
        let is_said = |word: &str| self.label.has(word) || is_in(&["glue", "choice"], word);
        let is_yes = |option: &&String| Said::new(option).each().next() == Some("yes");
        let is_read = (asks_may || asks_need)
            && is_one
            && !self.is_cut
            && !said.has("your country")
            && said.each().all(|word| is_in(&[class], word))
            && self
                .around
                .each()
                .all(|word| is_in(&["glue", "heading", "right"], word))
            && self.choices.each().all(is_said)
            && self.options.iter().filter(is_yes).count() < 2;
        let is_home = self
            .label
            .has_any(&["your current location", "your country of residence"]);
        let is_read = is_read && (named.is_none() || !is_home);
        let wide: &[&str] = match asks_need {
            true => &["future"],
            false => &["any", "full", "unrestricted"],
        };
        is_read.then(|| Permit {
            named,
            asks_need,
            is_wide: said.has_any(wide),
        })
    }

    /// The yes or no of the candidate's reply to a question for the right to work, when the reply says
    /// nothing more than the question does. "Yes, but only until 2027" is no yes.
    pub fn right_said(&self, reply: &str, names: &Names) -> Option<bool> {
        let class = if self.permit()?.asks_need {
            "needs"
        } else {
            "may"
        };
        let (reply, lands) = names.read(reply);
        let mut words = reply.each();
        let is_yes = match words.next()? {
            "yes" => true,
            "no" => false,
            _ => return None,
        };
        let is_said = |word: &str| self.label.has(word) || is_in(&["glue", class], word);
        let is_not = |word: &str| !is_yes && ["not", "don", "t"].contains(&word);
        let is_here = |land: &&Country| self.lands.iter().any(|own| own.code == land.code);
        let says_no_more = words.all(|word| is_said(word) || is_not(word));
        (says_no_more && lands.iter().all(is_here)).then_some(is_yes)
    }

    /// Whether the label says what the candidate is, was or has, and not only what they agree to.
    pub fn says_of_self(&self) -> bool {
        self.label.each().any(|word| is_in(&["self"], word))
    }

    /// What a reply is kept under, and what the candidate reads. Both hold all that the form says of the
    /// question, and the first one the kind of answer too, so a reply never fills another question.
    pub fn wording(&self) -> (String, String) {
        let label = asked(self.field).trim().to_owned();
        let is_yes_no = |option: &String| Said::new(option).is_any(&["yes", "no"]);
        let permit = self.permit();
        let kind = match self.field.control {
            Control::Checkbox => "tick".to_owned(),
            Control::Text | Control::LongText => "text".to_owned(),
            _ if self.options.is_empty() && permit.is_none() => "list".to_owned(),
            _ if permit.is_some() || self.options.iter().all(is_yes_no) => "yes or no".to_owned(),
            _ => self.options.join(" or "),
        };
        if let Some(permit) = permit {
            return (format!("{} | {kind}", permit.key()), label);
        }
        let turns = [&label, &self.heading, &self.help, &kind].into_iter();
        let turns = turns.filter(|text| !text.is_empty());
        let turns: Vec<String> = turns.map(|text| Said::new(text).key().to_owned()).collect();
        let heading = match self.heading.is_empty() {
            true => String::new(),
            false => format!("{}: ", self.heading),
        };
        let label = format!("{heading}{label} {}", self.help)
            .trim_end()
            .to_owned();
        (turns.join(" | "), label)
    }

    /// Whether pay in `currency` may answer the question: the form names no other one, and either it names
    /// this one or the job is in a country that pays in it. "$" is the dollar of that country.
    pub fn pays_in(&self, currency: &str, job: Option<&Country>) -> bool {
        let format = plainly(&self.field.format);
        let is_dollar = DOLLARS.contains(&currency);
        let codes = COUNTRIES.iter().map(|country| country.currency);
        let mut others = codes.filter(|code| *code != currency);
        let names_other = others.any(|other| format.has(&other.to_lowercase()))
            || !is_dollar && format.has("dollars");
        let parts = [&self.label, &self.around, &self.choices, &format];
        let code = currency.to_lowercase();
        let is_named = parts.into_iter().any(|said| said.has(&code));
        !names_other && (is_named || job.is_some_and(|job| job.currency == currency))
    }

    /// Whether the question may ask for a legal fact, as far as the app can tell.
    pub fn is_legal(&self) -> bool {
        let is_right = |word: &str| is_in(&OF_RIGHTS, word) || word == COUNTRY;
        let is_loaded = |said: &Said| said.each().any(is_right);
        let parts = [&self.label, &self.around, &self.choices];
        parts.into_iter().any(is_loaded)
    }

    /// Whether a model may answer: the question is about the candidate's work, and it holds no word
    /// that may ask for a legal fact, for pay or for a crime. A free text asks for a story.
    /// `resume` is every word of the resume.
    pub fn is_about_work(&self, resume: &Said) -> bool {
        let field = self.field;
        let is_free = !is_fact(field, self.options);
        let (topic, plain) = match is_free {
            true => (
                "topic",
                &["glue", "work", "essay", "topic", "will", NUMBERS][..],
            ),
            false => ("trigger", &["glue", "work", NUMBERS][..]),
        };
        let is_plain = |word: &str| {
            let is_own = has_word(resume, word) && !is_loaded(word);
            is_in(plain, word) || Level::of(word).is_some() || is_own
        };
        let is_topic = |word: &str| is_in(&[topic], word) || Level::of(word).is_some();
        let is_story = is_story(&self.label) && counts_no_money(&self.label);
        let format = Said::new(&field.format);
        let is_harmless = |word: &str| !is_loaded(word) && word != COUNTRY;
        let names_schools = self
            .label
            .has_any(&["school", "university", "college", "institution"]);
        let is_read = self.label.each().any(is_topic) && self.label.each().all(is_plain);
        !self.is_cut
            && (!is_free || is_story)
            && (is_read || !is_free && names_skill(&self.label))
            && self
                .around
                .each()
                .all(|word| is_plain(word) || is_in(&["heading"], word))
            && format.each().all(is_harmless)
            && (names_schools || self.choices.each().all(is_harmless))
    }
}
