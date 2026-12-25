//! The job titles the user can pick, and those a model suggests from their resume
//! (`coding-agent/specs/04-onboarding.md`).

use std::sync::LazyLock;

use findsyoujobs_sources::words::fold;
use findsyoujobs_store::{prefs as rows, resume};
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Request, Role, complete};
use crate::places::{Typed, unpacked};
use crate::prefs::{self, Prefs};
use crate::scoring::no_resume;
use crate::settings::stored;

const TITLES: &[u8] = include_bytes!("../data/titles.tsv.gz");
const PROMPT: &str = include_str!("titles.md");
/// Room for the titles and for a model that thinks before it writes.
const MAX_TOKENS: u32 = 4_096;
const MOST: usize = 8;
const LEAST_LETTERS: usize = 2;

struct Title {
    title: Box<str>,
    folded: Box<str>,
    /// Without spaces and hyphens, so "backend" finds "Back End".
    compact: Box<str>,
}

/// The shortest title first.
static INDEX: LazyLock<Result<Vec<Title>, String>> = LazyLock::new(|| {
    let text = unpacked(TITLES)?;
    let mut titles: Vec<Title> = text
        .lines()
        .filter_map(|line| line.split('\t').next())
        .map(|title| {
            let folded = fold(title);
            Title {
                title: title.into(),
                compact: compact(&folded).into(),
                folded: folded.into(),
            }
        })
        .collect();
    titles.sort_by_cached_key(|title| (title.title.chars().count(), title.folded.clone()));
    Ok(titles)
});

fn compact(folded: &str) -> String {
    folded.replace([' ', '-'], "")
}

/// The output of `titles.suggest`: up to 8 job titles, the best first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SuggestedTitles {
    pub titles: Vec<String>,
}

pub async fn suggest(_ctx: Ctx, input: Typed) -> Result<SuggestedTitles, CoreError> {
    let broken = |detail: String| CoreError::new(ErrorCode::ActionPanicked, detail);
    tokio::task::spawn_blocking(move || {
        let titles = INDEX.as_ref().map(|index| matching(index, &input.text));
        titles.map(|titles| SuggestedTitles { titles })
    })
    .await
    .map_err(|stopped| broken(stopped.to_string()))?
    .map_err(|error| broken(format!("the title data is broken: {error}")))
}

/// A title that starts with what the user typed, then one with a word that does, then the rest.
fn matching(index: &[Title], text: &str) -> Vec<String> {
    let typed = fold(text);
    if typed.chars().count() < LEAST_LETTERS {
        return Vec::new();
    }
    let (tight, word) = (compact(&typed), format!(" {typed}"));
    let mut found: [Vec<&str>; 3] = Default::default();
    for title in index {
        let place = if title.compact.starts_with(&tight) {
            0
        } else if title.folded.contains(&word) {
            1
        } else if title.compact.contains(&tight) {
            2
        } else {
            continue;
        };
        found[place].push(&title.title);
        if found[0].len() == MOST {
            break;
        }
    }
    let found = found.concat().into_iter().take(MOST);
    found.map(str::to_owned).collect()
}

/// Asks the connected model which titles the kept resume fits, and keeps its answer. When the user has
/// no title yet, the answer becomes their titles.
pub async fn from_resume(ctx: Ctx, input: NoInput) -> Result<Prefs, CoreError> {
    let kept = ctx.store.read(resume::get).await?.ok_or_else(no_resume)?;
    let request = Request {
        kind: Kind::Extract,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: format!("=== RESUME ===\n{}", kept.source.markdown.trim()),
        }],
        max_tokens: MAX_TOKENS,
    };
    let titles = json!(read(&complete(&ctx, &request).await?.text)?);
    ctx.store
        .write(move |db| {
            rows::suggest(db, &titles, kept.version)?;
            let mut preferences = rows::get(db)?;
            if preferences.titles == json!([]) {
                preferences.titles = titles;
                rows::set(db, &preferences)?;
            }
            Ok(())
        })
        .await?;
    prefs::get(ctx, input).await
}

#[derive(Deserialize)]
struct Answer {
    titles: Vec<String>,
}

/// The first 8 titles of a reply. It drops a title that is no job title, such as one with a tag in it,
/// and a reply with none left is no answer.
fn read(reply: &str) -> Result<Vec<String>, CoreError> {
    let unparseable = |detail: String| CoreError::new(ErrorCode::TitlesUnparseable, detail);
    let object = reply
        .find('{')
        .zip(reply.rfind('}'))
        .and_then(|(start, end)| reply.get(start..=end))
        .ok_or_else(|| unparseable("the reply has no JSON object".to_owned()))?;
    let answer: Answer = serde_json::from_str(object)
        .map_err(|error| unparseable(format!("the reply is not a list of titles: {error}")))?;
    let titles = answer.titles.into_iter().filter(|title| is_title(title));
    let mut titles = prefs::distinct(titles);
    titles.truncate(MOST);
    if titles.is_empty() {
        return Err(unparseable("the reply names no job title".to_owned()));
    }
    Ok(titles)
}

fn is_title(text: &str) -> bool {
    let is_markup = |letter: char| "<>{}[]\\`".contains(letter) || letter.is_control();
    text.contains(char::is_alphabetic)
        && !text.contains(is_markup)
        && text.trim().chars().count() <= prefs::LONGEST
}

/// The titles a model suggested, for the screen that shows the preferences.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FromResume {
    pub titles: Vec<String>,
    /// Whether the user saved another resume after the model read it.
    pub is_old: bool,
}

impl TryFrom<rows::Suggested> for FromResume {
    type Error = CoreError;

    fn try_from(row: rows::Suggested) -> Result<Self, CoreError> {
        Ok(Self {
            titles: stored("suggested_titles", row.titles)?,
            is_old: row.is_old,
        })
    }
}
