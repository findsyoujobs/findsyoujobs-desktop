//! What the app asks the candidate in its own words, so that 1 answer fits every form
//! (`coding-agent/specs/11-applier.md`, R11.4).

use findsyoujobs_store::applicant::Asking;
use findsyoujobs_store::apply::Kind;

use super::super::words::Said;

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
