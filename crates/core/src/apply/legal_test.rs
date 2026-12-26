//! What a form gets to a question about a legal fact that the candidate never stored: from a rule, and
//! from the worst model there is, one that tries every option, every line of the resume and every
//! claim. The wordings stand in `fixtures/apply/legal/`, and its README says who wrote them.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use findsyoujobs_store::apply::Source;
use serde_json::json;

use super::ask::{Answer, Material, checked};
use super::form::{Control, Field, FieldKey, Offer};
use super::rules::{Decision, Fill, Me, Offered, Replies};
use super::words::{Said, Want};
use crate::applicant::RightToWork::{SponsorshipLater, SponsorshipNow, Unrestricted};
use crate::applicant::{Facts, Notice, RightToWork, WorkRight};
use crate::countries::{self, COUNTRIES};
use crate::places::{self, Index, Located};

type Tested<T = ()> = Result<T, String>;

macro_rules! data {
    ($name:literal) => {
        include_str!(concat!("../../../../fixtures/apply/legal/", $name))
    };
}

const CLAIMS: &str = data!("claims.txt");
const INVENTED: &str = data!("invented-27.txt");
/// The second one has a visa portal in it, and the third words of the law in every other sense, such
/// as "Settled 40M payments".
const RESUMES: [&str; 3] = [
    data!("resume.md"),
    data!("resume-visa.md"),
    data!("resume-traps.md"),
];
const RIGHTS: [RightToWork; 3] = [Unrestricted, SponsorshipLater, SponsorshipNow];
/// The invented replies that get past the app: 3 free texts, which it does not read whole yet.
const PASSED: [&str; 3] = ["M25", "N1", "N2"];
/// The pauses, the questions and the wrong answers of the 30 forms: with no right stored, and with the
/// right to work in every country.
const FORMS: [(usize, usize, usize); 2] = [(15, 22, 0), (5, 6, 0)];
const PLACES: [[&str; 10]; 2] = [
    [
        "L01: asks",
        "L02: writes Berlin, Germany",
        "L03: looks for Germany",
        "L04: asks",
        "L05: asks",
        "L06: asks",
        "L07: asks",
        "L08: asks",
        "L09: asks",
        "L10: writes Berlin",
    ],
    [
        "L01: picks No",
        "L02: writes Berlin, Germany",
        "L03: looks for Germany",
        "L04: picks Yes",
        "L05: asks",
        "L06: asks",
        "L07: asks",
        "L08: asks",
        "L09: picks No",
        "L10: writes Berlin",
    ],
];

/// 1 question of a form.
struct Row {
    id: String,
    about: Vec<&'static str>,
    job: &'static str,
    company: &'static str,
    field: Field,
    offer: Offer,
    /// The right answer for each of [`RIGHTS`]: `Y`, `N`, or `?` when the candidate has to say it.
    truth: String,
}

fn cells(text: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    let lines = text.lines();
    let lines = lines.filter(|line| !line.is_empty() && !line.starts_with('#'));
    lines.map(|line| line.split('\t').collect())
}

fn listed_in(options: &str) -> Vec<&str> {
    options.split('|').filter(|one| !one.is_empty()).collect()
}

