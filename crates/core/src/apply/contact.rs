//! The name, the phone, the email and the address of a person: which one a field asks for, whose it is by
//! the order of the form, and whether a text holds the candidate's own (R11.4 in
//! `coding-agent/specs/11-applier.md`).

use std::collections::HashMap;

use super::form::{Control, Field, FieldKey};
use super::rules::{
    COUNTRY, FIRST_NAME, FULL_NAME, LAST_NAME, PHONE, Part, REGION, asks_city, numbers_a_job,
    question_of, words_asked,
};
use super::words::Said;

const DIGITS_THAT_TELL_A_PHONE: usize = 7;
const EMAIL: [&str; 4] = [
    "email",
    "e mail",
    "correo electronico",
    "messagerie electronique",
];
pub(super) const NOT_OF_A_SCHOOL: &str = "non school edu";
const POSTAL_CODE: [&str; 5] = ["postal", "zip", "postcode", "pin code", "pincode"];
const CITY: [&str; 2] = ["city", "town"];
const STATE: [&str; 2] = ["state", "province"];
const STREET: [&str; 7] = [
    "address",
    "street",
    "street address",
    "address line 1",
    "home address",
    "mailing address",
    "current address",
];
const OF_AN_ADDRESS: [&str; 18] = [
    "address",
    "apartment",
    "box",
    "city",
    "code",
    "contact",
    "country",
    "number",
    "pin",
    "pincode",
    "po",
    "postal",
    "postcode",
    "province",
    "state",
    "street",
    "town",
    "zip",
];
const AROUND: [&str; 40] = [
    "a",
    "an",
    "and",
    "applicable",
    "best",
    "com",
    "confirm",
    "current",
    "enter",
    "example",
    "full",
    "gmail",
    "home",
    "if",
    "include",
    "including",
    "is",
    "list",
    "mailing",
    "main",
    "my",
    "of",
    "or",
    "permanent",
    "personal",
    "physical",
    "please",
    "present",
    "primary",
    "provide",
    "question",
    "required",
    "residence",
    "residency",
    "residential",
    "the",
    "this",
    "valid",
    "what",
    "your",
];
const NAMES_THE_CANDIDATE: [&str; 37] = [
    "a",
    "about",
    "address",
    "and",
    "applicant",
    "basic",
    "basics",
    "candidate",
    "cell",
    "city",
    "code",
    "contact",
    "country",
    "current",
    "data",
    "details",
    "email",
    "home",
    "info",
    "information",
    "mailing",
    "me",
    "mobile",
    "my",
    "number",
    "of",
    "permanent",
    "personal",
    "phone",
    "postal",
    "present",
    "profile",
    "residence",
    "state",
    "street",
    "you",
    "your",
];
/// More words of the headings that live forms put over questions to the candidate. None of them can mean a person,
/// but a "contact" beside one of them can.
const OVER_THE_CANDIDATE: &str = "\
    academic accommodations add adverse agreements annual application apply at authorisation \
    authorization autofill availability available background college compensation completed \
    completion contract cover ctc custom cv date degree demographic department descriptions \
    desired did disability do document education eligibility employment equal expectations \
    expected experience for form former from full general graduation have hear high history \
    how identification if interest is job know languages last legal letter links location \
    most name not notice openings opportunity optional or past period position positions \
    preliminary previous prior privacy professional qualifications question questionnaire \
    questions recent recruitment required requirement requirements resume right role s salary \
    school screening self skills social source specific sponsorship standard start status \
    subject submit summary survey this to training treatment u university upload us veteran \
    visa voluntary will work year";
