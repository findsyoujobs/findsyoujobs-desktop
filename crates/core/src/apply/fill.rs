//! 1 page of a form: what goes in each field, putting it there, and reading it back.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use findsyoujobs_store::StoreError;
use findsyoujobs_store::applicant::{self, Asking, Question};
use findsyoujobs_store::apply::{
    self, Answer, AnswerState, Change, ChangeState, Refused, Source, Status, StepKind,
};

use super::ask::{self, Material};
use super::contact::{Contact, mark_those_of_another};
use super::form::{Choice, Control, Field, FieldKey, Picked, Sheet, Spot, same_text};
use super::rules::{Decision, Fill, Me, Part, SOURCE, Topic, is_phone_code};
use super::steps::{Ahead, FieldState, StepField, Then};
use super::words::{Said, Want, shows};
use crate::browser::{Answers, BrowserError, HeldBack, PageError, Watched};
use crate::clock::Deadline;
use crate::dispatch::Ctx;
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
    /// The facts of the candidate that it asks for. No line of the resume answers such a question.
    pub topics: Vec<Topic>,
}

/// What the app decided for 1 field.
struct Planned {
    position: u32,
    section: String,
    label: String,
    /// The field's question, as the app asks the candidate.
    asking: Asking,
    required: bool,
    source: Source,
    /// `None` leaves the field as it is.
    fill: Option<Fill>,
    state: AnswerState,
    /// When the page held it.
    filled_at: Option<i64>,
    /// Whether the field's list answered and has no option for this.
    is_not_offered: bool,
}

/// A field of the page that the app saw and has not decided on.
struct Undecided {
    section: String,
    label: String,
    required: bool,
}

impl Planned {
    /// Whether the run waits for another answer from the candidate, because the list does not offer theirs or the
    /// city that the app means.
    fn needs_another(&self) -> bool {
        let is_place = matches!(self.fill, Some(Fill::Search(_, Want::Place(_))));
        let is_missed = self.is_not_offered && self.state == AnswerState::Failed;
        is_missed && (self.source == Source::Candidate || self.required && is_place)
    }

    /// Whether the page shows the answer. The words that search a list are none, when no option took them. A
    /// text box shows them before anybody picks an option.
    fn is_shown(&self, field: &Field) -> bool {
        let is_left_over = match &self.fill {
            Some(Fill::Search(_, Want::Picked(_))) => false,
            Some(Fill::Search(typed, _)) => {
                let is_typed = field.control == Control::Typeahead && field.value == *typed;
                is_typed || self.state == AnswerState::Failed
            }
            _ => false,
        };
        !is_left_over && self.fill.as_ref().is_some_and(|fill| holds(field, fill))
    }
}

/// What became of an answer in its field.
enum Put {
    /// What the field took.
    Held(Fill),
    NotOffered,
    Lost,
}

/// What the form said was wrong with a field, and every answer it refused.
#[derive(Default)]
struct Wrong {
    error: String,
    refused: Vec<String>,
    /// The app has no try left, so only the candidate can say it.
    is_last: bool,
}

pub(super) struct Filler {
    pub run: OpCtx,
    pub run_id: String,
    pub application_id: String,
    pub folder: PathBuf,
    pub sheet: Arc<Sheet>,
    pub me: Me,
    pub material: Material,
    /// What the candidate told an earlier run to put in this form, for the fields that are to come.
    pub changes: Vec<Change>,
    live: Watched,
    page: u32,
    plan: HashMap<FieldKey, Planned>,
    /// How many answers the pages before this one hold.
    filled_before: usize,
    undecided: HashMap<FieldKey, Undecided>,
    /// The field that the app puts its answer in now.
    typing: Option<FieldKey>,
    /// Whether a model writes the answers of the undecided fields now.
    is_writing: bool,
    /// Where the button under the page leads.
    pub then: Then,
    wrong: HashMap<FieldKey, Wrong>,
    /// The place of each field on the page, in the order they came up.
    places: HashMap<FieldKey, u32>,
    /// What each field held when it came up. The form or the candidate may write in it later.
    first: HashMap<FieldKey, String>,
    pub pictures: u32,
}

/// Keeps what a run did, and tells the live view.
pub(super) async fn did(run: &OpCtx, run_id: &str, kind: StepKind) -> Result<(), CoreError> {
    let (ctx, id) = (&run.core, run_id.to_owned());
    let now = ctx.clock.now();
    let keep = move |db: &_| apply::did(db, &id, kind, now);
    ctx.store.write(keep).await?;
    ctx.live.changed();
    Ok(())
}