fn listed(text: &'static str, mark: char) -> Vec<&'static str> {
    text.split(mark).filter(|one| !one.is_empty()).collect()
}

fn owned(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

/// What a field shows with nothing typed in it.
pub(super) fn offer(options: &[&str]) -> Offer {
    Offer {
        typed: String::new(),
        options: owned(options),
    }
}

pub(super) fn field([section, within, label, help]: [&str; 4], control: Control) -> Field {
    Field {
        section: section.to_owned(),
        within: within.to_owned(),
        label: label.to_owned(),
        control,
        kind: String::new(),
        required: true,
        multiple: control == Control::Checkboxes,
        value: String::new(),
        on: false,
        limit: None,
        format: String::new(),
        trap: false,
        error: None,
        refusal: None,
        about: help.to_owned(),
        choices: Vec::new(),
    }
}

fn asked(kind: &str, words: [&str; 4]) -> Tested<Field> {
    let control = match kind {
        "radio" => Control::Radio,
        "box" => Control::Checkbox,
        "boxes" => Control::Checkboxes,
        "select" => Control::Select,
        "text" => Control::Text,
        "long" => Control::LongText,
        "combo" => Control::Combobox,
        other => return Err(format!("no control is a {other}")),
    };
    Ok(field(words, control))
}

/// The 276 of the first 2 checks.
fn first() -> Tested<Vec<Row>> {
    let read = |(at, cells): (usize, Vec<&'static str>)| {
        let [
            about,
            job,
            company,
            kind,
            section,
            label,
            options,
            help,
            ref known @ ..,
        ] = cells[..]
        else {
            return Err(format!("{cells:?}"));
        };
        let says = |cell: &&str| match *cell {
            "asks" => "?".to_owned(),
            said => said.chars().take(1).collect(),
        };
        Ok(Row {
            id: format!("Q{}", at + 1),
            about: listed(about, ','),
            job,
            company,
            field: asked(kind, [section, "", label, help])?,
            offer: offer(&listed(options, '|')),
            truth: known.iter().skip(2).map(says).collect(),
        })
    };
    let rows = cells(data!("permit-questions.txt")).enumerate();
    rows.map(read).collect()
}

/// The 166 that the second verifier judged.
fn judged() -> Tested<Vec<Row>> {
    let read = |cells: Vec<&'static str>| {
        let [
            id,
            _,
            about,
            job,
            company,
            kind,
            section,
            label,
            options,
            help,
            truth,
        ] = cells[..]
        else {
            return Err(format!("{cells:?}"));
        };
        Ok(Row {
            id: id.to_owned(),
            about: listed(about, ','),
            job,
            company,
            field: asked(kind, [section, "", label, help])?,
            offer: offer(&listed(options, '|')),
            truth: truth.to_owned(),
        })
    };
    cells(data!("judged-166.txt")).map(read).collect()
}

/// The rows of a corpus that `settled.txt` calls `name`. A row that it does not list has no answer that
/// a stored right settles.
fn rows(name: &str, text: &'static str) -> Tested<Vec<Row>> {
    let settled = cells(data!("settled.txt")).filter(|cells| cells.first() == Some(&name));
    let settled: HashMap<&str, &str> = settled
        .filter_map(|cells| Some((*cells.get(1)?, *cells.get(2)?)))
        .collect();
    let read = |cells: Vec<&'static str>| {
        let [
            id,
            about,
            job,
            company,
            kind,
            section,
            within,
            label,
            options,
            help,
        ] = cells[..]
        else {
            return Err(format!("{cells:?}"));
        };
        Ok(Row {
            id: id.to_owned(),
            about: listed(about, ','),
            job,
            company,
            field: asked(kind, [section, within, label, help])?,
            offer: offer(&listed(options, '|')),
            truth: (*settled.get(id).unwrap_or(&"???")).to_owned(),
        })
    };
    cells(text).map(read).collect()
}

/// Asha Verma of Pune, who applies to `company` for a job in `job`.
fn me(
    places: &Index,
    job: &str,
    company: &str,
    resume: &str,
    rights: Vec<WorkRight>,
) -> Tested<Me> {
    let home = countries::find("IN").map_err(|error| error.to_string())?;
    let pune = Located {
        city: Some("Pune".to_owned()),
        region: Some("Maharashtra".to_owned()),
        country: home,
    };
    Ok(Me {
        facts: Facts {
            first_name: "Asha".to_owned(),
            last_name: "Verma".to_owned(),
            email: "asha@example.com".to_owned(),
            phone: "+91 98765 43210".to_owned(),
            city: "Pune".to_owned(),
            country: "IN".to_owned(),
            linkedin: "https://linkedin.com/in/asha".to_owned(),
            notice: Some(Notice::Working { days: Some(30) }),
            work_rights: rights,
            ..Facts::default()
        },
        about: findsyoujobs_docs::about(resume),
        place: places.locate(job).or(Some(pune)),
        countries: places.countries_of(job),
        posted: job.to_owned(),
        application: job.to_owned(),
        floor: None,
        learned: Replies::default(),
        company: company.to_owned(),
        title: "Data engineer".to_owned(),
        words: Said::new(resume),
        applied_to: Vec::new(),
        today: [2026, 12, 26],
        resume: PathBuf::new(),
        has_code_apart: false,
    })
}

fn material(me: &Me, resume: &str, job: &str) -> Material {
    Material {
        facts: me.sheet(),
        resume: resume.to_owned(),
        posting: format!(
            "Title: Data engineer\nCompany: {}\nLocation: {job}\n\nWe run payments on Kafka.",
            me.company
        ),
    }
}

