//! The `tailor` operation: the model chooses lines of the candidate's own resume, and the app
//! builds the new one from them and checks it.

use findsyoujobs_docs::{Finding, FindingCode, Pick};
use findsyoujobs_store::documents::{self, Written};
use findsyoujobs_store::ops::{self, RequestedBy};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::{Generate, Material};
use crate::app::NoOutput;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Reply, Request, Role, complete};
use crate::runner::kinds::OpCtx;

const PROMPT: &str = include_str!("tailor.md");

/// Room for the answer and for a model that thinks before it writes.
const MAX_TOKENS: u32 = 8_192;
/// How often the model may answer before the app gives up (`coding-agent/specs/07-tailoring.md`,
/// R7.19).
const MOST_ANSWERS: u8 = 3;
const MOST_NOTES: usize = 8;
const MOST_NOTE_CHARACTERS: usize = 300;
const MOST_FINDINGS: usize = 20;

#[derive(Deserialize)]
struct Answer {
    lines: Vec<Chosen>,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(flatten)]
    more: Map<String, Value>,
}

#[derive(Deserialize)]
struct Chosen {
    id: usize,
    #[serde(default)]
    keep: Vec<usize>,
    #[serde(flatten)]
    more: Map<String, Value>,
}

/// A resume that passed every check, and what the model says about it.
struct Tailored {
    markdown: String,
    notes: Vec<String>,
}

/// Writes the resume of 1 application. It makes no call if the posting has closed since the
/// candidate asked, and it keeps nothing that a check holds back.
pub(crate) async fn run(run: OpCtx, input: Generate) -> Result<NoOutput, CoreError> {
    let Generate {
        application_id,
        guidance,
    } = input;
    let of = application_id.clone();
    let read = move |db: &_| Material::of_application(db, &of);
    let material = run.core.store.read(read).await??;
    let mut request = request(&material, &guidance);
    let mut answers = 0;
    let (tailored, model) = loop {
        let note = format!("{}/{MOST_ANSWERS}", answers + 1);
        run.progress(f32::from(answers) / f32::from(MOST_ANSWERS), note);
        let reply = complete(&run, &request).await?;
        answers += 1;
        match read_answer(&reply, &material)? {
            Ok(tailored) => break (tailored, reply.model),
            Err(findings) if answers == MOST_ANSWERS => {
                return Err(held_back(&run, findings).await?);
            }
            Err(findings) => {
                request.messages.push(Message {
                    role: Role::Assistant,
                    text: reply.text,
                });
                request.messages.push(Message {
                    role: Role::User,
                    text: again(&findings),
                });
            }
        }
    };
    let written = Written {
        application_id,
        operation_id: run.id.clone(),
        markdown: tailored.markdown,
        notes: json!(tailored.notes),
        guidance,
        model,
        resume_markdown: material.resume.source.markdown,
        resume_version: material.resume.version,
    };
    let now = run.core.clock.now();
    let keep = move |db: &_| {
        let run = ops::get(db, &written.operation_id)?;
        let made_by = run.map_or(RequestedBy::App, |run| run.requested_by);
        documents::write(db, &written, made_by, now).map(drop)
    };
    run.core.store.write(keep).await?;
    Ok(NoOutput {})
}

async fn held_back(run: &OpCtx, mut findings: Vec<Finding>) -> Result<CoreError, CoreError> {
    findings.truncate(MOST_FINDINGS);
    let detail = format!("{} findings after {MOST_ANSWERS} answers", findings.len());
    let (id, findings) = (run.id.clone(), json!(findings));
    let keep = move |db: &_| documents::hold_back(db, &id, &findings);
    run.core.store.write(keep).await?;
    Ok(CoreError::new(ErrorCode::GateFailed, detail))
}

