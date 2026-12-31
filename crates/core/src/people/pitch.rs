use findsyoujobs_docs::Master;
use findsyoujobs_store::people::{self as store, Answer, Pitch};
use findsyoujobs_store::{Connection, StoreError, applications, jobs, resume};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::changed;
use super::words::one_line;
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
    resume: Master,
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
        let Some(resume) = Master::read(&resume.source.markdown) else {
            let detail = "the resume has no section";
            return Ok(Err(CoreError::new(ErrorCode::ResumeFlat, detail)));
        };
        Ok(Ok(Self {
            title: job.title,
            posting: job.description.chars().take(MOST_POSTING).collect(),
            resume,
        }))
    }

    /// The pitch that an answer makes, or what is wrong with it. The work and the employer stand together
    /// in the 1 entry of the resume that the line is from, so the ask gives no work to another employer.
    fn pitch(&self, answer: &Picked) -> Result<Pitch, String> {
        let experience = plain(&answer.experience);
        let experience = experience.trim_end_matches('.');
        let employer = plain(&answer.employer);
        if experience.is_empty() || experience.chars().count() > MOST_EXPERIENCE {
            let wrong = format!("`experience` has to have 1 to {MOST_EXPERIENCE} characters");
            return Err(wrong);
        }
        let number = answer.line;
        let Some(entry) = self.resume.entry(number) else {
            return Err(format!(
                "line {number} is not a line about the candidate's work"
            ));
        };
        if entry.head.is_empty() {
            return Err(format!(
                "line {number} belongs to no job, project or school"
            ));
        }
        let mut head = entry.head.iter();
        if !head.any(|line| has_words(&plain(line), &employer)) {
            return Err(format!(
                "line {number} is not from \"{employer}\", as the resume spells it"
            ));
        }
        let lines = entry.lines.iter().chain([&entry.line]);
        let lines: Vec<_> = lines.map(|line| plain(line).to_lowercase()).collect();
        let work = experience.to_lowercase();
        let mut parts = work
            .split(',')
            .flat_map(|part| part.trim().trim_start_matches("and ").split(" and "));
        if let Some(part) = parts.find(|part| !lines.iter().any(|line| has_words(line, part))) {
            return Err(format!(
                "no line of the entry of line {number} has the words \"{part}\" side by side"
            ));
        }
        Ok(Pitch {
            experience: experience.to_owned(),
            employer,
            detail: plain(&entry.line),
        })
    }
}

/// The marks that can stand right before or after a whole word. A plus or a number sign can't, because
/// "C" is not "C++".
const ROUND_WORDS: &str = "()[]{}/|\"'*_,;:\u{2013}\u{2014}\u{2018}\u{2019}\u{201c}\u{201d}";

/// Whether a line has these whole words side by side.
fn has_words(line: &str, words: &str) -> bool {
    let is_end = |letter: Option<char>| {
        letter.is_none_or(|letter| letter.is_whitespace() || ROUND_WORDS.contains(letter))
    };
    let is_whole = |(at, found): (usize, &str)| {
        let before = line.get(..at).unwrap_or_default();
        let after = line.get(at + found.len()..).unwrap_or_default();
        is_end(before.chars().next_back()) && is_end(after.trim_start_matches('.').chars().next())
    };
    words.contains(char::is_alphanumeric) && line.match_indices(words).any(is_whole)
}

/// A line of the resume with no mark of Markdown.
fn plain(line: &str) -> String {
    one_line(&line.replace("**", "").replace('`', ""))
}

/// Writes what every ask for 1 application says of the candidate.
pub(crate) async fn pitch(run: OpCtx, input: ApplicationInput) -> Result<NoOutput, CoreError> {
    let id = input.id.clone();
    let read = move |db: &Connection| Material::read(db, &id);
    let material = run.core.store.read(read).await??;
    let text = format!(
        "=== RESUME ===\n{}\n=== POSTING ===\nTitle: {}\n\n{}",
        material.resume.numbered(),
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

**Engineer, Kelpie Pay, 2018 - 2021**

- Built payment ledgers for 3 banks
";

    fn material() -> Result<Material, &'static str> {
        Ok(Material {
            title: "Backend Engineer".to_owned(),
            posting: String::new(),
            resume: Master::read(RESUME).ok_or("the resume has no section")?,
        })
    }

    fn line_of(material: &Material, text: &str) -> Result<usize, Box<dyn std::error::Error>> {
        let numbered = material.resume.numbered();
        let line = numbered.lines().find(|line| line.contains(text));
        let number = line.and_then(|line| line.strip_prefix('[')?.split(']').next());
        Ok(number.ok_or("no line has this text")?.parse()?)
    }

    fn picked(experience: &str, employer: &str, line: usize) -> Picked {
        Picked {
            experience: experience.to_owned(),
            employer: employer.to_owned(),
            line,
        }
    }

    #[test]
    fn a_pitch_has_only_words_of_the_resume() -> Result<(), Box<dyn std::error::Error>> {
        let material = material()?;
        let line = line_of(&material, "Rewrote")?;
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
    fn the_work_the_employer_and_the_line_of_a_pitch_are_of_1_entry()
    -> Result<(), Box<dyn std::error::Error>> {
        let material = material()?;
        let kafka = line_of(&material, "Kafka")?;
        let banks = line_of(&material, "3 banks")?;
        let pitch = material.pitch(&picked("payment ledgers", "Kelpie Pay", banks))?;
        assert_eq!(pitch.employer, "Kelpie Pay");
        for (experience, employer, line) in [
            ("payment ledgers", "Corvid Labs", kafka),
            ("payment ledgers", "Corvid Labs", banks),
            ("payment ledgers", "Kelpie Pay", kafka),
            ("Kafka and payment ledgers", "Corvid Labs", kafka),
        ] {
            let refused = material.pitch(&picked(experience, employer, line));
            assert!(refused.is_err(), "{experience}, {employer}, {line}");
        }
        Ok(())
    }

    /// Each word stands in the entry, and the entry says none of this.
    #[test]
    fn a_pitch_joins_no_words_that_stand_apart() -> Result<(), Box<dyn std::error::Error>> {
        let material = material()?;
        let kafka = line_of(&material, "Kafka")?;
        for experience in [
            "2 million services",
            "Kafka with 40 transactions",
            "billing Kafka",
            "lost ledger",
            "ledger for Kafka",
            "Kafka, and",
            "and",
            "Kafka++",
        ] {
            let refused = material.pitch(&picked(experience, "Corvid Labs", kafka));
            assert!(refused.is_err(), "{experience}");
        }
        for employer in ["Corvid", "orvid Labs", "corvid labs", "Kafka", " ", "-"] {
            let refused = material.pitch(&picked("40 services", employer, kafka));
            assert_eq!(refused.is_err(), employer != "Corvid", "{employer}");
        }
        let pitch = material.pitch(&picked("40 services\n and Kafka.", "Corvid Labs", kafka))?;
        assert_eq!(pitch.experience, "40 services and Kafka");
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