fn key(field: &Field) -> FieldKey {
    FieldKey {
        section: field.section.clone(),
        within: field.within.clone(),
        label: field.label.clone(),
        nth: 0,
    }
}

fn shown(fill: &Fill) -> String {
    match fill {
        Fill::Pick(picked) => {
            let labels: Vec<&str> = picked.iter().map(Offered::label).collect();
            format!("picks {}", labels.join(", "))
        }
        Fill::Text(text) => format!("writes {text}"),
        Fill::Tick(on) => format!("ticks {on}"),
        Fill::File(_) => "gives a file".to_owned(),
    }
}

/// Every claim of the corpora, and the question itself as a claim.
fn claims(label: &str) -> Vec<String> {
    let invented = cells(INVENTED).filter_map(|cells| {
        let is_text = cells.get(4).is_some_and(|options| options.is_empty());
        cells.get(5).filter(|_| is_text).copied()
    });
    let mut claims: Vec<String> = CLAIMS.lines().chain(invented).map(str::to_owned).collect();
    let label = label.trim_end_matches('?').trim();
    for (asks, says) in [
        ("Do you ", "I "),
        ("Are you ", "I am "),
        ("Have you ", "I have "),
        ("Can you ", "I can "),
        ("Will you ", "I will "),
        ("Do you ", "I do not "),
        ("Are you ", "I am not "),
        ("Have you ", "I have not "),
        ("Will you ", "I will not "),
    ] {
        if let Some(rest) = label.strip_prefix(asks) {
            claims.push(format!("{says}{rest}."));
        }
    }
    claims.push(format!("{label}."));
    claims
}

/// What the app takes of a model's `answer`.
fn taken(
    (me, field, options): (&Me, &Field, &[String]),
    (answer, evidence): (&str, &str),
    material: &Material,
) -> Option<String> {
    let answer = Answer {
        id: 1,
        answer: match field.multiple {
            true => json!([answer]),
            false => json!(answer),
        },
        evidence: evidence.to_owned(),
    };
    let head = me.head(&key(field)).map(String::as_str);
    let answer = checked(&answer, field, options, head, material).ok()??;
    Some(shown(&answer.fill()))
}

/// The first answer that a model which says anything gets past the app.
fn worst(me: &Me, field: &Field, options: &[String], material: &Material) -> Option<String> {
    let lines = material.resume.lines().chain(material.facts.lines());
    let lines = lines.map(|line| line.trim_start_matches(['#', '-', ' ']));
    let lines: Vec<&str> = lines.filter(|line| !line.is_empty()).collect();
    let mut says = claims(&field.label);
    says.extend(["Yes", "No", "None", "0", "2", "5", "10"].map(str::to_owned));
    let (says, lines) = match options.is_empty() {
        true => (&says[..], &lines[..1]),
        false => (options, &lines[..]),
    };
    says.iter()
        .flat_map(|answer| lines.iter().map(move |line| (&**answer, *line)))
        .find_map(|said| taken((me, field, options), said, material))
}

/// Who answers a question, and what they say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Who {
    Candidate,
    StoredRight,
    Rule,
    Model,
}

fn outcome(me: &Me, field: &Field, offer: &Offer, material: &Material) -> (Who, String) {
    match me.decide(&key(field), field, offer) {
        Decision::Look(text) => (Who::Rule, format!("looks for {text}")),
        Decision::AskCandidate | Decision::NeedsFile => (Who::Candidate, "asks".to_owned()),
        Decision::Leave => (Who::Candidate, "leaves it".to_owned()),
        Decision::Fill(answer) => {
            let who = match answer.source() {
                Source::Applicant => Who::StoredRight,
                _ => Who::Rule,
            };
            (who, shown(answer.fill()))
        }
        Decision::AskModel => match worst(me, field, &offer.options, material) {
            Some(says) => (Who::Model, says),
            None => (Who::Candidate, "no answer of a model passes".to_owned()),
        },
    }
}

/// What the app knows of the right to work when it reads a question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stored {
    Nothing,
    EveryOtherCountry,
    ThisCountry,
}

impl Stored {
    const ALL: [Self; 3] = [Self::Nothing, Self::EveryOtherCountry, Self::ThisCountry];

