//! 1 page of a form: what goes in each field, putting it there, and reading it back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use findsyoujobs_store::applicant::{self, Question};
use findsyoujobs_store::apply::{self, Answer, AnswerState, Refused, Source, Status};
use serde_json::json;

use super::ask::{self, Material};
use super::form::{Choice, Control, FieldKey, Sheet, Spot, same_text};
use super::rules::{Decision, Fill, Me, Part, SOURCE, is_phone_code};
use super::words::Said;
use crate::browser::{BrowserError, PageError};
use crate::clock::Deadline;
use crate::documents;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

/// How often the app looks for fields that an answer brought up.
const MOST_LOOKS: usize = 8;
/// A field gets its answer this often before the app says that it does not keep it.
const MOST_TRIES: u8 = 2;

/// Why a run ends before it knows that the form went out.
#[derive(Debug)]
pub(super) struct Stop {
    pub status: Status,
    pub code: ErrorCode,
    pub detail: String,
}

impl Stop {
    pub fn new(status: Status, code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            status,
            code,
            detail: detail.into(),
        }
    }
}

impl<T: Into<CoreError>> From<T> for Stop {
    fn from(error: T) -> Self {
        let error = error.into();
        Self::new(Status::Failed, error.code(), error.detail())
    }
}

/// A question that a rule leaves to a model.
pub(super) struct Asked {
    pub spot: Spot,
    pub options: Vec<String>,
    /// The line of the resume that names the job or the degree this is about.
    pub head: Option<String>,
    /// What the form said of the last answer.
    pub error: Option<String>,
}

/// What the app decided for 1 field.
struct Planned {
    position: u32,
    section: String,
    label: String,
    required: bool,
    source: Source,
    /// `None` leaves the field as it is.
    fill: Option<Fill>,
    state: AnswerState,
}

/// What the form said was wrong with a field, and every answer it refused.
struct Wrong {
    error: String,
    refused: Vec<String>,
    /// The app has no try left, so only the candidate can say it.
    is_last: bool,
}

pub(super) struct Filler {
    pub run: OpCtx,
    pub run_id: String,
    pub folder: PathBuf,
    pub sheet: Arc<Sheet>,
    pub me: Me,
    pub material: Material,
    page: u32,
    plan: HashMap<FieldKey, Planned>,
    wrong: HashMap<FieldKey, Wrong>,
    /// The place of each field on the page, in the order they came up.
    places: HashMap<FieldKey, u32>,
    /// What each text field held when it came up. A form that reads the resume may write in it later.
    first: HashMap<FieldKey, String>,
    pictures: u32,
}

