//! The questions of a form that no rule can answer. A model answers them in 1 call for each page, and
//! the app takes an answer only when the candidate's own data holds it.

use std::collections::HashMap;

use findsyoujobs_docs::Degree;
use findsyoujobs_sources::words::{fold, words};
use serde::Deserialize;
use serde_json::{Value, json};

use super::contact::OwnContacts;
use super::fill::Asked;
use super::form::Control;
use super::rules::{Fill, NOT_KNOWN, Part, is_threshold};
use super::words::{Said, Span, Want, YEARS, is_year};
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Request, Role, complete};
use crate::runner::kinds::OpCtx;

const PROMPT: &str = include_str!("ask.md");
const MAX_TOKENS: u32 = 8_192;
/// The app names what is wrong with an answer once.
const MOST_ANSWERS: u8 = 2;
/// A list longer than this is one to search in, and the model never reads it whole.
const LONGEST_LIST: usize = 60;
/// A question of more words than this asks for more than a name.
const LONGEST_NAME_QUESTION: usize = 8;

const LICENCE: [&str; 10] = [
    "license",
    "licenses",
    "licence",
    "licences",
    "licensed",
    "certificate",
    "certificates",
    "certification",
    "certifications",
    "certified",
];

/// What a model may read, and what its answers are checked against.
pub(super) struct Material {
    /// The candidate's facts, as lines.
    pub facts: String,
    pub own: OwnContacts,
    pub resume: String,
    /// The title, the employer and the text of the posting.
    pub posting: String,
}

#[derive(Deserialize)]
struct Answers {
    answers: Vec<Answer>,
}

#[derive(Deserialize)]
struct Answer {
    id: usize,
    #[serde(default)]
    answer: Value,
    #[serde(default)]
    evidence: String,
}

/// 1 text as words alone, so a quote is found whatever its line breaks and its marks.
struct Text(String);

impl Text {
    fn new(texts: &[&str]) -> Self {
        Self(format!(
            " {} ",
            words(&fold(&texts.join("\n")), &[]).join(" ")
        ))
    }

    fn has(&self, passage: &str) -> bool {
        let passage = words(&fold(passage), &[]).join(" ");
        !passage.is_empty() && self.0.contains(&format!(" {passage} "))
    }
}

/// What the model says to each question, by its place in `asked`. A question that is not there has
/// no answer that the candidate's data holds.
pub(super) async fn answers(
    run: &OpCtx,
    material: &Material,
    asked: &[Asked],
) -> Result<HashMap<usize, Fill>, CoreError> {
    let mut request = Request {
        kind: Kind::Apply,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: table(material, asked),
        }],
        max_tokens: MAX_TOKENS,
    };
    let mut taken = HashMap::new();
    for tries in 1..=MOST_ANSWERS {
        let reply = complete(run, &request).await?;
        let refused = match read(&reply.text) {
            Ok(answers) => {
                let mut refused = Vec::new();
                for answer in answers {
                    let Some(question) = answer.id.checked_sub(1).and_then(|at| asked.get(at))
                    else {
                        refused.push(format!("- There is no question {}.", answer.id));
                        continue;
                    };
                    match checked(&answer, question, material) {
                        Ok(Some(fill)) => {
                            taken.insert(answer.id - 1, fill);
                        }
                        Ok(None) => {}
                        Err(why) => refused.push(format!("- Question {}: {why}", answer.id)),
                    }
                }
                refused
            }
            Err(error) if tries == MOST_ANSWERS => return Err(error),
            Err(_) => vec!["- It is not the 1 JSON object that the rules ask for.".to_owned()],
        };
        if refused.is_empty() {
            break;
        }
        let again = format!(
            "The app refused this:\n{}\n\nWrite the whole JSON object again, with this put right. Use null where the resume and the facts do not hold the answer.",
            refused.join("\n")
        );
        for (role, text) in [(Role::Assistant, reply.text), (Role::User, again)] {
            request.messages.push(Message { role, text });
        }
    }
    Ok(taken)
}

