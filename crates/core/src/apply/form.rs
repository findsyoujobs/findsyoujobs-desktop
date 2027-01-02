//! What the app sees of a form, and its only way to touch it.

use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use tokio::select;

use super::rules::{dates_the_line_before, shown};
use super::unsent::may_send;
use super::words::{Said, Want};
use crate::browser::{
    BrowserError, Key, MousePath, Node, Page, PageError, Pressed, Tab, TypingPlan,
};
use crate::clock::{Clock, Deadline};
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};

const FORM: &str = include_str!("form.js").trim_ascii_end();
const KEY_GAP: Duration = Duration::from_millis(12);
/// However long a text is, typing it takes no longer.
const LONGEST_TYPING: Duration = Duration::from_secs(2);
const MOUSE_POINTS: u32 = 6;
const MOUSE_GAP: Duration = Duration::from_millis(8);
/// The code in front of a phone number has no more digits in any country.
const LONGEST_DIAL_CODE: usize = 3;

/// How the candidate would put an answer in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Control {
    Text,
    LongText,
    Select,
    /// A list that opens under a field, and that typing narrows.
    Combobox,
    /// Workday's list of chips. It opens on a click, looks up what is typed on Enter, and may ask for
    /// a branch before its leaf.
    Prompt,
    /// A button that opens a list.
    Menu,
    /// A text field that suggests, and that forgets a text nobody picked.
    Typeahead,
    Checkbox,
    Checkboxes,
    Radio,
    /// 2 buttons, Yes and No.
    Buttons,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(super) struct Choice {
    pub label: String,
    pub on: bool,
    /// The words between this box and the one before it, when they are no label. The first box of a set
    /// has the words above the set.
    pub above: Option<Above>,
}

/// Words above a box that may ask a question of their own.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub(super) struct Above {
    pub label: String,
    pub required: bool,
}

/// What the form says is wrong with a field.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct FormError {
    pub words: String,
    /// It came up after the last [`Sheet::remember_errors`].
    pub is_new: bool,
}

/// 1 question of a form.
#[derive(Clone, Debug, Deserialize)]
pub(super) struct Field {
    /// The heading above it.
    pub section: String,
    /// The name of the group it is in, such as "From" for a month and a year.
    pub within: String,
    pub label: String,
    pub control: Control,
    /// The type of the input, such as `date`.
    pub kind: String,
    pub required: bool,
    pub multiple: bool,
    pub value: String,
    pub on: bool,
    pub limit: Option<usize>,
    /// What the empty field shows, such as "MM/DD/YYYY".
    pub format: String,
    /// The page's own name for it has the word "signature".
    pub signs: bool,
    /// It is there to catch a robot.
    pub trap: bool,
    pub error: Option<FormError>,
    /// Why the browser itself would not send the form with what the field holds.
    pub refusal: Option<String>,
    /// All the words around it.
    pub about: String,
    pub choices: Vec<Choice>,
    /// How many fields before it on the page ask the same words.
    #[serde(default)]
    pub twins: u32,
    #[serde(default)]
    pub dates_signature: bool,
    #[serde(default)]
    pub is_of_another: bool,
}

pub(super) fn keyed<'a>(
    field: &mut Field,
    before: impl Iterator<Item = (&'a FieldKey, &'a Field)> + Clone,
) -> FieldKey {
    let said = Said::new(&field.label);
    let asks = |(_, one): &(&FieldKey, &Field)| Said::new(&one.label) == said;
    field.twins = before.clone().filter(asks).map(|_| 1).sum();
    let mut key = FieldKey {
        section: field.section.clone(),
        within: field.within.clone(),
        label: field.label.clone(),
        nth: 0,
    };
    let is_twin = |(one, _): &(&FieldKey, &Field)| {
        (&one.section, &one.within, &one.label) == (&key.section, &key.within, &key.label)
    };
    key.nth = before.clone().filter(is_twin).count();
    let last = before.last();
    field.dates_signature = last.is_some_and(|(key, one)| dates_the_line_before(field, key, one));
    key
}

impl Field {
    /// It takes 1 character, as each box for a mailed code does.
    fn is_code_box(&self) -> bool {
        self.control == Control::Text && self.limit == Some(1)
    }
}

/// Which question a field is, across the times the form draws it. A field's id is no key, because
/// Workday and SmartRecruiters number their ids anew at each load.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FieldKey {
    pub section: String,
    pub within: String,
    pub label: String,
    /// How many fields before it have the same words.
    pub nth: usize,
}

impl FieldKey {
    /// Whether it is the same question, also under another heading. A page that took the form may change that.
    pub fn is_same_question(&self, other: &Self) -> bool {
        (&self.within, &self.label, self.nth) == (&other.within, &other.label, other.nth)
    }

    pub fn name_on_its_page(&self) -> String {
        let words = [&self.section, &self.within, &self.label].into_iter();
        let words = words.filter(|words| !words.is_empty()).map(String::as_str);
        let words = words.collect::<Vec<_>>().join(": ");
        match self.nth {
            0 => words,
            before => format!("{words} ({})", before + 1),
        }
    }
}

/// A field and its nodes, which end when the form draws it again.
#[derive(Clone, Debug)]
pub(super) struct Spot {
    pub node: Node,
    pub key: FieldKey,
    pub field: Field,
    /// The node of each choice of a group.
    pub choices: Vec<Node>,
}

/// A field, or 1 choice of the field before it.
#[derive(Deserialize)]
struct Seen {
    field: Option<Field>,
}

#[derive(Clone, Debug, Deserialize)]
pub(super) struct Button {
    pub text: String,
    /// It submits an HTML form.
    pub submits: bool,
    pub link: bool,
    /// It is in the page's header, its navigation or its footer.
    pub outside: bool,
    pub off: bool,
    /// The heading above it.
    pub section: String,
    /// The words of the layer it floats in, such as a cookie banner.
    pub over: String,
}

/// Fewer boxes of 1 character than this are no code.
const SHORTEST_CODE: usize = 4;