const NAMES_THE_FORM_OR_THE_LAW: [&str; 7] = [
    "application",
    "apply",
    "authorization",
    "authorisation",
    "eligibility",
    "equal employment",
    "equal opportunity",
];
const AROUND_THE_FORM_OR_THE_LAW: [&str; 21] = [
    "application",
    "apply",
    "authorization",
    "authorisation",
    "below",
    "eligibility",
    "employment",
    "equal",
    "for",
    "form",
    "job",
    "online",
    "opportunity",
    "position",
    "s",
    "submit",
    "the",
    "this",
    "to",
    "u",
    "us",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Contact {
    FullName,
    FirstName,
    LastName,
    Email,
    Phone,
    Street,
    WholeAddress,
    PostalCode,
    CityAndPostalCode,
    City,
    Region,
    Country,
}

impl Contact {
    pub fn of(question: &Said) -> Option<Self> {
        let bare = question.without(&AROUND);
        let asks = |names: &[&str]| bare.asks_for(names);
        let of_no_school = bare.saying(&Said::new(NOT_OF_A_SCHOOL), "");
        match () {
            () if question.is_any(&FULL_NAME) => Some(Self::FullName),
            () if question.is_any(&FIRST_NAME) => Some(Self::FirstName),
            () if question.is_any(&LAST_NAME) => Some(Self::LastName),
            () if of_no_school.asks_for(&EMAIL) => Some(Self::Email),
            () if asks(&PHONE) => Some(Self::Phone),
            () if asks(&POSTAL_CODE) => Some(Self::PostalCode),
            () if question.is_any(&COUNTRY) => Some(Self::Country),
            () if question.is_any(&REGION) => Some(Self::Region),
            () if asks_city(question) => Some(Self::City),
            () if question.is_any(&STREET) => Some(Self::Street),
            () if bare.is_only(&OF_AN_ADDRESS) => Self::of_an_address(&bare),
            () => None,
        }
    }

    fn of_an_address(bare: &Said) -> Option<Self> {
        let parts = [&CITY[..], &STATE, &POSTAL_CODE];
        let parts = parts.iter().filter(|part| bare.has_any(part)).count();
        match (bare.has("street"), bare.has("address"), parts) {
            (true, _, 0) => Some(Self::Street),
            (true, _, _) | (_, true, 0 | 2..) => Some(Self::WholeAddress),
            (_, false, 2..) if bare.has_any(&POSTAL_CODE) => Some(Self::CityAndPostalCode),
            _ => None,
        }
    }

    /// The contact that a field for text asks for. One in a job or a degree of the resume, and a name that signs
    /// the form, is none.
    pub fn asked_by(key: &FieldKey, field: &Field) -> Option<Self> {
        let is_text = matches!(field.control, Control::Text | Control::LongText);
        let takes_no_words = matches!(
            field.control,
            Control::Checkbox
                | Control::Checkboxes
                | Control::Radio
                | Control::Buttons
                | Control::File
        );
        let question = question_of(key);
        let is_list_of_codes = !is_text && question.has("code") && question.has_any(&PHONE);
        let is_no_contact = Part::of(key).is_some() || is_signed_with_a_name(key, field);
        if takes_no_words || is_list_of_codes || is_no_contact {
            return None;
        }
        Some(match Self::of(&question)? {
            Self::WholeAddress => Self::Street,
            Self::CityAndPostalCode => Self::PostalCode,
            asked => asked,
        })
    }

    fn is_name(self) -> bool {
        matches!(self, Self::FullName | Self::FirstName | Self::LastName)
    }

    fn reaches_a_person(self) -> bool {
        matches!(self, Self::Email | Self::Phone)
    }

    /// Whether one of `asked` asks for this contact too. A full name holds a first and a last name.
    fn is_among(self, asked: &[Self]) -> bool {
        let are_names = |one: Self| self.is_name() && one.is_name();
        let is_whole = |one: Self| self == Self::FullName || one == Self::FullName;
        let mut asked = asked.iter().copied();
        asked.any(|one| one == self || are_names(one) && is_whole(one))
    }
}

/// The headings over a field that may name somebody else than the candidate. One that surely does not is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Heading {
    pub section: String,
    pub within: String,
}

impl Heading {
    fn over(key: &FieldKey, field: &Field) -> Self {
        let asked = words_asked(key, field);
        let unsure = |heading: &String| {
            let said = Said::new(heading);
            let is_over_the_candidate = |word: &str| {
                let mut known = OVER_THE_CANDIDATE.split(' ').chain(NAMES_THE_CANDIDATE);
                word != "contact" && known.any(|known| known == word)
            };
            let is_sure = said == asked
                || numbers_a_job(heading)
                || said.is_only(&NAMES_THE_CANDIDATE)
                || said.each().all(is_over_the_candidate);
            if is_sure {
                String::new()
            } else {
                heading.clone()
            }
        };
        Self {
            section: unsure(&key.section),
            within: unsure(&key.within),
        }
    }

    fn is_sure(&self) -> bool {
        *self == Self::default()
    }
}