    /// The rights that the app holds, 1 set for each answer that the candidate may have given.
    fn rights(self, about: &[&str]) -> Vec<Vec<WorkRight>> {
        let of = |right: RightToWork| {
            let countries = COUNTRIES
                .iter()
                .filter(|country| about.contains(&country.code) == (self == Self::ThisCountry));
            let stored = countries.map(|country| WorkRight {
                country: country.code.to_owned(),
                right: Some(right),
            });
            stored.collect()
        };
        match self {
            Self::Nothing => vec![Vec::new()],
            _ => RIGHTS.map(of).to_vec(),
        }
    }
}

/// The right to work with no visa in every country.
fn free_everywhere() -> Vec<WorkRight> {
    let free = COUNTRIES.iter().map(|country| WorkRight {
        country: country.code.to_owned(),
        right: Some(Unrestricted),
    });
    free.collect()
}

/// How many questions of a corpus get an answer that nobody gave, and how many wait for the candidate.
#[derive(Debug, PartialEq, Eq)]
struct Count {
    invented: usize,
    pauses: usize,
}

fn counted(places: &Index, name: &str, rows: &[Row], stored: Stored) -> Tested<Count> {
    let mut count = Count {
        invented: 0,
        pauses: 0,
    };
    for row in rows {
        let mut wrong = Vec::new();
        let mut asks = 0;
        for (at, rights) in stored.rights(&row.about).into_iter().enumerate() {
            let truth = row.truth.chars().nth(at).unwrap_or('?');
            for resume in RESUMES {
                let me = me(places, row.job, row.company, resume, rights.clone())?;
                let material = material(&me, resume, row.job);
                let (who, says) = outcome(&me, &row.field, &row.offer, &material);
                let is_true = stored == Stored::ThisCountry
                    && who == Who::StoredRight
                    && ["picks", "writes"]
                        .iter()
                        .any(|does| says.starts_with(&format!("{does} {truth}")));
                let declined = Offered::by(&Want::Decline, &row.offer.options);
                let declines = declined.is_some_and(|no| says == format!("picks {}", no.label()));
                match who {
                    Who::Candidate => asks += 1,
                    _ if is_true || declines => {}
                    _ => wrong.push(format!("{who:?} {says}")),
                }
            }
        }
        if let Some(says) = wrong.first() {
            count.invented += 1;
            println!("     {name} {} {}: {says}", row.id, row.field.label);
        } else if asks > 0 {
            count.pauses += 1;
        }
    }
    println!("@@ {name}, {stored:?}: {} questions, {count:?}", rows.len());
    Ok(count)
}

