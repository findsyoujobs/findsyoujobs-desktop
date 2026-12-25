//! Applicant details: what forms ask that the resume does not say
//! (`coding-agent/specs/11-applier.md`, R11.1). The app never guesses a fact that is missing here.

use findsyoujobs_docs::{About, about};
use findsyoujobs_store::applicant::{self, Question};
use findsyoujobs_store::{Connection, StoreError, resume};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use url::Url;

use crate::app::NoInput;
use crate::countries;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::prefs::PayFloor;
use crate::settings::stored;

const LONGEST_FACT: usize = 200;
const LONGEST_ANSWER: usize = 2_000;
const MOST_NOTICE_DAYS: u16 = 730;
/// A number in Niue has 4 digits.
const FEWEST_PHONE_DIGITS: usize = 4;
/// With its country code, by <https://www.itu.int/rec/T-REC-E.164>.
const MOST_PHONE_DIGITS: usize = 15;
/// What stands before a country code in the place of `+`.
const EXIT_CODES: [&str; 2] = ["011", "00"];
/// The zeros of other digits: Arabic, Persian, Devanagari, Bengali, Gurmukhi, Gujarati, Tamil, Telugu,
/// Kannada, Malayalam and Thai.
const ZEROS: &str = "\u{660}\u{6f0}\u{966}\u{9e6}\u{a66}\u{ae6}\u{be6}\u{c66}\u{ce6}\u{d66}\u{e50}";
/// Words before a phone number that are no part of it.
const PHONE_NAMES: &str = "mobile|phone|telephone|tel|cell|mob|ph|whatsapp|no|number";
/// The `!` in the width of a Japanese letter. The signs up to `~` follow it in the same order.
const WIDE: char = '\u{ff01}';

/// The start of the key that a question about the right to work in a country has. The code of the
/// country ends it in capitals, which the key of no question of a form holds.
pub(crate) const RIGHT_KEY: &str = "right to work in ";

/// Whether the candidate may work in a country.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum RightToWork {
    /// They may work there for any employer, with no visa from one.
    Unrestricted,
    /// They may work there now, and need a visa from the employer later.
    SponsorshipLater,
    /// They need a visa from the employer to start.
    SponsorshipNow,
}

pub(crate) const RIGHTS: [RightToWork; 3] = {
    use RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
    [Unrestricted, SponsorshipLater, SponsorshipNow]
};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", schemars(extend("required" = ["country", "right"])))]
pub struct WorkRight {
    /// ISO 3166-1 alpha-2.
    pub country: String,
    /// Null until the candidate says it.
    pub right: Option<RightToWork>,
}

/// When the candidate can leave the job they have.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Notice {
    /// They have no job, so they can start now.
    Available,
    /// They have a job, and leave it this many days after they say so.
    #[cfg_attr(feature = "schema", schemars(extend("required" = ["type", "days"])))]
    Working {
        /// Null until the candidate says it.
        #[cfg_attr(feature = "schema", schemars(range(max = MOST_NOTICE_DAYS)))]
        days: Option<u16>,
    },
    /// They said so already.
    #[cfg_attr(feature = "schema", schemars(extend("required" = ["type", "last_day"])))]
    Serving {
        /// Such as `2027-01-31`. Null until the candidate says it.
        last_day: Option<String>,
    },
}

/// The candidate's facts. An empty text and a null say that the app does not know.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", schemars(extend("required" = [
    "first_name", "last_name", "preferred_name", "email", "phone", "street", "city", "region",
    "postal_code", "country", "linkedin", "github", "website", "work_rights", "notice",
    "current_pay"
])))]
pub struct Facts {
    pub first_name: String,
    pub last_name: String,
    pub preferred_name: String,
    pub email: String,
    /// With its country code, such as `+91 98765 43210`.
    pub phone: String,
    pub street: String,
    pub city: String,
    /// A state or a province.
    pub region: String,
    pub postal_code: String,
    /// ISO 3166-1 alpha-2.
    pub country: String,
    pub linkedin: String,
    pub github: String,
    pub website: String,
    pub work_rights: Vec<WorkRight>,
    pub notice: Option<Notice>,
    /// The pay a year in the job they have.
    pub current_pay: Option<PayFloor>,
}