/// The posting comes last, so no line in it can end its block.
fn table(material: &Material, asked: &[Asked]) -> String {
    let questions = asked.iter().enumerate().map(|(at, asked)| {
        let field = &asked.spot.field;
        let mut question = json!({ "id": at + 1, "question": field.label });
        let mut say = |name: &str, value: Value| question[name] = value;
        if field.label.is_empty() {
            say("question", json!(field.about));
        }
        for (name, text) in [("section", &field.section), ("part_of", &field.within)] {
            if !text.is_empty() {
                say(name, json!(text));
            }
        }
        if (1..=LONGEST_LIST).contains(&asked.options.len()) {
            say("options", json!(asked.options));
        }
        if field.multiple {
            say("several", json!(true));
        }
        if asks_threshold(asked) {
            say("threshold", json!(true));
        }
        if !asked.topics.is_empty() {
            say("facts", json!(true));
        }
        if let Some(limit) = field.limit {
            say("limit", json!(limit));
        }
        if let Some(error) = &asked.error {
            say("error", json!(error));
        }
        if field.control == Control::File {
            say("write", json!("cover letter"));
        }
        question
    });
    let questions: Vec<Value> = questions.collect();
    format!(
        "=== FACTS ===\n{}\n\n=== RESUME ===\n{}\n\n=== QUESTIONS ===\n{}\n\n=== POSTING ===\n{}",
        material.facts,
        material.resume.trim(),
        json!(questions),
        material.posting
    )
}

fn read(reply: &str) -> Result<Vec<Answer>, CoreError> {
    let unreadable = |detail: String| CoreError::new(ErrorCode::AnswersUnparseable, detail);
    let object = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(start, end)| reply.get(start..=end))
        .ok_or_else(|| unreadable("the answer holds no JSON object".to_owned()))?;
    let answers: Answers =
        serde_json::from_str(object).map_err(|error| unreadable(error.to_string()))?;
    Ok(answers.answers)
}

/// Whether the answer that keeps the candidate in the running needs no proof. The entries of the resume,
/// a list to choose several from and a long text say only what the resume says.
fn asks_threshold(asked: &Asked) -> bool {
    let field = &asked.spot.field;
    let is_1_level = !field.multiple && !matches!(field.control, Control::LongText | Control::File);
    is_1_level && Part::of(&asked.spot.key).is_none() && is_threshold(&Said::new(&field.label))
}