/// The boxes that take 1 character each of a mailed code, and the other fields.
pub(super) fn parted(spots: Vec<Spot>) -> (Vec<Spot>, Vec<Spot>) {
    let is_box = |spot: &Spot| spot.field.is_code_box();
    match spots.iter().filter(|spot| is_box(spot)).count() {
        SHORTEST_CODE.. => spots.into_iter().partition(is_box),
        _ => (Vec::new(), spots),
    }
}

pub(super) const SENDS: [&str; 14] = [
    "submit",
    "submit application",
    "submit your application",
    "submit my application",
    "submit this application",
    "send application",
    "send my application",
    "send",
    "apply",
    "apply now",
    "apply for this job",
    "complete application",
    "finish application",
    "finish",
];
const MOVES_ON: [&str; 9] = [
    "next",
    "continue",
    "save and continue",
    "save continue",
    "next step",
    "save and next",
    "review",
    "review application",
    "proceed",
];
/// The button that leads straight to an empty form comes first.
const OPENS: [&str; 12] = [
    "apply manually",
    "apply now",
    "apply for this job",
    "apply to this job",
    "apply for this position",
    "apply for job",
    "apply online",
    "apply on company site",
    "apply here",
    "start application",
    "i m interested",
    "apply",
];
/// What sends an invite or a message, on a site where the user writes to people.
const WRITES_TO: [&str; 7] = [
    "connect",
    "invite",
    "send invitation",
    "send invite",
    "send message",
    "send now",
    "send without a note",
];
const ADDS: [&str; 5] = [
    "add",
    "add another",
    "add work experience",
    "add experience",
    "add education",
];
/// The buttons of a cookie banner, the ones that give away least first.
const NO_COOKIES: [&str; 17] = [
    "reject all",
    "reject",
    "decline all",
    "decline",
    "decline all non necessary cookies",
    "deny",
    "only necessary",
    "necessary only",
    "necessary cookies only",
    "use necessary cookies only",
    "dismiss",
    "close",
    "got it",
    "ok",
    "accept",
    "accept all",
    "accept cookies",
];

impl Button {
    fn is_in_banner(&self) -> bool {
        Said::new(&self.over).has_any(&["cookie", "cookies"])
    }

    fn is_one_of(&self, names: &[&str]) -> bool {
        !self.outside && !self.is_in_banner() && Said::new(&self.text).is_any(names)
    }

    /// It sends the form it stands under.
    pub fn sends(&self) -> bool {
        !self.link && self.is_one_of(&SENDS)
    }

    /// A click on it may send something in the user's name. On a page that `asks_contact`, with an
    /// email or a file among its fields, any submit counts that opens no next page.
    pub fn may_send(&self, asks_contact: bool) -> bool {
        let sends_form = match asks_contact {
            true => self.sends() || self.submits && !self.moves_on(),
            false => self.sends() && self.opens_form().is_none(),
        };
        sends_form || self.is_one_of(&WRITES_TO)
    }

    /// It opens the next page of a form.
    pub fn moves_on(&self) -> bool {
        self.is_one_of(&MOVES_ON)
    }

    /// How early the app presses it to open the form of a posting.
    pub fn opens_form(&self) -> Option<usize> {
        let said = Said::new(&self.text);
        let at = OPENS.iter().position(|name| said.is(name))?;
        (self.is_one_of(&OPENS) && !self.off).then_some(at)
    }

    /// It adds 1 more job or degree to a form.
    pub fn adds(&self) -> bool {
        !self.off && self.is_one_of(&ADDS)
    }

    /// How early the app presses it to be rid of a cookie banner.
    pub fn ends_banner(&self) -> Option<usize> {
        let said = Said::new(&self.text);
        let at = NO_COOKIES.iter().position(|name| said.is(name))?;
        self.is_in_banner().then_some(at)
    }
}

/// What 1 frame of the page shows.
#[derive(Clone, Debug, Default, Deserialize)]
pub(super) struct Sight {
    pub mark: String,
    pub url: String,
    pub title: String,
    pub lines: Vec<String>,
    pub passwords: usize,
    pub challenge: bool,
    pub fields: usize,
    /// The buttons that were pressed since the document came. `None` is Return, where it writes no new line and
    /// takes no option. A CAPTCHA has none here.
    pub presses: Vec<Option<Button>>,
    pub top: bool,
    /// Whether the whole page has come.
    pub ready: bool,
}

impl Sight {
    /// The document that the frame shows, for as long as it shows it.
    pub fn document(&self) -> &str {
        self.mark.split(' ').next().unwrap_or_default()
    }

    /// How many of its presses may have sent a form.
    pub fn sends(&self) -> usize {
        let may_send = |button: &&Option<Button>| {
            let button = button.as_ref();
            button.is_none_or(|button| button.may_send(true))
        };
        self.presses.iter().filter(may_send).count()
    }
}

/// What became of a choice in a list.
pub(super) enum Picked {
    /// The option, in the form's own words.
    Option(String),
    /// The list answered, and no option will do.
    NotOffered,
    /// The list gave no answer in time, or lost the option.
    Lost,
}

/// The page that holds the form.
pub(super) struct Sheet {
    pub tab: Tab,
    ctx: Ctx,
}

fn call(what: &str) -> String {
    format!("(verbs) => ({FORM})(verbs).{what}")
}

fn typing(text: &str) -> TypingPlan {
    let count = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    let gap = LONGEST_TYPING.checked_div(count).unwrap_or(KEY_GAP);
    TypingPlan::even(text, gap.min(KEY_GAP))
}

pub(crate) fn mouse() -> MousePath {
    MousePath::straight(MOUSE_POINTS, MOUSE_GAP)
}

impl Sheet {
    pub fn new(ctx: Ctx, tab: Tab) -> Self {
        Self { tab, ctx }
    }

    pub async fn load(&self, url: &str) -> Result<(), BrowserError> {
        let load = async |page: Page| page.navigate(url).await;
        self.tab.run(Deadline::PAGE_LOAD, load).await.map(drop)
    }