/// The output of `applicant.get`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Applicant {
    pub facts: Facts,
    /// What the resume says. A form gets it where `facts` says nothing.
    pub from_resume: Facts,
    /// What forms asked that only the candidate can answer, the ones with no answer first.
    pub questions: Vec<FormQuestion>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FormQuestion {
    pub key: String,
    /// The words of the form.
    pub label: String,
    /// The answers the form offers, or empty when it takes any text.
    pub options: Vec<String>,
    pub answer: Option<String>,
    /// The application that waits for it.
    pub application_id: Option<String>,
    /// ISO 3166-1 alpha-2, when it asks if they may work there. Each option is then a [`RightToWork`].
    pub country: Option<String>,
}

/// The input of `applicant.answer`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AnswerQuestion {
    pub key: String,
    pub answer: String,
}

impl Facts {
    pub(crate) fn right_in(&self, country: &str) -> Option<RightToWork> {
        let mut rights = self.work_rights.iter();
        rights.find(|right| right.country == country)?.right
    }

    /// What the resume says of the person.
    pub(crate) fn of_resume(about: &About) -> Self {
        let link = |host: &str| {
            let of = about.links.iter().find(|link| link.contains(host));
            of.map(|link| with_scheme(link)).unwrap_or_default()
        };
        let name = about.name.clone().unwrap_or_default();
        let (first, last) = name.rsplit_once(' ').unwrap_or((&name, ""));
        let is_own =
            |link: &&String| !link.contains("linkedin.com") && !link.contains("github.com");
        Self {
            first_name: first.to_owned(),
            last_name: last.to_owned(),
            email: about.email.clone().unwrap_or_default(),
            phone: about.phone.clone().unwrap_or_default(),
            linkedin: link("linkedin.com"),
            github: link("github.com"),
            website: about
                .links
                .iter()
                .find(is_own)
                .map(|link| with_scheme(link))
                .unwrap_or_default(),
            ..Self::default()
        }
    }

    /// These facts, with what `other` says where they say nothing.
    pub(crate) fn or(self, other: Self) -> Self {
        let or = |own: String, other: String| if own.is_empty() { other } else { own };
        Self {
            first_name: or(self.first_name, other.first_name),
            last_name: or(self.last_name, other.last_name),
            email: or(self.email, other.email),
            phone: or(self.phone, other.phone),
            linkedin: or(self.linkedin, other.linkedin),
            github: or(self.github, other.github),
            website: or(self.website, other.website),
            ..self
        }
    }

