//! 1 page of a form: what goes in each field, putting it there, and reading it back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use findsyoujobs_store::applicant::{self, Question};
use findsyoujobs_store::apply::{self, Answer, AnswerState, Source, Status};
use serde_json::json;

use super::ask::{self, Checked, Material};
use super::form::{Control, Field, FieldKey, Offer, Sheet, Spot, same_text};
use super::rules::{Decision, Fill, Gated, Me, Offered, Part, is_phone_code};
use super::words::Said;
use crate::browser::{BrowserError, PageError};
use crate::clock::Deadline;
use crate::documents;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;

#[cfg(test)]
mod fill_test;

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
    pub offer: Offer,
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
    /// `None` leaves the field as it is.
    answer: Option<Gated>,
    /// What the field offered when the app decided.
    offer: Offer,
    state: AnswerState,
}

impl Planned {
    fn fill(&self) -> Option<&Fill> {
        self.answer.as_ref().map(Gated::fill)
    }
}

/// What a field did with its answer.
enum Took {
    It,
    Nothing,
    /// The list has more below the option that the app chose, and this answers that.
    Below(Gated),
    /// The list has more below the option, and the candidate has to choose there.
    Asks(Box<Spot>, Offer),
    /// The field no longer offers the option.
    Gone,
}

/// What the form said was wrong with a field, and every answer it refused.
struct Wrong {
    error: String,
    refused: Vec<String>,
}

