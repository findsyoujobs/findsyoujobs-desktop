//! The name, the phone, the email and the address of a person: which one a field asks for, whose it is by
//! the order of the form, and whether a text holds the candidate's own (R11.4 in
//! `coding-agent/specs/11-applier.md`).

use super::form::{Control, Field, FieldKey};
use super::rules::{
    COUNTRY, FIRST_NAME, FULL_NAME, LAST_NAME, PHONE, Part, REGION, asks_city, is_about_another,
    question_of,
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
    Name,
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
        let is_name = |names: &[&str]| question.is_any(names);
        match () {
            () if is_name(&FULL_NAME) || is_name(&FIRST_NAME) || is_name(&LAST_NAME) => {
                Some(Self::Name)
            }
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

    pub fn of_the_candidate(key: &FieldKey) -> Option<Self> {
        if Part::of(key).is_some() || is_about_another(key) {
            return None;
        }
        Some(match Self::of(&question_of(key))? {
            Self::WholeAddress => Self::Street,
            Self::CityAndPostalCode => Self::PostalCode,
            asked => asked,
        })
    }
}

pub(super) fn mark_those_of_another(
    page: Vec<(&FieldKey, &mut Field)>,
    asked_on_earlier_pages: &[Contact],
) {
    let holds_text = |field: &Field| {
        !matches!(
            field.control,
            Control::Checkbox
                | Control::Checkboxes
                | Control::Radio
                | Control::Buttons
                | Control::File
        )
    };
    let page = page.into_iter().filter(|(_, field)| holds_text(field));
    let page = page.filter_map(|(key, field)| Some((Contact::of_the_candidate(key)?, key, field)));
    let page: Vec<_> = page.collect();
    let mut own: Vec<(Contact, &FieldKey)> = Vec::new();
    let mut theirs: Vec<(&str, &str)> = Vec::new();
    for (asked, key, _) in &page {
        let has_asked = || own.iter().filter(|(one, _)| one == asked);
        let is_second = *asked != Contact::Name
            && (asked_on_earlier_pages.contains(asked) || has_asked().next().is_some());
        let is_known = |heading: &String, of: fn(&FieldKey) -> &String| {
            names_nobody_else(heading) || has_asked().any(|(_, one)| of(one) == heading)
        };
        let is_own = asks_the_candidate(key)
            || is_known(&key.section, |one| &one.section)
                && is_known(&key.within, |one| &one.within);
        match is_second && !is_own {
            true => theirs.push((&key.section, &key.within)),
            false => own.push((*asked, key)),
        }
    }
    for (_, key, field) in page {
        let is_theirs = theirs.contains(&(&key.section, &key.within)) && !asks_the_candidate(key);
        field.is_of_another = is_theirs || key.nth > 0;
    }
}

fn asks_the_candidate(key: &FieldKey) -> bool {
    Said::new(&key.label).has("your")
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
