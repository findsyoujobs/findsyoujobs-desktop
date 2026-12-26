//! The answers that need no model: which question a field is, and what the candidate's own data says
//! to it. A fact that is not there is never made up.

use std::collections::HashMap;
use std::path::PathBuf;

use findsyoujobs_docs::About;
use findsyoujobs_store::apply::Source;

use super::form::{Choice, Control, Field, FieldKey};
use super::permit::{Permit, WORK, countries_in, is_permit};
use super::words::{Level, Said, Span, Want, When, is_in, month_name};
use crate::applicant::{Facts, Notice, RIGHT_KEY, RightToWork, day};
use crate::countries::{self, Country};
use crate::places::Located;

/// Everything the app may say about the candidate and the job.
pub(super) struct Me {
    pub facts: Facts,
    pub about: About,
    /// Where the job is, or where the candidate lives when the posting names no place.
    pub place: Option<Located>,
    /// The country of the job, when the posting leaves no doubt.
    pub job_country: Option<&'static Country>,
    /// The least pay a year the candidate looks for, with its currency.
    pub floor: Option<(u32, String)>,
    /// The candidate's own answers to earlier forms, by the question's words.
    pub learned: HashMap<String, String>,
    pub application: String,
    pub company: String,
    /// The employers the candidate applied to before.
    pub applied_to: Vec<String>,
    /// The year, the month and the day where the candidate is.
    pub today: [u32; 3],
    pub resume: PathBuf,
    /// The form asks for the country code of the phone in a field of its own.
    pub has_code_apart: bool,
}

/// A part of the resume that a form asks for entry by entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Jobs,
    Degrees,
}

impl Part {
    pub fn named(heading: &Said) -> Option<Self> {
        if heading.has_any(&["education", "academic", "school", "degree"]) {
            return Some(Self::Degrees);
        }
        let is_job = !heading.has_any(&["equal employment", "equal opportunity"])
            && heading.has_any(&[
                "work experience",
                "employment",
                "work history",
                "employment history",
                "professional experience",
            ]);
        is_job.then_some(Self::Jobs)
    }

    /// The part that a field is about, and which entry of it, counted from 0.
    pub fn of(key: &FieldKey) -> Option<(Self, usize)> {
        let part = Self::named(&Said::new(&format!("{} {}", key.section, key.within)))?;
        let number = |text: &String| text.split_whitespace().next_back()?.parse::<usize>().ok();
        let number = number(&key.within).or_else(|| number(&key.section));
        Some((
            part,
            number.map_or(key.nth, |number| number.saturating_sub(1)),
        ))
    }
}

/// What goes in a field.
#[derive(Clone, Debug)]
pub(super) enum Fill {
    Text(String),
    /// The options to choose, in the form's own words.
    Pick(Vec<String>),
    /// What to type in a list that has no options before that, and which one to take.
    Search(String, Want),
    Tick(bool),
    File(PathBuf),
}

/// What a rule says of a field.
#[derive(Clone, Debug)]
pub(super) enum Decision {
    Fill(Fill, Source),
    /// It stays as it is.
    Leave,
    /// No rule knows the answer, and a model may.
    AskModel,
    /// The candidate alone knows the answer.
    AskCandidate,
    /// The form wants a file that the app does not have.
    NeedsFile,
}

/// What a rule answers, before it fits the kind of field.
enum Answer {
    /// The text for a text field, and what to choose in a list.
    Say(String, Want),
    Number(u32),
    When(When),
    Day([u32; 3]),
}

const SECRETS: [&str; 33] = [
    "social security",
    "ssn",
    "passport",
    "pan",
    "aadhaar",
    "aadhar",
    "date of birth",
    "birth date",
    "dob",
    "national id",
    "national identity",
    "tax id",
    "licence number",
    "license number",
    "driving licence",
    "driver s license",
    "marital status",
    "nationality",
    "citizenship",
    "religion",
    "father s name",
    "mother s name",
    "convicted",
    "criminal",
    "felony",
    "misdemeanor",
    "non compete",
    "noncompete",
    "non solicitation",
    "restrictive covenant",
    "debarred",
    "reason for leaving",
    "terminated",
];
const SELF_ID: [&str; 17] = [
    "gender",
    "sex",
    "race",
    "ethnicity",
    "ethnic",
    "hispanic",
    "latino",
    "hispanic latino",
    "veteran",
    "disability",
    "disabilities",
    "sexual orientation",
    "transgender",
    "lgbtq",
    "pronouns",
    "protected veteran",
    "age range",
];
const PAY: [&str; 8] = [
    "salary",
    "ctc",
    "compensation",
    "pay",
    "remuneration",
    "package",
    "salaries",
    "wage",
];
/// Words of a text that asks the candidate to agree. "Confirm" and "certify" may as well state a fact.
const CONSENT: &str = "agree|consent|accept|acknowledge|understand|authorize|authorise|privacy|\
    terms|policy|personal data|personal information|data protection|code of conduct|have read|\
    true and|and true|is true|are true|and accurate|accurate and|and correct|and complete";
/// What a candidate does by such a text, after "I" or "you". Anything else is a fact about them.
const AGREES: &str = "agree|do not agree|don t agree|consent|do not consent|accept|do not accept|\
    acknowledge|understand|authorize|authorise|certify|confirm|declare|attest|hereby|also|further|\
    decline|have read|have reviewed|have provided|have given|have submitted|gave|give|provide|\
    provided|submit|submitted|can withdraw|may withdraw|am applying|am hired";
const FACTS: &str = "i|am|sponsor|national|nationality|resident|allowed|stay|you are|you can|\
    you have|you hold|you may|you meet|you need|you will|you live|you do|you were|you require";
