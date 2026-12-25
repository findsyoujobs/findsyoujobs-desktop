use findsyoujobs_sources::canonical::canonical_url;
use findsyoujobs_sources::identity::{content_hash, fingerprint, role_key};
use findsyoujobs_sources::words::words;
use findsyoujobs_store::applications::{
    self, Application as Row, Event, EventKind, Logged, Origin, Stage,
};
use findsyoujobs_store::jobs::ManualJob;
use findsyoujobs_store::ops::{RequestedBy, State};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

/// The output of `applications.list`: every application, the one that changed its stage last first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Applications {
    pub applications: Vec<ApplicationCard>,
}

/// 1 application on the board. The title and the company are its job's. A time is in milliseconds
/// since 1970, UTC.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationCard {
    pub id: String,
    pub title: String,
    pub company: String,
    pub stage: Stage,
    pub origin: Origin,
    /// When it was sent, or null when the app does not know.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub applied_at: Option<i64>,
    /// When it came to its stage.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub stage_since: i64,
    /// How well its job fits the candidate, from 0 to 100.
    #[cfg_attr(feature = "schema", schemars(range(max = 100)))]
    pub score: Option<u8>,
    /// Where its tailored resume stands, or null when nobody asked for one.
    pub resume: Option<ResumeState>,
}

/// Where the tailored resume of an application stands.
#[derive(Clone, Copy, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ResumeState {
    Writing,
    Ready,
    /// The writing failed or was stopped, and there is none.
    NotWritten,
}

impl ResumeState {
    fn of(row: &Row) -> Option<Self> {
        match row.tailoring {
            Some(State::Queued | State::Running | State::Waiting) => Some(Self::Writing),
            _ if row.has_resume => Some(Self::Ready),
            Some(_) => Some(Self::NotWritten),
            None => None,
        }
    }
}

/// A whole application, with its history, the newest event first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Application {
    pub card: ApplicationCard,
    /// The link to its posting.
    pub url: Option<String>,
    pub location: String,
    pub notes: String,
    pub history: Vec<ApplicationEvent>,
}

/// 1 change in an application's history. A change of the notes names no stage.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ApplicationEvent {
    pub kind: EventKind,
    pub from_stage: Option<Stage>,
    pub to_stage: Option<Stage>,
    pub made_by: RequestedBy,
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub at: i64,
}

/// The input of `applications.add_manual`: an application the candidate sent outside the app. It
/// needs a link to the posting or the posting's text.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct LogApplication {
    pub title: String,
    pub company: String,
    /// `applied` or a later stage.
    pub stage: Stage,
    /// When it was sent, in milliseconds since 1970, UTC.
    #[cfg_attr(
        feature = "schema",
        schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))
    )]
    pub applied_at: i64,
    pub url: Option<String>,
    /// The posting's text.
    pub text: Option<String>,
    pub notes: Option<String>,
}

/// The application that `applications.get` is about.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApplicationInput {
    pub id: String,
}

/// The input of `applications.move`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct MoveApplication {
    pub id: String,
    pub stage: Stage,
}

/// The input of `applications.update`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ApplicationNotes {
    pub id: String,
    pub notes: String,
}

impl From<Row> for ApplicationCard {
    fn from(row: Row) -> Self {
        Self {
            resume: ResumeState::of(&row),
            score: row.score,
            id: row.id,
            title: row.title,
            company: row.company,
            stage: row.stage,
            origin: row.origin,
            applied_at: row.applied_at,
            stage_since: row.stage_since,
        }
    }
}

impl From<(Row, Vec<Event>)> for Application {
    fn from((mut row, history): (Row, Vec<Event>)) -> Self {
        Self {
            url: row.url.take(),
            location: std::mem::take(&mut row.location),
            notes: std::mem::take(&mut row.notes),
            card: row.into(),
            history: history
                .into_iter()
                .map(|event| ApplicationEvent {
                    kind: event.kind,
                    from_stage: event.from_stage,
                    to_stage: event.to_stage,
                    made_by: event.made_by,
                    at: event.created_at,
                })
                .collect(),
        }
    }
}

pub async fn list(ctx: Ctx, _input: NoInput) -> Result<Applications, CoreError> {
    let rows = ctx.store.read(applications::list).await?;
    Ok(Applications {
        applications: rows.into_iter().map(ApplicationCard::from).collect(),
    })
}

pub async fn get(ctx: Ctx, input: ApplicationInput) -> Result<Application, CoreError> {
    let id = input.id.clone();
    let found = ctx.store.read(move |db| applications::get(db, &id)).await?;
    known(found, input.id)
}

pub async fn add_manual(ctx: Ctx, input: LogApplication) -> Result<Application, CoreError> {
    let now = ctx.clock.now();
    let logged = logged(input, now)?;
    let title = logged.job.title.clone();
    let added = ctx.store.write(move |db| {
        applications::log(db, &logged, now)?.map_or(Ok(None), |id| applications::get(db, &id))
    });
    added
        .await?
        .map(Application::from)
        .ok_or_else(|| CoreError::new(ErrorCode::AlreadyTracked, title))
}

pub async fn change_stage(ctx: Ctx, input: MoveApplication) -> Result<Application, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let moved = ctx.store.write(move |db| {
        applications::change_stage(db, &id, input.stage, RequestedBy::User, now)?;
        applications::get(db, &id)
    });
    known(moved.await?, input.id)
}

pub async fn update(ctx: Ctx, input: ApplicationNotes) -> Result<Application, CoreError> {
    let (id, now) = (input.id.clone(), ctx.clock.now());
    let written = ctx.store.write(move |db| {
        applications::write_notes(db, &id, &input.notes, RequestedBy::User, now)?;
        applications::get(db, &id)
    });
    known(written.await?, input.id)
}

fn known(found: Option<(Row, Vec<Event>)>, id: String) -> Result<Application, CoreError> {
    found
        .map(Application::from)
        .ok_or_else(|| CoreError::new(ErrorCode::UnknownApplication, id))
}

fn logged(input: LogApplication, now: i64) -> Result<Logged, CoreError> {
    let title = named("title", &input.title)?;
    let company = named("company", &input.company)?;
    if matches!(input.stage, Stage::Queued | Stage::SeekingReferral) {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("an application that was sent can't be {}", input.stage),
        ));
    }
    if input.applied_at > now {
        return Err(CoreError::new(
            ErrorCode::InvalidInput,
            "applied_at is in the future",
        ));
    }
    let description = input.text.unwrap_or_default().trim().to_owned();
    let url = match input.url.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(link) => Some(
            canonical_url(link)
                .map_err(|error| CoreError::new(ErrorCode::NotAWebLink, error.to_string()))?,
        ),
    };
    let hash = if url.is_none() {
        Some(content_hash(&description).ok_or_else(|| {
            CoreError::new(
                ErrorCode::NoIdentity,
                "neither a link nor the posting's text",
            )
        })?)
    } else {
        None
    };
    Ok(Logged {
        job: ManualJob {
            canonical_url: url,
            content_hash: hash,
            fingerprint: fingerprint(&description),
            search_text: words(&format!("{title} {company}"), &[]).join(" "),
            role_key: role_key(&company, &title),
            title,
            company,
            description,
        },
        stage: input.stage,
        notes: input.notes.unwrap_or_default(),
        applied_at: input.applied_at,
    })
}

fn named(field: &str, value: &str) -> Result<String, CoreError> {
    match value.trim() {
        "" => Err(CoreError::new(
            ErrorCode::InvalidInput,
            format!("the {field} is empty"),
        )),
        name => Ok(name.to_owned()),
    }
}