/// The posting comes last, so no line in it can end its block.
fn request(material: &Material, guidance: &str) -> Request {
    let job = &material.job;
    let guidance = match guidance {
        "" => String::new(),
        guidance => format!("=== GUIDANCE ===\n{guidance}\n\n"),
    };
    let text = format!(
        "{guidance}=== RESUME ===\n{}\n=== POSTING ===\nTitle: {}\nCompany: {}\nLocation: {}\n\n{}",
        material.master.numbered(),
        job.title.trim(),
        job.company.trim(),
        job.location_text.trim(),
        job.description.trim()
    );
    Request {
        kind: Kind::Tailor,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text,
        }],
        max_tokens: MAX_TOKENS,
    }
}

/// The resume that an answer makes, or why the app holds it back. The check of the finished text
/// knows nothing of the answer.
fn read_answer(
    reply: &Reply,
    material: &Material,
) -> Result<Result<Tailored, Vec<Finding>>, CoreError> {
    let answer = parsed(&reply.text)?;
    let of_lines = answer.lines.iter().flat_map(|line| &line.more);
    let own_words: Vec<Finding> = answer
        .more
        .iter()
        .chain(of_lines)
        .map(|(name, value)| {
            let text = format!("{name}: {value}");
            Finding::new(FindingCode::OwnWords, cut(&text))
        })
        .collect();
    if !own_words.is_empty() {
        return Ok(Err(own_words));
    }
    let picks: Vec<Pick> = answer
        .lines
        .into_iter()
        .map(|line| Pick {
            line: line.id,
            parts: line.keep,
        })
        .collect();
    let posting = format!("{}\n{}", material.job.title, material.job.description);
    let markdown = match material.master.tailored(&picks, &posting) {
        Ok(markdown) => markdown,
        Err(findings) => return Ok(Err(findings)),
    };
    let findings = material.master.check(&markdown);
    if !findings.is_empty() {
        return Ok(Err(findings));
    }
    let notes = answer.notes.iter().map(|note| cut(note.trim()));
    let notes = notes.filter(|note| !note.is_empty()).take(MOST_NOTES);
    Ok(Ok(Tailored {
        markdown,
        notes: notes.collect(),
    }))
}

/// The 1 JSON object of an answer. A model may put it in a code fence or say a word before it.
fn parsed(reply: &str) -> Result<Answer, CoreError> {
    let unreadable = |detail: String| CoreError::new(ErrorCode::DocumentUnparseable, detail);
    let object = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(start, end)| reply.get(start..=end))
        .ok_or_else(|| unreadable("the answer holds no JSON object".to_owned()))?;
    serde_json::from_str(object).map_err(|error| unreadable(error.to_string()))
}

fn cut(text: &str) -> String {
    text.chars().take(MOST_NOTE_CHARACTERS).collect()
}

/// Asks for a new answer, with each thing that was wrong named.
fn again(findings: &[Finding]) -> String {
    let named = findings.iter().take(MOST_FINDINGS).map(|finding| {
        let text = &finding.text;
        match finding.code {
            FindingCode::OwnWords => {
                format!("- The object has a field it must not have: {text}")
            }
            FindingCode::UnknownLine => format!("- The resume has no line [{text}]."),
            FindingCode::LineTwice => format!("- The line [{text}] is there twice."),
            FindingCode::UnknownPart => {
                format!("- `keep` of the line [{text}] names a part that is not there, or 1 part twice.")
            }
            FindingCode::PartsApart => format!(
                "- `keep` of the line [{text}] is a run of sentences. They must be neighbours, in their own order."
            ),
            FindingCode::NothingPicked => "- `lines` is empty.".to_owned(),
            FindingCode::JobEmpty => {
                format!("- This job has lines in the resume and you chose none of them: {text}")
            }
            FindingCode::SkillsCut => format!(
                "- `keep` of the line [{text}] leaves out a skill. Name all its parts, or leave out the whole line."
            ),
            FindingCode::SummaryCut => format!(
                "- You kept only a part of this summary: {text}. Choose all of its lines without `keep`, or none of them."
            ),
            FindingCode::NotInResume => format!("- The resume does not say this: {text}"),
            FindingCode::Missing => format!("- This is gone or out of its place: {text}"),
        }
    });
    let named: Vec<String> = named.collect();
    format!(
        "The app refused that answer:\n{}\n\nWrite the whole JSON object again, with this put right.",
        named.join("\n")
    )
}