    /// The tab that this page opened.
    pub async fn opened(&self) -> Result<Self, BrowserError> {
        let page = self.act(async |page: Page| page.opened().await).await?;
        let tab = self.tab.beside(page);
        Ok(Self::new(self.ctx.clone(), tab))
    }

    /// Presses the button of a cookie banner that gives away least, and waits until that button is gone.
    /// JazzHR's banner takes 0.2 s to fade out, and a second press in that time misses it.
    pub async fn end_banner(&self) -> Result<(), CoreError> {
        let buttons = self.buttons().await?.into_iter();
        let buttons = buttons.filter_map(|(node, one)| Some((one.ends_banner()?, node, one.text)));
        let Some((_, node, pressed)) = buttons.min_by_key(|(at, ..)| *at) else {
            return Ok(());
        };
        self.click(&node).await?;
        let script = format!("(verbs, node) => verbs.until(() => ({FORM})(verbs).gone(node))");
        let clock = &self.ctx.clock;
        let wait = async |page: Page| {
            let gone = page.ask::<bool>(&node, &script, vec![]);
            match clock.within(Deadline::BANNER_GOES, gone).await {
                Ok(Err(PageError::NodeGone { .. })) => Ok(true),
                Ok(gone) => gone,
                Err(_) => Ok(false),
            }
        };
        if self.act(wait).await? {
            return Ok(());
        }
        let detail = format!("the cookie banner stays after a press on {pressed:?}");
        Err(CoreError::new(ErrorCode::BannerStays, detail))
    }

    async fn act<T, F>(&self, action: impl FnOnce(Page) -> F) -> Result<T, BrowserError>
    where
        F: Future<Output = Result<T, PageError>>,
    {
        let deadline = Deadline::PAGE_ACTION.plus(LONGEST_TYPING);
        self.tab.run(deadline, action).await
    }

    /// What `script` reads, as soon as it reads something, or `None` once `limit` passes.
    async fn patiently<T: DeserializeOwned>(
        &self,
        limit: Deadline,
        script: String,
    ) -> Result<Option<T>, BrowserError> {
        let clock = &self.ctx.clock;
        let wait = async |page: Page| match clock.within(limit, page.wait_until(&script)).await {
            Ok(read) => read.map(Some),
            Err(_) => Ok(None),
        };
        self.tab.run(limit.plus(LONGEST_TYPING), wait).await
    }

    /// Every field that a person sees, once nothing on the page is busy. The boxes for a mailed code
    /// are not among them, so no rule and no model answers those.
    pub async fn fields(&self) -> Result<Vec<Spot>, BrowserError> {
        self.patiently::<bool>(Deadline::FORM_BUSY, call("still()"))
            .await?;
        Ok(parted(self.seen_fields().await?).1)
    }

    /// The boxes for a mailed code, in the order of its characters.
    pub async fn code_boxes(&self) -> Result<Vec<Spot>, BrowserError> {
        Ok(parted(self.seen_fields().await?).0)
    }

    /// Every field that a person sees now.
    pub async fn seen_fields(&self) -> Result<Vec<Spot>, BrowserError> {
        let read = async |page: Page| page.survey::<Seen>(&call("fields()")).await;
        let mut sets: Vec<(Node, Field, Vec<Node>)> = Vec::new();
        for (node, seen) in self.act(read).await? {
            match (seen.field, sets.last_mut()) {
                (Some(field), _) => sets.push((node, field, Vec::new())),
                (None, Some((_, _, choices))) => choices.push(node),
                (None, None) => {}
            }
        }
        let mut spots: Vec<Spot> = Vec::new();
        for (first, set, choices) in sets {
            let mut choices = choices.into_iter();
            for mut field in questions(set) {
                let before = spots.iter().map(|spot| (&spot.key, &spot.field));
                let key = keyed(&mut field, before);
                let choices: Vec<Node> = choices.by_ref().take(field.choices.len()).collect();
                spots.push(Spot {
                    node: choices.first().unwrap_or(&first).clone(),
                    key,
                    field,
                    choices,
                });
            }
        }
        Ok(spots)
    }

    /// The fields that the browser itself would hold a click on submit for, and why.
    pub async fn refusals(&self) -> Result<Vec<(FieldKey, String)>, BrowserError> {
        let spots = self.seen_fields().await?.into_iter();
        let refused = spots.filter_map(|spot| Some((spot.key, spot.field.refusal?)));
        Ok(refused.collect())
    }

    pub async fn buttons(&self) -> Result<Vec<(Node, Button)>, BrowserError> {
        self.act(async |page| page.survey(&call("buttons()")).await)
            .await
    }

    /// Takes every error the page shows now as an old one, which says nothing of the next click.
    pub async fn remember_errors(&self) -> Result<(), BrowserError> {
        let script = call("remember()");
        self.act(async |page| page.survey::<()>(&script).await)
            .await
            .map(drop)
    }

    /// What each frame shows, the page itself first. A frame that the candidate can't see shows no lines.
    pub async fn sights(&self) -> Result<Vec<Sight>, BrowserError> {
        let read = format!(
            "(verbs) => [[document.body ?? document.documentElement, ({FORM})(verbs).page()]]"
        );
        let read = async |page: Page| {
            let mut sights = page.survey::<Sight>(&read).await?;
            for (node, sight) in &mut sights {
                match is_in_sight(&page, node).await {
                    Ok(true) => {}
                    Ok(false) | Err(PageError::NodeGone { .. }) => sight.lines.clear(),
                    Err(error) => return Err(error),
                }
            }
            Ok(sights)
        };
        let sights = self.act(read).await?;
        Ok(sights.into_iter().map(|(_, sight)| sight).collect())
    }

    /// What a frame shows once it differs from every sight in `known`.
    pub async fn changed(
        &self,
        known: &[String],
        limit: Deadline,
    ) -> Result<Option<Sight>, BrowserError> {
        self.patiently(limit, call(&format!("changed({})", json!(known))))
            .await
    }