fn said(fill: &Fill) -> String {
    match fill {
        Fill::Text(text) | Fill::Search(text, _) => text.clone(),
        Fill::Pick(labels) => labels.join(", "),
        Fill::Tick(true) => "Yes".to_owned(),
        Fill::Tick(false) => "No".to_owned(),
        Fill::File(path) => name_of(path),
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Whether a field holds what the app put there, as the page reads now.
fn holds(spot: &Spot, fill: &Fill) -> bool {
    let field = &spot.field;
    let is_on = |choice: &Choice, labels: &[String]| choice.on == labels.contains(&choice.label);
    match (field.control, fill) {
        (Control::Checkbox, Fill::Tick(on)) => field.on == *on,
        (Control::File, Fill::File(path)) => field.value == name_of(path),
        (Control::Radio | Control::Buttons | Control::Checkboxes, Fill::Pick(labels)) => {
            field.choices.iter().all(|choice| is_on(choice, labels))
        }
        (_, Fill::Pick(labels)) => {
            let held: Vec<&str> = field.value.split('\n').collect();
            let is_held = |label: &String| {
                let is_part = |held: &&str| !held.is_empty() && label.contains(*held);
                held.contains(&label.as_str()) || held.iter().any(is_part)
            };
            labels.iter().all(is_held)
        }
        (_, Fill::Text(text)) if text.is_empty() => field.value.is_empty(),
        (_, Fill::Text(text)) => same_text(&field.value, text),
        _ => false,
    }
}

impl Filler {
    pub fn new(
        run: OpCtx,
        run_id: String,
        folder: PathBuf,
        sheet: Arc<Sheet>,
        me: Me,
        material: Material,
    ) -> Self {
        Self {
            run,
            run_id,
            folder,
            sheet,
            me,
            material,
            page: 1,
            plan: HashMap::new(),
            wrong: HashMap::new(),
            places: HashMap::new(),
            first: HashMap::new(),
            pictures: 0,
        }
    }

    /// Goes on to the next page of the form.
    pub fn turn(&mut self) {
        self.page += 1;
        self.plan.clear();
        self.wrong.clear();
        self.places.clear();
        self.first.clear();
    }

    /// Answers every field of the page, the ones that an answer brings up too, and reads each back.
    pub async fn fill_page(&mut self) -> Result<(), Stop> {
        for _ in 0..MOST_LOOKS {
            self.sheet.end_banner().await?;
            let mut spots = self.sheet.fields().await?;
            if self.add_entries(&spots).await? {
                spots = self.sheet.fields().await?;
            }
            self.me.has_code_apart |= spots.iter().any(|spot| is_phone_code(&spot.field));
            for spot in &spots {
                let first = self.first.entry(spot.key.clone());
                first.or_insert_with(|| spot.field.value.clone());
            }
            let mut new: Vec<Spot> = spots.into_iter().filter(|spot| self.is_new(spot)).collect();
            for first in [Control::File, Control::Checkbox] {
                if new.iter().any(|spot| spot.field.control == first) {
                    new.retain(|spot| spot.field.control == first);
                }
            }
            if new.is_empty() {
                return self.verify().await;
            }
            self.answer(new).await?;
        }
        let detail = "the form asks more after each answer";
        Err(Stop::new(Status::Failed, ErrorCode::FormStuck, detail))
    }

    /// Presses "Add" until the page has room for every job and every degree of the resume.
    async fn add_entries(&self, spots: &[Spot]) -> Result<bool, Stop> {
        let mut has_added = false;
        for part in [Part::Jobs, Part::Degrees] {
            let shown = spots.iter().filter_map(|spot| Part::of(&spot.key));
            let shown = shown.filter(|(own, _)| *own == part);
            let shown = shown.map(|(_, at)| at + 1).max().unwrap_or(0);
            for _ in shown..self.me.heads(part).len() {
                let buttons = self.sheet.buttons().await?.into_iter();
                let mut adds = buttons.filter(|(_, one)| {
                    let heading = Said::new(&format!("{} {}", one.section, one.text));
                    one.adds() && Part::named(&heading) == Some(part)
                });
                let Some((node, _)) = adds.next() else {
                    break;
                };
                let sights = self.sheet.sights().await?;
                let known: Vec<String> = sights.into_iter().map(|sight| sight.mark).collect();
                self.sheet.click(&node).await?;
                self.sheet.changed(&known, Deadline::FORM_SHOWS).await?;
                has_added = true;
            }
        }
        Ok(has_added)
    }

    fn is_new(&self, spot: &Spot) -> bool {
        self.plan.get(&spot.key).is_none_or(|planned| {
            planned.fill.is_none() && spot.field.required && !planned.required
        })
    }

    /// Answers `spots`: by rule first, then by 1 call to a model for all the rest.
    async fn answer(&mut self, spots: Vec<Spot>) -> Result<(), Stop> {
        let mut asked = Vec::new();
        let mut unknown = Vec::new();
        let mut keys = Vec::new();
        for mut spot in spots {
            let wrong = self.wrong.get(&spot.key);
            spot.field.required |= wrong.is_some();
            let options = self.options(&spot).await?;
            let decision = self.me.decide(&spot.key, &spot.field, &options);
            let decision = match (decision, wrong) {
                (Decision::Fill(fill, source), Some(wrong))
                    if wrong.is_last || wrong.refused.contains(&said(&fill)) =>
                {
                    self.other(&spot, wrong, source)?
                }
                (Decision::AskModel, Some(wrong)) if wrong.is_last => Decision::AskCandidate,
                (decision, _) => decision,
            };
            keys.push(spot.key.clone());
            match decision {
                Decision::Fill(fill, source) => self.keep(&spot, Some(fill), source),
                Decision::Leave => self.keep(&spot, None, Source::LeftEmpty),
                Decision::AskCandidate => unknown.push((spot, options)),
                Decision::NeedsFile => {
                    let label = spot.field.label;
                    return Err(Stop::new(Status::Blocked, ErrorCode::FileNeeded, label));
                }
                Decision::AskModel => asked.push(Asked {
                    head: self.me.head(&spot.key).cloned(),
                    error: wrong.map(|wrong| wrong.error.clone()),
                    options,
                    spot,
                }),
            }
        }
        if !asked.is_empty() {
            let mut answers = ask::answers(&self.run, &self.material, &asked).await?;
            for (at, asked) in asked.into_iter().enumerate() {
                let fill = match answers.remove(&at) {
                    Some(Fill::Text(letter)) if asked.spot.field.control == Control::File => {
                        Some(Fill::File(self.letter(&letter).await?))
                    }
                    fill => fill,
                };
                match fill {
                    Some(fill) if self.is_refused(&asked.spot.key, &fill) => {
                        unknown.push((asked.spot, asked.options));
                    }
                    Some(fill) => self.keep(&asked.spot, Some(fill), Source::Model),
                    None if asked.spot.field.required => unknown.push((asked.spot, asked.options)),
                    None => self.keep(&asked.spot, None, Source::LeftEmpty),
                }
            }
        }
        if !unknown.is_empty() {
            return Err(self.ask_candidate(unknown).await?);
        }
        self.write().await?;
        for key in keys {
            self.put(&key).await?;
        }
        self.write().await
    }

    /// Another way to say what the form refused, or else the candidate says it.
    fn other(&self, spot: &Spot, wrong: &Wrong, source: Source) -> Result<Decision, Stop> {
        if spot.field.control == Control::File {
            let detail = format!("{}: {}", spot.key.label, wrong.error);
            let code = ErrorCode::SubmitRefused;
            return Err(Stop::new(Status::NotSubmitted, code, detail));
        }
        let phone = self.me.national_phone();
        let phone = phone.filter(|phone| !wrong.refused.contains(phone));
        let phone = phone.filter(|_| source != Source::Candidate && !wrong.is_last);
        if Said::new(&spot.field.label).has_any(&["phone", "mobile", "telephone"])
            && let Some(phone) = phone
        {
            return Ok(Decision::Fill(Fill::Text(phone), Source::Applicant));
        }
        Ok(Decision::AskCandidate)
    }

    fn is_refused(&self, key: &FieldKey, fill: &Fill) -> bool {
        let wrong = self.wrong.get(key);
        wrong.is_some_and(|wrong| wrong.refused.contains(&said(fill)))
    }

    fn keep(&mut self, spot: &Spot, fill: Option<Fill>, source: Source) {
        let is_text = matches!(spot.field.control, Control::Text | Control::LongText);
        let is_written_over = is_text && self.first.get(&spot.key) != Some(&spot.field.value);
        let fill = fill.or_else(|| is_written_over.then(|| Fill::Text(String::new())));
        let next = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        let position = *self.places.entry(spot.key.clone()).or_insert(next);
        let state = match fill {
            Some(_) => AnswerState::Planned,
            None => AnswerState::Empty,
        };
        let planned = Planned {
            position,
            section: spot.field.section.clone(),
            label: spot.field.label.clone(),
            required: spot.field.required,
            source,
            fill,
            state,
        };
        self.plan.insert(spot.key.clone(), planned);
    }

    async fn options(&self, spot: &Spot) -> Result<Vec<String>, Stop> {
        let field = &spot.field;
        let is_closed = matches!(
            field.control,
            Control::Combobox | Control::Prompt | Control::Menu
        );
        if !is_closed || field.trap {
            return Ok(super::rules::shown(&field.choices));
        }
        Ok(self.sheet.offered(spot).await?)
    }

    async fn ask_candidate(&self, unknown: Vec<(Spot, Vec<String>)>) -> Result<Stop, CoreError> {
        let labels: Vec<String> = unknown
            .iter()
            .map(|(spot, _)| spot.field.label.clone())
            .collect();
        let now = self.run.core.clock.now();
        let questions: Vec<(Question, Option<Refused>)> = unknown
            .into_iter()
            .map(|(spot, options)| {
                let (key, label) = self.me.question(&spot.field.label);
                let wrong = self.wrong.get(&spot.key);
                let last = wrong.and_then(|wrong| wrong.refused.last());
                let refused = last.or(self.me.learned.get(&key)).map(|answer| Refused {
                    answer: answer.clone(),
                    error: wrong.map(|wrong| wrong.error.clone()).unwrap_or_default(),
                });
                let options = match spot.field.control {
                    Control::Checkbox => json!(["Yes", "No"]),
                    _ => json!(options),
                };
                let question = Question {
                    key,
                    label,
                    options,
                    answer: None,
                };
                (question, refused)
            })
            .collect();
        let run_id = self.run_id.clone();
        let keep = move |db: &_| {
            for (question, _) in &questions {
                applicant::ask(db, question, now)?;
            }
            let asked = questions.into_iter();
            let asked: Vec<_> = asked.map(|(one, refused)| (one.key, refused)).collect();
            apply::asks(db, &run_id, &asked)
        };
        self.run.core.store.write(keep).await?;
        let detail = labels.join("; ");
        Ok(Stop::new(
            Status::WaitingForUser,
            ErrorCode::NeedsAnswer,
            detail,
        ))
    }

    async fn letter(&self, text: &str) -> Result<PathBuf, CoreError> {
        let facts = &self.me.facts;
        let name = format!("{} {}", facts.first_name, facts.last_name);
        let markdown = format!("# {}\n\n{text}\n", name.trim());
        let pdf = documents::printed(&self.run.core, &markdown, "Cover letter").await?;
        let stem = format!("{} Cover letter", name.trim());
        documents::keep(self.folder.clone(), &stem, "pdf", pdf).await
    }

    /// Puts the planned answer in its field.
    async fn put(&mut self, key: &FieldKey) -> Result<(), Stop> {
        for tries in 1..=MOST_TRIES {
            let Some(fill) = self.plan.get(key).and_then(|planned| planned.fill.clone()) else {
                return Ok(());
            };
            let spots = self.sheet.seen_fields().await?;
            let Some(spot) = spots.into_iter().find(|spot| spot.key == *key) else {
                self.set(key, AnswerState::Failed, None);
                return Ok(());
            };
            if holds(&spot, &fill) {
                self.set(key, AnswerState::Filled, None);
                return Ok(());
            }
            match self.act(&spot, &fill).await {
                Ok(Some(held)) => {
                    self.set(key, AnswerState::Filled, Some(held));
                    return Ok(());
                }
                Ok(None) => {}
                Err(error @ (BrowserError::Deadline | BrowserError::PageClosed)) => {
                    return Err(error.into());
                }
                Err(BrowserError::Page(PageError::ClickBlocked { .. })) => {
                    self.sheet.end_banner().await?;
                }
                Err(error) if tries == MOST_TRIES => {
                    eprintln!(
                        "a field of the form did not take its answer: {}",
                        error.code()
                    );
                }
                Err(_) => {}
            }
        }
        self.set(key, AnswerState::Failed, None);
        Ok(())
    }

    fn set(&mut self, key: &FieldKey, state: AnswerState, held: Option<Fill>) {
        if let Some(planned) = self.plan.get_mut(key) {
            planned.state = state;
            planned.fill = held.or(planned.fill.take());
        }
    }

    /// Gives what the field took, or `None` when it has no option for the answer.
    async fn act(&self, spot: &Spot, fill: &Fill) -> Result<Option<Fill>, BrowserError> {
        let sheet = &self.sheet;
        let nodes = spot.field.choices.iter().zip(&spot.choices);
        match (spot.field.control, fill) {
            (Control::File, Fill::File(path)) => {
                let is_there = sheet.upload(&spot.node, path).await?;
                return Ok(is_there.then(|| fill.clone()));
            }
            (Control::Checkbox, Fill::Tick(on)) => sheet.set_checked(&spot.node, *on).await?,
            (Control::Select, Fill::Pick(labels)) => {
                for label in labels {
                    sheet.select(&spot.node, label).await?;
                }
            }
            (Control::Radio, Fill::Pick(labels)) => {
                for (_, node) in nodes.filter(|(choice, _)| labels.contains(&choice.label)) {
                    sheet.set_checked(node, true).await?;
                }
            }
            (Control::Checkboxes, Fill::Pick(labels)) => {
                for (choice, node) in nodes {
                    sheet
                        .set_checked(node, labels.contains(&choice.label))
                        .await?;
                }
            }
            (Control::Buttons, Fill::Pick(labels)) => {
                for (_, node) in nodes.filter(|(choice, _)| labels.contains(&choice.label)) {
                    sheet.click(node).await?;
                }
            }
            (Control::Combobox | Control::Prompt | Control::Menu, Fill::Pick(labels)) => {
                let mut held = Vec::new();
                for label in labels {
                    let is_it = |offered: &[String]| {
                        let own = offered.iter().position(|one| one == label);
                        own.or_else(|| SOURCE.among(offered))
                    };
                    let Some(leaf) = sheet.pick(spot, "", is_it).await? else {
                        return Ok(None);
                    };
                    held.push(leaf);
                }
                if spot.field.multiple {
                    sheet.finish(spot).await?;
                }
                return Ok(Some(Fill::Pick(held)));
            }
            (_, Fill::Search(typed, want)) => {
                let picked = sheet
                    .pick(spot, typed, |offered| want.among(offered))
                    .await?;
                return Ok(picked.map(|label| Fill::Pick(vec![label])));
            }
            (_, Fill::Text(text)) => sheet.type_text(&spot.node, text).await?,
            _ => return Ok(None),
        }
        Ok(Some(fill.clone()))
    }

    /// Compares every field with the plan, and puts right once what a later answer changed. The app
    /// never sends a form that holds something else, or that lacks a required answer.
    async fn verify(&mut self) -> Result<(), Stop> {
        for tries in 1..=MOST_TRIES {
            let mut strays = Vec::new();
            for spot in self.sheet.fields().await? {
                let Some(planned) = self.plan.get(&spot.key) else {
                    continue;
                };
                let is_right = match &planned.fill {
                    Some(fill) => holds(&spot, fill),
                    None => true,
                };
                let is_blank = spot.field.value.is_empty()
                    && !spot.field.on
                    && !spot.field.choices.iter().any(|choice| choice.on);
                if is_right {
                    if planned.fill.is_some() {
                        self.set(&spot.key, AnswerState::Filled, None);
                    }
                } else if planned.required || !is_blank || tries < MOST_TRIES {
                    strays.push(spot);
                } else {
                    self.set(&spot.key, AnswerState::Failed, None);
                }
            }
            let Some(first) = strays.first() else {
                return self.write().await;
            };
            if tries == MOST_TRIES {
                let label = first.key.label.clone();
                for spot in &strays {
                    self.set(&spot.key, AnswerState::Failed, None);
                }
                self.write().await?;
                let is_said = |spot: &Spot| {
                    let planned = self.plan.get(&spot.key);
                    planned.is_some_and(|planned| planned.source == Source::Candidate)
                };
                strays.retain(is_said);
                let mut unknown = Vec::new();
                for spot in strays {
                    let options = self.options(&spot).await?;
                    unknown.push((spot, options));
                }
                if !unknown.is_empty() {
                    return Err(self.ask_candidate(unknown).await?);
                }
                return Err(Stop::new(Status::Failed, ErrorCode::FieldNotFilled, label));
            }
            for spot in strays {
                self.put(&spot.key).await?;
            }
        }
        Ok(())
    }

    /// Takes in what the form says is wrong, so the next look at the page answers those fields anew.
    /// After the last try it asks the candidate.
    pub fn put_right(&mut self, fields: Vec<(FieldKey, String)>, is_last: bool) {
        for (key, error) in fields {
            let planned = self.plan.remove(&key);
            let refused = planned.and_then(|planned| planned.fill.as_ref().map(said));
            let wrong = self.wrong.entry(key).or_insert_with(|| Wrong {
                error: String::new(),
                refused: Vec::new(),
                is_last,
            });
            wrong.error = error;
            wrong.is_last = is_last;
            wrong.refused.extend(refused);
        }
    }

    async fn write(&self) -> Result<(), Stop> {
        let answers: Vec<Answer> = self
            .plan
            .values()
            .map(|planned| Answer {
                page: self.page,
                position: planned.position,
                section: planned.section.clone(),
                label: planned.label.clone(),
                required: planned.required,
                source: planned.source,
                answer: planned.fill.as_ref().map(said).unwrap_or_default(),
                state: planned.state,
            })
            .collect();
        let run_id = self.run_id.clone();
        let write = move |db: &_| apply::write_answers(db, &run_id, &answers);
        Ok(self.run.core.store.write(write).await?)
    }

    /// Keeps a picture of the page as it is.
    pub async fn picture(&mut self) -> Result<(), Stop> {
        let picture = self.sheet.picture().await?;
        self.pictures += 1;
        let stem = self.pictures.to_string();
        documents::keep(self.folder.clone(), &stem, "png", picture).await?;
        let (id, count) = (self.run_id.clone(), self.pictures);
        let keep = move |db: &_| apply::pictured(db, &id, count);
        Ok(self.run.core.store.write(keep).await?)
    }
}