/// Words about the legal status of a person that say too little for the app to know the question.
const STATUS: &str = "your status|my status|legal status|current status|status in|papers|your stay|\
    my stay|stay in|allowed to|entitled|eligible|eligibility|permit|permits|legal in|legally in|\
    be legal|been legal|restriction|restrictions|resident of|security clearance";
const MARKETING: [&str; 11] = [
    "marketing",
    "newsletter",
    "talent pool",
    "talent community",
    "job alerts",
    "future opportunities",
    "future openings",
    "sms",
    "text messages",
    "promotional",
    "keep me informed",
];
const AGREE: &[&str] = &[
    "agree",
    "acknowledge",
    "consent",
    "accept",
    "confirm",
    "yes",
];
/// Words of a question about what the candidate can do, which a model may answer from the resume.
const SKILL: &[&str] = &[
    "experience",
    "years",
    "proficient",
    "proficiency",
    "familiar",
    "knowledge",
    "skilled",
    "fluent",
    "worked with",
    "hands on",
];
/// More words that send a question to the resume, and to a model.
const RESUME: &str = "used|built|led|managed|integrated|designed|developed|degree|education|\
    university|graduate|graduated|gpa|certification|certifications|language|languages|tools|\
    technologies|project|projects|skills|current company|current employer|job title|current title|\
    designation";
/// Words of a question that asks for the candidate's own words, which a model writes.
const OPEN: &str = "why|describe|explain|tell us|tell me|share an example|give an example|how would|\
    how do|how did|how have|how many|what do you know|which team|do you want|interested|interests|\
    cover letter|summary|about yourself|anything else|additional information|headline";
/// The first words of any other question that takes a long text.
const ASKS: [&str; 4] = ["what", "how", "which", "if"];
/// Every word of a box that says a job or a degree goes on.
const GOES_ON: &str = "i|am|currently|current|present|presently|still|work|working|employed|study|\
    studying|attending|enrolled|attend|here|in|at|this|is|my|the|to|job|role|position|company|\
    school|employer";
/// How and when the candidate works, when a form asks if they are able to.
const DAYS: &str = "office|shift|shifts|weekend|weekends|saturday|saturdays|sunday|sundays|night|\
    nights|overtime|schedule|time zone|timezone|business hours|days a week|days per week|\
    environment|essential functions|lift";
const WILLING: &str = "willing|comfortable|open|okay|relocate|commute|travel|onsite|on site|hybrid";
const ADULT: &str = "18 years|over 18|at least 18|legal working age|legal age";
/// Words that an option adds to its yes or no without saying more.
const FILLER: &str = "i|am|m|do|don|t|did|will|won|would|have|has|not|my|the|a|an|to|this|that";
const NEUTRAL: &str = "select|please|choose|pick|an|a|one|option|answer|not|sure|unsure|prefer|to|\
    say|i|don|t|do|know|rather|wish";
const SOURCES: &[&str] = &[
    "company website",
    "careers website",
    "company career site",
    "career site",
    "careers site",
    "career page",
    "careers page",
    "company careers page",
    "corporate website",
    "website",
    "company site",
    "careers",
    "job board",
    "online",
    "internet",
    "other",
];
/// The app applies on the employer's own site, so that is where the candidate heard of the job.
pub(super) const SOURCE: Want = Want::FirstOf(SOURCES);
const CAREERS_PAGE: &str = "Company careers page";

impl Me {
    /// What the candidate's data says to a field that offers `options`: their right to work, then what
    /// they answered before, then a rule. The candidate gets every question that no rule knows.
    pub fn decide(&self, key: &FieldKey, field: &Field, options: &[String]) -> Decision {
        if field.trap {
            return Decision::Leave;
        }
        if field.control == Control::File {
            return self.file(field, &Said::new(&field.label));
        }
        let permit = self.permit(field, options);
        let right = permit.and_then(|permit| self.facts.right_in(permit.country.code));
        if let Some(fill) = right.and_then(|right| self.by_right(field, options, right)) {
            return Decision::Fill(fill, Source::Applicant);
        }
        let rule = self.rule(self.head(key), field, options);
        if let Some(answer) = self.learned.get(&self.question(field, options).0) {
            let want = match answer.to_lowercase().as_str() {
                "yes" => Want::Yes,
                "no" => Want::No,
                _ => Want::Named(answer.clone()),
            };
            let fill = match rule {
                Some(_) => fitted(field, options, Answer::Say(answer.clone(), want)),
                None => self.said_again(field, options, answer),
            };
            let fill = fill.map(|fill| Decision::Fill(fill, Source::Candidate));
            return fill.unwrap_or(missing(field));
        }
        rule.unwrap_or(missing(field))
    }