fn said(fill: &Fill) -> String {
    match fill {
        Fill::Text(text) | Fill::Search(_, Want::Picked(text)) | Fill::Search(text, _) => {
            text.clone()
        }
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

fn held(field: &Field) -> Option<Fill> {
    let value = Some(field.value.clone()).filter(|value| !value.is_empty());
    match field.control {
        Control::Checkbox => Some(Fill::Tick(field.on)),
        Control::Radio | Control::Buttons | Control::Checkboxes => {
            let on = field.choices.iter().filter(|choice| choice.on);
            let on: Vec<String> = on.map(|choice| choice.label.clone()).collect();
            (!on.is_empty()).then_some(Fill::Pick(on))
        }
        Control::File => value.map(|name| Fill::File(name.into())),
        Control::Text | Control::LongText | Control::Typeahead => value.map(Fill::Text),
        Control::Select | Control::Combobox | Control::Prompt | Control::Menu => {
            value.map(|value| Fill::Pick(value.split('\n').map(str::to_owned).collect()))
        }
    }
}

fn read(field: &Field) -> String {
    held(field).as_ref().map(said).unwrap_or_default()
}

/// Whether the candidate changed a field. A half-typed text or a lost file is still the app's.
fn is_by_hand(planned: Option<&Planned>, first: Option<&String>, field: &Field) -> bool {
    let now = read(field);
    let is_new = first.map_or(!now.is_empty(), |first| *first != now);
    let filled = planned.and_then(|planned| Some((planned.fill.as_ref()?, planned.state)));
    filled.map_or(is_new, |(fill, state)| {
        let is_lost = field.control == Control::File && now.is_empty();
        let is_filled = state == AnswerState::Filled && !is_lost;
        !holds(field, fill) && (is_filled || is_new && !said(fill).starts_with(&now))
    })
}

/// Whether the page shows nothing in a field that the form requires, whatever the app put there. A box
/// with no tick is an answer.
fn is_missing(field: &Field) -> bool {
    field.required && !field.trap && held(field).is_none()
}

/// Whether a field holds what the app put there, as the page reads now.
fn holds(field: &Field, fill: &Fill) -> bool {
    let is_on = |choice: &Choice, labels: &[String]| choice.on == labels.contains(&choice.label);
    match (field.control, fill) {
        (Control::Checkbox, Fill::Tick(on)) => field.on == *on,
        (Control::File, Fill::File(path)) => field.value == name_of(path),
        (Control::Radio | Control::Buttons | Control::Checkboxes, Fill::Pick(labels)) => {
            field.choices.iter().all(|choice| is_on(choice, labels))
        }
        (_, Fill::Pick(labels)) => {
            let held: Vec<&str> = field.value.split('\n').collect();
            let is_held = |label: &String| held.iter().any(|held| shows(held, label));
            let is_planned = |held: &&str| labels.iter().any(|label| shows(held, label));
            labels.iter().all(is_held) && held.iter().all(is_planned)
        }
        (_, Fill::Search(_, want)) => {
            let shown = std::slice::from_ref(&field.value);
            !field.value.contains('\n') && want.among(shown).is_some()
        }
        (_, Fill::Text(text)) => field.value == *text || same_text(&field.value, text),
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
        live: Watched,
    ) -> Self {
        Self {
            run,
            run_id,
            application_id,
            folder,
            sheet,
            me,
            material,
            changes: Vec::new(),
            live,
            page: 1,
            plan: HashMap::new(),
            filled_before: 0,
            undecided: HashMap::new(),
            typing: None,
            is_writing: false,
            then: Then::Unknown,
            wrong: HashMap::new(),
            places: HashMap::new(),
            first: HashMap::new(),
            pictures: 0,
        }
    }

    /// Goes on to the next page of the form.
    pub fn turn(&mut self) {
        self.page += 1;
        self.filled_before += self.count(AnswerState::Filled);
        let asked = self.plan.keys().filter_map(Contact::of_the_candidate);
        self.me.asked_on_earlier_pages.extend(asked);
        self.plan.clear();
        self.wrong.clear();
        self.places.clear();
        self.first.clear();
        self.undecided.clear();
        self.then = Then::Unknown;
    }

    /// Keeps what the run did, and tells the live view.
    pub async fn did(&self, kind: StepKind) -> Result<(), CoreError> {
        did(&self.run, &self.run_id, kind).await
    }

    /// Whether the candidate has the page now, because they asked for a pause before the press on Submit.
    pub async fn pauses(&self) -> Result<bool, Stop> {
        let id = self.application_id.clone();
        let asked = self.run.core.store.read(move |db| apply::pause_of(db, &id));
        let pauses = asked.await?.is_some();
        if pauses {
            self.live.pauses().await.map_err(BrowserError::from)?;
        }
        Ok(pauses)
    }

    /// Where the button under the page leads, as the page shows it now.
    pub fn leads(&mut self, then: Then) {
        self.then = then;
        self.tell();
    }

    fn count(&self, state: AnswerState) -> usize {
        let planned = self.plan.values();
        planned.filter(|planned| planned.state == state).count()
    }

    /// Tells the live view how far the form is.
    fn tell(&self) {
        let number = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        self.live.plans(Ahead {
            page: self.page,
            fields: self.ahead(),
            then: self.then,
        });
        self.live.answered(Answers {
            filled: number(self.filled_before + self.count(AnswerState::Filled)),
            left: number(self.undecided.len() + self.count(AnswerState::Planned)),
        });
    }

    /// Each field of the page, in the order that the app fills them.
    fn ahead(&self) -> Vec<StepField> {
        let mut places: Vec<_> = self.places.iter().collect();
        places.sort_unstable_by_key(|(_, place)| **place);
        let fields = places.into_iter().filter_map(|(key, _)| {
            let mut field = StepField::from(&self.record(key)?);
            if self.typing.as_ref() == Some(key) {
                field.state = FieldState::Typing;
            } else if self.is_writing && self.undecided.contains_key(key) {
                field.state = FieldState::Writing;
            }
            Some(field)
        });
        fields.collect()
    }

    /// What the record keeps of 1 field of the page.
    fn record(&self, key: &FieldKey) -> Option<Answer> {
        let (page, position) = (self.page, *self.places.get(key)?);
        let Some(planned) = self.plan.get(key) else {
            let field = self.undecided.get(key)?;
            return Some(Answer {
                page,
                position,
                section: field.section.clone(),
                label: field.label.clone(),
                required: field.required,
                source: Source::LeftEmpty,
                answer: String::new(),
                state: AnswerState::Planned,
                filled_at: None,
            });
        };
        Some(Answer {
            page,
            position,
            section: planned.section.clone(),
            label: planned.label.clone(),
            required: planned.required,
            source: planned.source,
            answer: planned.fill.as_ref().map(said).unwrap_or_default(),
            state: planned.state,
            filled_at: planned.filled_at,
        })
    }

    /// Takes in the fields that the app has to decide on, and gives each its place.
    fn sees(&mut self, new: &[Spot]) {
        let undecided = new.iter().map(|spot| {
            let field = Undecided {
                section: spot.field.section.clone(),
                label: spot.field.label.clone(),
                required: spot.field.required,
            };
            (spot.key.clone(), field)
        });
        self.undecided = undecided.collect();
        let mut in_turn: Vec<_> = new.iter().collect();
        in_turn.sort_by_key(|spot| {
            let first = [Control::File, Control::Checkbox];
            let turn = first
                .iter()
                .position(|control| *control == spot.field.control);
            turn.unwrap_or(first.len())
        });
        for spot in in_turn {
            self.place(&spot.key);
        }
    }

    fn place(&mut self, key: &FieldKey) -> u32 {
        let next = u32::try_from(self.places.len()).unwrap_or(u32::MAX);
        *self.places.entry(key.clone()).or_insert(next)
    }

    /// Answers every field of the page, the ones that an answer brings up too, and reads each back.
    pub async fn fill_page(&mut self) -> Result<(), Stop> {
        for _ in 0..MOST_LOOKS {
            self.sheet.end_banner().await?;
            self.take_changes().await?;
            let mut spots = self.fields().await?;
            if self.add_entries(&spots).await? {
                spots = self.fields().await?;
            }
            self.me.has_code_apart |= spots.iter().any(|spot| is_phone_code(&spot.field));
            for spot in &spots {
                let first = self.first.entry(spot.key.clone());
                first.or_insert_with(|| read(&spot.field));
            }
            let mut new: Vec<Spot> = spots.into_iter().filter(|spot| self.is_new(spot)).collect();
            self.sees(&new);
            let (id, page) = (self.run_id.clone(), self.page);
            let now = self.run.core.clock.now();
            let turned = move |db: &_| apply::turned(db, &id, page, now);
            self.run.core.store.write(turned).await?;
            self.write().await?;
            self.tell();
            for first in [Control::File, Control::Checkbox] {
                if new.iter().any(|spot| spot.field.control == first) {
                    new.retain(|spot| spot.field.control == first);
                }
            }
            if new.is_empty() {
                return self.verify().await;
            }
            if let Some(file) = new.iter().find(|spot| spot.field.control == Control::File) {
                self.sheet.quiet(&file.node).await?;
            }
            self.answer(new).await?;
        }
        let detail = "the form asks more after each answer";
        Err(Stop::new(Status::Failed, ErrorCode::FormStuck, detail))
    }

    async fn fields(&self) -> Result<Vec<Spot>, BrowserError> {
        let mut spots = self.sheet.fields().await?;
        let page = spots.iter_mut().map(|spot| (&spot.key, &mut spot.field));
        mark_those_of_another(page.collect(), &self.me.asked_on_earlier_pages);
        Ok(spots)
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
                    one.adds() && Part::named([&one.section, &one.text]) == Some(part)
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

    /// Answers `spots`, and keeps each answer that it decided before a stop.
    async fn answer(&mut self, spots: Vec<Spot>) -> Result<(), Stop> {
        let decided = self.decide(spots).await;
        self.tell();
        self.write().await?;
        let keys = decided?;
        for key in &keys {
            self.take_changes().await?;
            self.put(key).await?;
            self.write_field(key).await?;
        }
        self.ask_for_others(&keys).await
    }

    /// Decides what goes in each of `spots`: by rule first, then by 1 call to a model for all the rest.
    async fn decide(&mut self, spots: Vec<Spot>) -> Result<Vec<FieldKey>, Stop> {
        let mut asked = Vec::new();
        let mut unknown = Vec::new();
        let (mut keys, mut is_told) = (Vec::new(), Vec::new());
        for mut spot in spots {
            let wrong = self.wrong.get(&spot.key);
            spot.field.required |= wrong.is_some();
            let Some(options) = self.options_unless_held_back(&spot).await? else {
                self.keep(&spot, &[], None, Source::LeftEmpty);
                self.set(&spot.key, AnswerState::Failed, None);
                continue;
            };
            let told = self.told_before(&spot, &options);
            if told.is_some() {
                is_told.push(spot.key.clone());
            }
            let decision = match told.flatten() {
                Some(fill) => Decision::Fill(fill, Source::Candidate),
                None => self.me.decide(&spot.key, &spot.field, &options),
            };
            let wrong = self.wrong.get(&spot.key);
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
                Decision::Fill(fill, source) => self.keep(&spot, &options, Some(fill), source),
                Decision::Leave => self.keep(&spot, &options, None, Source::LeftEmpty),
                Decision::AskCandidate => unknown.push(self.asking(&spot, &options)),
                Decision::AskOnce(asking) => unknown.push((spot.key, asking)),
                Decision::NeedsFile => {
                    let label = spot.field.label;
                    return Err(Stop::new(Status::Blocked, ErrorCode::FileNeeded, label));
                }
                Decision::NeedsName => {
                    let (status, label) = (Status::WaitingForUser, spot.field.label);
                    return Err(Stop::new(status, ErrorCode::NameNeeded, label));
                }
                Decision::AskModel => asked.push(Asked {
                    topics: self.me.topics(&spot.key, &spot.field),
                    head: self.me.head(&spot.key).cloned(),
                    error: wrong.map(|wrong| wrong.error.clone()),
                    options,
                    spot,
                }),
            }
        }
        if !asked.is_empty() {
            self.is_writing = true;
            self.tell();
            self.write().await?;
            let answers = ask::answers(&self.run, &self.material, &asked).await;
            self.is_writing = false;
            let mut answers = answers?;
            for (at, asked) in asked.into_iter().enumerate() {
                let fill = match answers.remove(&at) {
                    Some(Fill::Text(letter)) if asked.spot.field.control == Control::File => {
                        Some(Fill::File(self.letter(&letter).await?))
                    }
                    fill => fill,
                };
                match fill {
                    Some(fill) if self.is_refused(&asked.spot.key, &fill) => {
                        unknown.push(self.asking(&asked.spot, &asked.options));
                    }
                    Some(fill) => {
                        self.keep(&asked.spot, &asked.options, Some(fill), Source::Model);
                    }
                    None if asked.spot.field.required => {
                        unknown.push(self.asking(&asked.spot, &asked.options));
                    }
                    None => {
                        self.keep(&asked.spot, &asked.options, None, Source::LeftEmpty);
                    }
                }
            }
        }
        if !unknown.is_empty() {
            let told = self.open_changes().await?;
            unknown.retain(|(key, _)| {
                is_told.contains(key) || !told.iter().any(|change| self.is_about(change, key))
            });
        }
        if !unknown.is_empty() {
            unknown.sort_by_key(|(asked, _)| keys.iter().position(|key| key == asked));
            return Err(self.ask_candidate(unknown).await?);
        }
        Ok(keys)
    }

    async fn open_changes(&self) -> Result<Vec<Change>, Stop> {
        let id = self.run_id.clone();
        let read = move |db: &_| apply::open_changes(db, &id);
        Ok(self.run.core.store.read(read).await?)
    }

    fn is_about(&self, change: &Change, key: &FieldKey) -> bool {
        let of_key = self.record(key);
        of_key.is_some_and(|one| {
            (one.section, one.label) == (change.section.clone(), change.label.clone())
        })
    }

    /// Puts each answer that the candidate asked for in its field. A field that does not take it keeps the one it has. The
    /// app decides on a field that it has not reached yet first.
    async fn take_changes(&mut self) -> Result<(), Stop> {
        for change in self.open_changes().await? {
            let mut keys = self.places.keys();
            let Some(key) = keys.find(|key| self.is_about(&change, key)).cloned() else {
                self.became(change, ChangeState::NotOffered).await?;
                continue;
            };
            if self.undecided.contains_key(&key) {
                self.changes.insert(0, change);
                continue;
            }
            let is_in = self.takes(&key, &change.answer).await?;
            self.write_field(&key).await?;
            let state = match is_in {
                true => ChangeState::InForm,
                false => ChangeState::NotOffered,
            };
            self.became(change, state).await?;
        }
        Ok(())
    }

    async fn became(&self, change: Change, state: ChangeState) -> Result<(), Stop> {
        let id = self.run_id.clone();
        let keep = move |db: &_| apply::changed(db, &id, &change, state);
        self.run.core.store.write(keep).await?;
        self.run.core.live.changed();
        Ok(())
    }

    /// Whether the field holds `answer` now. If it does not, it has its old answer again.
    async fn takes(&mut self, key: &FieldKey, answer: &str) -> Result<bool, Stop> {
        let spots = self.fields().await?;
        let Some(spot) = spots.into_iter().find(|spot| spot.key == *key) else {
            return Ok(false);
        };
        let Some(options) = self.options_unless_held_back(&spot).await? else {
            return Ok(false);
        };
        let Some(fill) = self.told(&spot, &options, answer) else {
            return Ok(false);
        };
        let before = self.plan.remove(key);
        self.keep(&spot, &options, Some(fill), Source::Candidate);
        self.put(key).await?;
        let planned = self.plan.get(key);
        if planned.is_some_and(|planned| planned.state == AnswerState::Filled) {
            return Ok(true);
        }
        self.me.learned.remove(0);
        if let Some(mut before) = before {
            let is_typed = spot.field.control == Control::Typeahead;
            let empty = is_typed.then(|| Fill::Text(String::new()));
            before.fill = before.fill.or(empty);
            before.state = match before.fill {
                Some(_) => AnswerState::Planned,
                None => AnswerState::Empty,
            };
            self.plan.insert(key.clone(), before);
            self.put(key).await?;
        }
        Ok(false)
    }

    /// What goes in a field when the candidate said `answer` to it, unless the field does not take that.
    fn told(&mut self, spot: &Spot, options: &[String], answer: &str) -> Option<Fill> {
        let question = Question {
            key: String::new(),
            asking: self.me.asking(&spot.key, &spot.field, options),
            is_of_any_kind: false,
            answer: Some(answer.to_owned()),
        };
        self.me.learned.insert(0, question);
        match self.me.decide(&spot.key, &spot.field, options) {
            Decision::Fill(fill, Source::Candidate) => Some(fill),
            _ => {
                self.me.learned.remove(0);
                None
            }
        }
    }

    /// The same for what the candidate said before the app came to the field. It counts once.
    fn told_before(&mut self, spot: &Spot, options: &[String]) -> Option<Option<Fill>> {
        let is_of_field =
            |one: &Change| (&one.section, &one.label) == (&spot.field.section, &spot.field.label);
        let change = self.changes.iter().find(|one| is_of_field(one))?.clone();
        self.changes.retain(|one| !is_of_field(one));
        Some(self.told(spot, options, &change.answer))
    }

    /// Asks the candidate for another answer to each of `keys` whose list does not offer the one it got.
    async fn ask_for_others(&mut self, keys: &[FieldKey]) -> Result<(), Stop> {
        let (mut missed, mut details) = (Vec::new(), Vec::new());
        for key in keys {
            let Some(planned) = self.plan.get(key).filter(|planned| planned.needs_another()) else {
                continue;
            };
            let answer = planned.fill.as_ref().map(said).unwrap_or_default();
            details.push(format!("{}: {answer}", planned.label));
            missed.push((key.clone(), planned.asking.clone()));
            self.wrong
                .entry(key.clone())
                .or_default()
                .refused
                .push(answer);
        }
        if missed.is_empty() {
            return Ok(());
        }
        Err(Stop {
            code: ErrorCode::AnswerNotOffered,
            detail: details.join("; "),
            ..self.ask_candidate(missed).await?
        })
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

    fn keep(&mut self, spot: &Spot, options: &[String], fill: Option<Fill>, source: Source) {
        let is_text = matches!(spot.field.control, Control::Text | Control::LongText);
        let is_written_over = is_text && self.first.get(&spot.key) != Some(&read(&spot.field));
        let fill = fill.or_else(|| is_written_over.then(|| Fill::Text(String::new())));
        let position = self.place(&spot.key);
        let state = match fill {
            Some(_) => AnswerState::Planned,
            None => AnswerState::Empty,
        };
        let planned = Planned {
            position,
            section: spot.field.section.clone(),
            label: spot.field.label.clone(),
            asking: self.me.asking(&spot.key, &spot.field, options),
            required: spot.field.required,
            source,
            fill,
            state,
            filled_at: None,
            is_not_offered: false,
        };
        self.undecided.remove(&spot.key);
        self.plan.insert(spot.key.clone(), planned);
    }

    async fn options_unless_held_back(&self, spot: &Spot) -> Result<Option<Vec<String>>, Stop> {
        let field = &spot.field;
        let is_closed = matches!(
            field.control,
            Control::Combobox | Control::Prompt | Control::Menu
        );
        if !is_closed || field.trap {
            return Ok(Some(super::rules::shown(&field.choices)));
        }
        let name = spot.key.name_on_its_page();
        self.sheet.tab.begins(&name);
        let offered = self.sheet.offered(spot).await?;
        Ok((!offered.is_empty() || !self.is_held_back(&name)).then_some(offered))
    }

    /// A field and what it asks the candidate.
    fn asking(&self, spot: &Spot, options: &[String]) -> (FieldKey, Asking) {
        let asking = self.me.asking(&spot.key, &spot.field, options);
        (spot.key.clone(), asking)
    }

    /// Keeps what the run asks the candidate, each with the answer that the form did not take.
    async fn ask_candidate(&self, unknown: Vec<(FieldKey, Asking)>) -> Result<Stop, CoreError> {
        let labels = unknown.iter().map(|(_, asking)| asking.label.as_str());
        let detail = labels.collect::<Vec<_>>().join("; ");
        let now = self.run.core.clock.now();
        let asks: Vec<_> = unknown
            .into_iter()
            .map(|(key, asking)| {
                let wrong = self.wrong.get(&key);
                let last = wrong.and_then(|wrong| wrong.refused.last());
                let refused = self.me.told(&asking).or(last);
                let refused = refused.map(|answer| Refused {
                    answer: answer.clone(),
                    error: wrong.map(|wrong| wrong.error.clone()).unwrap_or_default(),
                });
                (asking, refused)
            })
            .collect();
        let run_id = self.run_id.clone();
        let keep = move |db: &_| {
            let asked = asks
                .into_iter()
                .map(|(asking, refused)| Ok((applicant::ask(db, &asking, now)?, refused)));
            apply::asks(db, &run_id, &asked.collect::<Result<Vec<_>, StoreError>>()?)
        };
        self.run.core.store.write(keep).await?;
        let (status, code) = (Status::WaitingForUser, ErrorCode::NeedsAnswer);
        Ok(Stop::new(status, code, detail))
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
        let name = key.name_on_its_page();
        for tries in 1..=MOST_TRIES {
            let Some(planned) = self.plan.get(key) else {
                return Ok(());
            };
            let Some(fill) = planned.fill.clone() else {
                return Ok(());
            };
            let spots = self.sheet.seen_fields().await?;
            let Some(spot) = spots.into_iter().find(|spot| spot.key == *key) else {
                self.set(key, AnswerState::Failed, None);
                return Ok(());
            };
            if planned.is_shown(&spot.field) {
                self.set(key, AnswerState::Filled, None);
                return Ok(());
            }
            let typed = match &fill {
                Fill::Search(typed, _) => typed,
                _ => "",
            };
            let enters = self.sheet.enters(&spot, typed).await?;
            let text = match &fill {
                Fill::Text(_) | Fill::File(_) => said(&fill),
                _ => String::new(),
            };
            self.sheet.tab.begins(&name);
            self.sheet.tab.writes([&self.me.facts.email, &text]);
            self.typing = Some(key.clone());
            self.tell();
            match self.act(&spot, &fill, enters).await {
                Ok(Put::Held(held)) => {
                    self.set(key, AnswerState::Filled, Some(held));
                    return Ok(());
                }
                Ok(Put::NotOffered) => {
                    let is_not_offered = !self.is_held_back(&name);
                    if let Some(planned) = self.plan.get_mut(key) {
                        planned.is_not_offered = is_not_offered;
                    }
                }
                Ok(Put::Lost) => {}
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
            self.set(key, AnswerState::Failed, None);
            if self.is_held_back(&name) {
                return Ok(());
            }
        }
        Ok(())
    }

    pub fn is_held_back(&self, act: &str) -> bool {
        let held_back = self.sheet.tab.held_back();
        let needs_an_answer = |one: &HeldBack| one.kind != "Ping";
        held_back
            .iter()
            .any(|one| one.during == act && needs_an_answer(one))
    }

    pub fn stop_for_held_back_fields(&self) -> Option<Stop> {
        let failed = self.plan.iter().filter(|(key, planned)| {
            planned.state == AnswerState::Failed && self.is_held_back(&key.name_on_its_page())
        });
        let mut failed: Vec<_> = failed
            .map(|(_, planned)| (planned.position, planned.label.as_str()))
            .collect();
        failed.sort_unstable();
        let labels: Vec<_> = failed.iter().map(|(_, label)| *label).collect();
        if labels.is_empty() {
            return None;
        }
        let filled = self.filled_before + self.count(AnswerState::Filled);
        let detail = format!(
            "filled {filled} of {}. A test run held back a request of each other field: {}",
            filled + labels.len(),
            labels.join("; ")
        );
        let code = ErrorCode::RequestHeldBack;
        Some(Stop::new(Status::Failed, code, detail))
    }

    pub async fn keep_held_back(&self) -> Result<(), Stop> {
        let held_back = self.sheet.tab.held_back();
        if held_back.is_empty() {
            return Ok(());
        }
        let bad =
            |error: serde_json::Error| CoreError::new(ErrorCode::FileNotWritten, error.to_string());
        let list = serde_json::to_vec_pretty(&held_back).map_err(bad)?;
        documents::keep(self.folder.clone(), "held back", "json", list).await?;
        Ok(())
    }

    fn set(&mut self, key: &FieldKey, state: AnswerState, held: Option<Fill>) {
        let now = self.run.core.clock.now();
        if let Some(planned) = self.plan.get_mut(key) {
            let is_new = held.is_some() || planned.state != state;
            let is_held = state == AnswerState::Filled;
            planned.filled_at = if is_new {
                is_held.then_some(now)
            } else {
                planned.filled_at
            };
            planned.state = state;
            planned.fill = held.or(planned.fill.take());
        }
        self.typing = None;
        self.tell();
    }

    async fn act(&self, spot: &Spot, fill: &Fill, enters: bool) -> Result<Put, BrowserError> {
        let sheet = &self.sheet;
        let nodes = spot.field.choices.iter().zip(&spot.choices);
        match (spot.field.control, fill) {
            (Control::File, Fill::File(path)) => {
                let is_there = sheet.upload(&spot.node, path).await?;
                return Ok(match is_there {
                    true => Put::Held(fill.clone()),
                    false => Put::Lost,
                });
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
                    match sheet.pick(spot, "", enters, is_it).await? {
                        Picked::Option(leaf) => held.push(leaf),
                        Picked::NotOffered => return Ok(Put::NotOffered),
                        Picked::Lost => return Ok(Put::Lost),
                    }
                }
                if spot.field.multiple {
                    sheet.finish(spot).await?;
                }
                return Ok(Put::Held(Fill::Pick(held)));
            }
            (_, Fill::Search(typed, want)) => {
                let picked = sheet
                    .pick(spot, typed, enters, |offered| want.among(offered))
                    .await?;
                return Ok(match picked {
                    Picked::Option(label) => {
                        Put::Held(Fill::Search(typed.clone(), Want::Picked(label)))
                    }
                    Picked::NotOffered => Put::NotOffered,
                    Picked::Lost => Put::Lost,
                });
            }
            (_, Fill::Text(text)) => sheet.type_text(&spot.node, text).await?,
            _ => return Ok(Put::Lost),
        }
        Ok(Put::Held(fill.clone()))
    }

    /// Compares every field with the plan, and puts right once what a later answer changed. The app
    /// never sends a form that holds something else, or that lacks a required answer or a file that the
    /// app put in. A file still waits if the candidate took the page before it was in.
    async fn verify(&mut self) -> Result<(), Stop> {
        for key in self.lost_files(false).await? {
            let state = self.plan.get(&key).map(|one| one.state);
            if state == Some(AnswerState::Planned) {
                self.put(&key).await?;
            }
        }
        for tries in 1..=MOST_TRIES {
            let mut strays = Vec::new();
            let is_sent = self.sheet.has_sent_files().await?;
            let lost = self.lost_files(is_sent).await?;
            if !lost.is_empty() {
                let code = match is_sent {
                    true => ErrorCode::FieldNotFilled,
                    false => ErrorCode::UploadUnfinished,
                };
                return Err(self.not_filled(&lost, code).await?);
            }
            let spots = self.fields().await?;
            for spot in spots {
                if is_missing(&spot.field) {
                    strays.push(spot);
                    continue;
                }
                let Some(planned) = self.plan.get(&spot.key) else {
                    continue;
                };
                let is_right = planned.fill.is_none() || planned.is_shown(&spot.field);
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
            if strays.is_empty() {
                return self.write().await;
            }
            if tries == MOST_TRIES {
                let strays: Vec<FieldKey> = strays.into_iter().map(|spot| spot.key).collect();
                let stop = self.not_filled(&strays, ErrorCode::FieldNotFilled).await?;
                let said = strays.into_iter().filter_map(|key| {
                    let planned = self.plan.get(&key)?;
                    let is_said = planned.source == Source::Candidate;
                    let is_open = is_said && !self.is_held_back(&key.name_on_its_page());
                    is_open.then(|| (key, planned.asking.clone()))
                });
                let said: Vec<_> = said.collect();
                return Err(match said.is_empty() {
                    true => stop,
                    false => self.ask_candidate(said).await?,
                });
            }
            for spot in strays {
                self.put(&spot.key).await?;
            }
        }
        Ok(())
    }

    /// The fields whose file the page still sends, or does not show. A form may take the field away once
    /// it has the file, so this reads the whole page.
    async fn lost_files(&self, is_sent: bool) -> Result<Vec<FieldKey>, Stop> {
        let mut lost = Vec::new();
        for (key, planned) in &self.plan {
            if let Some(Fill::File(path)) = &planned.fill
                && !(is_sent && self.sheet.shows_file(&name_of(path)).await?)
            {
                lost.push(key.clone());
            }
        }
        Ok(lost)
    }

    /// Records that `keys` do not hold their answers. The stop names the first.
    async fn not_filled(&mut self, keys: &[FieldKey], code: ErrorCode) -> Result<Stop, Stop> {
        for key in keys {
            self.set(key, AnswerState::Failed, None);
        }
        self.write().await?;
        let mut others = keys
            .iter()
            .filter(|key| !self.is_held_back(&key.name_on_its_page()));
        match (others.next(), self.stop_for_held_back_fields()) {
            (None, Some(stop)) => {
                self.picture().await?;
                Ok(stop)
            }
            (other, _) => {
                let first = other.or(keys.first()).map(|key| key.label.as_str());
                let detail = first.unwrap_or_default();
                Ok(Stop::new(Status::Failed, code, detail))
            }
        }
    }

    /// The candidate has the page, so the app puts nothing in.
    pub fn lets_go(&mut self) {
        (self.typing, self.is_writing) = (None, false);
        self.tell();
    }

    /// Keeps each answer that the candidate put in the form while they had it, with no time, because
    /// nobody told the app when. On a page the app has not read yet, it cannot tell theirs from the form's
    /// own.
    pub async fn adopt(&mut self) -> Result<(), Stop> {
        let spots = self.fields().await?;
        if spots.iter().any(|spot| self.first.contains_key(&spot.key)) {
            let new = spots.iter().filter(|spot| self.is_new(spot)).cloned();
            self.sees(&new.collect::<Vec<_>>());
            for spot in &spots {
                let first = self.first.get(&spot.key);
                if is_by_hand(self.plan.get(&spot.key), first, &spot.field) {
                    self.keep(spot, &[], held(&spot.field), Source::Candidate);
                    if let Some(planned) = self.plan.get_mut(&spot.key) {
                        planned.state = AnswerState::Filled;
                    }
                }
            }
        } else if !self.first.is_empty() {
            self.turn();
        }
        self.tell();
        self.write().await
    }

    /// Takes in what the form says is wrong, so the next look at the page answers those fields anew.
    /// After the last try it asks the candidate.
    pub fn put_right(&mut self, fields: Vec<(FieldKey, String)>, is_last: bool) {
        for (key, error) in fields {
            let planned = self.plan.remove(&key);
            let refused = planned.and_then(|planned| planned.fill.as_ref().map(said));
            let wrong = self.wrong.entry(key).or_default();
            wrong.error = error;
            wrong.is_last = is_last;
            wrong.refused.extend(refused);
        }
    }

    /// Keeps the page as the app has it now.
    async fn write(&self) -> Result<(), Stop> {
        let fields: Vec<_> = self
            .places
            .keys()
            .filter_map(|key| self.record(key))
            .collect();
        let (run_id, page) = (self.run_id.clone(), self.page);
        let write = move |db: &_| apply::write_page(db, &run_id, page, &fields);
        Ok(self.run.core.store.write(write).await?)
    }

    async fn write_field(&self, key: &FieldKey) -> Result<(), Stop> {
        let (run_id, field) = (self.run_id.clone(), self.record(key));
        let write = move |db: &_| apply::write_answers(db, &run_id, field.as_slice());
        Ok(self.run.core.store.write(write).await?)
    }

    /// Keeps a picture of the page as it is.
    pub async fn picture(&mut self) -> Result<(), Stop> {
        self.pictures += 1;
        let (core, folder) = (&self.run.core, self.folder.clone());
        Ok(keep_picture(core, &self.sheet, folder, &self.run_id, self.pictures).await?)
    }
}

pub(super) async fn keep_picture(
    core: &Ctx,
    sheet: &Sheet,
    folder: PathBuf,
    run_id: &str,
    number: u32,
) -> Result<(), CoreError> {
    let picture = sheet.picture().await?;
    documents::keep(folder, &number.to_string(), "png", picture).await?;
    let id = run_id.to_owned();
    let keep = move |db: &_| apply::pictured(db, &id, number);
    Ok(core.store.write(keep).await?)
}

#[cfg(test)]
#[cfg(unix)]
mod file_test;
#[cfg(test)]
mod hand_test;
