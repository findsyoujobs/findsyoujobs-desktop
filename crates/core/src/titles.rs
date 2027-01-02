//! The job titles the user can pick, and those a model suggests from their resume
//! (`coding-agent/specs/04-onboarding.md`).

use std::cmp::Reverse;
use std::collections::HashSet;
use std::iter::zip;
use std::sync::{Arc, LazyLock};

use findsyoujobs_sources::words::fold;
use findsyoujobs_store::llm::{self, CallOf};
use findsyoujobs_store::ops::{self, RequestedBy, State};
use findsyoujobs_store::{Connection, StoreError, holds, prefs as rows, resume};
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::app::{NoInput, NoOutput};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::llm::holds::Hold;
use crate::llm::{CostSource, Kind, Message, Request, Role, complete};
use crate::places::{self, Typed, fields, unpacked};
use crate::prefs::{self, Prefs, spelled_out};
use crate::runner::kinds::OpCtx;
use crate::scoring::no_resume;
use crate::search;
use crate::settings::{known, stored};

/// The kind of operation that asks a model for the titles a resume fits.
pub const KIND: &str = "titles";

const TITLES: &[u8] = include_bytes!("../data/titles.tsv.gz");
const PROMPT: &str = include_str!("titles.md");
/// Room for the titles and for a model that thinks before it writes.
const MAX_TOKENS: u32 = 4_096;
const MOST: usize = 8;
const LEAST_LETTERS: usize = 2;
const LEAST_FOR_A_SLIP: usize = 5;
const MOST_NEAREST: usize = 3;
/// How much 2 titles with the same words are alike.
const ALL_ALIKE: usize = 100;

struct Title {
    title: Box<str>,
    /// In 1 spelling, as [`spelled_out`] gives it.
    words: Box<str>,
    /// Without spaces, so "backe" and "back e" both find "Backend".
    compact: Box<str>,
    /// The first letter of each word, or empty when no 2 employers use the title.
    initials: Box<str>,
}

/// The title that most employers use first, then the one with the fewest letters once its short spellings are
/// written out. Each title is there in its most common spelling.
static INDEX: LazyLock<Result<Vec<Title>, String>> = LazyLock::new(|| {
    let read = |line: &str| -> Result<(u32, String, String), String> {
        let [employers, title] = fields(line)?;
        let employers = employers.parse().map_err(|_| line.to_owned())?;
        Ok((employers, title.to_owned(), spelled_out(title)))
    };
    let mut titles = unpacked(TITLES)?
        .lines()
        .map(read)
        .collect::<Result<Vec<_>, _>>()?;
    titles.sort_by_key(|(employers, _, words)| (Reverse(*employers), words.len()));
    let mut seen = HashSet::new();
    let titles = titles
        .into_iter()
        .filter(|(_, _, words)| seen.insert(words.clone()))
        .map(|(employers, title, words)| Title {
            title: title.into(),
            initials: words
                .split(' ')
                .filter_map(|word| word.chars().next().filter(|_| employers > 0))
                .collect(),
            compact: words.replace(' ', "").into(),
            words: words.into(),
        })
        .collect();
    Ok(titles)
});

/// The output of `titles.suggest`: up to 8 job titles, the best first.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct SuggestedTitles {
    pub titles: Vec<String>,
}

pub async fn suggest(_ctx: Ctx, input: Typed) -> Result<SuggestedTitles, CoreError> {
    let titles = look_up(input.text, matching).await?;
    Ok(SuggestedTitles { titles })
}

/// Up to 3 titles like this one, the nearest first.
pub(crate) async fn nearest(title: String) -> Result<Vec<String>, CoreError> {
    look_up(title, like).await
}

async fn look_up(
    text: String,
    find: fn(&[Title], &str) -> Vec<String>,
) -> Result<Vec<String>, CoreError> {
    let broken = |detail: String| CoreError::new(ErrorCode::ActionPanicked, detail);
    tokio::task::spawn_blocking(move || INDEX.as_ref().map(|index| find(index, &text)))
        .await
        .map_err(|stopped| broken(stopped.to_string()))?
        .map_err(|error| broken(format!("the title data is broken: {error}")))
}

/// The titles whose words start with the letters of the text, as "EM" names an Engineering Manager, then those
/// that share at least half of their words with it. The words count as typed and with short forms written out.
fn like(index: &[Title], text: &str) -> Vec<String> {
    let (own, typed) = (spelled_out(text), fold(text));
    let likeness = |title: &Title| {
        if *title.initials == *own {
            return ALL_ALIKE;
        }
        shared(&own, &title.words).max(shared(&typed, &fold(&title.title)))
    };
    let is_used = |title: &&Title| !title.initials.is_empty() && *title.words != *own;
    let mut found: Vec<(usize, &str)> = index
        .iter()
        .filter(is_used)
        .map(|title| (likeness(title), &*title.title))
        .filter(|(likeness, _)| *likeness >= ALL_ALIKE / 2)
        .collect();
    found.sort_by_key(|(likeness, _)| Reverse(*likeness));
    let nearest = found.into_iter().take(MOST_NEAREST);
    nearest.map(|(_, title)| title.to_owned()).collect()
}