    /// What a rule says of a question that it knows. No rule knows one about the right to work.
    fn rule(&self, head: Option<&String>, field: &Field, options: &[String]) -> Option<Decision> {
        let text = asked(field);
        let label = Said::new(text);
        if self.is_permit(text, options) || label.has_one(STATUS) {
            return None;
        }
        let context = format!("{}\n{text}\n{}", heading(field), help(field, options));
        let is_legal = self.is_permit(&context, options);
        if field.control == Control::Checkbox {
            if let Some(head) = head.filter(|_| label.holds_only(GOES_ON)) {
                let goes_on = Span::of(head).is_open;
                return Some(Decision::Fill(Fill::Tick(goes_on), Source::Resume));
            }
            let is_known = !is_legal && self.is_consent(field, options) || is_adult(&label);
            return is_known.then(|| tick(field, &label));
        }
        let is_part = label.is_any(&["month", "day", "year"]) && !field.within.is_empty();
        let asked = match is_part {
            true => Said::new(&field.within),
            false => label.saying(&Said::new(&self.company), "this company"),
        };
        let known = match head {
            _ if field.label.trim().is_empty() => None,
            Some(head) => self.entry(head, field, &label, options),
            None => self.known(field, &asked, options, is_legal),
        };
        let is_open = options.is_empty()
            && (label.has_one(OPEN)
                || field.control == Control::LongText
                    && label.each().next().is_some_and(|word| ASKS.contains(&word))
                    && countries_in(text, &self.company).is_empty());
        let is_of_entry =
            Part::named(&Said::new(&heading(field))).is_some() && !label.has_one("i|you|status");
        let is_for_model = is_open || is_of_entry || label.has_any(SKILL) || label.has_one(RESUME);
        let is_for_model = is_for_model && !is_legal && !label.has_one(ADULT);
        known.or_else(|| is_for_model.then_some(Decision::AskModel))
    }

    fn file(&self, field: &Field, label: &Said) -> Decision {
        let around = format!("{} {} {}", field.section, field.within, field.about);
        let around = Said::new(&around);
        let names_no_file = label.key().is_empty()
            || label.has_any(&["upload", "attach", "drop file", "select files"]);
        let says = |words: &[&str]| label.has_any(words) || names_no_file && around.has_any(words);
        if says(&["cover letter", "covering letter", "motivation letter"]) {
            return match field.required {
                true => Decision::AskModel,
                false => Decision::Leave,
            };
        }
        if around.has("autofill") && !field.required {
            return Decision::Leave;
        }
        if says(&["resume", "cv", "curriculum vitae", "lebenslauf"]) {
            return Decision::Fill(Fill::File(self.resume.clone()), Source::Resume);
        }
        match field.required {
            true => Decision::NeedsFile,
            false => Decision::Leave,
        }
    }

    /// The head of the job or the degree that a field of a repeated section is about.
    pub fn head(&self, key: &FieldKey) -> Option<&String> {
        let (part, at) = Part::of(key)?;
        self.heads(part).get(at)
    }

    pub fn heads(&self, part: Part) -> &[String] {
        match part {
            Part::Jobs => &self.about.jobs,
            Part::Degrees => &self.about.degrees,
        }
    }

    /// A date or the level of a degree, read out of the resume's own line.
    fn entry(
        &self,
        head: &str,
        field: &Field,
        label: &Said,
        options: &[String],
    ) -> Option<Decision> {
        let span = Span::of(head);
        let place = Said::new(&format!("{} {}", field.within, field.label));
        let found = |answer: Option<Answer>| {
            let fill = answer.and_then(|answer| fitted(field, options, answer));
            Some(match fill {
                Some(fill) => Decision::Fill(fill, Source::Resume),
                None if field.required => Decision::AskCandidate,
                None => Decision::Leave,
            })
        };
        if label.is_any(&["degree", "degree type", "level of education"]) {
            let level = Level::of(head)?;
            return found(Some(Answer::Say(String::new(), Want::Level(level))))
                .filter(|_| !options.is_empty());
        }
        if place.has_any(&["start", "from", "started", "first year"]) {
            return found(span.start.and_then(|when| dated(field, &place, when)));
        }
        if place.has_any(&[
            "end",
            "to",
            "graduation",
            "ended",
            "last year",
            "graduated",
            "completion",
        ]) {
            return found(span.end.and_then(|when| dated(field, &place, when)));
        }
        None
    }

