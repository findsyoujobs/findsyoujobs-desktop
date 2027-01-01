//! What a rule says to each question on a right to work, a visa, a notice, a start and a pay that live
//! forms asked, and to each wording that a check of these rules made (`fixtures/apply/PROVENANCE.md`).

use super::super::form::Control;
use super::once::once;
use super::tests::{answered, field, me, says};
use super::*;
use crate::applicant::WorkRight;
use crate::prefs::PayFloor;

const QUESTIONS: &str = include_str!("../../../../../fixtures/apply/questions.txt");
const RIGHTS: [RightToWork; 3] = [
    RightToWork::Unrestricted,
    RightToWork::SponsorshipLater,
    RightToWork::SponsorshipNow,
];

/// A candidate in India who told the app nothing, for a job there.
fn new_at(company: &str) -> Me {
    let mut me = me(None, "IN");
    me.facts.work_rights.clear();
    me.facts.country = "IN".to_owned();
    me.company = company.to_owned();
    me
}

/// The same candidate with every fact, and with the same right to work in every country.
fn known_at(company: &str, right: RightToWork) -> Me {
    let mut me = new_at(company);
    let rights = COUNTRIES.iter().map(|country| WorkRight {
        country: country.code.to_owned(),
        right: Some(right),
    });
    me.facts.work_rights = rights.collect();
    me.facts.notice = Some(Notice::Working { days: Some(45) });
    me.facts.current_pay = Some(PayFloor {
        amount: 2_400_000,
        currency: "INR".to_owned(),
    });
    me.floor = Some((4_800_000, "INR".to_owned()));
    me.learned = vec![answered(once("What is your nationality?", &[]), "Indian")];
    me
}

/// What a rule says to a candidate who told nothing, and then to 1 with each of the 3 rights to work.
/// 1 answer stands for 3 that are the same.
fn outcome(company: &str, offered: &str, label: &str) -> [String; 2] {
    let options: Vec<&str> = match offered {
        "" | "1 box" => Vec::new(),
        _ => offered.split(" | ").collect(),
    };
    let control = match (offered, options.is_empty()) {
        ("1 box", _) => Control::Checkbox,
        (_, true) => Control::Text,
        (_, false) => Control::Radio,
    };
    let field = field(label, control, true);
    let new = says(&new_at(company), &field, &options);
    let mut known = RIGHTS.map(|right| says(&known_at(company, right), &field, &options));
    let is_same = known.iter().all(|one| *one == known[0]);
    let known = match is_same {
        true => std::mem::take(&mut known[0]),
        false => known.join(" / "),
    };
    [new, known]
}

#[test]
fn r11_47_a_rule_answers_only_the_questions_that_it_reads_whole() -> Result<(), String> {
    let (mut wrong, mut of_forms, mut by_rule) = (Vec::new(), 0, 0);
    for line in QUESTIONS.lines() {
        let cells: Vec<&str> = line.split('\t').collect();
        let [source, company, offered, new, known, label] = cells[..] else {
            return Err(line.to_owned());
        };
        let said = outcome(company, offered, label);
        if said != [new, known] {
            wrong.push(format!("{label} [{offered}]\n  {said:?}"));
        }
        let is_by_rule = !["asks a model", "asks the candidate"].contains(&known);
        of_forms += u32::from(source != "check");
        by_rule += u32::from(source != "check" && is_by_rule);
    }
    println!("rules answer {by_rule} of {of_forms} questions of live forms");
    let wrong = (!wrong.is_empty()).then(|| wrong.join("\n"));
    assert_eq!(wrong, None);
    Ok(())
}