    /// The options that a field offers for what is typed in it. `None` says that it gave no answer in
    /// time.
    async fn options(&self, node: &Node, typed: &str) -> Result<Option<Vec<String>>, BrowserError> {
        let clock = &self.ctx.clock;
        let script = format!(
            "(verbs, node, typed) => verbs.until(() => ({FORM})(verbs).options(node, typed))"
        );
        let read = async |page: Page| {
            let read = page.ask(node, &script, vec![json!(typed)]);
            match clock.within(Deadline::LIST_OPENS, read).await {
                Ok(options) => options.map(Some),
                Err(_) => Ok(None),
            }
        };
        self.act(read).await
    }

    async fn open(&self, spot: &Spot) -> Result<(), BrowserError> {
        self.click(&spot.node).await.map(drop)
    }

    async fn shut(&self, spot: &Spot) -> Result<(), BrowserError> {
        self.act(async |page| page.press(&spot.node, Key::Escape).await)
            .await
    }

    /// Opens a list to read what it offers, and closes it again. A list that waits for a text offers
    /// nothing yet.
    pub async fn offered(&self, spot: &Spot) -> Result<Vec<String>, BrowserError> {
        self.open(spot).await?;
        let options = self.options(&spot.node, "").await?;
        self.shut(spot).await?;
        Ok(options.unwrap_or_default())
    }

    pub async fn click(&self, node: &Node) -> Result<Pressed, BrowserError> {
        self.act(async |page: Page| page.click(node, &mouse()).await)
            .await
    }

    pub async fn type_text(&self, node: &Node, text: &str) -> Result<(), BrowserError> {
        let plan = typing(text);
        match self
            .act(async |page| page.type_text(node, &plan).await)
            .await
        {
            Err(BrowserError::Page(PageError::ValueChanged { read })) if same_text(&read, text) => {
                Ok(())
            }
            typed => typed.map(drop),
        }
    }

    /// Types 1 character of a code in its box, in place of what the box holds. The page itself goes on
    /// to the next box.
    pub async fn type_code(&self, spot: &Spot, character: char) -> Result<(), BrowserError> {
        let empty = (!spot.field.value.is_empty()).then(String::new);
        for text in empty.into_iter().chain([character.to_string()]) {
            let plan = typing(&text).staying();
            self.act(async |page| page.type_text(&spot.node, &plan).await)
                .await?;
        }
        Ok(())
    }

    pub async fn select(&self, node: &Node, label: &str) -> Result<(), BrowserError> {
        self.act(async |page| page.select_option(node, label).await)
            .await
    }

    pub async fn set_checked(&self, node: &Node, on: bool) -> Result<(), BrowserError> {
        self.act(async |page| page.set_checked(node, on, &mouse()).await)
            .await
    }

    /// Whether this list looks up `typed` only on Enter, a key that can send a form.
    pub async fn enters(&self, spot: &Spot, typed: &str) -> Result<bool, CoreError> {
        let enters = spot.field.control == Control::Prompt && !typed.is_empty();
        if enters {
            may_send(&self.ctx).await?;
        }
        Ok(enters)
    }

    /// Opens the list of a field, types `typed` when it says something, and clicks the option that
    /// `choose` takes. It gives that option's words. Of a branch it gives the leaf. [`Sheet::enters`]
    /// says whether it presses Enter.
    pub async fn pick(
        &self,
        spot: &Spot,
        typed: &str,
        enters: bool,
        choose: impl Fn(&[String]) -> Option<usize>,
    ) -> Result<Picked, BrowserError> {
        self.open(spot).await?;
        if !typed.is_empty() {
            let plan = typing(typed).staying();
            self.act(async |page| page.type_text(&spot.node, &plan).await)
                .await?;
        }
        if enters {
            self.act(async |page| page.press(&spot.node, Key::Enter).await)
                .await?;
        }
        let Some(offered) = self.options(&spot.node, typed).await? else {
            self.shut(spot).await?;
            return Ok(Picked::Lost);
        };
        let Some(label) = choose(&offered).and_then(|at| offered.get(at)) else {
            self.shut(spot).await?;
            return Ok(Picked::NotOffered);
        };
        let taken = self.take(spot, label).await?;
        if spot.field.control != Control::Prompt || matches!(taken, Picked::Lost) {
            return Ok(taken);
        }
        let leaves = self.below(&spot.node, &offered).await?;
        let leaf = match &leaves[..] {
            [] => return Ok(taken),
            [only] => only,
            _ => match choose(&leaves).and_then(|at| leaves.get(at)) {
                Some(leaf) => leaf,
                None => {
                    self.shut(spot).await?;
                    return Ok(Picked::NotOffered);
                }
            },
        };
        self.take(spot, leaf).await
    }

    /// The options that a branch opened. A leaf opens none.
    async fn below(&self, node: &Node, offered: &[String]) -> Result<Vec<String>, BrowserError> {
        let script = format!(
            "(verbs, node, offered) => verbs.until(() => ({FORM})(verbs).below(node, offered))"
        );
        let clock = &self.ctx.clock;
        let read = async |page: Page| {
            let read = page.ask(node, &script, vec![json!(offered)]);
            match clock.within(Deadline::LIST_OPENS, read).await {
                Ok(leaves) => leaves,
                Err(_) => Ok(Vec::new()),
            }
        };
        self.act(read).await
    }

    /// Clicks an option of the list that is open. A list that takes the press and hides leaves the
    /// click with nothing to land on, so what the field holds says whether the pick worked.
    async fn take(&self, spot: &Spot, label: &str) -> Result<Picked, BrowserError> {
        let list = format!("(verbs) => ({FORM})(verbs).listed()");
        let options = async |page: Page| page.survey::<String>(&list).await;
        let options = self.act(options).await?;
        let option = options.into_iter().find(|(_, words)| words == label);
        let Some((option, _)) = option else {
            self.shut(spot).await?;
            return Ok(Picked::Lost);
        };
        match self.click(&option).await {
            Err(BrowserError::Page(PageError::ClickNotReceived)) => {}
            clicked => drop(clicked?),
        }
        Ok(Picked::Option(label.to_owned()))
    }