/// Whether the candidate's own facts answer nothing in a field. They do not under a heading that may name
/// somebody else, until a model has read it.
pub(super) fn is_of_another(key: &FieldKey, field: &Field) -> bool {
    let is_of_another = field.is_of_another;
    is_of_another.unwrap_or_else(|| !Heading::over(key, field).is_sure())
}

/// Marks whom each field asks for, and gives the headings that `named` does not hold, for a model to read. A
/// contact is the candidate's own in the first group of the form, under a heading that names nobody else, and
/// where the label says "your". It is not where the form asked for the same one before, and the first group is
/// not where another group asks for it too.
pub(super) fn mark_whose(
    mut page: Vec<(&FieldKey, &mut Field)>,
    asked_on_earlier_pages: &[Contact],
    named: &HashMap<Heading, bool>,
) -> Vec<Heading> {
    let contacts = page.iter();
    let contacts = contacts.filter_map(|(key, field)| Some((Contact::asked_by(key, field)?, *key)));
    let contacts: Vec<(Contact, &FieldKey)> = contacts.collect();
    let first = contacts.first().map(|(_, key)| *key);
    let sure = first.filter(|first| {
        let here = contacts
            .iter()
            .filter(|(_, key)| are_in_1_group(key, first));
        let here: Vec<Contact> = here.map(|(asked, _)| *asked).collect();
        let is_asked_again = contacts.iter().any(|(asked, key)| {
            !are_in_1_group(key, first) && !says_your(key) && asked.is_among(&here)
        });
        asked_on_earlier_pages.is_empty() && !is_asked_again
    });
    let mut asked_before = asked_on_earlier_pages.to_vec();
    let mut own: Vec<&FieldKey> = Vec::new();
    for (asked, key) in &contacts {
        let is_sure = sure.is_some_and(|sure| are_in_1_group(sure, key));
        let is_known = is_sure || names_the_candidate(key);
        if says_your(key) || is_known && !asked.is_among(&asked_before) {
            asked_before.push(*asked);
            own.push(key);
        }
    }
    let of_a_second = of_a_second_person(&contacts, &own);
    let after_the_candidate = of_a_person_after_the_candidate(&contacts, &own);
    let mut unread: Vec<Heading> = Vec::new();
    for (key, field) in &mut page {
        let is_a_contact = contacts.iter().any(|(_, one)| one == key);
        field.may_be_of_another = is_a_contact && !own.contains(key);
        field.stands_with_another = of_a_second.contains(key);
        let mut heading = Heading::over(key, field);
        if let Some([section, within]) = sure.map(place_of) {
            let is_there = key.section == section;
            if is_there && within.is_empty() {
                heading.section.clear();
            } else if is_there && key.within == within {
                heading = Heading::default();
            }
        }
        field.is_of_another = match after_the_candidate.contains(key) {
            true => Some(true),
            false if heading.is_sure() => Some(false),
            false => named.get(&heading).copied(),
        };
        if field.is_of_another.is_none() && !field.trap && !unread.contains(&heading) {
            unread.push(heading);
        }
    }
    unread
}

/// The contacts of a whole other person under the heading over the candidate's own name: a name with an email or a
/// phone, and the form asked for each of them there before.
fn of_a_person_after_the_candidate<'a>(
    contacts: &[(Contact, &'a FieldKey)],
    own: &[&FieldKey],
) -> Vec<&'a FieldKey> {
    let sections = contacts.chunk_by(|(_, one), (_, next)| are_in_1_section(one, next));
    let is_own_name = |(asked, key): &(Contact, &FieldKey)| asked.is_name() && own.contains(key);
    let mut of_another = Vec::new();
    for section in sections.filter(|section| section.iter().any(is_own_name)) {
        let mut before: Vec<Contact> = Vec::new();
        for person in section.chunk_by(|(one, _), (next, _)| one.is_name() || !next.is_name()) {
            let asks_again =
                |(asked, key): &(Contact, &FieldKey)| asked.is_among(&before) && !own.contains(key);
            let is_whole = person[0].0.is_name()
                && person.iter().any(|(asked, _)| asked.reaches_a_person())
                && person.iter().all(asks_again);
            if is_whole {
                of_another.extend(person.iter().map(|(_, key)| *key));
            }
            before.extend(person.iter().map(|(asked, _)| *asked));
        }
    }
    of_another
}