/// The fill that an answer makes, `None` when the model knows no answer, or why the app refuses it.
fn checked(answer: &Answer, asked: &Asked, material: &Material) -> Result<Option<Fill>, String> {
    let texts = match &answer.answer {
        Value::Null => return Ok(None),
        Value::String(text) if text.trim().is_empty() => return Ok(None),
        Value::String(text) => vec![text.trim().to_owned()],
        Value::Array(list) => {
            let texts = list.iter().map(|one| one.as_str().map(str::to_owned));
            let texts: Option<Vec<String>> = texts.collect();
            texts.ok_or("`answer` is a list of something other than text")?
        }
        Value::Bool(_) | Value::Number(_) => vec![answer.answer.to_string()],
        Value::Object(_) => return Err("`answer` is an object".to_owned()),
    };
    let field = &asked.spot.field;
    if texts.iter().any(|text| material.own.are_in(text)) {
        return Err("it holds the candidate's own contact, which the app alone writes".to_owned());
    }
    if !asked.topics.is_empty() {
        settled(&answer.evidence, &material.facts)?;
    }
    let own = Text::new(&[&material.resume, &material.facts]);
    let is_listed = (1..=LONGEST_LIST).contains(&asked.options.len());
    if is_listed {
        if let Some(stray) = texts.iter().find(|text| !asked.options.contains(text)) {
            return Err(format!("\"{stray}\" is not among the options"));
        }
        if !field.multiple && texts.len() != 1 {
            return Err("it takes 1 option".to_owned());
        }
        if field.multiple && asked.topics.is_empty() {
            if let Some(stray) = texts.iter().find(|text| !own.has(text)) {
                return Err(format!("the resume does not name \"{stray}\""));
            }
        } else if asked.topics.is_empty() && !asks_threshold(asked) {
            proven(&answer.evidence, &field.label, &own)?;
            in_year(&texts[0], &answer.evidence)?;
            of_degree(&texts[0], &answer.evidence, asked.head.as_deref())?;
        }
        return Ok((!texts.is_empty()).then_some(Fill::Pick(texts)));
    }
    let [text] = &texts[..] else {
        return Err("it takes 1 text".to_owned());
    };
    if asked.head.is_some() && field.control == Control::LongText {
        if !own.has(text) {
            return Err("it is not copied from the resume".to_owned());
        }
    } else if let Some(head) = &asked.head {
        if !Text::new(&[head]).has(text) {
            return Err(format!("this entry of the resume does not say \"{text}\""));
        }
    } else if !(asks_threshold(asked) && text.parse::<f64>().is_ok()) {
        let known = [
            &material.resume,
            &material.facts,
            &material.posting,
            &field.label,
        ];
        if let Some(stray) = stray_fact(text, &Text::new(&known.map(String::as_str))) {
            return Err(format!("nothing the app has says \"{stray}\""));
        }
    }
    let is_name = field.control == Control::Text && asks_employer(&field.label);
    if is_name && Span::of(text) != Span::default() {
        return Err("the name of an employer has no dates".to_owned());
    }
    if let Some(limit) = field.limit.filter(|limit| text.chars().count() > *limit) {
        return Err(format!("it is longer than {limit} characters"));
    }
    let is_number = text.parse::<f64>().is_ok();
    if field.kind == "number" && !is_number {
        return Err("the field takes a number alone".to_owned());
    }
    Ok(Some(match field.control {
        Control::Combobox | Control::Prompt | Control::Typeahead | Control::Menu => {
            Fill::Search(text.clone(), Want::Named(text.clone()))
        }
        _ => Fill::Text(text.clone()),
    }))
}

/// Whether an answer rests on lines of the facts, and on none that says that a fact is not known.
fn settled(evidence: &str, facts: &str) -> Result<(), String> {
    let of_facts: Vec<Text> = facts.lines().map(|line| Text::new(&[line])).collect();
    let mut lines = evidence
        .lines()
        .filter(|line| !line.trim().is_empty())
        .peekable();
    let is_empty = lines.peek().is_none();
    for line in lines {
        let Some(fact) = of_facts.iter().find(|fact| fact.has(line)) else {
            return Err(format!("`evidence` is no line of the facts: {line}"));
        };
        if fact.has(NOT_KNOWN) {
            return Err(format!("the facts do not answer it, so give null: {line}"));
        }
    }
    match is_empty {
        true => Err("`evidence` holds no line of the facts".to_owned()),
        false => Ok(()),
    }
}

/// Whether a question asks for an employer by name, and not when, how long or why.
fn asks_employer(label: &str) -> bool {
    let label = Said::new(label);
    label.count() <= LONGEST_NAME_QUESTION
        && label.has_any(&["employer", "company", "organization", "organisation"])
        && !label.has_any(&[
            "date", "dates", "when", "years", "long", "period", "why", "our",
        ])
}

/// Whether the resume says what an answer rests on. A question that names a number needs a passage with
/// a number as high, and one that names a licence needs a passage that names one too.
fn proven(evidence: &str, question: &str, own: &Text) -> Result<(), String> {
    if !own.has(evidence) {
        return Err("`evidence` is not a passage of the resume or the facts".to_owned());
    }
    let is_licence = |text: &str| Said::new(text).has_any(&LICENCE);
    if is_licence(question) && !is_licence(evidence) {
        return Err("`evidence` names no licence and no certificate".to_owned());
    }
    let counts = |text: &str| -> Vec<u32> {
        let counts = Said::new(text);
        let counts = counts.each().filter_map(|word| word.parse().ok());
        counts.filter(|count| !YEARS.contains(count)).collect()
    };
    let Some(wanted) = counts(question).into_iter().max() else {
        return Ok(());
    };
    match counts(evidence).into_iter().any(|count| count >= wanted) {
        true => Ok(()),
        false => Err(format!("`evidence` states no number of {wanted} or more")),
    }
}

