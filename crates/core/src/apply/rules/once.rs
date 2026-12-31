//! What the app asks the candidate in its own words, so that 1 answer fits every form, and the facts
//! that an answer states (`coding-agent/specs/11-applier.md`, R11.46).

use findsyoujobs_store::applicant::Asking;
use findsyoujobs_store::apply::Kind;

use super::super::words::Said;
use super::{MONEY, OTHER_DOLLARS, RIGHT, SPONSOR, is_able};
use crate::applicant::{Facts, MOST_NOTICE_DAYS, Notice, RightToWork, WorkRight, day};
use crate::countries::{COUNTRIES, Country};
use crate::error::{CoreError, ErrorCode};

const MAY_WORK: &str = "May you work in this country?";
const RIGHTS: [(&str, RightToWork); 3] = [
    (
        "For any employer, with no visa from one",
        RightToWork::Unrestricted,
    ),
    (
        "Now, but I need a visa from the employer later",
        RightToWork::SponsorshipLater,
    ),
    (
        "Only with a visa from the employer",
        RightToWork::SponsorshipNow,
    ),
];
const NOTICE: &str = "How many days of notice must you give? Write 0 if you can start at once. If you gave notice already, write the date of your last working day, such as 2027-01-31.";
const NATIONALITY: &str = "What is your nationality?";
const INDIAN_COUNTS: [(&str, u32); 9] = [
    ("lpa", 100_000),
    ("lakh", 100_000),
    ("lakhs", 100_000),
    ("lac", 100_000),
    ("lacs", 100_000),
    ("l", 100_000),
    ("crore", 10_000_000),
    ("crores", 10_000_000),
    ("cr", 10_000_000),
];
const A_YEAR: [&str; 4] = ["a", "per", "year", "annum"];
/// An amount below this leaves out that it counts lakhs or thousands, as "50" does.
const LEAST_PAY_A_YEAR: u32 = 1_000;
/// Words that make a question on the right to work ask for more than that, or for the opposite.
const BESIDE_THE_RIGHT: [&str; 8] = [
    "visa",
    "visas",
    "permit",
    "permits",
    "need",
    "require",
    "unrestricted",
    "restrictions",
];

pub(super) fn once(asked: &str, answers: &[&str]) -> Asking {
    Asking {
        words: Said::new(asked).key().to_owned(),
        label: asked.to_owned(),
        kind: match answers.is_empty() {
            true => Kind::Text,
            false => Kind::Choice,
        },
        options: answers.iter().map(|&answer| answer.to_owned()).collect(),
        nth: 0,
    }
}

pub(super) fn right_to_work(country: &Country) -> Asking {
    let asked = format!("{MAY_WORK} ({})", country.name);
    once(&asked, &RIGHTS.map(|(label, _)| label))
}

pub(super) fn notice() -> Asking {
    once(NOTICE, &[])
}

pub(super) fn nationality() -> Asking {
    once(NATIONALITY, &[])
}

pub(super) fn yearly_pay(pay: Pay, currency: &str) -> Asking {
    let name = pay.name().to_lowercase();
    let asked = format!(
        "What is your {name} pay a year in {currency}, before tax? Write the number alone."
    );
    once(&asked, &[])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pay {
    Current,
    Expected,
}

impl Pay {
    pub fn name(self) -> &'static str {
        match self {
            Self::Current => "Current",
            Self::Expected => "Expected",
        }
    }
}

fn pay_asked(asking: &Asking) -> Option<&'static str> {
    let mut currencies = COUNTRIES.iter().map(|country| country.currency);
    currencies.find(|currency| {
        let is_it = |pay| yearly_pay(pay, currency).label == asking.label;
        is_it(Pay::Current) || is_it(Pay::Expected)
    })
}

pub(super) fn amount(answer: &str, currency: &str) -> Option<u32> {
    let answer = answer.to_lowercase();
    let is_digit = |c: char| c.is_ascii_digit();
    let (first, last) = (answer.find(is_digit)?, answer.rfind(is_digit)?);
    let (before, count, after) = (&answer[..first], &answer[first..=last], &answer[last + 1..]);
    let mut after: Vec<&str> = after.split_whitespace().collect();
    let in_lakhs = |(name, _): &&(&str, u32)| currency == "INR" && after.first() == Some(name);
    let unit = INDIAN_COUNTS.iter().find(in_lakhs).map(|(_, unit)| *unit);
    if unit.is_some() {
        after.remove(0);
    }
    let mut around = before.split_whitespace().chain(after);
    if !around.all(|word| is_name_of(currency, word) || A_YEAR.contains(&word)) {
        return None;
    }
    let (whole, part) = count.split_once('.').unwrap_or((count, ""));
    let groups: Vec<&str> = whole.split([',', ' ']).collect();
    if groups.len() > 1 && groups.last().is_some_and(|last| last.len() != 3) {
        return None;
    }
    let count: u32 = format!("{}{part}", groups.concat()).parse().ok()?;
    let parts = 10_u32.checked_pow(u32::try_from(part.len()).ok()?)?;
    let amount = count.checked_mul(unit.unwrap_or(1) / parts)?;
    (amount >= LEAST_PAY_A_YEAR).then_some(amount)
}