    fn known(
        &self,
        field: &Field,
        label: &Said,
        options: &[String],
        is_legal: bool,
    ) -> Option<Decision> {
        let facts = &self.facts;
        let is_choice = !options.is_empty();
        let own = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        let give = |answer: Answer, source: Source| {
            Some(match fitted(field, options, answer) {
                Some(fill) => Decision::Fill(fill, source),
                None => Decision::AskModel,
            })
        };
        let fact = |text: Option<String>| match text {
            Some(text) => give(
                Answer::Say(text.clone(), Want::Named(text)),
                Source::Applicant,
            ),
            None => Some(missing(field)),
        };
        let yes_or_no = |yes: bool, source: Source| {
            let say = match yes {
                true => Answer::Say("Yes".to_owned(), Want::Yes),
                false => Answer::Say("No".to_owned(), Want::No),
            };
            Some(match fitted(field, options, say) {
                Some(fill) => Decision::Fill(fill, source),
                None if field.required => Decision::AskModel,
                None => Decision::Leave,
            })
        };

        if label.has_any(&SECRETS) {
            return Some(missing(field));
        }
        if label.has_any(&PAY) {
            return self.pay(field, label, options);
        }
        if label.has_any(&["notice period", "notice", "days notice"]) {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => self.notice(field, options, days),
            });
        }
        if label.has_any(&[
            "start date",
            "available to start",
            "start work",
            "can you start",
            "could you start",
            "available from",
            "date available",
            "date of availability",
            "earliest start",
            "earliest date",
            "how soon",
        ]) {
            return Some(match self.days_left() {
                None => missing(field),
                Some(days) => {
                    let start = later(self.today, days);
                    match fitted(field, options, Answer::Day(start)) {
                        Some(fill) => Decision::Fill(fill, Source::Applicant),
                        None => self.notice(field, options, days),
                    }
                }
            });
        }
        let is_about_health = options
            .iter()
            .any(|option| Said::new(option).has("have a disability"));
        if (label.has_any(&SELF_ID) || is_about_health) && !label.has("accommodation") {
            let decline = Want::Decline.among(options).map(|at| options[at].clone());
            return Some(match decline {
                Some(option) => Decision::Fill(Fill::Pick(vec![option]), Source::Rule),
                None if field.required => Decision::AskCandidate,
                None => Decision::Leave,
            });
        }
        if label.has_any(&["referred", "referral", "referrer", "who referred you"])
            && !label.has_any(&["how did you hear", "hear about"])
        {
            return yes_or_no(false, Source::Rule);
        }
        if label.has_any(&[
            "how did you hear",
            "how did you find",
            "how did you learn",
            "where did you hear",
            "where did you find",
            "how you heard",
            "hear about us",
            "heard about",
        ]) || label.is_any(&["source", "job source"])
        {
            let say = Answer::Say(CAREERS_PAGE.to_owned(), SOURCE);
            return give(say, Source::Rule);
        }
        if label.has_any(&["ai", "chatgpt", "artificial intelligence", "llm"])
            && label.has_any(&[
                "application",
                "answers",
                "this form",
                "cover letter",
                "responses",
            ])
            && label.has_any(&["use", "used", "using", "written", "generated"])
        {
            return Some(missing(field));
        }
        if label.has_any(&[
            "relative",
            "relatives",
            "family member",
            "family members",
            "conflict of interest",
            "conflicts of interest",
        ]) {
            return Some(missing(field));
        }
        if label.has_any(&["applied", "application"])
            && label.has_any(&["before", "previously", "in the past", "ever"])
            && (is_choice || field.control == Control::Buttons)
        {
            let name = Said::new(&self.company);
            let before = self.applied_to.iter().any(|one| Said::new(one) == name);
            return yes_or_no(before, Source::Rule);
        }
        if label.has_any(&["worked", "employed", "employee", "work for"])
            && label.has_any(&[
                "previously",
                "ever",
                "currently",
                "former",
                "formerly",
                "past",
                "before",
            ])
            && label.has_any(&[
                "us",
                "our company",
                "here",
                "subsidiary",
                "affiliate",
                "this company",
            ])
        {
            let name = Said::new(&self.company);
            let was = self
                .about
                .jobs
                .iter()
                .any(|job| Said::new(job).has(name.key()));
            return yes_or_no(was, Source::Resume);
        }
        if is_adult(label) {
            return yes_or_no(true, Source::Rule);
        }
        let offers = |want: &Want| want.among(options).is_some();
        let is_yes_or_no = is_choice && offers(&Want::Yes) && offers(&Want::No);
        if is_yes_or_no && !is_legal && self.is_flexible(&field.label) {
            return yes_or_no(true, Source::Rule);
        }
        if is_choice && label.has_any(&MARKETING) && offers(&Want::No) {
            return yes_or_no(false, Source::Rule);
        }
        if options.len() <= 2 && is_choice && !is_legal && self.is_consent(field, options) {
            let say = Answer::Say(String::new(), Want::FirstOf(AGREE));
            return give(say, Source::Rule);
        }
        if label.is_any(&[
            "date",
            "today s date",
            "date signed",
            "signature date",
            "date of signature",
        ]) {
            return give(Answer::Day(self.today), Source::Rule);
        }
        if options
            .iter()
            .filter(|option| has_phone_code(option))
            .count()
            * 2
            > options.len()
            || is_phone_code(field)
        {
            return Some(match self.phone_code(options) {
                Some(option) => Decision::Fill(Fill::Pick(vec![option]), Source::Applicant),
                None if options.is_empty() => {
                    let name = self.phone_country().map(|country| country.name.to_owned());
                    match (name, self.dial_code()) {
                        (Some(name), Some(code)) => {
                            let want = Want::PhoneCode(code, self.phone_country());
                            Decision::Fill(Fill::Search(name, want), Source::Applicant)
                        }
                        _ => missing(field),
                    }
                }
                None => missing(field),
            });
        }
        if label.count() > 7 {
            return None;
        }
        let full = own(&format!("{} {}", facts.first_name, facts.last_name));
        let full = full
            .map(|name| name.trim().to_owned())
            .filter(|name| !name.is_empty());
        if label.is_any(&[
            "first name",
            "given name",
            "given name s",
            "forename",
            "legal first name",
            "first",
        ]) {
            return fact(own(&facts.first_name));
        }
        if label.is_any(&[
            "last name",
            "surname",
            "family name",
            "legal last name",
            "last",
        ]) {
            return fact(own(&facts.last_name));
        }
        if label.has_any(&[
            "middle name",
            "middle initial",
            "suffix",
            "prefix",
            "salutation",
        ]) {
            return (!field.required).then_some(Decision::Leave);
        }
        if label.has_any(&["preferred name", "preferred first name", "nickname"]) {
            return fact(own(&facts.preferred_name).or(own(&facts.first_name)));
        }
        if label.is_any(&[
            "name",
            "full name",
            "legal name",
            "full legal name",
            "your name",
            "your full name",
            "candidate name",
            "applicant name",
            "first and last name",
            "signature",
            "your signature",
            "electronic signature",
            "e signature",
            "type your name",
            "signature full name",
        ]) {
            return fact(full);
        }
        if label.has_any(&["email", "e mail", "email address"]) {
            return fact(own(&facts.email));
        }
        if label.has_any(&[
            "phone",
            "mobile",
            "telephone",
            "contact number",
            "cell",
            "phone number",
        ]) {
            if label.has_any(&["type", "device", "extension"]) {
                return match label.has("extension") {
                    true => Some(Decision::Leave),
                    false => give(
                        Answer::Say(
                            "Mobile".to_owned(),
                            Want::FirstOf(&["mobile", "cell", "cellular"]),
                        ),
                        Source::Rule,
                    ),
                };
            }
            let national = self.national_phone().filter(|_| self.has_code_apart);
            return fact(national.or(own(&facts.phone)));
        }
        if label.has("linkedin") {
            return fact(own(&facts.linkedin));
        }
        if label.has_any(&["github", "gitlab"]) {
            return fact(own(&facts.github));
        }
        if label.has_any(&[
            "website",
            "portfolio",
            "personal site",
            "personal website",
            "blog",
        ]) {
            return fact(own(&facts.website));
        }
        if label.has_any(&[
            "twitter",
            "facebook",
            "instagram",
            "x profile",
            "address line 2",
            "apartment",
            "suite",
        ]) {
            return Some(missing(field));
        }
        if is_legal {
            return None;
        }
        self.location(field, label, options, &fact)
    }

    /// Whether a yes says only how the candidate likes to work, and not that they may work somewhere.
    fn is_flexible(&self, text: &str) -> bool {
        let said = Said::new(text);
        let is_able = said.has("able");
        let is_abroad = !countries_in(text, &self.company).is_empty();
        let is_known = said.has_one(WILLING) || is_able && said.has_one(DAYS);
        is_known && !(is_abroad && (is_able || said.has_one(WORK))) && !said.has_any(SKILL)
    }

    /// Whether the candidate agrees to something by a question, and states no fact of their own.
    fn is_consent(&self, field: &Field, options: &[String]) -> bool {
        let wording = self.wording(field, options);
        let text = format!("{wording} {}", options.join(" "));
        let agreed = |text: &str| {
            AGREES.split('|').fold(Said::new(text), |said, does| {
                let said = said.saying(&Said::new(&format!("i {does}")), "");
                said.saying(&Said::new(&format!("you {does}")), "")
            })
        };
        Said::new(&wording).has_one(CONSENT)
            && !agreed(&text).has_one(FACTS)
            && !agreed(&help(field, options)).has_one("i|am")
            && !Said::new(&text).has_one(STATUS)
            && countries_in(&text, &self.company).is_empty()
    }

    fn location(
        &self,
        field: &Field,
        label: &Said,
        options: &[String],
        fact: &impl Fn(Option<String>) -> Option<Decision>,
    ) -> Option<Decision> {
        let place = self.place.as_ref();
        let give = |text: Option<&String>, want: Option<Want>| {
            let Some((text, want)) = text.zip(want) else {
                return Some(missing(field));
            };
            let fill = fitted(field, options, Answer::Say(text.clone(), want));
            Some(fill.map_or(missing(field), |fill| Decision::Fill(fill, Source::Posting)))
        };
        if label.is_any(&[
            "address",
            "street",
            "street address",
            "address line 1",
            "home address",
            "mailing address",
            "current address",
        ]) {
            return fact(Some(self.facts.street.clone()).filter(|street| !street.is_empty()));
        }
        if label.has_any(&[
            "postal code",
            "zip",
            "zip code",
            "postcode",
            "pin code",
            "pincode",
        ]) {
            return fact(Some(self.facts.postal_code.clone()).filter(|code| !code.is_empty()));
        }
        let country = place.map(|place| place.country);
        if label.is_any(&[
            "country",
            "country region",
            "country of residence",
            "current country",
            "which country do you live in",
            "country territory",
        ]) {
            let name = country.map(|country| country.name.to_owned());
            return give(name.as_ref(), country.map(Want::Country));
        }
        let region = place.and_then(|place| place.region.as_ref());
        if label.is_any(&[
            "state",
            "province",
            "region",
            "state province",
            "state region",
            "county",
            "state or province",
            "state province region",
        ]) {
            return give(region, region.cloned().map(Want::Named));
        }
        let is_place = label.is_any(&[
            "city",
            "town",
            "current city",
            "city of residence",
            "location",
            "location city",
            "current location",
            "your location",
            "city state",
            "city and country",
            "city country",
            "city state country",
            "city and state",
        ]) || label.has_any(&[
            "where are you located",
            "where are you based",
            "where do you live",
            "where are you currently",
            "currently located",
            "currently based",
        ]);
        if !is_place {
            return None;
        }
        let place = place?;
        let around: Vec<String> = [region.cloned(), Some(place.country.name.to_owned())]
            .into_iter()
            .flatten()
            .collect();
        let city = place.city.as_ref().or(region);
        let Some(city) = city else {
            let name = place.country.name.to_owned();
            return give(Some(&name), Some(Want::Country(place.country)));
        };
        let is_city =
            label.has_any(&["city", "town"]) && label.count() <= 3 && !label.has("location");
        let text = match is_city
            || matches!(
                field.control,
                Control::Combobox | Control::Prompt | Control::Typeahead
            ) {
            true => city.clone(),
            false => format!("{city}, {}", place.country.name),
        };
        give(Some(&text), Some(Want::Place(city.clone(), around)))
    }

    fn is_permit(&self, text: &str, options: &[String]) -> bool {
        is_permit(&format!("{text}\n{}", options.join("\n")), &self.company)
    }

    /// The words of a question. The ones around its label come with it when the label says too little
    /// alone, or when they are about the right to work or another country.
    fn wording(&self, field: &Field, options: &[String]) -> String {
        let (label, help) = (asked(field), help(field, options));
        let around = format!("{}\n{help}", heading(field));
        let job = self.job_country.map(|job| job.code);
        let mut named = countries_in(&around, &self.company).into_iter();
        let is_apart = self.is_permit(&help, &[]) || named.any(|one| job != Some(one.code));
        let says_enough = self.is_permit(label, options)
            || Said::new(label).count() > 3
                && !self.is_permit(&format!("{label}\n{around}"), options);
        if says_enough && !is_apart {
            return label.to_owned();
        }
        let parts = [&field.section, &field.within, label, &help].into_iter();
        let parts = parts.filter(|part| !Said::new(part).key().is_empty());
        parts.collect::<Vec<_>>().join(" · ")
    }

    /// A question about the right to work that the app knows whole. A box states a fact instead.
    fn permit(&self, field: &Field, options: &[String]) -> Option<Permit> {
        let label = asked(field);
        let is_whole = field.control != Control::Checkbox
            && self.is_permit(label, options)
            && self.wording(field, options) == label;
        let home = countries::find(&self.facts.country).ok();
        let read = || Permit::read(label, &self.company, self.job_country, home);
        is_whole.then(read)?
    }

    /// What a candidate with this right says, when the right and the options leave no doubt.
    fn by_right(&self, field: &Field, options: &[String], right: RightToWork) -> Option<Fill> {
        let yes = self.permit(field, options)?.answer(right)?;
        match options.is_empty() {
            true => self.said_again(field, options, if yes { "Yes" } else { "No" }),
            false => plain(&Said::new(asked(field)), options, yes),
        }
    }

    /// What the candidate answered before, in the same words or in others for the same yes or no.
    fn said_again(&self, field: &Field, options: &[String], answer: &str) -> Option<Fill> {
        let same = Answer::Say(answer.to_owned(), Want::Exactly(answer.to_owned()));
        fitted(field, options, same).or_else(|| {
            let question = Said::new(&self.wording(field, options));
            plain(&question, options, yes_in(&question, answer)?)
        })
    }

    /// The key and the words that the app keeps a question under. Where the candidate may work is 1
    /// question for each country, whatever a form's words for it. Any other question that no rule knows
    /// counts for the country of the job alone, or for the application when that country is in doubt.
    pub fn question(&self, field: &Field, options: &[String]) -> (String, String) {
        let key = |label: &str| Said::new(label).key().to_owned();
        if self.rule(None, field, options).is_some() {
            return (key(asked(field)), asked(field).to_owned());
        }
        let label = self.wording(field, options);
        if let Some(permit) = self.permit(field, options) {
            let country = permit.country;
            let settled = self.by_right(field, options, RightToWork::Unrestricted);
            if settled.is_some() && self.facts.right_in(country.code).is_none() {
                let label = format!("Where you may work: {}", country.name);
                return (format!("{RIGHT_KEY}{}", country.code), label);
            }
            if permit.is_named {
                return (key(&label), label);
            }
        }
        let own = (&*self.application, &*self.company);
        let (scope, name) = self.job_country.map_or(own, |job| (job.code, job.name));
        let key = format!("{} in {}", key(&label), scope.to_lowercase());
        let mut named = countries_in(&label, &self.company).into_iter();
        match named.any(|one| one.code == scope) {
            true => (key, label),
            false => (key, format!("{label} ({name})")),
        }
    }

    fn days_left(&self) -> Option<u32> {
        match self.facts.notice.as_ref()? {
            Notice::Available => Some(0),
            Notice::Working { days } => days.map(u32::from),
            Notice::Serving { last_day } => {
                let left = number(day(last_day.as_ref()?)?) - number(self.today);
                Some(u32::try_from(left).unwrap_or(0))
            }
        }
    }

    fn notice(&self, field: &Field, options: &[String], days: u32) -> Decision {
        let label = Said::new(&field.label);
        let text = match days {
            _ if field.kind == "number" || label.has_any(&["in days", "days"]) => days.to_string(),
            0 => "Available immediately".to_owned(),
            days => format!("{days} days"),
        };
        let as_months = options
            .iter()
            .any(|option| Said::new(option).has_any(&["month", "months"]));
        let days = f64::from(days);
        let amount = if as_months {
            (days / 30.0).round()
        } else {
            days
        };
        let at_once = Want::FirstOf(&["immediate", "immediately", "available now", "none"]);
        let want = match days {
            0.0 if at_once.among(options).is_some() => at_once,
            _ => Want::Number(amount),
        };
        match fitted(field, options, Answer::Say(text, want)) {
            Some(fill) => Decision::Fill(fill, Source::Applicant),
            None => Decision::AskModel,
        }
    }

    fn pay(&self, field: &Field, label: &Said, options: &[String]) -> Option<Decision> {
        let is_current = label.has_any(&["current", "present", "last drawn", "existing"]);
        let is_wanted = label.has_any(&[
            "expected",
            "expectation",
            "expectations",
            "desired",
            "target",
            "requirement",
            "requirements",
            "expect",
            "looking for",
            "minimum",
            "require",
            "range",
        ]);
        let (pay, source) = if is_current && !is_wanted {
            let pay = self.facts.current_pay.as_ref();
            (
                pay.map(|pay| (pay.amount, pay.currency.clone())),
                Source::Applicant,
            )
        } else if is_wanted {
            (self.floor.clone(), Source::Search)
        } else {
            return None;
        };
        let Some((amount, currency)) = pay else {
            return Some(missing(field));
        };
        let in_lakhs =
            label.has_any(&["lpa", "lakh", "lakhs", "lacs"]) || field.format.contains("LPA");
        let count = match in_lakhs {
            true => tenths(amount / 10_000),
            false => amount.to_string(),
        };
        let is_bare = field.kind == "number" || label.has("numbers only") || in_lakhs;
        let text = match is_bare {
            true => count,
            false => format!("{currency} {}", grouped(amount)),
        };
        let shown = f64::from(amount) / if in_lakhs { 100_000.0 } else { 1.0 };
        let fill = fitted(field, options, Answer::Say(text, Want::Number(shown)));
        Some(fill.map_or(Decision::AskModel, |fill| Decision::Fill(fill, source)))
    }

    fn phone_country(&self) -> Option<&'static Country> {
        let place = self.place.as_ref().map(|place| place.country);
        countries::find(&self.facts.country).ok().or(place)
    }

    /// The code at the start of the phone number, such as `+91`, when a space ends it.
    fn dial_code(&self) -> Option<String> {
        let code = self.facts.phone.split([' ', '-', '(']).next()?;
        let is_code = code.starts_with('+') && (2..=5).contains(&code.len());
        is_code.then(|| code.to_owned())
    }

    fn phone_code(&self, options: &[String]) -> Option<String> {
        let phone: String = self
            .facts
            .phone
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let digits = phone.strip_prefix('+')?;
        let code = (1..=4)
            .rev()
            .filter_map(|length| digits.get(..length))
            .find(|code| {
                let ends = |option: &&String| {
                    let shown = option.rsplit('+').next().unwrap_or_default();
                    let shown: String = shown.chars().filter(char::is_ascii_digit).collect();
                    option.contains('+') && shown == **code
                };
                options.iter().any(|option| ends(&option))
            })?;
        let want = Want::PhoneCode(format!("+{code}"), self.phone_country());
        want.among(options).map(|at| options[at].clone())
    }

    /// The phone number for a form that asks the country code in a field of its own.
    pub fn national_phone(&self) -> Option<String> {
        let code = self.dial_code()?;
        let rest = self.facts.phone.strip_prefix(&code)?;
        Some(rest.trim_start_matches([' ', '-']).to_owned())
    }

    fn who(&self) -> Vec<String> {
        let facts = &self.facts;
        let name = format!("Name: {} {}", facts.first_name, facts.last_name);
        let lives = self.place.as_ref().map(|place| {
            let city = place.city.as_deref().unwrap_or_default();
            format!("Location: {city}, {}", place.country.name)
        });
        [name].into_iter().chain(lives).collect()
    }

    /// How to reach the candidate and where they live, with the contact lines that are a place.
    pub fn contact(&self, is_place: impl Fn(&String) -> bool) -> String {
        let about = &self.about;
        let reached = [&about.name, &about.email, &about.phone].into_iter();
        let reached = reached.flatten().chain(&about.links);
        let lives = about.rest.iter().filter(|part| is_place(part));
        let lines = self.who().into_iter().chain(reached.chain(lives).cloned());
        lines.collect::<Vec<_>>().join("\n")
    }

    /// All the app may say of the candidate, for a model to read.
    pub fn sheet(&self) -> String {
        let mut sheet = self.who();
        if let Some(days) = self.days_left() {
            sheet.push(format!("Notice: {days} days"));
        }
        if let Some((amount, currency)) = &self.floor {
            sheet.push(format!(
                "Expected pay a year: {currency} {}",
                grouped(*amount)
            ));
        }
        sheet.join("\n")
    }
}

