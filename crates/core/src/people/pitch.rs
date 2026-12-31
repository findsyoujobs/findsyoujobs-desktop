//! What a model writes for the asks: 1 phrase about the candidate, from their own resume, and the label
//! of a reply (`coding-agent/specs/12-linkedin-plugin.md`, R12.23). No name of a person goes to it.

use findsyoujobs_docs::Master;
use findsyoujobs_store::people::{self as store, Answer, Pitch};
use findsyoujobs_store::{Connection, StoreError, applications, jobs, resume};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::changed;
use crate::app::NoOutput;
use crate::applications::ApplicationInput;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Request, Role, complete};
use crate::runner::kinds::OpCtx;

const PITCH: &str = include_str!("pitch.md");
const REPLY: &str = include_str!("reply.md");

/// Room for 1 object and for a model that thinks before it writes.
const MAX_TOKENS: u32 = 2_048;
const MOST_ANSWERS: u8 = 3;
const MOST_EXPERIENCE: usize = 60;
const MOST_POSTING: usize = 6_000;

/// What a model picks from the resume.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Picked {
    experience: String,
    employer: String,
    line: usize,
}

struct Material {
    title: String,
    posting: String,
    resume: String,
    /// The lines of the resume with their numbers.
    numbered: String,
}

impl Material {
    fn read(db: &Connection, id: &str) -> Result<Result<Self, CoreError>, StoreError> {
        let Some((application, _)) = applications::get(db, id)? else {
            return Ok(Err(CoreError::new(ErrorCode::UnknownApplication, id)));
        };
        let Some((job, _)) = jobs::get(db, &application.job_id)? else {
            return Ok(Err(CoreError::new(
                ErrorCode::UnknownJob,
                application.job_id,
            )));
        };
        let Some(resume) = resume::get(db)? else {
            let detail = "the app keeps no resume";
            return Ok(Err(CoreError::new(ErrorCode::NoResume, detail)));
        };
        let markdown = resume.source.markdown;
        let Some(master) = Master::read(&markdown) else {
            let detail = "the resume has no section";
            return Ok(Err(CoreError::new(ErrorCode::ResumeFlat, detail)));
        };
        Ok(Ok(Self {
            title: job.title,
            posting: job.description.chars().take(MOST_POSTING).collect(),
            numbered: master.numbered(),
            resume: markdown,
        }))
    }

    /// The pitch that an answer makes, or what is wrong with it. Every word about the candidate has to
    /// be in their resume.
    fn pitch(&self, answer: &Picked) -> Result<Pitch, String> {
        let experience = answer.experience.trim().trim_end_matches('.');
        let employer = answer.employer.trim();
        if experience.is_empty() || experience.chars().count() > MOST_EXPERIENCE {
            let wrong = format!("`experience` has to have 1 to {MOST_EXPERIENCE} characters");
            return Err(wrong);
        }
        let known = words(&self.resume);
        let of_resume = |word: &String| known.contains(word) || JOINS.contains(&word.as_str());
        if let Some(word) = words(experience).iter().find(|word| !of_resume(word)) {
            return Err(format!("the resume does not have the word \"{word}\""));
        }
        if employer.is_empty() || !self.resume.contains(employer) {
            return Err(format!("the resume does not name \"{employer}\""));
        }
        let start = format!("[{}] ", answer.line);
        let mut lines = self.numbered.lines();
        let line = lines.find_map(|line| line.strip_prefix(&start));
        let Some(line) = line else {
            let line = answer.line;
            return Err(format!(
                "line {line} is not a line about the candidate's work"
            ));
        };
        Ok(Pitch {
            experience: experience.to_owned(),
            employer: employer.to_owned(),
            detail: plain(line),
        })
    }
}

const JOINS: [&str; 6] = ["and", "of", "for", "with", "in", "on"];

fn words(text: &str) -> Vec<String> {
    let split = text.split(|letter: char| !letter.is_alphanumeric());
    let words = split.filter(|word| !word.is_empty());
    words.map(str::to_lowercase).collect()
}

/// A line of the resume with no mark of Markdown or of its numbered parts.
fn plain(line: &str) -> String {
    let marked = line.replace("**", "").replace('`', "");
    let words = marked.split_whitespace();
    let is_number = |word: &&str| {
        let inner = word
            .strip_prefix('(')
            .and_then(|word| word.strip_suffix(')'));
        inner.is_some_and(|inner| inner.parse::<usize>().is_ok())
    };
    let words: Vec<_> = words.filter(|word| !is_number(word)).collect();
    words.join(" ")
}

