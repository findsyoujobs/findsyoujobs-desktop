//! The questions of a form that no rule can answer. A model answers them in 1 call for each page, and
//! the app takes an answer only when the candidate's own data holds it.

use std::collections::HashMap;

use findsyoujobs_sources::words::{fold, words};
use serde::Deserialize;
use serde_json::{Value, json};

use super::fill::Asked;
use super::form::{Control, Field};
use super::rules::{Fill, Offered, Passage, is_fact, is_no, proven};
use super::words::Want;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Request, Role, complete};
use crate::runner::kinds::OpCtx;

const PROMPT: &str = include_str!("ask.md");
const MAX_TOKENS: u32 = 8_192;
/// The app names what is wrong with an answer once.
const MOST_ANSWERS: u8 = 2;
/// A list longer than this is one to search in, and the model never reads it whole.
const LONGEST_LIST: usize = 60;

/// What a model may read, and what its answers are checked against.
pub(super) struct Material {
    /// The candidate's facts, as lines.
    pub facts: String,
    pub resume: String,
    /// The title, the employer and the text of the posting.
    pub posting: String,
}

#[derive(Deserialize)]
struct Answers {
    answers: Vec<Answer>,
}

#[derive(Deserialize)]
pub(super) struct Answer {
    pub id: usize,
    #[serde(default)]
    pub answer: Value,
    #[serde(default)]
    pub evidence: String,
}

/// What a model said, once the app checked it, with the proof that a fact needs. Only [`checked`] makes one.
#[derive(Clone, Debug)]
pub(super) struct Checked {
    fill: Fill,
    passage: Option<Passage>,
}

impl Checked {
    pub fn fill(self) -> Fill {
        self.fill
    }

    pub fn is_proven(&self) -> bool {
        self.passage.is_some()
    }

    pub fn text(&self) -> Option<&str> {
        match &self.fill {
            Fill::Text(text) => Some(text),
            _ => None,
        }
    }