    fn checked(mut self) -> Result<Self, CoreError> {
        let refused = |detail: String| Err(CoreError::new(ErrorCode::InvalidInput, detail));
        for (name, fact) in [
            ("first_name", &mut self.first_name),
            ("last_name", &mut self.last_name),
            ("preferred_name", &mut self.preferred_name),
            ("email", &mut self.email),
            ("phone", &mut self.phone),
            ("street", &mut self.street),
            ("city", &mut self.city),
            ("region", &mut self.region),
            ("postal_code", &mut self.postal_code),
            ("country", &mut self.country),
            ("linkedin", &mut self.linkedin),
            ("github", &mut self.github),
            ("website", &mut self.website),
        ] {
            *fact = fact.split_whitespace().collect::<Vec<_>>().join(" ");
            if fact.chars().count() > LONGEST_FACT {
                return refused(format!("{name} has over {LONGEST_FACT} characters"));
            }
        }
        if !self.email.is_empty() && !is_email(&self.email) {
            let detail = "the email is not 1 address";
            return Err(CoreError::new(ErrorCode::EmailInvalid, detail));
        }
        let has_phone = !self.phone.is_empty();
        self.phone = plain_phone(&self.phone);
        if has_phone && !is_phone(&self.phone) {
            let detail = format!(
                "the phone has not {FEWEST_PHONE_DIGITS} to {MOST_PHONE_DIGITS} digits before an extension"
            );
            return Err(CoreError::new(ErrorCode::PhoneInvalid, detail));
        }
        for (name, link) in [
            ("linkedin", &mut self.linkedin),
            ("github", &mut self.github),
            ("website", &mut self.website),
        ] {
            if link.is_empty() {
                continue;
            }
            *link = with_scheme(link);
            if !is_web_link(link) {
                let detail = format!("{name} is no link to a web page");
                return Err(CoreError::new(ErrorCode::NotAWebLink, detail));
            }
        }
        let codes = self.work_rights.iter().map(|right| &right.country);
        for code in codes.chain([&self.country]).filter(|code| !code.is_empty()) {
            countries::find(code)?;
        }
        let mut named: Vec<&String> = self
            .work_rights
            .iter()
            .map(|right| &right.country)
            .collect();
        named.sort_unstable();
        if named.windows(2).any(|two| two[0] == two[1]) {
            return refused("work_rights names a country twice".to_owned());
        }
        match &self.notice {
            Some(Notice::Working { days: Some(days) }) if *days > MOST_NOTICE_DAYS => {
                return refused(format!("the notice is over {MOST_NOTICE_DAYS} days"));
            }
            Some(Notice::Serving {
                last_day: Some(last_day),
            }) if day(last_day).is_none() => {
                return refused("last_day is no date such as 2027-01-31".to_owned());
            }
            _ => {}
        }
        Ok(self)
    }
}

fn is_domain(text: &str) -> bool {
    text.contains('.') && text.split('.').all(|part| !part.is_empty())
}

fn is_email(text: &str) -> bool {
    text.split_once('@').is_some_and(|(name, domain)| {
        !name.is_empty() && is_domain(domain) && !domain.contains('@') && !text.contains(' ')
    })
}

/// A phone number in the digits and signs that a form can read, with no name before it, such as "Tel:"
/// or "Mobile".
fn plain_phone(text: &str) -> String {
    let plain = |c: char| {
        let digits = ZEROS.chars().flat_map(|zero| ('0'..='9').zip(zero..));
        let mut alike = digits.chain(('!'..='~').zip(WIDE..));
        alike.find(|(_, other)| *other == c).map_or(c, |one| one.0)
    };
    let text: String = text.chars().map(plain).collect();
    let phone = match text.split_once(':') {
        Some((name, phone)) if !name.contains(|c: char| c.is_ascii_digit()) => phone,
        _ => &text,
    };
    let is_name = |word: &&str| {
        let word = word.trim_end_matches('.').to_lowercase();
        PHONE_NAMES.split('|').any(|name| name == word)
    };
    let words = phone.split_whitespace().skip_while(is_name);
    words.collect::<Vec<_>>().join(" ")
}

/// Whether a text is 1 phone number of any country, with or without its country code. Letters or a
/// `#` start its extension.
fn is_phone(text: &str) -> bool {
    let number = text.split(|c: char| c.is_alphabetic() || c == '#').next();
    let digits = number.unwrap_or_default().chars();
    let digits: String = digits.filter(char::is_ascii_digit).collect();
    let exit = EXIT_CODES.iter().find(|code| digits.starts_with(**code));
    let most = MOST_PHONE_DIGITS + exit.map_or(0, |code| code.len());
    (FEWEST_PHONE_DIGITS..=most).contains(&digits.len())
}

fn is_web_link(link: &str) -> bool {
    Url::parse(link).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.domain().is_some_and(is_domain)
            && url.username().is_empty()
            && url.password().is_none()
            && !link.contains(' ')
    })
}

/// The year, the month and the day of a text such as `2027-01-31`.
pub(crate) fn day(text: &str) -> Option<[u32; 3]> {
    let parts: Vec<u32> = text
        .split('-')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    let [year, month, day] = parts[..] else {
        return None;
    };
    let is_day = (1970..=2200).contains(&year) && (1..=12).contains(&month);
    (is_day && (1..=31).contains(&day)).then_some([year, month, day])
}

fn with_scheme(link: &str) -> String {
    if link.contains("://") {
        link.to_owned()
    } else {
        format!("https://{link}")
    }
}