    /// Closes a list that stays open after a pick, as one that takes several does.
    pub async fn finish(&self, spot: &Spot) -> Result<(), BrowserError> {
        self.shut(spot).await
    }

    /// Waits until the page that holds `node` has all that its scripts asked for. Greenhouse's page asks
    /// for the keys of its uploads after its load, and loses a file that comes before them.
    pub async fn quiet(&self, node: &Node) -> Result<(), BrowserError> {
        let (clock, limit) = (&self.ctx.clock, Deadline::FORM_QUIET);
        let wait = async |page: Page| match clock.within(limit, page.quiet(node)).await {
            Ok(quiet) => quiet,
            Err(_) => Ok(()),
        };
        self.tab.run(limit.plus(LONGEST_TYPING), wait).await
    }

    /// Puts a file in the form and waits until the form shows it. JazzHR, the system behind
    /// applytojob.com, hides its file input until a press on "Attach resume".
    pub async fn upload(&self, node: &Node, file: &Path) -> Result<bool, BrowserError> {
        let openers = call("openers()");
        let openers = async |page: Page| page.survey::<()>(&openers).await;
        if let Some((opener, ())) = self.act(openers).await?.first() {
            self.click(opener).await?;
        }
        let files = [file.to_path_buf()];
        match self.act(async |page| page.upload(node, &files).await).await {
            Err(BrowserError::Page(PageError::NodeGone { .. })) => {}
            sent => sent?,
        }
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        self.holds_file(&name).await
    }

    /// Hears what the frame of the form sends from now on, or the page's own frame.
    pub async fn listen(&self) -> Result<(), BrowserError> {
        let node = self.in_the_form().await?;
        self.act(async |page| page.listen(node.as_ref()).await)
            .await
    }

    /// Learns where the form sends data while the app fills it.
    pub async fn learn(&self) -> Result<(), BrowserError> {
        let node = self.in_the_form().await?;
        self.act(async |page| page.learn(node.as_ref()).await).await
    }

    async fn in_the_form(&self) -> Result<Option<Node>, BrowserError> {
        let sender = self
            .buttons()
            .await?
            .into_iter()
            .find(|(_, one)| one.sends());
        Ok(match sender {
            Some((node, _)) => Some(node),
            None => self
                .seen_fields()
                .await?
                .into_iter()
                .next()
                .map(|spot| spot.node),
        })
    }

    /// Whether the page rests before `limit`: it has the answer to all that it sent, and sends nothing
    /// more for a short while.
    pub async fn rests(&self, limit: Deadline) -> Result<bool, BrowserError> {
        let clock = &self.ctx.clock;
        let wait = async |page: Page| match clock.within(limit, rest(clock, &page)).await {
            Ok(rested) => rested.map(|()| true),
            Err(_) => Ok(false),
        };
        self.tab.run(limit.plus(LONGEST_TYPING), wait).await
    }

    /// Whether the page has sent the files that the app put in. Ashby's page draws the file's name first,
    /// and then sends the file in 3 requests. A page that never rests has sent them once no request with a
    /// file or to its own site runs. A file that the server refused is not sent.
    pub async fn has_sent_files(&self) -> Result<bool, BrowserError> {
        let is_over = self.rests(Deadline::UPLOAD).await? || !self.tab.page().uploads();
        if let Some(took) = self.tab.page().upload_took() {
            eprintln!("the form's last upload took {} ms", took.as_millis());
        }
        let is_test = !self.tab.held_back().is_empty();
        Ok(is_over && (is_test || !self.tab.page().has_lost_file()))
    }

    /// Whether the page shows the file. Once the file failed and the page rests, no name is on its way. A page
    /// that rests has the file, even while it still says that it loads.
    pub async fn holds_file(&self, name: &str) -> Result<bool, BrowserError> {
        let (clock, still) = (&self.ctx.clock, call("still()"));
        let filed = call(&format!("filed({})", json!(name)));
        let shown = async |page: Page| {
            select! {
                biased;
                shown = page.wait_until::<bool>(&filed) => drop(shown?),
                rested = rest(clock, &page) => {
                    rested?;
                    if page.has_lost_file() {
                        return Ok(false);
                    }
                    page.wait_until::<bool>(&filed).await?;
                }
            }
            select! {
                biased;
                still = page.wait_until::<bool>(&still) => still,
                rested = rest(clock, &page) => rested.map(|()| true),
            }
        };
        let wait = async |page: Page| match clock.within(Deadline::UPLOAD, shown(page)).await {
            Ok(shown) => shown,
            Err(_) => Ok(false),
        };
        let limit = Deadline::UPLOAD.plus(LONGEST_TYPING);
        self.tab.run(limit, wait).await
    }

    /// Whether the page shows a file of this name now.
    pub async fn shows_file(&self, name: &str) -> Result<bool, BrowserError> {
        let script = call(&format!("shown({})", json!(name)));
        let read = async |page: Page| page.survey::<bool>(&script).await;
        let frames = self.act(read).await?;
        Ok(frames.into_iter().any(|(_, is_shown)| is_shown))
    }

    /// The year, the month and the day where the candidate is.
    pub async fn today(&self) -> Result<[u32; 3], BrowserError> {
        let read = call("today()");
        let today: Option<[u32; 3]> = self.patiently(Deadline::LIST_OPENS, read).await?;
        today.ok_or(BrowserError::Deadline)
    }

    pub async fn picture(&self) -> Result<Vec<u8>, BrowserError> {
        self.act(async |page| page.whole_screenshot().await).await
    }
}