fn is_name_of(currency: &str, word: &str) -> bool {
    let is_other_dollar = OTHER_DOLLARS.contains(&currency);
    let sign_of = if is_other_dollar { "USD" } else { currency };
    let mut money = MONEY.iter().filter(|(code, _)| *code == sign_of);
    let is_name =
        |(_, [sign, one, many, _]): &(&str, [&str; 4])| [*sign, *one, *many].contains(&word);
    word == currency.to_lowercase() || money.any(is_name)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Permit {
    MayWork,
    MayWorkWithNoVisaFromAnEmployer,
    NeedsAVisaFromTheEmployer,
    SeveralThings,
}

impl Permit {
    /// `None` when the question asks for a status that Applicant details do not hold.
    pub fn asked_in(label: &Said) -> Option<Self> {
        let visa = label.place_of_first(&SPONSOR);
        let right = label.place_of_first(&RIGHT);
        let is_status = visa.or(right).is_none() && !is_able(label);
        if is_status || label.has_any(&["what", "comfortable"]) {
            return None;
        }
        let without = label.after_each("without");
        let not = label.after_each("not");
        let needs = |(_, next): &(usize, Said)| next.starts("need") || next.starts("require");
        let none = without.into_iter().chain(not.into_iter().filter(needs));
        let none = none.filter(|(_, next)| next.has_any(&SPONSOR));
        let none = none.map(|(at, _)| at).min();
        if none.is_some_and(|none| right.is_some_and(|at| at < none) || visa > Some(none)) {
            return Some(Self::MayWorkWithNoVisaFromAnEmployer);
        }
        Some(match (right, visa) {
            (Some(right), Some(visa)) if right < visa => Self::SeveralThings,
            (_, Some(_)) if label.place_of_last("are you") < visa => {
                Self::NeedsAVisaFromTheEmployer
            }
            (_, None) if !label.has_any(&BESIDE_THE_RIGHT) => Self::MayWork,
            _ => Self::SeveralThings,
        })
    }

    pub fn is_so(self, right: RightToWork) -> Option<bool> {
        match self {
            Self::MayWork => Some(right != RightToWork::SponsorshipNow),
            Self::MayWorkWithNoVisaFromAnEmployer => Some(right == RightToWork::Unrestricted),
            Self::NeedsAVisaFromTheEmployer => Some(right != RightToWork::Unrestricted),
            Self::SeveralThings => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum Fact {
    Right(WorkRight),
    Notice(Notice),
}

impl Fact {
    pub fn is_asked_by(asking: &Asking) -> bool {
        asking.label == NOTICE || country_asked(asking).is_some()
    }

    /// What the facts say to a question that asks for one of them.
    pub fn told(facts: &Facts, asking: &Asking) -> Option<String> {
        if asking.label == NOTICE {
            return match facts.notice.as_ref()? {
                Notice::Available => Some("0".to_owned()),
                Notice::Working { days } => days.map(|days| days.to_string()),
                Notice::Serving { last_day } => last_day.clone(),
            };
        }
        let right = facts.right_in(country_asked(asking)?)?;
        let (label, _) = RIGHTS.iter().find(|(_, one)| *one == right)?;
        Some((*label).to_owned())
    }

    pub fn stated(asking: &Asking, answer: &str) -> Result<Option<Self>, CoreError> {
        if let Some(country) = country_asked(asking) {
            let right = RIGHTS.iter().find(|(label, _)| *label == answer);
            let (_, right) = right.ok_or_else(|| {
                let detail = "the answer is none that the question offers";
                CoreError::new(ErrorCode::InvalidInput, detail)
            })?;
            return Ok(Some(Self::Right(WorkRight {
                country: country.code.to_owned(),
                right: Some(*right),
            })));
        }
        if let Some(currency) = pay_asked(asking) {
            let unclear = || {
                let detail = format!("the answer is not 1 amount a year in {currency}");
                CoreError::new(ErrorCode::PayUnclear, detail)
            };
            amount(answer, currency).ok_or_else(unclear)?;
        }
        if asking.label != NOTICE {
            return Ok(None);
        }
        let notice = notice_in(answer).ok_or_else(|| {
            let detail = format!(
                "the answer is neither 0 to {MOST_NOTICE_DAYS} days nor a date such as 2027-01-31"
            );
            CoreError::new(ErrorCode::NoticeUnclear, detail)
        })?;
        Ok(Some(Self::Notice(notice)))
    }
}

fn country_asked(asking: &Asking) -> Option<&'static Country> {
    let name = asking.label.strip_prefix(MAY_WORK)?.strip_prefix(" (")?;
    let name = name.strip_suffix(')')?;
    COUNTRIES.iter().find(|country| country.name == name)
}

impl Facts {
    pub(super) fn right_in(&self, country: &Country) -> Option<RightToWork> {
        let mut rights = self.work_rights.iter();
        rights.find(|right| right.country == country.code)?.right
    }

    pub(crate) fn with(mut self, fact: Fact) -> Self {
        match fact {
            Fact::Right(right) => {
                self.work_rights.retain(|one| one.country != right.country);
                self.work_rights.push(right);
            }
            Fact::Notice(notice) => self.notice = Some(notice),
        }
        self
    }
}

fn notice_in(answer: &str) -> Option<Notice> {
    if day(answer).is_some() {
        let last_day = Some(answer.to_owned());
        return Some(Notice::Serving { last_day });
    }
    let said = Said::new(answer);
    if said.is_any(&["0", "immediate", "immediately", "immediate joiner"]) {
        return Some(Notice::Available);
    }
    let words: Vec<&str> = said.each().collect();
    let (count, unit) = match words[..] {
        [count] => (count, 1),
        [count, _] => (count, said.unit()?),
        _ => return None,
    };
    let days = count.parse::<u32>().ok()?.checked_mul(unit)?;
    let days = u16::try_from(days)
        .ok()
        .filter(|days| *days <= MOST_NOTICE_DAYS)?;
    Some(match days {
        0 => Notice::Available,
        _ => Notice::Working { days: Some(days) },
    })
}

pub(super) fn asks_nationality(label: &Said) -> bool {
    let around = ["what", "is", "your", "please", "indicate", "nationality"];
    label.has("nationality") && label.is_only(&around)
}