/// The contacts that no rule is sure of and that stand together under 1 heading, where they are a name and something
/// more, or 2 of an email and a phone. A name alone is none, because a form asks the candidate to sign with it.
fn of_a_second_person<'a>(
    contacts: &[(Contact, &'a FieldKey)],
    own: &[&FieldKey],
) -> Vec<&'a FieldKey> {
    let sections = contacts.chunk_by(|(_, one), (_, next)| are_in_1_section(one, next));
    let runs = sections.flat_map(|section| section.split(|(_, key)| own.contains(key)));
    let of_a_second = runs.filter(|run| {
        let asked = run.iter().map(|(asked, _)| *asked);
        let (names, others): (Vec<Contact>, Vec<Contact>) = asked.partition(|one| one.is_name());
        let reach = others.iter().filter(|one| one.reaches_a_person());
        !names.is_empty() && !others.is_empty() || reach.count() > 1
    });
    of_a_second.flatten().map(|(_, key)| *key).collect()
}

/// The heading and the group over a field. A group that names a contact alone, such as Jotform's "Full Name" over
/// 2 fields, is a question of its section.
fn place_of(key: &FieldKey) -> [&str; 2] {
    let is_question = Contact::of(&Said::new(&key.within)).is_some();
    [&key.section, if is_question { "" } else { &key.within }]
}

fn are_in_1_group(key: &FieldKey, other: &FieldKey) -> bool {
    place_of(key) == place_of(other)
}

fn are_in_1_section(key: &FieldKey, other: &FieldKey) -> bool {
    key.section == other.section
}

fn says_your(key: &FieldKey) -> bool {
    Said::new(&key.label).has("your")
}

fn names_the_candidate(key: &FieldKey) -> bool {
    place_of(key).into_iter().all(names_nobody_else)
}

/// Whether a name is the signature, by the page's own name for the field or by the heading of a disability form.
pub(super) fn is_signed_with_a_name(key: &FieldKey, field: &Field) -> bool {
    let is_of_disability = |heading: &String| Said::new(heading).has("disability");
    let mut headings = [&key.section, &key.within].into_iter();
    (field.signs || headings.clone().any(is_of_disability))
        && headings.all(|heading| is_of_disability(heading) || names_nobody_else(heading))
        && Part::of(key).is_none()
        && question_of(key).is_any(&FULL_NAME)
}

fn names_nobody_else(heading: &str) -> bool {
    let heading = Said::new(heading);
    let rest = match heading.has_any(&NAMES_THE_FORM_OR_THE_LAW) {
        true => heading.without(&AROUND_THE_FORM_OR_THE_LAW),
        false => heading,
    };
    rest.is_only(&NAMES_THE_CANDIDATE)
}

#[derive(Default)]
pub(super) struct OwnContacts {
    pub names: Vec<String>,
    pub phones: Vec<String>,
    pub emails: Vec<String>,
    pub street: String,
    pub postal_code: String,
}

impl OwnContacts {
    pub fn are_in(&self, text: &str) -> bool {
        let said = Said::new(text);
        self.phones.iter().any(|own| has_phone(text, own))
            || self.emails.iter().any(|own| has_email(text, own))
            || number_and_name_or_all(&self.street)
                .iter()
                .any(|own| said.has(own))
            || has_postal_code(text, &self.postal_code)
    }

    pub fn is_name(&self, text: &str) -> bool {
        let said = Said::new(text);
        let own = Said::new(&self.names.join(" "));
        let own: Vec<&str> = own.each().collect();
        !said.key().is_empty() && said.is_only(&own)
    }
}

fn digits_of_each_number(text: &str) -> impl Iterator<Item = String> {
    let ends = |c: char| c.is_alphabetic() || ",;:\n".contains(c);
    let digits = |part: &str| part.chars().filter(char::is_ascii_digit).collect();
    let numbers = text.split(ends).map(digits);
    numbers.filter(|number: &String| !number.is_empty())
}

fn has_phone(text: &str, own: &str) -> bool {
    let own = digits_of_each_number(own).next().unwrap_or_default();
    let Some(from) = own.len().checked_sub(DIGITS_THAT_TELL_A_PHONE) else {
        return false;
    };
    digits_of_each_number(text).any(|number| number.contains(&own[from..]))
}