/// Ends once the page has the answer to all that it sent, and sends nothing more for a short while.
async fn rest(clock: &Clock, page: &Page) -> Result<(), PageError> {
    loop {
        let sent = page.answered().await?;
        let pause = match sent.has_failed {
            true => Deadline::PAGE_RETRIES,
            false => Deadline::PAGE_RESTS,
        };
        let since = |last| clock.since(tokio::time::Instant::from_std(last));
        let past = sent.last.map_or(Duration::MAX, since);
        let more = clock.within(pause.minus(past), page.sends_after(sent));
        match more.await {
            Ok(more) => more?,
            Err(_) => return Ok(()),
        }
    }
}

/// Whether the candidate can see each frame around `node`.
async fn is_in_sight(page: &Page, node: &Node) -> Result<bool, PageError> {
    let seen = format!("(verbs, frame) => ({FORM})(verbs).seen(frame)");
    let mut is_seen = true;
    for frame in page.frames_around(node).await? {
        is_seen &= page.ask::<bool>(&frame, &seen, Vec::new()).await?;
    }
    Ok(is_seen)
}

/// The questions that a set of boxes asks. Words between 2 boxes begin a new one when 2 or more boxes
/// stand under each. A help text under each option begins none.
fn questions(set: Field) -> Vec<Field> {
    let mut asked: Vec<Field> = Vec::new();
    for choice in &set.choices {
        if let Some(Above { label, required }) = choice.above.clone() {
            asked.push(Field {
                label,
                required,
                choices: Vec::new(),
                ..set.clone()
            });
        }
        if let Some(last) = asked.last_mut() {
            last.choices.push(choice.clone());
        }
    }
    if asked.len() < 2 || asked.iter().any(|one| one.choices.len() < 2) {
        asked = vec![set];
    }
    for one in &mut asked {
        let options = shown(&one.choices);
        let offers = |want: Want| want.among(&options).is_some();
        one.multiple &= !(offers(Want::Yes) && offers(Want::No));
    }
    asked
}

/// Whether a field holds `text`, in its own format. A number may lose the zeros in front of it. A phone
/// field puts spaces and brackets around the digits, and may leave out the country code.
pub(super) fn same_text(read: &str, text: &str) -> bool {
    let bare = |text: &str| -> String {
        let kept = text.chars().filter(|c| c.is_alphanumeric());
        kept.flat_map(char::to_lowercase).collect()
    };
    let (held, wanted) = (bare(read), bare(text));
    if held == wanted {
        return !held.is_empty();
    }
    let is_number = |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
    let is_code = |left_out: &str| text.starts_with('+') && left_out.len() <= LONGEST_DIAL_CODE;
    let is_same = held.trim_start_matches('0') == wanted.trim_start_matches('0')
        || wanted.strip_suffix(&held).is_some_and(is_code);
    is_number(&held) && is_number(&wanted) && is_same
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the app read of a real form that wants a mailed code (`fixtures/apply/PROVENANCE.md`).
    #[derive(Deserialize)]
    struct CodeStep {
        code: Vec<Field>,
        refused: Vec<Field>,
    }

    #[test]
    fn the_code_step_of_greenhouse_has_8_boxes_and_each_holds_what_the_page_says_of_the_code()
    -> Result<(), serde_json::Error> {
        let step = include_str!("../../../../fixtures/apply/code-step.json");
        let step: CodeStep = serde_json::from_str(step)?;
        let (boxes, fields): (Vec<_>, Vec<_>) = step.code.into_iter().partition(Field::is_code_box);
        assert_eq!((boxes.len(), fields.len()), (8, 14));
        assert_eq!(boxes[0].label, "Security code");
        assert!(boxes.iter().all(|one| one.error.is_none()));
        let says = |one: &Field| one.error.as_ref().map(|error| error.words.clone());
        let said: Vec<_> = step.refused.iter().map(says).collect();
        assert_eq!(said, vec![Some("This code is not right.".to_owned()); 8]);
        Ok(())
    }

    #[test]
    fn r11_9_a_field_holds_a_text_in_its_own_format_and_never_a_part_of_it() {
        for (read, text, is_same) in [
            ("Asha", "asha", true),
            ("", "Asha", false),
            ("Ash", "Asha", false),
            ("+91 98765 43210", "+91 9876543210", true),
            ("(98765) 43210", "+91 9876543210", true),
            ("", "+91 9876543210", false),
            ("0", "+91 9876543210", false),
            ("3210", "+91 9876543210", false),
            ("3", "03", true),
            ("03", "3", true),
            ("2,500,000", "2500000", true),
            ("0", "0", true),
            ("", "0", false),
            ("", "00", false),
            ("-", "0", false),
            ("0", "30", false),
            ("5", "15", false),
            ("500000", "2500000", false),
            ("", "", false),
        ] {
            assert_eq!(same_text(read, text), is_same, "\"{read}\" for \"{text}\"");
        }
    }
}

#[cfg(test)]
#[cfg(unix)]
mod banner_tests {
    use std::error::Error;
    use std::sync::Arc;

    use findsyoujobs_fake_llm::{FakeLlm, Reply};
    use findsyoujobs_store::Store;
    use tempfile::TempDir;

    use super::*;
    use crate::browser::Jar;
    use crate::clock::Clock;
    use crate::secrets::Secrets;

    /// A real form in the app's own browser, and the folder that browser keeps its data in. `scripts`
    /// says which scripts of the page may run.
    async fn opened(
        form: &'static str,
        scripts: &'static str,
    ) -> Result<(TempDir, Sheet), Box<dyn Error>> {
        let (folder, employer) = (TempDir::new()?, FakeLlm::start().await?);
        let page = [
            ("Content-Type", "text/html; charset=utf-8"),
            ("Content-Security-Policy", scripts),
        ];
        employer.otherwise(move |_| Reply::new(200, &page).chunk(form));
        let store = Arc::new(Store::open(folder.path())?);
        let ctx = Ctx {
            secrets: Secrets::in_memory()?,
            ..Ctx::new(folder.path().to_owned(), store, Arc::new(Clock::start(0)))?
        };
        let sheet = Sheet::new(ctx.clone(), ctx.browser.open(Jar::Profile).await?);
        sheet.load(employer.url()).await?;
        Ok((folder, sheet))
    }