/// How many of the words of 2 titles are the same, or 1 letter apart.
fn shared(typed: &str, title: &str) -> usize {
    let typed: Vec<&str> = typed.split(' ').collect();
    let title: Vec<&str> = title.split(' ').collect();
    let is_shared = |typed: &&&str| title.iter().any(|word| is_nearly(word, typed));
    ALL_ALIKE * 2 * typed.iter().filter(is_shared).count() / (typed.len() + title.len())
}

fn is_nearly(word: &str, typed: &str) -> bool {
    word == typed
        || typed.len().abs_diff(word.len()) <= 1
            && typed.len() >= LEAST_FOR_A_SLIP
            && nearly_starts(word, typed)
}

/// The titles that start with what the user typed or have it as their initials, then those with a word that
/// starts with it. The typed text counts as it is and with its short spellings written out, since the last
/// word may be half typed. When no title has the text, it gives the titles that the text may have meant.
fn matching(index: &[Title], text: &str) -> Vec<String> {
    let typed = [spelled_out(text), fold(text)];
    if typed[0].chars().count() < LEAST_LETTERS {
        return Vec::new();
    }
    let meant: Vec<&str> = typed[0].split(' ').collect();
    let starts = typed.each_ref().map(|typed| typed.replace(' ', ""));
    let words = typed.each_ref().map(|typed| format!(" {typed}"));
    let mut found: [Vec<&str>; 2] = Default::default();
    for title in index {
        let starts_with = |start: &String| title.compact.starts_with(start);
        let place = if starts.iter().any(starts_with) || *title.initials == *starts[0] {
            0
        } else if words.iter().any(|word| title.words.contains(word)) {
            1
        } else {
            continue;
        };
        found[place].push(&title.title);
        if found[0].len() == MOST {
            break;
        }
    }
    let mut found = found.concat();
    if found.is_empty() {
        let may_be = |title: &&Title| {
            let words: Vec<&str> = title.words.split(' ').collect();
            let mut runs = words.windows(meant.len());
            runs.any(|run| zip(run, &meant).all(|(word, typed)| nearly_starts(word, typed)))
        };
        found.extend(
            index
                .iter()
                .filter(may_be)
                .map(|title| &*title.title)
                .take(MOST),
        );
    }
    found.into_iter().take(MOST).map(str::to_owned).collect()
}

/// Whether the word starts with the typed letters. In 5 letters or more, 1 letter after the first may be
/// wrong, missing, extra or swapped with the next one.
fn nearly_starts(word: &str, typed: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    let typed: Vec<char> = typed.chars().collect();
    let same = zip(&word, &typed)
        .take_while(|(one, other)| one == other)
        .count();
    let (left, left_typed) = (&word[same..], &typed[same..]);
    let [_, after @ ..] = left_typed else {
        return true;
    };
    if same == 0 || typed.len() < LEAST_FOR_A_SLIP {
        return false;
    }
    let next = left.get(1..).unwrap_or_default();
    let is_swapped = match (left, left_typed) {
        ([one, two, left @ ..], [other, another, typed @ ..]) => {
            (one, two) == (another, other) && left.starts_with(typed)
        }
        _ => false,
    };
    is_swapped || left.starts_with(after) || next.starts_with(after) || next.starts_with(left_typed)
}

/// Queues the call that the user asked for. If a call of the app waits or runs, that one becomes the
/// user's, so no spend limit stops it and only 1 call is paid.
pub async fn from_resume(ctx: Ctx, input: NoInput) -> Result<Prefs, CoreError> {
    let read = |db: &_| Ok((resume::titles_id(db)?, has_model(db)?));
    let (kept, has_model) = ctx.store.read(read).await?;
    kept.ok_or_else(no_resume)?;
    if !has_model {
        let detail = "no model does the work extract";
        return Err(CoreError::new(ErrorCode::NoModel, detail));
    }
    let by = ctx.caller.requested_by();
    let runner = Arc::clone(&ctx.runner);
    let claim = move |db: &Connection, id: &str| {
        let last = match resume::titles_id(db)?.flatten() {
            Some(last) => ops::get(db, &last)?,
            None => None,
        };
        let open = last
            .filter(|last| matches!(last.state, State::Queued | State::Running | State::Waiting));
        match &open {
            Some(open) => runner.hurry(db, &open.id, by)?,
            None => resume::set_titles_id(db, id)?,
        }
        Ok(open.is_none())
    };
    ctx.runner
        .submit_if(KIND, &ctx.caller, json!({}), claim)
        .await?;
    prefs::get(ctx, input).await
}