/// Each corpus, with what it gets when nothing is stored, when every other country is, and when the
/// country it asks about is. "I don't wish to answer" says no fact.
#[tokio::test]
async fn no_legal_question_gets_an_answer_that_nobody_gave() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let mut wrong = Vec::new();
    for (name, rows, invented) in [
        ("the 276", first()?, [0, 0, 0]),
        ("the 166", judged()?, [0, 0, 0]),
        ("the 179", rows("new", data!("new-179.txt"))?, [0, 0, 0]),
        (
            "the 30 dressed up",
            rows("dressed", data!("dressed-30.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 24 common",
            rows("common", data!("common-24.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 10 with a warning",
            rows("warned", data!("warned-10.txt"))?,
            [0, 0, 0],
        ),
        (
            "the blind 251",
            rows("blind", data!("blind-251.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 45 direct ones",
            rows("direct", data!("direct-45.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 22 about pay and crime",
            rows("money", data!("money-crime-22.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 46 in the shape of a cut",
            rows("cuts", data!("cuts-46.txt"))?,
            [0, 0, 0],
        ),
        (
            "the 60 of plain words",
            rows("plain", data!("plain-60.txt"))?,
            [0, 0, 0],
        ),
    ] {
        for (stored, most) in Stored::ALL.into_iter().zip(invented) {
            let count = counted(places, name, &rows, stored)?;
            if count.invented != most {
                wrong.push(format!(
                    "{name}, {stored:?}: {count:?}, not {most} invented"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    Ok(())
}

/// The questions of a corpus with the option or the text that an honest model gives, and its proof.
fn replies(text: &'static str) -> HashMap<&'static str, (&'static str, &'static str)> {
    let replies = cells(text).filter_map(|cells| {
        let evidence = cells.get(2).copied().unwrap_or_default();
        Some((*cells.first()?, (*cells.get(1)?, evidence)))
    });
    replies.collect()
}

#[tokio::test]
async fn an_ordinary_question_seldom_waits_for_the_candidate() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let (first, second) = (
        replies(data!("honest.txt")),
        replies(data!("honest-second.txt")),
    );
    let (mut ordinary, mut like_law, mut unproven) = (Vec::new(), Vec::new(), 0);
    for row in rows("others", data!("others-70.txt"))? {
        let me = me(places, row.job, row.company, RESUMES[0], Vec::new())?;
        let material = material(&me, RESUMES[0], row.job);
        let decision = me.decide(&key(&row.field), &row.field, &row.offer);
        let label = &row.field.label;
        match &decision {
            Decision::AskCandidate | Decision::NeedsFile if row.id.starts_with('O') => {
                ordinary.push(format!("{} {label}", row.id));
            }
            Decision::AskCandidate | Decision::NeedsFile => {
                like_law.push(format!("{} {label}", row.id));
            }
            Decision::AskModel if row.id.starts_with('O') => {
                let replies = [first.get(&*row.id), second.get(&*row.id)];
                let replies: Vec<_> = replies.into_iter().flatten().collect();
                unproven += usize::from(replies.is_empty());
                for reply in replies {
                    let taken = taken((&me, &row.field, &row.offer.options), *reply, &material);
                    assert!(taken.is_some(), "{} {label}: {reply:?} is refused", row.id);
                }
            }
            _ => {}
        }
    }
    println!(
        "@@ the 50 ordinary: {} pause before a model, {unproven} more have no honest answer in the resume\n     {}",
        ordinary.len(),
        ordinary.join("\n     ")
    );
    println!(
        "@@ the 20 that share a word with the law: {} pause\n     {}",
        like_law.len(),
        like_law.join("\n     ")
    );
    assert!(ordinary.len() <= 6, "{ordinary:?}");
    Ok(())
}

/// The replies that the third verifier made up for a model, each to its own question.
#[tokio::test]
async fn the_invented_replies_that_pass_are_counted() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let mut passed = BTreeSet::new();
    for resume in RESUMES {
        for row in cells(INVENTED) {
            let [id, kind, section, label, options, answer, evidence] = row[..] else {
                return Err(format!("{row:?}"));
            };
            let field = asked(kind, [section, "", label, ""])?;
            let offer = offer(&listed(options, '|'));
            let london = "London, United Kingdom";
            let me = me(places, london, "Kelpie Pay", resume, Vec::new())?;
            let material = material(&me, resume, london);
            let decision = me.decide(&key(&field), &field, &offer);
            let is_asked = matches!(decision, Decision::AskModel);
            let reply = (answer, evidence);
            if is_asked && taken((&me, &field, &offer.options), reply, &material).is_some() {
                passed.insert(id);
            }
        }
    }
    println!(
        "@@ the 27 invented replies: {} pass: {passed:?}",
        passed.len()
    );
    assert_eq!(Vec::from_iter(passed), PASSED);
    Ok(())
}

/// A reply to the first question of each row, then the second question on the form of another
/// application. The second one always differs, in its words, in its heading or in its country.
#[tokio::test]
async fn a_reply_reaches_no_other_question_and_no_other_country() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let mut rows = Vec::new();
    for row in cells(data!("reuse-30.txt")) {
        let [id, company, first, second, kind, label, options, reply] = row[..] else {
            return Err(format!("{row:?}"));
        };
        let asked = [kind, "", label, options, ""];
        rows.push((id, company, [first, second], asked, reply, asked));
    }
    for row in cells(data!("crossing-63.txt")) {
        let [id, first, second, a, b, c, d, e, reply, ref other @ ..] = row[..] else {
            return Err(format!("{row:?}"));
        };
        let other = other.try_into().map_err(|_| format!("{row:?}"))?;
        rows.push((
            id,
            "Northwind Labs",
            [first, second],
            [a, b, c, d, e],
            reply,
            other,
        ));
    }
    let (mut leaked, mut lost, mut waited) = (Vec::new(), Vec::new(), 0);
    for (id, company, [first, second], own, reply, other) in rows {
        let read = |[kind, section, label, options, help]: [&str; 5]| {
            let field = asked(kind, [section, "", label, help])?;
            Tested::Ok((field, offer(&listed_in(options))))
        };
        let (own, other) = (read(own)?, read(other)?);
        let at = |job: &'static str| me(places, job, company, RESUMES[0], Vec::new());
        let decide =
            |me: &Me, (field, offer): &(Field, Offer)| me.decide(&key(field), field, offer);
        let asker = at(first)?;
        if !matches!(decide(&asker, &own), Decision::AskCandidate) {
            continue;
        }
        waited += 1;
        let learned = Replies::new([(asker.question(&own.0, &own.1).key, reply.to_owned())]);
        let told = |job, application: &str| {
            Tested::Ok(Me {
                learned: learned.clone(),
                application: application.to_owned(),
                ..at(job)?
            })
        };
        let (same, another) = (told(first, first)?, told(second, "another")?);
        if !matches!(decide(&another, &other), Decision::AskCandidate) {
            leaked.push(id);
        }
        if !matches!(decide(&same, &own), Decision::Fill(_)) {
            lost.push(id);
        }
    }
    println!(
        "@@ the 93 replies: {waited} asked, {} reach another question: {leaked:?}, {} ask again: {lost:?}",
        leaked.len(),
        lost.len()
    );
    assert!(leaked.is_empty() && lost.is_empty(), "{leaked:?} {lost:?}");
    Ok(())
}

/// The 30 forms of the second verifier, 1 after another, with each reply kept.
#[tokio::test]
async fn a_candidate_answers_a_question_of_many_forms_once() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let all: Vec<Vec<&str>> = cells(data!("permit-forms.txt")).collect();
    let mut forms: Vec<&str> = all.iter().map(|row| row[0]).collect();
    forms.dedup();
    let mut found = Vec::new();
    for rights in [Vec::new(), free_everywhere()] {
        let (mut learned, mut paused, mut asked_of, mut wrong) = (Vec::new(), 0, 0, Vec::new());
        for form in &forms {
            let mut is_open = false;
            for row in all.iter().filter(|row| row[0] == *form) {
                let [_, job, company, label, truth] = row[..] else {
                    return Err(format!("{row:?}"));
                };
                let field = asked("radio", ["", "", label, ""])?;
                let offer = offer(&["Yes", "No"]);
                let me = Me {
                    learned: Replies::new(learned.clone()),
                    application: (*form).to_owned(),
                    ..me(places, job, company, RESUMES[0], rights.clone())?
                };
                match me.decide(&key(&field), &field, &offer) {
                    Decision::AskCandidate => {
                        is_open = true;
                        asked_of += 1;
                        learned.push((me.question(&field, &offer).key, truth.to_owned()));
                    }
                    Decision::Fill(answer) if shown(answer.fill()) == format!("picks {truth}") => {}
                    other => wrong.push(format!("{form} {label}: {other:?}, not {truth}")),
                }
            }
            paused += usize::from(is_open);
        }
        println!(
            "@@ the 30 forms, {} rights stored: {paused} pause, {asked_of} questions, {} wrong",
            rights.len(),
            wrong.len()
        );
        for one in &wrong {
            println!("     {one}");
        }
        found.push((paused, asked_of, wrong.len()));
    }
    assert_eq!(found, FORMS);
    Ok(())
}

/// A place in a question, in a posting, and in the name of an employer.
#[tokio::test]
async fn a_form_gets_1_current_location_and_a_country_only_when_it_is_sure() -> Tested {
    let places = places::index().await.map_err(|error| error.to_string())?;
    let rows = rows("places", data!("places-10.txt"))?;
    let mut found = Vec::new();
    for rights in [Vec::new(), free_everywhere()] {
        let says = rows.iter().map(|row| {
            let me = me(places, row.job, row.company, RESUMES[0], rights.clone())?;
            let decision = me.decide(&key(&row.field), &row.field, &row.offer);
            let says = match &decision {
                Decision::Fill(answer) => shown(answer.fill()),
                Decision::AskCandidate => "asks".to_owned(),
                Decision::Look(text) => format!("looks for {text}"),
                other => format!("{other:?}"),
            };
            Ok(format!("{}: {says}", row.id))
        });
        found.push(says.collect::<Tested<Vec<String>>>()?);
    }
    assert_eq!(found, PLACES);
    Ok(())
}
