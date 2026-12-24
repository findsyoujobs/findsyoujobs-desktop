//! How well a job fits the candidate (`coding-agent/specs/06-scoring.md`).

mod llm;

#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};

use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::complete;

/// A shorter description says too little to judge a job by.
const MIN_DESCRIPTION: usize = 200;

/// The input of `scoring.score`: 1 job and the resume it is judged against, as text.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ScoreInput {
    /// The resume, in markdown.
    pub resume: String,
    pub posting: PostingText,
    /// What the candidate wants, in their own words: locations, roles, work authorization.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub preferences: String,
}

/// A job as its posting words it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct PostingText {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub company: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub location: String,
    pub description: String,
}

/// How well 1 job fits the candidate.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct JobScore {
    /// From 0 to 100.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: u8,
    pub method: Method,
    /// 1 to 4 lines, the most useful first.
    pub reasons: Vec<String>,
    /// The match table, the gaps and what changed the score, in markdown.
    pub breakdown_md: String,
    /// The axes the method could judge. One it could not judge is absent.
    pub factors: Vec<Factor>,
    /// The model that answered, by the provider's name for it.
    pub model: String,
    /// What the call cost in US dollars, or null when the provider does not say.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub cost_usd: Option<f64>,
}

/// How a score was made.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Method {
    Llm,
}

/// 1 axis of a score.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Factor {
    pub axis: Axis,
    /// From 0 to 1, where 1 is a full match.
    pub value: f64,
    pub evidence: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    HardRequirements,
    CoreStack,
    Years,
    Level,
    LocationPreference,
    Logistics,
    NiceToHaves,
}

/// Asks the connected model for the score. It stores nothing.
pub async fn score(ctx: Ctx, input: ScoreInput) -> Result<JobScore, CoreError> {
    if input.resume.trim().is_empty() {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "the resume is empty",
        ));
    }
    let length = input.posting.description.trim().chars().count();
    if length < MIN_DESCRIPTION {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("the description has {length} characters, and a score needs {MIN_DESCRIPTION}"),
        ));
    }
    let reply = complete(&ctx, &llm::request(&input)).await?;
    llm::read(reply)
}

#[cfg(feature = "schema")]
fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}