/// The words of a question. A box with no label of its own has them around it.
fn asked(field: &Field) -> &str {
    match field.label.trim().is_empty() {
        true => &field.about,
        false => &field.label,
    }
}

fn heading(field: &Field) -> String {
    format!("{} {}", field.section, field.within)
}

fn missing(field: &Field) -> Decision {
    match field.required {
        true => Decision::AskCandidate,
        false => Decision::Leave,
    }
}

fn tick(field: &Field, label: &Said) -> Decision {
    let signs = label.has_any(&["certify", "attest", "declare", "true and complete"]);
    match field.required || signs && !label.has_any(&MARKETING) {
        true => Decision::Fill(Fill::Tick(true), Source::Rule),
        false => Decision::Leave,
    }
}

/// The words around a question that neither its label nor its options say.
fn help(field: &Field, options: &[String]) -> String {
    let said = options.iter().filter(|option| option.len() > 3);
    let said = said.map(String::as_str).chain([asked(field)]);
    let about = said.fold(field.about.clone(), |about, text| about.replace(text, " "));
    let is_option = |word: &str| options.iter().any(|option| option == word);
    let is_word = |word: &&str| word.contains(char::is_alphanumeric) && !is_option(word);
    let words = about.split_whitespace().filter(is_word);
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a question is about the age alone.
fn is_adult(label: &Said) -> bool {
    label.has_one(ADULT) && !label.has("and")
}

/// The yes or no of a text that says nothing more than its question does.
fn yes_in(question: &Said, text: &str) -> Option<bool> {
    let text = Said::new(text);
    let mut words = text.each();
    let yes = match words.next()? {
        "yes" => true,
        "no" => false,
        _ => return None,
    };
    let is_said = |word: &str| question.has(word) || is_in(FILLER, word);
    words.all(is_said).then_some(yes)
}

/// The option that says `yes` or no, when the form offers 1 plain yes, 1 plain no and nothing else.
fn plain(question: &Said, options: &[String], yes: bool) -> Option<Fill> {
    let says_more = |option: &&String| !Said::new(option).holds_only(NEUTRAL);
    let offered: Vec<&String> = options.iter().filter(says_more).collect();
    let [first, second] = offered[..] else {
        return None;
    };
    match (yes_in(question, first)?, yes_in(question, second)?) {
        (one, other) if one == other => None,
        (one, _) if one == yes => Some(Fill::Pick(vec![first.clone()])),
        _ => Some(Fill::Pick(vec![second.clone()])),
    }
}

/// Whether a field asks for the country code of a phone number alone.
pub(super) fn is_phone_code(field: &Field) -> bool {
    Said::new(&field.label).is_any(&[
        "country phone code",
        "phone country code",
        "country code",
        "phone code",
    ])
}

fn has_phone_code(option: &str) -> bool {
    let code = option
        .rsplit_once('+')
        .map(|(_, code)| code.trim_end_matches(')'));
    code.is_some_and(|code| {
        !code.is_empty() && code.chars().all(|c| c.is_ascii_digit() || " -".contains(c))
    })
}

/// Puts an answer in the form that a field takes, or `None` when it takes none of it.
fn fitted(field: &Field, options: &[String], answer: Answer) -> Option<Fill> {
    let (text, want) = match answer {
        Answer::Say(text, want) => (text, want),
        Answer::Number(number) => (number.to_string(), Want::Number(f64::from(number))),
        Answer::When(when) => return month_and_year(field, options, when),
        Answer::Day(day) => (dated_text(field, day)?, Want::Named(String::new())),
    };
    if !options.is_empty() {
        let at = want.among(options)?;
        return Some(Fill::Pick(vec![options[at].clone()]));
    }
    match field.control {
        Control::Combobox | Control::Prompt | Control::Typeahead | Control::Menu
            if !text.is_empty() =>
        {
            Some(Fill::Search(text, want))
        }
        Control::Text | Control::LongText if !text.is_empty() => {
            let fits = field
                .limit
                .is_none_or(|limit| text.chars().count() <= limit);
            let is_number = text.parse::<f64>().is_ok();
            (fits && (field.kind != "number" || is_number)).then_some(Fill::Text(text))
        }
        Control::Checkbox => match text.as_str() {
            "Yes" => Some(Fill::Tick(true)),
            "No" => Some(Fill::Tick(false)),
            _ => None,
        },
        _ => None,
    }
}

/// The part of a resume's date that a field asks: the month, the year or both.
fn dated(field: &Field, place: &Said, when: When) -> Option<Answer> {
    let name = month_name(when.month.unwrap_or(1));
    if place.has("year") {
        return Some(Answer::Number(when.year));
    }
    if place.has("month") {
        let month = when.month?;
        let want = match field.kind == "number" || field.control == Control::Text {
            true => return Some(Answer::Number(month)),
            false => Want::Named(name.clone()),
        };
        return Some(Answer::Say(name, want));
    }
    Some(Answer::When(when))
}

fn month_and_year(field: &Field, options: &[String], when: When) -> Option<Fill> {
    if !options.is_empty() {
        let at = Want::Number(f64::from(when.year)).among(options)?;
        return Some(Fill::Pick(vec![options[at].clone()]));
    }
    let format = field.format.to_uppercase();
    let (year, month) = (when.year, when.month);
    let text = match (field.kind.as_str(), format.as_str()) {
        ("month", _) => format!("{year}-{:02}", month?),
        ("date", _) => format!("{year}-{:02}-01", month?),
        ("number", _) | (_, "YYYY") => year.to_string(),
        (_, "MM/DD/YYYY") => format!("{:02}/01/{year}", month?),
        (_, "DD/MM/YYYY") => format!("01/{:02}/{year}", month?),
        (_, "MM/YYYY") => format!("{:02}/{year}", month?),
        _ => match month {
            Some(month) => format!("{} {year}", month_name(month)),
            None => year.to_string(),
        },
    };
    Some(Fill::Text(text))
}

fn dated_text(field: &Field, [year, month, day]: [u32; 3]) -> Option<String> {
    if !matches!(
        field.control,
        Control::Text | Control::LongText | Control::Typeahead
    ) {
        return None;
    }
    match Said::new(&field.label).key() {
        "month" => return Some(format!("{month:02}")),
        "day" => return Some(format!("{day:02}")),
        "year" => return Some(year.to_string()),
        _ => {}
    }
    let format = field.format.to_uppercase();
    let in_us = ["MM/DD/YYYY", "PICK DATE...", "SELECT DATE"].contains(&format.as_str());
    Some(match field.kind.as_str() {
        "date" => format!("{year}-{month:02}-{day:02}"),
        "month" => format!("{year}-{month:02}"),
        "number" => return None,
        _ if in_us => format!("{month:02}/{day:02}/{year}"),
        _ if format == "DD/MM/YYYY" => format!("{day:02}/{month:02}/{year}"),
        _ if format == "YYYY-MM-DD" => format!("{year}-{month:02}-{day:02}"),
        _ => format!("{day} {} {year}", month_name(month)),
    })
}

/// Tenths of a number, with no digit that says nothing: 185 is "18.5", and 180 is "18".
fn tenths(count: u32) -> String {
    match count % 10 {
        0 => (count / 10).to_string(),
        rest => format!("{}.{rest}", count / 10),
    }
}

fn grouped(amount: u32) -> String {
    let digits = amount.to_string();
    let mut grouped = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// The number of a day, counted from 1970-01-01 in the Gregorian calendar.
fn number([year, month, day]: [u32; 3]) -> i64 {
    let (year, month, day) = (i64::from(year), i64::from(month), i64::from(day));
    let year = if month <= 2 { year - 1 } else { year };
    let of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    year * 365 + year / 4 - year / 100 + year / 400 + of_year - 719_468
}

fn later(from: [u32; 3], days: u32) -> [u32; 3] {
    let [mut year, mut month, mut day] = from;
    for _ in 0..days {
        let next = number([year, month, day]) + 1;
        let (after_year, after_month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        if number([after_year, after_month, 1]) == next {
            (year, month, day) = (after_year, after_month, 1);
        } else {
            day += 1;
        }
    }
    [year, month, day]
}

/// The options of a field that shows them all the time.
pub(super) fn shown(choices: &[Choice]) -> Vec<String> {
    choices.iter().map(|choice| choice.label.clone()).collect()
}

#[cfg(test)]
mod gate;