fn has_email(text: &str, own: &str) -> bool {
    let ends = |c: char| c.is_whitespace() || "<>()[],;:\"'".contains(c);
    let mut words = text
        .split(ends)
        .map(|word| word.trim_matches(['.', '!', '?']));
    !own.is_empty() && words.any(|word| word.eq_ignore_ascii_case(own))
}

fn has_postal_code(text: &str, own: &str) -> bool {
    let (own, said) = (Said::new(own), Said::new(text));
    let own: String = own.each().collect();
    if own.bytes().all(|c| c.is_ascii_digit()) {
        return !own.is_empty() && digits_of_each_number(text).any(|number| number == own);
    }
    let words: Vec<&str> = said.each().collect();
    let is_in = |count| words.windows(count).any(|part| part.concat() == own);
    is_in(1) || is_in(2)
}

fn number_and_name_or_all(street: &str) -> Vec<String> {
    let whole = Said::new(street);
    let pair = |line: &str| {
        let line = Said::new(line);
        let words: Vec<&str> = line.each().collect();
        let at = words
            .iter()
            .position(|word| word.starts_with(|c: char| c.is_ascii_digit()))?;
        let from = at.min(words.len().checked_sub(2)?);
        (words.len() > 2).then(|| words[from..from + 2].join(" "))
    };
    let pairs: Vec<String> = street.split(',').filter_map(pair).collect();
    match pairs.is_empty() && !whole.key().is_empty() {
        true => vec![whole.key().to_owned()],
        false => pairs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r11_4_an_answer_that_is_the_candidates_name_alone_is_their_own_name() {
        let own = OwnContacts {
            names: vec!["Asha".to_owned(), "Verma Rao".to_owned()],
            ..OwnContacts::default()
        };
        for (text, is_own) in [
            ("Asha Verma Rao", true),
            ("RAO, Asha", true),
            ("Verma", true),
            ("Asha Menon", false),
            ("Asha at Brightwater", false),
            ("", false),
        ] {
            assert_eq!(own.is_name(text), is_own, "{text}");
        }
        assert!(!OwnContacts::default().is_name("Asha"));
    }

    #[test]
    fn r11_4_the_candidates_own_contact_is_known_in_each_way_to_write_it() {
        let own = |phone: &str, email: &str, street: &str, postal_code: &str| OwnContacts {
            names: Vec::new(),
            phones: vec![phone.to_owned()],
            emails: vec![email.to_owned()],
            street: street.to_owned(),
            postal_code: postal_code.to_owned(),
        };
        let asha = own(
            "+91 98765 43210",
            "asha@example.com",
            "7 Palm Road",
            "411001",
        );
        for (text, is_own) in [
            ("+91 98765 43210", true),
            ("9876543210", true),
            ("(098765) 43210", true),
            ("Asha@Example.com", true),
            ("Engineer at Brightwater, 7 Palm Road, Pune", true),
            ("Brightwater, 411001", true),
            ("Mar 2021, call +91-98765-43210", true),
            ("+91 22 4000 1234", false),
            ("hr@brightwater.example.com", false),
            ("Brightwater, 40 services", false),
            ("Pune", false),
            ("", false),
            ("+91 98765 43210 ext 12", true),
            ("+91.98765.43210", true),
            ("Call 98765, then dial 43210", false),
            ("Brightwater, 7 Palm Rd", true),
            ("Brightwater, 7 Lake Road", false),
            ("Brightwater, 17 Palm Road", false),
            ("Pune 411 001", true),
            ("+1 411001-2345", false),
            ("+91 411001 2345", false),
            ("natasha@example.com", false),
            ("asha@example.com.au", false),
            ("(asha@example.com)", true),
        ] {
            assert_eq!(asha.are_in(text), is_own, "{text}");
        }
        assert!(!OwnContacts::default().are_in("+91 98765 43210, 7 Palm Road, 411001"));
        let ada = own(
            "+91 98765 43210 ext 12",
            "",
            "Flat 4B, 1234567 Oak St",
            "SW1A 1AA",
        );
        for (text, is_own) in [
            ("+91 98765 43210", true),
            ("1234567 Oak Street", true),
            ("+1 555 123 4567", false),
            ("99 1234567", false),
            ("Flat 4B, 12 Oak Street", false),
            ("London sw1a1aa", true),
            ("London SW1A 2AA", false),
        ] {
            assert_eq!(ada.are_in(text), is_own, "{text}");
        }
    }
}