    /// The option of a list that is the text the model gave.
    pub fn among(&self, options: &[String]) -> Option<Self> {
        let want = Want::Exactly(self.text()?.to_owned());
        let option = Offered::by(&want, options)?;
        Some(Self {
            fill: Fill::Pick(vec![option]),
            passage: self.passage.clone(),
        })
    }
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
) -> Result<HashMap<usize, Checked>, CoreError> {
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
                    let (field, head) = (&question.spot.field, question.head.as_deref());
                    match checked(&answer, field, &question.offer.options, head, material) {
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
        if (1..=LONGEST_LIST).contains(&asked.offer.options.len()) {
            say("options", json!(asked.offer.options));
        }
        if field.multiple {
            say("several", json!(true));
        } else if asked.head.is_none() && is_fact(field, &asked.offer.options) {
            say("proof", json!(true));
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

/// The answer in the form that the field takes, `None` when the model knows no answer, or why the app refuses it.
pub(super) fn checked(
    answer: &Answer,
    field: &Field,
    options: &[String],
    head: Option<&str>,
    material: &Material,
) -> Result<Option<Checked>, String> {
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
    let own = Text::new(&[&material.resume, &material.facts]);
    let option = |text: &String| {
        let option = Offered::by(&Want::Exactly(text.clone()), options);
        option.ok_or_else(|| format!("\"{text}\" is not among the options"))
    };
    let prove = |text: &str| {
        let own = [&*material.resume, &*material.facts];
        proven(&answer.evidence, &field.label, (text, options), &own)
    };
    let is_listed = (1..=LONGEST_LIST).contains(&options.len());
    if is_listed {
        let picked = texts.iter().map(option).collect::<Result<Vec<_>, _>>()?;
        if !field.multiple && texts.len() != 1 {
            return Err("it takes 1 option".to_owned());
        }
        let passage = match &texts[..] {
            [text] if !field.multiple && is_no(text) => return Ok(None),
            [text] if !field.multiple => Some(prove(text)?),
            _ => None,
        };
        if let Some(stray) = texts.iter().find(|text| field.multiple && !own.has(text)) {
            return Err(format!("the resume does not name \"{stray}\""));
        }
        let fill = Fill::Pick(picked);
        return Ok((!texts.is_empty()).then_some(Checked { fill, passage }));
    }
    let [text] = &texts[..] else {
        return Err("it takes 1 text".to_owned());
    };
    let mut passage = None;
    if head.is_some() && field.control == Control::LongText {
        if !own.has(text) {
            return Err("it is not copied from the resume".to_owned());
        }
    } else if let Some(head) = head {
        if !Text::new(&[head]).has(text) {
            return Err(format!("this entry of the resume does not say \"{text}\""));
        }
    } else if is_fact(field, options) {
        if is_no(text) {
            return Ok(None);
        }
        passage = Some(prove(text)?);
    } else {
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
    if let Some(limit) = field.limit.filter(|limit| text.chars().count() > *limit) {
        return Err(format!("it is longer than {limit} characters"));
    }
    let is_number = text.parse::<f64>().is_ok();
    if field.kind == "number" && !is_number {
        return Err("the field takes a number alone".to_owned());
    }
    let fill = match options.is_empty() {
        true => Fill::Text(text.clone()),
        false => Fill::Pick(vec![option(text)?]),
    };
    Ok(Some(Checked { fill, passage }))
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
    use crate::apply::legal_test::{field, offer};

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

    /// What the app takes of `answer`, with `evidence` from a small resume.
    fn takes(label: &str, options: &[&str], [answer, evidence]: [&str; 2]) -> Option<Checked> {
        let control = match options.is_empty() {
            true => Control::Text,
            false => Control::Radio,
        };
        let resume = "Backend engineer with 6 years in payments.\nKafka since 2018.\nMoved to Kafka with no lost message.\nJava with Selenium: 4 years.\nRan Kubernetes clusters in production.\nMoved 12 services in payments.\nB.Tech Computer Science, COEP, 2016";
        let material = Material {
            facts: "City: Pune".to_owned(),
            resume: resume.to_owned(),
            posting: "We use COBOL and 9 mainframes.".to_owned(),
        };
        let said = Answer {
            id: 1,
            answer: json!(answer),
            evidence: evidence.to_owned(),
        };
        let field = field(["", "", label, ""], control);
        let options = offer(options).options;
        checked(&said, &field, &options, None, &material)
            .ok()
            .flatten()
    }

    #[test]
    fn a_fact_of_the_candidate_needs_a_line_of_the_resume_that_fits() {
        const YES_NO: &[&str] = &["Yes", "No"];
        const YEARS: &[&str] = &["Less than 3 years", "3-5 years", "More than 5 years"];
        const LEVELS: &[&str] = &["High school", "Bachelor's", "Master's"];
        let (kafka, java) = ("Kafka since 2018", "Java with Selenium: 4 years");
        let (years, clusters) = ("6 years in payments", "Ran Kubernetes clusters");
        let degree = "B.Tech Computer Science, COEP, 2016";
        let five = "Do you have 5+ years of experience in payments?";
        let eight = "Do you have 8+ years of experience in payments?";
        let has_kafka = "Do you have experience with Kafka?";
        let either =
            "Do you have experience with Kubernetes or an equivalent platform such as ECS?";
        let tests = "Do you have experience with A/B or canary tests?";
        let skills = "Skills";
        let in_java = "How many years of experience do you have in Java?";
        let bachelor = "Do you have a Bachelor's degree in Computer Science?";
        let master = "Do you have a Master's degree in Computer Science?";
        let any = "Do you have a Bachelor's, Master's or PhD in Computer Science, Mathematics or a related field?";
        for (label, options, answer, evidence, is_taken) in [
            (five, YES_NO, "Yes", years, true),
            (five, YES_NO, "Yes", kafka, false),
            (five, YES_NO, "Yes", "9 years in payments", false),
            (eight, YES_NO, "Yes", years, false),
            (five, YES_NO, "Yes", "Moved 12 services in payments", false),
            (tests, YES_NO, "Yes", degree, false),
            (in_java, &[], "Java", java, false),
            (skills, &[], "Java", java, true),
            (
                skills,
                &[],
                "I can start with no help from you",
                java,
                false,
            ),
            (skills, &[], "Yes", java, false),
            (has_kafka, &[], "Yes", kafka, true),
            (has_kafka, &[], "Yes", clusters, false),
            (has_kafka, &[], "No", "Kafka with no lost message", false),
            ("Highest degree", &[], "Bachelor's", degree, true),
            ("Highest degree", &[], "Master's", degree, false),
            (has_kafka, YES_NO, "Yes", kafka, true),
            (has_kafka, YES_NO, "Yes", "", false),
            (has_kafka, YES_NO, "Yes", clusters, false),
            (has_kafka, YES_NO, "No", kafka, false),
            (has_kafka, YES_NO, "Yes", "Kafka since 2018. Java", false),
            (either, YES_NO, "Yes", clusters, true),
            (either, YES_NO, "Yes", java, false),
            (
                "Do you have experience with Java and Selenium?",
                YES_NO,
                "Yes",
                java,
                true,
            ),
            (
                "Do you have experience with Java and Cucumber?",
                YES_NO,
                "Yes",
                java,
                false,
            ),
            (
                "Do you have experience with COBOL?",
                YES_NO,
                "Yes",
                java,
                false,
            ),
            (in_java, YEARS, "3-5 years", java, true),
            (in_java, YEARS, "More than 5 years", java, false),
            (in_java, YEARS, "3-5 years", kafka, false),
            (in_java, &[], "4", java, true),
            (in_java, &[], "9", java, false),
            (in_java, &[], "6", years, false),
            (in_java, &[], "4 years, and I am a citizen", java, false),
            (bachelor, YES_NO, "Yes", degree, true),
            (master, YES_NO, "Yes", degree, false),
            (any, YES_NO, "Yes", degree, true),
            (
                "Highest level of education",
                LEVELS,
                "Bachelor's",
                degree,
                true,
            ),
            (
                "Highest level of education",
                LEVELS,
                "Master's",
                degree,
                false,
            ),
            ("Current employer", &[], "Brightwater", kafka, false),
        ] {
            let taken = takes(label, options, [answer, evidence]);
            assert_eq!(taken.is_some(), is_taken, "{label} {answer}: {evidence}");
        }
    }
}