pub(super) struct Filler {
    pub run: OpCtx,
    pub run_id: String,
    pub application_id: String,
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
        Fill::Text(text) => text.clone(),
        Fill::Pick(picked) => {
            let labels: Vec<&str> = picked.iter().map(Offered::label).collect();
            labels.join(", ")
        }
        Fill::Tick(true) => "Yes".to_owned(),
        Fill::Tick(false) => "No".to_owned(),
        Fill::File(path) => name_of(path),
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Whether a field holds what the app put there, as the page reads now. A list may show a part of the
/// option that `offered` it, such as "+91" for "India +91".
fn holds(field: &Field, fill: &Fill, offered: &[String]) -> bool {
    match (field.control, fill) {
        (Control::Checkbox, Fill::Tick(on)) => field.on == *on,
        (Control::File, Fill::File(path)) => field.value == name_of(path),
        (Control::Radio | Control::Buttons | Control::Checkboxes, Fill::Pick(picked)) => {
            let on = field.choices.iter().filter(|choice| choice.on);
            let on: Vec<&str> = on.map(|choice| &*choice.label).collect();
            on.len() == picked.len() && picked.iter().all(|one| on.contains(&one.label()))
        }
        (_, Fill::Pick(picked)) => {
            let held: Vec<&str> = field.value.split('\n').collect();
            let is_held = |one: &Offered| {
                let label = Said::new(one.label());
                let is_part = |held: &&str| {
                    let is_other = offered.iter().any(|option| option == held);
                    let held = Said::new(held);
                    !is_other && !held.key().is_empty() && label.has(held.key())
                };
                held.contains(&one.label()) || held.iter().any(is_part)
            };
            picked.iter().all(is_held)
        }
        (_, Fill::Text(text)) if text.is_empty() => field.value.is_empty(),
        (_, Fill::Text(text)) => same_text(&field.value, text),
        _ => false,
    }
}

impl Filler {
    pub fn new(
        run: OpCtx,
        (run_id, application_id): (String, String),
        folder: PathBuf,
        sheet: Arc<Sheet>,
        me: Me,
        material: Material,
    ) -> Self {
        Self {
            run,
            run_id,
            application_id,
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
            if !new.is_empty() {
                self.answer(new).await?;
            } else if self.verify().await? {
                return Ok(());
            }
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
            planned.answer.is_none() && spot.field.required && !planned.required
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
            let (decision, offer) = self.decided(&spot).await?;
            let decision = match (decision, wrong) {
                (Decision::Fill(answer), Some(wrong))
                    if wrong.refused.contains(&said(answer.fill())) =>
                {
                    self.other(&spot, wrong)?
                }
                (decision, _) => decision,
            };
            keys.push(spot.key.clone());
            match decision {
                Decision::Fill(answer) => self.keep(&spot, Some(answer), offer),
                Decision::Leave => self.keep(&spot, None, offer),
                Decision::AskCandidate | Decision::Look(_) => unknown.push((spot, offer)),
                Decision::NeedsFile => {
                    let label = spot.field.label;
                    return Err(Stop::new(Status::Blocked, ErrorCode::FileNeeded, label));
                }
                Decision::AskModel => asked.push(Asked {
                    head: self.me.head(&spot.key).cloned(),
                    error: wrong.map(|wrong| wrong.error.clone()),
                    offer,
                    spot,
                }),
            }
        }
        if !asked.is_empty() {
            let mut answers = ask::answers(&self.run, &self.material, &asked).await?;
            for (at, asked) in asked.into_iter().enumerate() {
                let Asked { spot, offer, .. } = asked;
                let (answer, offer) = match answers.remove(&at) {
                    Some(checked) => self.put_in_form(&spot, offer, checked).await?,
                    None => (None, offer),
                };
                if let Some(answer) = &answer {
                    self.refuse_twice(&spot.key, answer.fill())?;
                }
                match answer.is_none() && spot.field.required {
                    true => unknown.push((spot, offer)),
                    false => self.keep(&spot, answer, offer),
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

    /// Another way to say what the form refused.
    fn other(&self, spot: &Spot, wrong: &Wrong) -> Result<Decision, Stop> {
        let phone = self.me.phone_apart();
        let phone = phone.filter(|phone| !wrong.refused.contains(&said(phone.fill())));
        if Said::new(&spot.field.label).has_any(&["phone", "mobile", "telephone"])
            && let Some(phone) = phone
        {
            return Ok(Decision::Fill(phone));
        }
        Err(refused(&spot.key, &wrong.error))
    }

    fn refuse_twice(&self, key: &FieldKey, fill: &Fill) -> Result<(), Stop> {
        match self.wrong.get(key) {
            Some(wrong) if wrong.refused.contains(&said(fill)) => Err(refused(key, &wrong.error)),
            _ => Ok(()),
        }
    }

    /// What the app says to a field, after it saw each option that the field offers.
    async fn decided(&self, spot: &Spot) -> Result<(Decision, Offer), Stop> {
        let offer = self.sheet.offered(spot, "").await?;
        match self.me.decide(&spot.key, &spot.field, &offer) {
            Decision::Look(typed) => {
                let offer = self.sheet.offered(spot, &typed).await?;
                Ok((self.me.decide(&spot.key, &spot.field, &offer), offer))
            }
            decision => Ok((decision, offer)),
        }
    }

    /// What a model said, in the form that the field takes. The options of a list that shows them only
    /// after typing are read like all others, and may take the question from the model.
    async fn put_in_form(
        &self,
        spot: &Spot,
        offer: Offer,
        checked: Checked,
    ) -> Result<(Option<Gated>, Offer), Stop> {
        let Some(text) = checked.text() else {
            return Ok((Some(Gated::model(checked)), offer));
        };
        if spot.field.control == Control::File {
            let letter = self.letter(text).await?;
            return Ok((Some(Gated::letter(&checked, letter)), offer));
        }
        if !spot.field.control.opens() {
            return Ok((Some(Gated::model(checked)), offer));
        }
        let offer = self.sheet.offered(spot, text).await?;
        let answer = match self.me.decide(&spot.key, &spot.field, &offer) {
            Decision::Fill(answer) => Some(answer),
            Decision::AskModel => checked.among(&offer.options).map(Gated::model),
            _ => None,
        };
        Ok((answer, offer))
    }

    fn keep(&mut self, spot: &Spot, answer: Option<Gated>, offer: Offer) {
        let is_text = matches!(spot.field.control, Control::Text | Control::LongText);
        let is_written_over = is_text && self.first.get(&spot.key) != Some(&spot.field.value);
        let answer = answer.or_else(|| is_written_over.then(Gated::nothing));
        let next = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        let position = *self.places.entry(spot.key.clone()).or_insert(next);
        let state = match answer {
            Some(_) => AnswerState::Planned,
            None => AnswerState::Empty,
        };
        let planned = Planned {
            position,
            section: spot.field.section.clone(),
            label: spot.field.label.clone(),
            required: spot.field.required,
            answer,
            offer,
            state,
        };
        self.plan.insert(spot.key.clone(), planned);
    }

    async fn ask_candidate(&self, unknown: Vec<(Spot, Offer)>) -> Result<Stop, CoreError> {
        let labels: Vec<String> = unknown
            .iter()
            .map(|(spot, _)| spot.field.label.clone())
            .collect();
        let now = self.run.core.clock.now();
        let questions: Vec<Question> = unknown
            .into_iter()
            .map(|(spot, offer)| {
                let (key, label) = self.me.question(&spot.field, &offer);
                let is_own = offer.typed.is_empty() || self.me.learned.contains_key(&key);
                let options = match spot.field.control {
                    Control::Checkbox => json!(["Yes", "No"]),
                    _ if is_own => json!(offer.options),
                    _ => json!([]),
                };
                Question {
                    key,
                    label,
                    options,
                    answer: None,
                    application_id: Some(self.application_id.clone()),
                }
            })
            .collect();
        let keep = move |db: &_| {
            let mut questions = questions.iter();
            questions.try_for_each(|question| applicant::ask(db, question, now))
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

    /// Puts the planned answer in its field. If the field no longer offers the answer, the plan forgets
    /// it, and the next look at the page decides anew.
    async fn put(&mut self, key: &FieldKey) -> Result<(), Stop> {
        for tries in 1..=MOST_TRIES {
            let planned = self.plan.get(key);
            let Some((planned, fill)) = planned.and_then(|own| Some((own, own.fill()?))) else {
                return Ok(());
            };
            let spots = self.sheet.seen_fields().await?;
            let Some(spot) = spots.into_iter().find(|spot| spot.key == *key) else {
                self.set(key, AnswerState::Failed);
                return Ok(());
            };
            if holds(&spot.field, fill, &planned.offer.options) {
                self.set(key, AnswerState::Filled);
                return Ok(());
            }
            match self.act(&spot, fill, &planned.offer.typed).await {
                Ok(Took::It) => {
                    self.set(key, AnswerState::Filled);
                    return Ok(());
                }
                Ok(Took::Below(answer)) => {
                    if let Some(planned) = self.plan.get_mut(key) {
                        planned.answer = Some(answer);
                        planned.state = AnswerState::Filled;
                    }
                    return Ok(());
                }
                Ok(Took::Asks(spot, offer)) => {
                    return Err(self.ask_candidate(vec![(*spot, offer)]).await?);
                }
                Ok(Took::Gone) => {
                    self.plan.remove(key);
                    return Ok(());
                }
                Ok(Took::Nothing) => {}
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
        self.set(key, AnswerState::Failed);
        Ok(())
    }

    fn set(&mut self, key: &FieldKey, state: AnswerState) {
        if let Some(planned) = self.plan.get_mut(key) {
            planned.state = state;
        }
    }

    async fn act(&self, spot: &Spot, fill: &Fill, typed: &str) -> Result<Took, BrowserError> {
        let (sheet, field) = (&self.sheet, &spot.field);
        let picked = match fill {
            Fill::Pick(picked) => picked,
            Fill::File(path) if field.control == Control::File => {
                let is_there = sheet.upload(&spot.node, path).await?;
                return Ok(if is_there { Took::It } else { Took::Nothing });
            }
            Fill::Tick(on) if field.control == Control::Checkbox => {
                sheet.set_checked(&spot.node, *on).await?;
                return Ok(Took::It);
            }
            Fill::Text(text) => {
                sheet.type_text(&spot.node, text).await?;
                return Ok(Took::It);
            }
            Fill::File(_) | Fill::Tick(_) => return Ok(Took::Nothing),
        };
        if field.control.opens() {
            for option in picked {
                let offered = sheet.opened_list(spot, typed).await?;
                if !sheet.take(spot, option.label()).await? {
                    return Ok(Took::Gone);
                }
                if field.control == Control::Prompt {
                    let options = sheet.below(&spot.node, &offered).await?;
                    match picked.len() {
                        _ if options.is_empty() => {}
                        1 => return self.below(spot, option, options).await,
                        _ => return Ok(Took::Nothing),
                    }
                }
            }
            if field.multiple {
                sheet.finish(spot).await?;
            }
            return Ok(Took::It);
        }
        let is_there = |one: &Offered| field.choices.iter().any(|own| own.label == one.label());
        if !picked.iter().all(is_there) {
            return Ok(Took::Gone);
        }
        if field.control == Control::Select {
            for option in picked {
                sheet.select(&spot.node, option.label()).await?;
            }
        }
        for (choice, node) in field.choices.iter().zip(&spot.choices) {
            let is_picked = picked.iter().any(|one| one.label() == choice.label);
            match field.control {
                Control::Checkboxes => sheet.set_checked(node, is_picked).await?,
                Control::Radio if is_picked => sheet.set_checked(node, true).await?,
                Control::Buttons if is_picked => drop(sheet.click(node).await?),
                _ => {}
            }
        }
        Ok(Took::It)
    }

    /// Chooses among the `options` below a branch, which are a question of their own.
    async fn below(
        &self,
        spot: &Spot,
        branch: &Offered,
        options: Vec<String>,
    ) -> Result<Took, BrowserError> {
        let mut spot = spot.clone();
        branch.label().clone_into(&mut spot.field.within);
        let offer = Offer {
            typed: String::new(),
            options,
        };
        if let Decision::Fill(answer) = self.me.decide(&spot.key, &spot.field, &offer)
            && let Fill::Pick(picked) = answer.fill()
            && let [leaf] = &picked[..]
        {
            return Ok(match self.sheet.take(&spot, leaf.label()).await? {
                true => Took::Below(answer),
                false => Took::Gone,
            });
        }
        self.sheet.finish(&spot).await?;
        Ok(Took::Asks(Box::new(spot), offer))
    }

    /// Compares every field with the plan, and puts right once what a later answer changed. The app
    /// never sends a form that holds something else, or that lacks a required answer. `false` says that
    /// a field needs a new answer.
    async fn verify(&mut self) -> Result<bool, Stop> {
        for tries in 1..=MOST_TRIES {
            let mut strays = Vec::new();
            for spot in self.sheet.fields().await? {
                let Some(planned) = self.plan.get(&spot.key) else {
                    continue;
                };
                let is_right = planned
                    .fill()
                    .is_none_or(|fill| holds(&spot.field, fill, &planned.offer.options));
                let is_blank = spot.field.value.is_empty()
                    && !spot.field.on
                    && !spot.field.choices.iter().any(|choice| choice.on);
                if is_right {
                    if planned.answer.is_some() {
                        self.set(&spot.key, AnswerState::Filled);
                    }
                } else if planned.required || !is_blank || tries < MOST_TRIES {
                    strays.push(spot.key);
                } else {
                    self.set(&spot.key, AnswerState::Failed);
                }
            }
            let Some(first) = strays.first() else {
                self.write().await?;
                return Ok(true);
            };
            if tries == MOST_TRIES {
                let label = first.label.clone();
                for key in &strays {
                    self.set(key, AnswerState::Failed);
                }
                self.write().await?;
                return Err(Stop::new(Status::Failed, ErrorCode::FieldNotFilled, label));
            }
            for key in &strays {
                self.put(key).await?;
            }
            if strays.iter().any(|key| !self.plan.contains_key(key)) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Takes in what the form says is wrong, so the next look at the page answers those fields anew.
    pub fn put_right(&mut self, fields: Vec<(FieldKey, String)>) {
        for (key, error) in fields {
            let planned = self.plan.remove(&key);
            let refused = planned.and_then(|planned| planned.fill().map(said));
            let wrong = self.wrong.entry(key).or_insert_with(|| Wrong {
                error: String::new(),
                refused: Vec::new(),
            });
            wrong.error = error;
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
                source: planned
                    .answer
                    .as_ref()
                    .map_or(Source::LeftEmpty, Gated::source),
                answer: planned.fill().map(said).unwrap_or_default(),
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

fn refused(key: &FieldKey, error: &str) -> Stop {
    let detail = format!("{}: {error}", key.label);
    Stop::new(Status::NotSubmitted, ErrorCode::SubmitRefused, detail)
}
