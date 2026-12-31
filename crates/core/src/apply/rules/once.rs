//! What the app asks the candidate in its own words, so that 1 answer fits every form, and the facts
//! that an answer states (`coding-agent/specs/11-applier.md`, R11.46).

use findsyoujobs_store::applicant::{Asking, Question};
use findsyoujobs_store::apply::Kind;

use super::super::words::Said;
use super::{
    PAY, RIGHT, SPONSOR, asks_current_and_expected_pay, asks_notice_period, countries_in, is_able,
};
use crate::applicant::{Facts, MOST_NOTICE_DAYS, Notice, RightToWork, WorkRight, day};
use crate::countries::{COUNTRIES, Country};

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
const RUPEES_IN_A_LAKH: u32 = 100_000;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Permit {
    MayWork,
    MayWorkWithNoVisaFromAnEmployer,
    NeedsAVisaFromTheEmployer,
}

impl Permit {
    pub fn asked_first_in(label: &Said) -> Option<Self> {
        if label.has_any(&["what", "comfortable"]) {
            return None;
        }
        let visa = label.place_of_first(&SPONSOR);
        let right = label.place_of_first(&RIGHT);
        if visa.is_some() && label.has_any(&["without", "not require", "not need"]) {
            return Some(Self::MayWorkWithNoVisaFromAnEmployer);
        }
        match (right, visa) {
            (Some(right), Some(visa)) if right < visa => Some(Self::MayWork),
            (_, Some(_)) => Some(Self::NeedsAVisaFromTheEmployer),
            (Some(_), None) => Some(Self::MayWork),
            (None, None) => is_able(label).then_some(Self::MayWork),
        }
    }

    pub fn is_so(self, right: RightToWork) -> bool {
        match self {
            Self::MayWork => right != RightToWork::SponsorshipNow,
            Self::MayWorkWithNoVisaFromAnEmployer => right == RightToWork::Unrestricted,
            Self::NeedsAVisaFromTheEmployer => right != RightToWork::Unrestricted,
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

    pub fn stated(asking: &Asking, answer: &str) -> Result<Option<Self>, String> {
        if let Some(country) = country_asked(asking) {
            let right = RIGHTS.iter().find(|(label, _)| *label == answer);
            let (_, right) = right.ok_or("the answer is none that the question offers")?;
            return Ok(Some(Self::Right(WorkRight {
                country: country.code.to_owned(),
                right: Some(*right),
            })));
        }
        if asking.label != NOTICE {
            return Ok(None);
        }
        let notice = notice_in(answer, Some(1)).ok_or_else(|| {
            format!(
                "the answer is neither 0 to {MOST_NOTICE_DAYS} days nor a date such as 2027-01-31"
            )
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

    pub(crate) fn or_from_answers(self, learned: &[Question]) -> Self {
        let work_rights = match self.work_rights.is_empty() {
            true => rights_told(learned),
            false => self.work_rights,
        };
        let notice = self.notice.or_else(|| same_from_all(notices_told(learned)));
        Self {
            work_rights,
            notice,
            ..self
        }
    }
}

fn same_from_all<T: PartialEq>(mut said: impl Iterator<Item = T>) -> Option<T> {
    let first = said.next()?;
    said.all(|one| one == first).then_some(first)
}

fn told(learned: &[Question]) -> impl Iterator<Item = (Said, &str)> {
    learned.iter().filter_map(|one| {
        let answer = one.answer.as_deref()?;
        Some((Said::new(&one.asking.label), answer))
    })
}

fn rights_told(learned: &[Question]) -> Vec<WorkRight> {
    let said: Vec<_> = told(learned).filter_map(permit_told).collect();
    let rights = COUNTRIES.iter().filter_map(|country| {
        let says = |permit: Permit| {
            let of = said
                .iter()
                .filter(|(of, asked, _)| (*of, *asked) == (country.code, permit));
            let mut of = of.map(|(_, _, yes)| *yes);
            let first = of.next();
            of.all(|yes| Some(yes) == first).then_some(first)
        };
        let right = match (
            says(Permit::MayWork)?,
            says(Permit::MayWorkWithNoVisaFromAnEmployer)?,
            says(Permit::NeedsAVisaFromTheEmployer)?,
        ) {
            (Some(true) | None, Some(true), Some(false) | None)
            | (Some(true), None, Some(false)) => RightToWork::Unrestricted,
            (Some(true), None | Some(false), Some(true)) => RightToWork::SponsorshipLater,
            (Some(false), None | Some(false), Some(true) | None) => RightToWork::SponsorshipNow,
            _ => return None,
        };
        Some(WorkRight {
            country: country.code.to_owned(),
            right: Some(right),
        })
    });
    rights.collect()
}

fn permit_told((label, answer): (Said, &str)) -> Option<(&'static str, Permit, bool)> {
    let yes = match answer.to_lowercase().as_str() {
        "yes" => true,
        "no" => false,
        _ => return None,
    };
    let [country] = countries_in(&label)[..] else {
        return None;
    };
    let permit = Permit::asked_first_in(&label)?;
    let is_clear = permit != Permit::NeedsAVisaFromTheEmployer
        || !label.has("are you") && (yes || label.has("future"));
    is_clear.then_some((country.code, permit, yes))
}

fn notices_told(learned: &[Question]) -> impl Iterator<Item = Notice> {
    let asked =
        told(learned).filter(|(label, _)| asks_notice_period(label) && !label.has_any(&PAY));
    asked.filter_map(|(label, answer)| notice_in(answer, label.unit()))
}

fn notice_in(answer: &str, days_in_a_bare_1: Option<u32>) -> Option<Notice> {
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
        [count] => (count, days_in_a_bare_1?),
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

pub(super) fn pay_told(learned: &[Question], pay: Pay, currency: &str) -> Option<u32> {
    let asked = told(learned).filter(|(label, _)| {
        label.has_any(&PAY)
            && asks_current_and_expected_pay(label) == [pay == Pay::Current, pay == Pay::Expected]
    });
    same_from_all(asked.filter_map(|(_, answer)| lakhs(answer.strip_prefix(currency)?)))
}

pub(super) fn lakhs(amount: &str) -> Option<u32> {
    let count = amount.trim().strip_suffix("LPA")?.trim_end();
    count.parse::<u32>().ok()?.checked_mul(RUPEES_IN_A_LAKH)
}

pub(super) fn asks_nationality(label: &Said) -> bool {
    let around = ["what", "is", "your", "please", "indicate", "nationality"];
    label.has("nationality") && label.is_only(&around)
}

pub(super) fn nationality_told(learned: &[Question]) -> Option<&str> {
    let typed = learned.iter().filter(|one| one.asking.options.is_empty());
    let typed = typed.filter(|one| asks_nationality(&Said::new(&one.asking.label)));
    same_from_all(typed.filter_map(|one| one.answer.as_deref()))
}