/// Writes what every ask for 1 application says of the candidate.
pub(crate) async fn pitch(run: OpCtx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let read = move |db: &Connection| Material::read(db, &id);
    let material = run.core.store.read(read).await??;
    let text = format!(
        "=== RESUME ===\n{}\n=== POSTING ===\nTitle: {}\n\n{}",
        material.numbered,
        material.title.trim(),
        material.posting.trim()
    );
    let mut request = request(PITCH, text);
    let mut answers = 0;
    let pitch = loop {
        let reply = complete(&run, &request).await?;
        answers += 1;
        let picked = object::<Picked>(&reply.text);
        let wrong = match picked.and_then(|picked| material.pitch(&picked)) {
            Ok(pitch) => break pitch,
            Err(wrong) => wrong,
        };
        if answers == MOST_ANSWERS {
            return Err(CoreError::new(ErrorCode::GateFailed, wrong));
        }
        request.messages.push(Message {
            role: Role::Assistant,
            text: reply.text,
        });
        request.messages.push(Message {
            role: Role::User,
            text: format!("The app refuses this answer: {wrong}. Answer again."),
        });
    };
    let keep = move |db: &Connection| store::set_pitch(db, &input.id, &pitch);
    run.core.store.write(keep).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

/// The input of a run that reads 1 reply.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReplyInput {
    pub id: String,
}

#[derive(Deserialize)]
struct Labelled {
    answer: Answer,
}

/// Reads what 1 reply says. One that the model can't label counts as "other", which the candidate reads.
pub(crate) async fn label(run: OpCtx, input: ReplyInput) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let read = move |db: &Connection| {
        let mut replies = store::replies(db)?.into_iter();
        Ok(replies.find(|reply| reply.id == id && reply.answer.is_none()))
    };
    let Some(reply) = run.core.store.read(read).await? else {
        return Ok(NoOutput {});
    };
    let request = request(REPLY, format!("=== REPLY ===\n{}", reply.quote));
    let answer = match complete(&run, &request).await {
        Ok(said) => match object::<Labelled>(&said.text) {
            Ok(labelled) => labelled.answer,
            Err(wrong) => {
                eprintln!("a model gave no label for a reply: {wrong}");
                Answer::Other
            }
        },
        Err(error) if error.code() == ErrorCode::Cancelled => return Err(error),
        Err(error) => {
            eprintln!("no model could read a reply: {error}");
            Answer::Other
        }
    };
    let keep = move |db: &Connection| store::answer(db, &input.id, answer);
    run.core.store.write(keep).await?;
    changed(&run.core);
    Ok(NoOutput {})
}

fn request(system: &str, text: String) -> Request {
    Request {
        kind: Kind::Draft,
        system: system.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text,
        }],
        max_tokens: MAX_TOKENS,
    }
}

/// The 1 object in a model's answer.
fn object<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    let ends = text.find('{').zip(text.rfind('}'));
    let object = ends.and_then(|(start, end)| text.get(start..=end));
    let object = object.ok_or("the answer has no JSON object")?;
    serde_json::from_str(object).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESUME: &str = "\
# Asha Verma

asha@example.com

## Experience

**Senior engineer, Corvid Labs, Mar 2021 - Present**

- Rewrote the **billing ledger** that carries 2 million transactions a day
- Moved 40 services to Kafka with no lost message
";

    fn material() -> Result<Material, &'static str> {
        let master = Master::read(RESUME).ok_or("the resume has no section")?;
        Ok(Material {
            title: "Backend Engineer".to_owned(),
            posting: String::new(),
            resume: RESUME.to_owned(),
            numbered: master.numbered(),
        })
    }

    fn line_of(material: &Material, text: &str) -> Result<usize, Box<dyn std::error::Error>> {
        let line = material.numbered.lines().find(|line| line.contains(text));
        let number = line.and_then(|line| line.strip_prefix('[')?.split(']').next());
        Ok(number.ok_or("no line has this text")?.parse()?)
    }

    #[test]
    fn a_pitch_has_only_words_of_the_resume() -> Result<(), Box<dyn std::error::Error>> {
        let material = material()?;
        let line = line_of(&material, "Rewrote")?;
        let picked = |experience: &str, employer: &str, line| Picked {
            experience: experience.to_owned(),
            employer: employer.to_owned(),
            line,
        };
        let pitch = material.pitch(&picked("billing ledger and Kafka", "Corvid Labs", line))?;
        assert_eq!(pitch.experience, "billing ledger and Kafka");
        assert_eq!(
            pitch.detail,
            "Rewrote the billing ledger that carries 2 million transactions a day"
        );
        for (experience, employer, line) in [
            ("quantum computing", "Corvid Labs", line),
            ("billing ledger", "Google", line),
            ("billing ledger", "", line),
            ("", "Corvid Labs", line),
            ("billing ledger", "Corvid Labs", 999),
        ] {
            let refused = material.pitch(&picked(experience, employer, line));
            assert!(refused.is_err(), "{experience}, {employer}, {line}");
        }
        Ok(())
    }

    #[test]
    fn a_label_is_1_of_3_words() -> Result<(), String> {
        let read = |text| object::<Labelled>(text).map(|labelled| labelled.answer);
        assert_eq!(read("```json\n{\"answer\": \"yes\"}\n```")?, Answer::Yes);
        assert_eq!(read("{\"answer\":\"other\"}")?, Answer::Other);
        assert!(read("{\"answer\":\"maybe\"}").is_err());
        assert!(read("yes").is_err());
        Ok(())
    }
}
