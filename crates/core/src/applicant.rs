//! Applicant details: what forms ask that the resume does not say
//! (`coding-agent/specs/11-applier.md`, R11.1). The app never guesses a fact that is missing here.

#[cfg(feature = "schema")]
use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use findsyoujobs_docs::{About, about};
use findsyoujobs_store::applicant::{self, Question};
use findsyoujobs_store::apply::Kind;
use findsyoujobs_store::chats::Level;
use findsyoujobs_store::{Connection, StoreError, resume, settings as switches};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::app::{NoInput, NoOutput};
use crate::apply;
use crate::countries;
use crate::dispatch::{Caller, Ctx};
use crate::error::{CoreError, ErrorCode};
use crate::places::{self, Index};
use crate::prefs::PayFloor;
use crate::settings::stored;

const LONGEST_FACT: usize = 200;
const LONGEST_ANSWER: usize = 2_000;
const MOST_NOTICE_DAYS: u16 = 730;
/// A number in Niue has 4 digits.
const FEWEST_PHONE_DIGITS: usize = 4;
/// With its country code, by <https://www.itu.int/rec/T-REC-E.164>.
const MOST_PHONE_DIGITS: usize = 15;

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
    /// What forms asked that only the candidate can answer, those of the newest form first.
    pub questions: Vec<FormQuestion>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FormQuestion {
    pub key: String,
    /// The words of the form.
    pub label: String,
    pub kind: Kind,
    /// The answers the form offers, or empty when it takes any of its kind.
    pub options: Vec<String>,
    /// With 1 option on each line when it takes several.
    pub answer: Option<String>,
    /// The employers whose waiting form the app sends by itself when the user saves an answer here.
    pub sends: Vec<String>,
}

/// The output of `applicant.answer`.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Answered {
    pub applicant: Applicant,
    /// The employers whose form the app sends because of this answer, as of the write that kept it.
    pub sends: Vec<String>,
}

/// The input of `applicant.answer`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct AnswerQuestion {
    pub key: String,
    /// With 1 option on each line when the question takes several.
    pub answer: String,
}

/// The input of `applicant.change`: [`Facts`] with only those that change.
#[derive(Deserialize)]
pub struct ChangeFacts(serde_json::Map<String, serde_json::Value>);

#[cfg(feature = "schema")]
impl JsonSchema for ChangeFacts {
    fn schema_name() -> Cow<'static, str> {
        "ChangeFacts".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut facts = Facts::json_schema(generator);
        facts.remove("required");
        facts.insert(
            "description".to_owned(),
            "A fact it leaves out stays as it is.".into(),
        );
        facts
    }
}

/// The input of `applicant.draft`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct DraftAnswer {
    pub key: String,
    /// What stands in the field now, which may be nothing.
    pub draft: String,
}