    /// What ending the banner of Qube Cinema's form gives, and the banner's buttons before and after.
    /// The banner takes 0.2 s to fade out after the press.
    async fn ended(
        scripts: &'static str,
    ) -> Result<(Result<(), ErrorCode>, [Vec<String>; 2]), Box<dyn Error>> {
        let form = include_str!("../../../../fixtures/apply/jazzhr-cookie-banner.html");
        let (_folder, sheet) = opened(form, scripts).await?;
        let shown = async || -> Result<Vec<String>, BrowserError> {
            let buttons = sheet.buttons().await?.into_iter();
            let ends = buttons.filter(|(_, one)| one.ends_banner().is_some());
            Ok(ends.map(|(_, one)| one.text).collect())
        };
        let before = shown().await?;
        let ended = sheet.end_banner().await;
        let ended = ended.map_err(|error| error.code());
        let after = shown().await?;
        sheet.ctx.browser.close().await;
        Ok((ended, [before, after]))
    }

    #[tokio::test]
    async fn a_cookie_banner_is_gone_once_the_app_has_ended_it() -> Result<(), Box<dyn Error>> {
        let (ended, [before, after]) = ended("script-src 'unsafe-inline'").await?;
        assert_eq!(before, ["Dismiss", "REJECT ALL"]);
        assert_eq!(after, [""; 0]);
        assert_eq!(ended, Ok(()));
        Ok(())
    }

    /// The middle of the short label "Yes" is a gap between its box and its word that takes no press.
    #[tokio::test]
    async fn a_box_is_ticked_when_the_middle_of_its_label_takes_no_press()
    -> Result<(), Box<dyn Error>> {
        let form = include_str!("../../../../fixtures/apply/forminator-yes-no-boxes.html");
        let (_folder, sheet) = opened(form, "script-src 'none'").await?;
        let seasonal = async || -> Result<Spot, Box<dyn Error>> {
            let label = "Are you comfortable with Seasonal Employment?";
            let mut spots = sheet.seen_fields().await?.into_iter();
            Ok(spots.find(|spot| spot.field.label == label).ok_or(label)?)
        };
        sheet
            .set_checked(&seasonal().await?.choices[0], true)
            .await?;
        let ticked = seasonal().await?.field.choices;
        let ticked: Vec<(&str, bool)> = ticked.iter().map(|one| (&*one.label, one.on)).collect();
        assert_eq!(ticked, [("Yes", true), ("No", false)]);
        sheet.ctx.browser.close().await;
        Ok(())
    }

    /// The page chooses the first option of both lists on load.
    #[tokio::test]
    async fn no_answer_is_no_option_and_decline_to_answer_is_1() -> Result<(), Box<dyn Error>> {
        let form = include_str!("../../../../fixtures/apply/jazzhr-several-options.html");
        let (_folder, sheet) = opened(form, "script-src 'unsafe-inline'").await?;
        let fields = sheet.fields().await?;
        for (label, value, first) in [
            (
                "What's your citizenship / employment eligibility?",
                "",
                "I am a U.S. Citizen/Permanent Resident",
            ),
            ("Gender", "Decline to answer", "Decline to answer"),
        ] {
            let field = fields.iter().find(|spot| spot.field.label == label);
            let field = &field.ok_or(label)?.field;
            assert_eq!(
                (field.value.as_str(), field.choices[0].label.as_str()),
                (value, first)
            );
        }
        sheet.ctx.browser.close().await;
        Ok(())
    }

    #[tokio::test]
    async fn a_cookie_banner_that_stays_is_a_failure_with_a_code() -> Result<(), Box<dyn Error>> {
        let (ended, [before, after]) = ended("script-src 'none'").await?;
        assert_eq!(before, after);
        assert_eq!(ended, Err(ErrorCode::BannerStays));
        Ok(())
    }

    /// Lever shows the last 2 fields once the candidate chose a disability status. The recording has no
    /// script, so this one shows them. JazzHR shows all 3 from the start.
    #[tokio::test]
    async fn r11_30_the_reader_finds_the_signature_on_2_disability_forms()
    -> Result<(), Box<dyn Error>> {
        let lever = concat!(
            include_str!("../../../../fixtures/apply/lever-open-list.html"),
            r#"<script>document.getElementById("disabilitySignatureSection").style.display = "block"</script>"#
        );
        let jazzhr = include_str!("../../../../fixtures/apply/jazzhr-disability-form.html");
        for (form, heading) in [
            (lever, "How do you know if you have a disability?"),
            (jazzhr, ""),
        ] {
            let (_folder, sheet) = opened(form, "script-src 'unsafe-inline'").await?;
            let fields = sheet.fields().await?.into_iter().map(|spot| spot.field);
            let read: Vec<_> = fields
                .filter(|one| ["Name", "Date"].contains(&one.label.as_str()))
                .map(|one| (one.section, one.label, one.signs, one.dates_signature))
                .collect();
            let read_as =
                |label: &str, signs, dates| (heading.to_owned(), label.to_owned(), signs, dates);
            let [name, date] = &read[..] else {
                return Err(format!("{read:?}").into());
            };
            assert_eq!(name, &read_as("Name", true, false));
            assert_eq!(date, &read_as("Date", !heading.is_empty(), true));
            sheet.ctx.browser.close().await;
        }
        Ok(())
    }

    /// A set of boxes under "Please answer". Words before a box stand between it and the one before it.
    fn set(boxes: &[(&str, &str)]) -> Field {
        let choices = boxes.iter().map(|&(above, label)| Choice {
            label: label.to_owned(),
            on: false,
            above: (!above.is_empty()).then(|| Above {
                label: above.to_owned(),
                required: true,
            }),
        });
        Field {
            section: String::new(),
            within: String::new(),
            label: "Please answer".to_owned(),
            control: Control::Checkboxes,
            kind: "checkbox".to_owned(),
            required: true,
            multiple: true,
            value: String::new(),
            on: false,
            limit: None,
            format: String::new(),
            signs: false,
            trap: false,
            error: None,
            refusal: None,
            about: String::new(),
            choices: choices.collect(),
            twins: 0,
            dates_signature: false,
            is_of_another: false,
        }
    }