/// The country whose right to work the question with this key asks.
pub(crate) fn country_of_right(key: &str) -> Option<&str> {
    let code = key.strip_prefix(RIGHT_KEY)?;
    countries::find(code).is_ok().then_some(code)
}

/// The facts the candidate saved, and those of their resume.
pub(crate) fn read(
    db: &Connection,
) -> Result<(Option<serde_json::Value>, Option<About>), StoreError> {
    let resume = resume::get(db)?;
    let about = resume.map(|resume| about(&resume.source.markdown));
    Ok((applicant::facts(db)?, about))
}

pub(crate) fn saved(facts: Option<serde_json::Value>) -> Result<Facts, CoreError> {
    facts.map_or(Ok(Facts::default()), |facts| stored("facts", facts))
}

pub async fn get(ctx: Ctx, _input: NoInput) -> Result<Applicant, CoreError> {
    let read = |db: &_| Ok((read(db)?, applicant::questions(db)?));
    let ((facts, about), questions) = ctx.store.read(read).await?;
    let facts = saved(facts)?;
    let read = |question| FormQuestion::of(question, &facts);
    let questions = questions.into_iter().map(read);
    let mut questions: Vec<FormQuestion> = questions.collect::<Result<_, _>>()?;
    questions.sort_by_key(|question| question.answer.is_some());
    Ok(Applicant {
        facts,
        from_resume: about.map_or(Facts::default(), |about| Facts::of_resume(&about)),
        questions,
    })
}

impl FormQuestion {
    fn of(question: Question, facts: &Facts) -> Result<Self, CoreError> {
        let country = country_of_right(&question.key).map(str::to_owned);
        let known = |country: &String| {
            let right = json!(facts.right_in(country));
            right.as_str().map(str::to_owned)
        };
        Ok(Self {
            key: question.key,
            label: question.label,
            options: stored("options", question.options)?,
            answer: country.as_ref().map_or(question.answer, known),
            application_id: question.application_id,
            country,
        })
    }
}

/// Replaces every fact.
pub async fn save(ctx: Ctx, input: Facts) -> Result<Applicant, CoreError> {
    let facts = json!(input.checked()?);
    ctx.store
        .write(move |db| applicant::save(db, &facts))
        .await?;
    get(ctx, NoInput {}).await
}

/// Makes an answer about the right to work in `country` a fact, or says `false` when no form asked it.
fn keep_right(db: &Connection, country: &str, answer: &str) -> Result<bool, CoreError> {
    let refused =
        |error: serde_json::Error| CoreError::new(ErrorCode::InvalidInput, error.to_string());
    let right = serde_json::from_value(json!(answer)).map_err(refused)?;
    let questions = applicant::questions(db)?;
    let mut asked = questions.iter().map(|one| country_of_right(&one.key));
    if !asked.any(|one| one == Some(country)) {
        return Ok(false);
    }
    let mut facts = saved(applicant::facts(db)?)?;
    facts.work_rights.retain(|one| one.country != country);
    facts.work_rights.push(WorkRight {
        country: country.to_owned(),
        right: Some(right),
    });
    applicant::save(db, &json!(facts))?;
    Ok(true)
}

/// Keeps the candidate's answer to a question of a form. Every later form that asks the same gets it.
pub async fn answer(ctx: Ctx, input: AnswerQuestion) -> Result<Applicant, CoreError> {
    let answer = input.answer.trim().to_owned();
    if answer.is_empty() || answer.chars().count() > LONGEST_ANSWER {
        let detail = format!("an answer has 1 to {LONGEST_ANSWER} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let (key, now) = (input.key.clone(), ctx.clock.now());
    let keep = move |db: &_| match country_of_right(&key) {
        Some(country) => Ok(keep_right(db, country, &answer)),
        None => applicant::answer(db, &key, &answer, now).map(Ok),
    };
    if !ctx.store.write(keep).await?? {
        return Err(CoreError::new(ErrorCode::UnknownQuestion, input.key));
    }
    get(ctx, NoInput {}).await
}