impl Facts {
    /// What the resume says of the person.
    pub(crate) fn of_resume(about: &About, places: &Index) -> Self {
        let home = about.rest.iter().find_map(|line| places.home(line));
        let country = home.as_ref().map(|home| home.country.code.to_owned());
        let (city, region) = home.map_or((None, None), |home| (home.city, home.region));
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
            city: city.unwrap_or_default(),
            region: region.unwrap_or_default(),
            country: country.unwrap_or_default(),
            ..Self::default()
        }
    }

    /// These facts, with what `other` says where they say nothing. The city, the region and the country come from
    /// `other` together, and only when they are the same place.
    pub(crate) fn or(self, other: Self) -> Self {
        let or = |own: String, other: String| if own.is_empty() { other } else { own };
        let homes = [
            (&self.city, &other.city),
            (&self.region, &other.region),
            (&self.country, &other.country),
        ];
        let is_1_home = homes
            .iter()
            .all(|(own, other)| own.is_empty() || own == other);
        let (city, region, country) = match is_1_home {
            true => (other.city, other.region, other.country),
            false => (self.city, self.region, self.country),
        };
        Self {
            city,
            region,
            country,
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
            return Err(no_email());
        }
        if !self.phone.is_empty() && !is_phone(&self.phone) {
            return Err(no_phone());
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

/// Whether a text is 1 phone number of any country, with or without its country code. Letters or a
/// `#` start its extension.
fn is_phone(text: &str) -> bool {
    let number = text.split(|c: char| c.is_alphabetic() || c == '#').next();
    let digits = number.unwrap_or_default().chars();
    let digits = digits.filter(char::is_ascii_digit).count();
    (FEWEST_PHONE_DIGITS..=MOST_PHONE_DIGITS).contains(&digits)
}

fn no_email() -> CoreError {
    CoreError::new(ErrorCode::EmailInvalid, "the email is not 1 address")
}

fn no_phone() -> CoreError {
    let detail = format!(
        "the phone has not {FEWEST_PHONE_DIGITS} to {MOST_PHONE_DIGITS} digits before an extension"
    );
    CoreError::new(ErrorCode::PhoneInvalid, detail)
}

pub(crate) fn contact_problem(contact: &str) -> Option<CoreError> {
    match contact.contains('@') {
        true => (!is_email(contact)).then(no_email),
        false => (!contact.is_empty() && !is_phone(contact)).then(no_phone),
    }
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
    let read = |db: &_| {
        let questions = applicant::questions(db)?.into_iter().map(|question| {
            let sends = apply::sends(db, &question.key, None)?;
            Ok((question, sends))
        });
        Ok((
            read(db)?,
            questions.collect::<Result<Vec<_>, StoreError>>()?,
        ))
    };
    let ((facts, about), questions) = ctx.store.read(read).await?;
    let places = places::index().await?;
    let of_resume = about.map(|about| Facts::of_resume(&about, places));
    Ok(Applicant {
        facts: saved(facts)?,
        from_resume: of_resume.unwrap_or_default(),
        questions: questions
            .into_iter()
            .map(|(question, sends)| FormQuestion::of(question, sends))
            .collect(),
    })
}

impl FormQuestion {
    pub(crate) fn of(question: Question, sends: Vec<String>) -> Self {
        Self {
            key: question.key,
            label: question.asking.label,
            kind: question.asking.kind,
            options: question.asking.options,
            answer: question.answer,
            sends,
        }
    }
}

/// Replaces every fact.
pub async fn save(ctx: Ctx, input: Facts) -> Result<Applicant, CoreError> {
    let facts = serde_json::json!(input.checked()?);
    ctx.store
        .write(move |db| applicant::save(db, &facts))
        .await?;
    get(ctx, NoInput {}).await
}

/// Replaces the facts that `input` names, with the checks of [`save`], and leaves every other as it is.
pub async fn change(ctx: Ctx, input: ChangeFacts) -> Result<Applicant, CoreError> {
    let mut facts = serde_json::json!(saved(ctx.store.read(applicant::facts).await?)?);
    for (name, fact) in input.0 {
        facts[name] = fact;
    }
    let bad = |error: serde_json::Error| CoreError::new(ErrorCode::InvalidInput, error.to_string());
    save(ctx, serde_json::from_value(facts).map_err(bad)?).await
}

/// Keeps the candidate's answer to a question of a form, and in the same write queues every form that
/// waited for this answer alone. Every later form that asks the same gets it. An answer that Casey
/// brings sends a form only when Casey may apply by itself (R13.6, R13.18).
pub async fn answer(ctx: Ctx, input: AnswerQuestion) -> Result<Answered, CoreError> {
    let answer = input.answer.trim().to_owned();
    if answer.is_empty() || answer.chars().count() > LONGEST_ANSWER {
        let detail = format!("an answer has 1 to {LONGEST_ANSWER} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let key = input.key.clone();
    if !ctx
        .store
        .read(move |db| applicant::is_asked(db, &key))
        .await?
    {
        return Err(CoreError::new(ErrorCode::UnknownQuestion, input.key));
    }
    let may_send = match &ctx.caller {
        Caller::User => true,
        Caller::Agent(turn) => {
            turn.level == Level::Autopilot && ctx.store.read(switches::get).await?.autopilot_apply
        }
    };
    let now = ctx.clock.now();
    let sends = Arc::new(OnceLock::new());
    let told = Arc::clone(&sends);
    let keep = move |db: &_| {
        applicant::answer(db, &input.key, &answer, now)?;
        let (companies, forms) = apply::answered(db, &input.key, may_send)?;
        told.get_or_init(|| companies);
        Ok(forms)
    };
    ctx.runner
        .submit_batch(apply::KIND, &ctx.caller, keep)
        .await?;
    Ok(Answered {
        applicant: get(ctx, NoInput {}).await?,
        sends: sends.get().cloned().unwrap_or_default(),
    })
}

/// Keeps what the candidate types as an answer, before they save it. It sends no form, and no form gets it.
pub async fn draft(ctx: Ctx, input: DraftAnswer) -> Result<NoOutput, CoreError> {
    if input.draft.chars().count() > LONGEST_ANSWER {
        let detail = format!("an answer has at most {LONGEST_ANSWER} characters");
        return Err(CoreError::new(ErrorCode::InvalidInput, detail));
    }
    let key = input.key.clone();
    let keep = move |db: &_| applicant::draft(db, &input.key, &input.draft);
    match ctx.store.write(keep).await? {
        true => Ok(NoOutput {}),
        false => Err(CoreError::new(ErrorCode::UnknownQuestion, key)),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_home_comes_whole_from_the_resume_or_from_what_the_candidate_saved() {
        let home = |city: &str, region: &str, country: &str| Facts {
            city: city.to_owned(),
            region: region.to_owned(),
            country: country.to_owned(),
            ..Facts::default()
        };
        let resume = home("Pune", "Maharashtra", "IN");
        for (own, whole) in [
            (home("", "", ""), &resume),
            (home("", "", "IN"), &resume),
            (home("Pune", "", ""), &resume),
            (home("Mumbai", "", "IN"), &home("Mumbai", "", "IN")),
            (home("", "", "US"), &home("", "", "US")),
            (home("", "Karnataka", ""), &home("", "Karnataka", "")),
        ] {
            assert_eq!(json!(own.or(resume.clone())), json!(whole));
        }
        let own = home("Mumbai", "", "IN");
        assert_eq!(json!(own.clone().or(Facts::default())), json!(own));
    }
}
