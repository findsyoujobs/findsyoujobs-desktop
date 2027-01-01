//! The name, the phone, the email and the address of a person: which one a field asks for, whose it is by
//! the order of the form, and whether a text holds the candidate's own (R11.4 in
//! `coding-agent/specs/11-applier.md`).

use super::form::{Control, Field, FieldKey};
use super::rules::{
    COUNTRY, FIRST_NAME, FULL_NAME, LAST_NAME, PHONE, Part, REGION, asks_city, asks_fact,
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
/// Roles of another person. The model says whose a contact is. These keep the candidate's own contact out of the field
/// where the model is unsure, or where its reason speaks against its answer. A role that is not here costs something
/// only then.
const ROLES: [&str; 8] = [
    "emergency",
    "guardian",
    "manager",
    "parent",
    "referee",
    "reference",
    "references",
    "supervisor",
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
/// Words of the headings that live forms put over questions on the candidate's pay, notice and right to work.
const OVER_THE_FACTS: [&str; 37] = [
    "annual",
    "application",
    "authorisation",
    "authorization",
    "autofill",
    "availability",
    "available",
    "compensation",
    "completed",
    "contract",
    "ctc",
    "custom",
    "date",
    "descriptions",
    "document",
    "eligibility",
    "expectations",
    "expected",
    "form",
    "from",
    "general",
    "job",
    "location",
    "notice",
    "period",
    "positions",
    "preliminary",
    "question",
    "questionnaire",
    "questions",
    "resume",
    "right",
    "salary",
    "screening",
    "start",
    "to",
    "work",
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

    /// A street or a city can be another one of the candidate's own.
    fn reaches_a_person(self) -> bool {
        self.is_name() || matches!(self, Self::Email | Self::Phone)
    }

    /// Whether one of `asked` asks for this contact too. A full name holds a first and a last name.
    fn is_among(self, asked: &[Self]) -> bool {
        let are_names = |one: Self| self.is_name() && one.is_name();
        let is_whole = |one: Self| self == Self::FullName || one == Self::FullName;
        let mut asked = asked.iter().copied();
        asked.any(|one| one == self || are_names(one) && is_whole(one))
    }
}

/// Marks each field that may ask for somebody else than the candidate. A contact is the candidate's own in the
/// first group of the form, under a heading that names nobody else, and where the label says "your". It is not
/// where the form asked for the same one before, and the first group is not where another group asks for it too.
pub(super) fn mark_those_that_may_be_of_another(
    mut page: Vec<(&FieldKey, &mut Field)>,
    asked_on_earlier_pages: &[Contact],
) {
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
    let is_about_a_person = |key: &FieldKey| {
        let near: [fn(&FieldKey, &FieldKey) -> bool; 2] = [are_in_1_group, are_in_1_section];
        near.iter().any(|are_near| {
            let mut here = contacts.iter().filter(|(_, one)| are_near(one, key));
            let is_first = first.is_some_and(|first| are_near(first, key));
            let is_own = own.iter().any(|one| are_near(one, key));
            !is_first && !is_own && here.any(|(asked, _)| asked.reaches_a_person())
        })
    };
    let of_a_second = of_a_second_person(&contacts, &own);
    for (key, field) in &mut page {
        let is_a_contact = contacts.iter().any(|(_, one)| one == key);
        field.stands_with_another = match is_a_contact {
            true => of_a_second.contains(key) || stands_under_another_role(key),
            false => of_a_second.iter().any(|one| are_in_1_section(one, key)),
        };
        field.may_be_of_another = match is_a_contact {
            true => !own.contains(key),
            false if asks_fact(&words_asked(key, field)) => {
                Part::of(key).is_none() && !stands_over_the_facts(key, field)
            }
            false => {
                let is_own = says_your(key) || names_the_candidate(key) || names_the_law(key);
                let is_of_the_resume = Part::of(key).is_some();
                !is_own
                    && !is_of_the_resume
                    && !is_signed_with_a_name(key, field)
                    && is_about_a_person(key)
            }
        };
    }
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

/// Whether the heading or the group over a field names the role of another person.
pub(super) fn stands_under_another_role(key: &FieldKey) -> bool {
    [&key.section, &key.within]
        .into_iter()
        .any(|heading| names_another_role(heading))
}

pub(super) fn names_another_role(text: &str) -> bool {
    Said::new(text).has_any(&ROLES)
}

fn says_your(key: &FieldKey) -> bool {
    Said::new(&key.label).has("your")
}

fn names_the_candidate(key: &FieldKey) -> bool {
    place_of(key).into_iter().all(names_nobody_else)
}

/// Whether no heading over a question on a fact can name another person. A form can repeat the question there.
fn stands_over_the_facts(key: &FieldKey, field: &Field) -> bool {
    let asked = words_asked(key, field);
    place_of(key).into_iter().all(|heading| {
        let said = Said::new(heading);
        names_nobody_else(heading)
            || said == asked
            || said.without(&NAMES_THE_CANDIDATE).is_only(&OVER_THE_FACTS)
    })
}

/// Whether the heading over a field names the application or the law, such as the questions on equal employment.
fn names_the_law(key: &FieldKey) -> bool {
    let [section, within] = place_of(key);
    within.is_empty() && Said::new(section).has_any(&NAMES_THE_FORM_OR_THE_LAW)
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