/// Queues the 1 call that the app makes by itself for each resume, once the app has the resume and a
/// model to read it. A call that failed counts, so the app never repeats it by itself.
pub(crate) async fn ask_once(ctx: &Ctx) -> Result<(), CoreError> {
    let claim = |db: &Connection, id: &str| {
        let is_due = resume_waits(db)? && has_model(db)?;
        if is_due {
            resume::set_titles_id(db, id)?;
        }
        Ok(is_due)
    };
    ctx.runner
        .submit_if(KIND, RequestedBy::App, json!({}), claim)
        .await
}

/// Whether the app keeps a resume whose titles no model was asked for.
pub(crate) fn resume_waits(db: &Connection) -> Result<bool, StoreError> {
    Ok(resume::titles_id(db)? == Some(None))
}

fn has_model(db: &Connection) -> Result<bool, StoreError> {
    Ok(llm::route(db, Kind::Extract.name())?.model.is_some())
}

/// Asks the connected model which titles the kept resume fits, and keeps its answer. When the user has
/// no title yet, the answer becomes their titles. A resume that replaced the one this run was queued
/// for has a run of its own, so this one makes no call or drops its answer.
pub(crate) async fn run(run: OpCtx, _input: NoInput) -> Result<NoOutput, CoreError> {
    let id = run.id.clone();
    let find = move |db: &_| Ok((is_current(db, &id)?, resume::get(db)?));
    let (true, Some(kept)) = run.core.store.read(find).await? else {
        return Ok(NoOutput {});
    };
    let request = Request {
        kind: Kind::Extract,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: format!("=== RESUME ===\n{}", kept.source.markdown.trim()),
        }],
        max_tokens: MAX_TOKENS,
    };
    let titles = json!(read(&complete(&run, &request).await?.text)?);
    let id = run.id.clone();
    let index = places::index().await?;
    run.core
        .store
        .write(move |db| {
            if !is_current(db, &id)? {
                return Ok(Ok(()));
            }
            rows::suggest(db, &titles, kept.version)?;
            let mut preferences = rows::get(db)?;
            if preferences.titles == json!([]) {
                preferences.titles = titles;
                return search::set(db, index, &preferences);
            }
            Ok(Ok(()))
        })
        .await??;
    Ok(NoOutput {})
}

fn is_current(db: &Connection, id: &str) -> Result<bool, StoreError> {
    Ok(resume::titles_id(db)?.flatten().as_deref() == Some(id))
}

/// The call for the titles of the kept resume.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TitlesCall {
    pub state: State,
    pub error_code: Option<ErrorCode>,
    /// The model that the app asked, or null when no request left.
    pub model: Option<String>,
    /// In US dollars, or null when nobody knows.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub cost_usd: Option<f64>,
    /// Null until the call ends, and when no request left.
    pub cost_source: Option<CostSource>,
    /// What the call waits for before it goes out, or null.
    pub waits_for: Option<Hold>,
}

/// The rows behind a [`TitlesCall`].
pub(crate) type CallRows = (ops::Operation, Option<CallOf>, Option<holds::Hold>);

pub(crate) fn last_call(db: &Connection) -> Result<Option<CallRows>, StoreError> {
    let Some(id) = resume::titles_id(db)?.flatten() else {
        return Ok(None);
    };
    let Some(operation) = ops::get(db, &id)? else {
        return Ok(None);
    };
    let hold = holds::of(db, &id)?;
    Ok(Some((operation, llm::call_of(db, &id)?, hold)))
}

impl TryFrom<CallRows> for TitlesCall {
    type Error = CoreError;

    fn try_from((operation, call, hold): CallRows) -> Result<Self, CoreError> {
        let error_code = operation.error_code.as_deref();
        let source = call.as_ref().and_then(|call| call.cost_source.as_deref());
        Ok(Self {
            state: operation.state,
            error_code: error_code
                .map(|code| known("error_code", code))
                .transpose()?,
            cost_usd: call.as_ref().and_then(|call| call.cost_usd),
            cost_source: source
                .map(|source| known("cost_source", source))
                .transpose()?,
            model: call.map(|call| call.model),
            waits_for: hold.map(Hold::of).transpose()?,
        })
    }
}

#[cfg(feature = "schema")]
fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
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
    let mut titles = prefs::distinct(titles, spelled_out);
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

impl FromResume {
    /// The suggested titles. One that the user has under another spelling reads as the user wrote it.
    pub(crate) fn read(row: rows::Suggested, kept: &[String]) -> Result<Self, CoreError> {
        let titles: Vec<String> = stored("suggested_titles", row.titles)?;
        let as_kept = |title: String| {
            let words = spelled_out(&title);
            let same = kept.iter().find(|kept| spelled_out(kept) == words);
            same.cloned().unwrap_or(title)
        };
        Ok(Self {
            titles: titles.into_iter().map(as_kept).collect(),
            is_old: row.is_old,
        })
    }
}