/// Whether the passage behind an option that is a year states that year.
fn in_year(picked: &str, evidence: &str) -> Result<(), String> {
    match is_year(picked) && !Said::new(evidence).has(picked.trim()) {
        true => Err(format!("`evidence` does not state the year {picked}")),
        false => Ok(()),
    }
}

/// Whether an option that names a degree says no other one than the passage behind it, and that passage is about
/// the degree that the question is for.
fn of_degree(picked: &str, evidence: &str, head: Option<&str>) -> Result<(), String> {
    let (own, shown) = (head.and_then(Degree::of), Degree::of(evidence));
    if own.is_some() && shown.is_some() && own != shown {
        return Err("`evidence` is about another degree than this entry of the resume".to_owned());
    }
    match Degree::of(picked).zip(own.or(shown)) {
        Some((picked_degree, own)) if !own.is_also(&picked_degree) => {
            Err(format!("the resume names another degree than \"{picked}\""))
        }
        _ => Ok(()),
    }
}

/// The first number or name of a text that `known` does not hold. A name is a word with a capital
/// letter that starts no sentence, or one with a capital after its first letter.
fn stray_fact(text: &str, known: &Text) -> Option<String> {
    let mut starts = true;
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        let is_name = bare.chars().next().is_some_and(char::is_uppercase) && !starts
            || bare.chars().skip(1).any(char::is_uppercase);
        let is_number = bare.chars().any(|c| c.is_ascii_digit());
        let is_plain = matches!(
            bare,
            "I" | "I'm" | "I've" | "I'd" | "I'll" | "Dear" | "Sincerely"
        );
        if (is_name || is_number) && !is_plain {
            let stem = bare.trim_end_matches("'s").trim_end_matches("\u{2019}s");
            if !known.has(stem) {
                return Some(bare.to_owned());
            }
        }
        starts = word.ends_with(['.', '!', '?', ':']) || bare.is_empty() && starts;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_states_no_number_and_no_name_that_the_app_does_not_have() {
        let known = Text::new(&["I moved 40 services to Kafka at Brightwater. 4M transfers"]);
        for (text, stray) in [
            ("Your work on Kafka is what I did at Brightwater.", None),
            ("Moving 40 services taught me care. Speed came later.", None),
            ("I moved 400 services.", Some("400")),
            ("I ran it on Kubernetes.", Some("Kubernetes")),
            ("PostgreSQL is my tool.", Some("PostgreSQL")),
            ("Brightwater's ledgers settle 4M transfers.", None),
        ] {
            assert_eq!(stray_fact(text, &known).as_deref(), stray, "{text}");
        }
    }

    #[test]
    fn r11_4_a_question_for_the_name_of_an_employer_is_known_by_its_words() {
        for (label, asks) in [
            ("Current Employer Name", true),
            ("Current Company", true),
            ("Company name", true),
            ("Who is your current or previous employer?", true),
            ("What company do you currently work at?", true),
            ("Current company and dates of employment", false),
            ("Years at your current company", false),
            ("How long have you been with your employer?", false),
            ("Why do you want to leave your employer?", false),
            ("What do you know about our company?", false),
            ("Notice Period (days)", false),
            (
                "Did a former employer or company ever refuse to give you a reference?",
                false,
            ),
        ] {
            assert_eq!(asks_employer(label), asks, "{label}");
        }
    }

    #[test]
    fn a_number_of_years_needs_a_passage_that_states_it() {
        let own = Text::new(&["Backend engineer with 6 years in payments. Kafka since 2018."]);
        let question = "Do you have 5+ years of experience in payments?";
        assert_eq!(proven("6 years in payments", question, &own), Ok(()));
        assert!(proven("Kafka since 2018", question, &own).is_err());
        assert!(proven("9 years in payments", question, &own).is_err());
        let more = "Do you have 8+ years of experience in payments?";
        assert!(proven("6 years in payments", more, &own).is_err());
        assert!(proven("", "Do you know Kafka?", &own).is_err());
    }

    #[test]
    fn a_licence_needs_a_passage_that_names_one() {
        let own = Text::new(&["6 years in payments. FAA ATP certificate, 2019."]);
        for question in [
            "Check Yes if you have an ATP license",
            "Do you have a current Minnesota teaching license?",
            "Are you AWS certified?",
        ] {
            assert!(proven("6 years in payments", question, &own).is_err());
            assert_eq!(proven("FAA ATP certificate", question, &own), Ok(()));
        }
    }

    #[test]
    fn r11_47_an_answer_on_a_fact_copies_lines_of_the_facts_and_none_that_is_not_known() {
        let facts = "Nationality: Indian\nNotice: 60 days, and has not given notice yet. Earliest start date 23 February 2027\nRight to work in any other country or region: not known";
        for (evidence, is_settled) in [
            ("Nationality: Indian", true),
            ("Earliest start date 23 February 2027", true),
            ("Nationality: Indian\n\nNotice: 60 days", true),
            ("", false),
            (" \n", false),
            ("Backend engineer in Berlin", false),
            ("Nationality: Indian\nBackend engineer in Berlin", false),
            ("Nationality: Indian Notice: 60 days", false),
            ("Right to work in any other country or region", false),
            (
                "Nationality: Indian\nRight to work in any other country or region: not known",
                false,
            ),
        ] {
            let shown = settled(evidence, facts).is_ok();
            assert_eq!(shown, is_settled, "{evidence:?}");
        }
    }

    /// Palantir's menu of years on Lever, for a candidate whose resume names a degree and no high school.
    #[test]
    fn r11_4_an_option_that_is_a_year_needs_a_passage_with_that_year() {
        let degree = "B.Tech in Computer Science, Pune Institute, 2013 - 2017";
        for (picked, evidence, is_shown) in [
            ("2020", degree, false),
            ("2017", degree, true),
            ("2017", "B.Tech in Computer Science", false),
            ("2027", "Notice: 30 days", false),
            ("Bachelor's", degree, true),
            ("Other", degree, true),
            ("3 to 5 years", "6 years in payments", true),
        ] {
            let shown = in_year(picked, evidence).is_ok();
            assert_eq!(shown, is_shown, "{picked} for {evidence}");
        }
    }

    /// Greenhouse's menu of degrees, for a resume with an MS and a BE.
    #[test]
    fn r11_4_an_option_that_is_a_degree_needs_a_passage_with_that_degree() {
        let master = "MS Statistics · Sep 2014 – May 2016, University of Harbourtown";
        let bachelor = "BE Civil Engineering · Jul 2008 – Apr 2012";
        let mba = "Master of Business Administration (M.B.A.)";
        for (picked, evidence, head, is_shown) in [
            (mba, "MS Statistics", Some(master), false),
            (mba, "University of Harbourtown", Some(master), false),
            (mba, "MS Statistics", None, false),
            (mba, "MBA, Riverbend School of Management, 2010", None, true),
            ("Master's Degree", "MS Statistics", Some(master), true),
            ("Master's Degree", bachelor, None, false),
            ("Bachelor's Degree", bachelor, Some(master), false),
            ("Bachelor's Degree", bachelor, Some(bachelor), true),
            ("Other", bachelor, Some(master), false),
            ("Other", "University of Harbourtown", Some(master), true),
            ("Yes", bachelor, None, true),
        ] {
            let shown = of_degree(picked, evidence, head).is_ok();
            assert_eq!(shown, is_shown, "{picked} for {evidence} in {head:?}");
        }
    }
}