    /// The label of each question, whether it takes several answers, and what it offers.
    fn asked(boxes: &[(&str, &str)]) -> Vec<(String, bool, String)> {
        let questions = questions(set(boxes)).into_iter();
        let told = |one: Field| {
            let labels: Vec<&str> = one.choices.iter().map(|one| one.label.as_str()).collect();
            let labels = labels.join(", ");
            (one.label, one.multiple, labels)
        };
        questions.map(told).collect()
    }

    #[test]
    fn words_between_2_pairs_of_boxes_begin_a_question_of_their_own() {
        let pairs = [
            ("Please answer. Are you over 18?", "Yes"),
            ("", "No"),
            ("Can you work nights?", "Yes"),
            ("", "No"),
        ];
        let yes_no = || "Yes, No".to_owned();
        let questions = [
            (
                "Please answer. Are you over 18?".to_owned(),
                false,
                yes_no(),
            ),
            ("Can you work nights?".to_owned(), false, yes_no()),
        ];
        assert_eq!(asked(&pairs), questions);
        let helped = [
            ("Which do you know?", "Python"),
            ("3.10 or later", "Rust"),
            ("2021 edition", "Go"),
        ];
        let languages = "Python, Rust, Go".to_owned();
        assert_eq!(
            asked(&helped),
            [("Please answer".to_owned(), true, languages)]
        );
    }

    /// No recorded form has 2 questions in 1 set of boxes. So this moves the parts of Digital Green's
    /// second question under its first, and the reader must still find both.
    #[tokio::test]
    async fn the_reader_finds_the_words_between_2_pairs_of_boxes() -> Result<(), Box<dyn Error>> {
        const MOVE: &str = r#"() => {
            const partsOf = (id) => document.getElementById(`resumator-questionnaire-q${id}-label`).parentElement;
            const first = partsOf(2851574);
            first.append(...partsOf(2851578).childNodes);
            return [[first, first.querySelectorAll("input[type=checkbox]").length]];
        }"#;
        let form = include_str!("../../../../fixtures/apply/jazzhr-yes-no-boxes.html");
        let (_folder, sheet) = opened(form, "script-src 'none'").await?;
        let pairs = async || -> Result<Vec<(String, bool, bool, String)>, BrowserError> {
            let fields = sheet
                .seen_fields()
                .await?
                .into_iter()
                .map(|spot| spot.field);
            let fields = fields.filter(|one| one.choices.len() > 1);
            let told = |one: Field| {
                let options = shown(&one.choices).join(", ");
                (one.label, one.required, one.multiple, options)
            };
            Ok(fields.map(told).collect())
        };
        let labels = [
            "Do you have at least a basic understanding of embeddings, similarity search, or how LLMs retrieve relevant information?",
            "Are you willing to come for an in person interview ?",
        ];
        let both = labels.map(|label| (label.to_owned(), true, false, "Yes, No".to_owned()));
        assert_eq!(pairs().await?, both);
        let moved = sheet.act(async |page| page.survey::<usize>(MOVE).await);
        assert_eq!(moved.await?[0].1, 4);
        assert_eq!(pairs().await?, both);
        sheet.ctx.browser.close().await;
        Ok(())
    }

    #[test]
    fn boxes_that_say_yes_and_no_take_1_answer() {
        let several = |labels: &[&str]| {
            let boxes: Vec<(&str, &str)> = labels.iter().map(|&label| ("", label)).collect();
            asked(&boxes).iter().any(|(_, multiple, _)| *multiple)
        };
        for labels in [
            &["Yes", "No"][..],
            &["Yes, I can", "No, I cannot"],
            &[
                "Yes, I have a disability (India)",
                "No, I don't have a disability (India)",
            ],
            &[
                "Yes",
                "No",
                "Not Applicable to the Position I am Applying For",
            ],
        ] {
            assert!(!several(labels), "{labels:?}");
        }
        for labels in [
            &["PT", "FT"][..],
            &["Evenings", "Nights", "Days"],
            &[
                "No previous work experience",
                "Internship(s)",
                "Campus job(s)",
            ],
        ] {
            assert!(several(labels), "{labels:?}");
        }
    }

    #[test]
    fn the_button_that_declines_ends_teamtailors_cookie_banner() {
        let ends = |text: &&str| {
            let button = Button {
                text: (*text).to_owned(),
                submits: false,
                link: false,
                outside: false,
                off: false,
                section: String::new(),
                over: "This website uses cookies to ensure you get the best experience.".to_owned(),
            };
            button.ends_banner().is_some()
        };
        let buttons = [
            "Cookie Policy",
            "Accept all cookies",
            "Decline all non-necessary cookies",
            "Cookie preferences",
        ];
        let ended: Vec<&str> = buttons.into_iter().filter(ends).collect();
        assert_eq!(ended, ["Decline all non-necessary cookies"]);
    }
}

#[cfg(test)]
#[cfg(unix)]
mod enter_test;

#[cfg(test)]
mod casey_tests {
    use super::Button;

    fn button(text: &str, submits: bool) -> Button {
        Button {
            text: text.to_owned(),
            submits,
            link: false,
            outside: false,
            off: false,
            section: String::new(),
            over: String::new(),
        }
    }

    #[test]
    fn casey_leaves_every_button_that_may_send() {
        for (text, submits, alone, in_a_form) in [
            ("Submit application", false, true, true),
            ("Send", false, true, true),
            ("Connect", false, true, true),
            ("Send without a note", false, true, true),
            ("Apply now", false, false, true),
            ("Done", true, false, true),
            ("Next", true, false, false),
            ("Search", false, false, false),
        ] {
            let button = button(text, submits);
            assert_eq!(button.may_send(false), alone, "{text} on its own");
            assert_eq!(button.may_send(true), in_a_form, "{text} in a form");
        }
    }
}
