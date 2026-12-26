//! A spike for SRI-83, in tests only. An answer that says something of the candidate leaves the app
//! only with a proof of where it comes from: a stored fact, their own reply, a passage of the resume,
//! or a rule that has read every word of the question. A word that the app does not know gives no
//! proof, so a wording that nobody thought of asks the candidate.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test stops at a bad corpus row"
)]

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::*;
use crate::applicant::WorkRight;
use crate::countries::COUNTRIES;

mod corpora;

type Class = HashSet<&'static str>;

static CLASSES: LazyLock<HashMap<&str, Class>> = LazyLock::new(|| {
    let mut classes: HashMap<&str, Class> = HashMap::new();
    for line in include_str!("gate-words.txt")
        .lines()
        .chain(include_str!("gate-essay.txt").lines())
    {
        let (class, words) = line.split_once('|').expect(line);
        if class != "same" && class != "say" {
            classes.entry(class).or_default().extend(words.split(' '));
        }
    }
    classes
});

static SAME: LazyLock<Vec<(Said, &str)>> = LazyLock::new(|| {
    let lines = include_str!("gate-words.txt").lines();
    let pairs = lines.filter_map(|line| line.strip_prefix("same|")?.split_once('='));
    pairs
        .map(|(long, short)| (Said::new(long), short))
        .collect()
});

/// Stock phrases of real forms about the right to work, each with the plain words that say the same.
static SAY: LazyLock<Vec<(Said, &str)>> = LazyLock::new(|| {
    let lines = include_str!("gate-words.txt").lines();
    let mut pairs: Vec<_> = lines
        .filter_map(|line| line.strip_prefix("say|")?.split_once('='))
        .map(|(long, short)| (Said::new(long), short))
        .collect();
    pairs.sort_by_key(|(long, _)| std::cmp::Reverse(long.count()));
    pairs
});

/// What stands for the name of a country in a text that the gate reads.
const LAND: &str = "atcountry";
const TOWN: &str = "atcity";

static LANDS: LazyLock<Vec<(Said, &'static Country)>> = LazyLock::new(|| {
    let more = "united states of america=US|usa=US|u s a=US|u s=US|the us=US|uk=GB|u k=GB|uae=AE";
    let more = more.split('|').filter_map(|pair| pair.split_once('='));
    let more = more.filter_map(|(name, code)| Some((Said::new(name), countries::find(code).ok()?)));
    let mut lands: Vec<_> = COUNTRIES
        .iter()
        .map(|land| (Said::new(land.name), land))
        .chain(more)
        .collect();
    lands.sort_by_key(|(name, _)| std::cmp::Reverse(name.key().len()));
    lands
});

fn is_word(class: &str, word: &str) -> bool {
    CLASSES.get(class).is_some_and(|words| words.contains(word))
}

/// Whether a word says who a person is or what they may do in 1 of its senses.
fn is_loaded(word: &str) -> bool {
    ["legal", "two", "people"]
        .iter()
        .any(|class| is_word(class, word))
}

fn is_number(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_digit())
}

/// A text as words, where "US" is the country.
fn plainly(text: &str) -> Said {
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.map(|word| if word == "US" { "United States" } else { word });
    Said::new(&words.collect::<Vec<_>>().join(" "))
}

/// Why an answer may leave the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Proof {
    /// A value that says nothing but itself, such as a name, a phone number or the stored pay.
    Own,
    /// The stored right to work in this country.
    Right(&'static str),
    /// The candidate's own reply to the same question in the same country.
    Reply,
    /// What the candidate wants or agrees to, by a question that the app read whole.
    Will,
    /// What the app itself knows, by a question that it read whole.
    App,
    /// A passage of the resume holds the question and the answer.
    Resume,
}

#[derive(Clone, Debug)]
pub(super) enum Verdict {
    Send(Fill, Proof),
    /// A model may answer, and the resume has to prove what it says.
    Closed,
    /// A model may write, and each word has to come from the resume or be a plain one.
    Essay,
    Ask(Key),
    Leave,
}

/// What a reply is kept under. A reply counts in 1 country, or for 1 application when the country is
/// in doubt. No question can leave the country out.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Key {
    Right(&'static str),
    Words { question: String, scope: String },
}

pub(super) struct Gate {
    pub me: Me,
    pub title: String,
    /// Where the posting says the job is.
    pub posted: String,
    pub resume: String,
    pub replies: HashMap<Key, String>,
}

/// A question with everything around it, in the words that the gate reads.
struct Question<'a> {
    field: &'a Field,
    options: &'a [String],
    label: Said,
    around: Said,
    lands: Vec<&'static Country>,
}

impl Gate {
    fn read(&self, text: &str) -> (Said, Vec<&'static Country>) {
        let mut said = plainly(text).saying(&plainly(&self.me.company), "this company");
        if !self.title.is_empty() {
            said = said.saying(&Said::new(&self.title), "this role");
        }
        for (long, short) in SAME.iter() {
            said = said.saying(long, short);
        }
        let mut lands = Vec::new();
        for (name, land) in LANDS.iter() {
            if said.has(name.key()) {
                lands.push(*land);
                said = said.saying(name, LAND);
            }
        }
        let place = self.me.place.as_ref();
        let towns = place
            .into_iter()
            .flat_map(|place| place.city.iter().chain(&place.region));
        for town in towns {
            said = said.saying(&Said::new(town), TOWN);
        }
        (said, lands)
    }

    fn question<'a>(&self, field: &'a Field, options: &'a [String]) -> Question<'a> {
        let (label, mut lands) = self.read(asked(field));
        let (around, more) = self.read(&format!("{} {}", heading(field), help(field, options)));
        lands.extend(more);
        Question {
            field,
            options,
            label,
            around,
            lands,
        }
    }

    /// The answer to a field and its proof, or who has to answer it.
    pub fn decide(&self, key: &FieldKey, field: &Field, options: &[String]) -> Verdict {
        if field.trap {
            return Verdict::Leave;
        }
        let question = self.question(field, options);
        if let Some(found) = self.by_right(&question) {
            return found;
        }
        let own = Key::Words {
            question: self.whole(&question),
            scope: self.scope(),
        };
        let reply = self.replies.get(&own);
        if let Some(fill) = reply.and_then(|reply| self.me.said_again(field, options, reply)) {
            return Verdict::Send(fill, Proof::Reply);
        }
        if let (Some(head), false) = (self.me.head(key), field.control == Control::Checkbox) {
            let found = self
                .me
                .entry(head, field, &Said::new(&field.label), options);
            if let Some(Decision::Fill(fill, _)) = found {
                return Verdict::Send(fill, Proof::Resume);
            }
        }
        if let Some((fill, proof)) = self.by_rule(key, &question) {
            return Verdict::Send(fill, proof);
        }
        if let Some(Decision::AskCandidate) = self.known(&question) {
            return Verdict::Ask(own);
        }
        if let Some(country) = self.needs_right(&question) {
            return match self.me.facts.right_in(country) {
                Some(RightToWork::Unrestricted) => match self.yes(&question, true) {
                    Some(fill) => Verdict::Send(fill, Proof::Right(country)),
                    None => Verdict::Ask(own),
                },
                Some(_) => Verdict::Ask(own),
                None => Verdict::Ask(Key::Right(country)),
            };
        }
        let is_of_right = |said: &Said| {
            said.each()
                .any(|word| is_word("legal", word) || is_word("people", word))
                || !question.lands.is_empty()
        };
        if self.is_essay(&question)
            && !is_of_right(&question.label)
            && !is_of_right(&question.around)
        {
            return Verdict::Essay;
        }
        if self.is_provable(&question) {
            return Verdict::Closed;
        }
        match field.required {
            true => Verdict::Ask(own),
            false => Verdict::Leave,
        }
    }

    fn scope(&self) -> String {
        let country = self.me.job_country.map(|land| land.code.to_owned());
        country.unwrap_or_else(|| self.me.application.clone())
    }

    /// Every word that a form puts around a question, so a reply counts for that question alone.
    fn whole(&self, question: &Question) -> String {
        let field = question.field;
        let options = question.options.join(" ");
        let text = [
            &*heading(field),
            asked(field),
            &*help(field, question.options),
            &*options,
        ];
        Said::new(&text.join(" ")).key().to_owned()
    }

    /// Whether every word of a text belongs to 1 of these classes.
    fn holds_only(said: &Said, classes: &[&str]) -> bool {
        let is_known = |word: &str| classes.iter().any(|class| is_word(class, word));
        said.each().all(|word| {
            is_known(word)
                || is_number(word) && classes.contains(&"numbers")
                || word == LAND && classes.contains(&LAND)
                || word == TOWN && classes.contains(&TOWN)
        })
    }

    /// The country of a question, unless its name is also a part of where the job is or of who the
    /// employer is.
    fn is_sure(&self, country: &Country) -> bool {
        let is_job = self
            .me
            .job_country
            .is_some_and(|job| job.code == country.code);
        let name = Said::new(country.name);
        let stands_in = |text: &str| Said::new(text).has(name.key());
        is_job || !stands_in(&self.posted) && !stands_in(&self.me.company)
    }

    /// What the stored right says to a question that the app reads whole. The candidate's current
    /// location is the place that the form gets, which is the job's.
    fn by_right(&self, question: &Question) -> Option<Verdict> {
        let (field, options, me) = (question.field, question.options, &self.me);
        if field.control == Control::Checkbox || field.label.trim().is_empty() {
            return None;
        }
        let own = plainly(&me.company);
        let is_shouted = !field.label.contains(char::is_lowercase);
        let mut label = if is_shouted {
            Said::new(&field.label)
        } else {
            plainly(&field.label).saying(&own, "")
        };
        for (long, short) in SAY.iter() {
            label = label.saying(long, short);
        }
        let read = |text: &str| Permit::read(text, &me.company, me.job_country, me.job_country);
        let permit = read(&field.label).or_else(|| read(label.key()))?;
        let around = ["glue", "right", "heading"];
        if !self.is_sure(permit.country) || !Self::holds_only(&question.around, &around) {
            return None;
        }
        let code = permit.country.code;
        let say = |right| match options.is_empty() {
            true => me.said_again(
                field,
                options,
                if permit.answer(right)? { "Yes" } else { "No" },
            ),
            false => plain(&Said::new(&field.label), options, permit.answer(right)?),
        };
        say(RightToWork::Unrestricted)?;
        Some(match me.facts.right_in(code) {
            None => Verdict::Ask(Key::Right(code)),
            Some(right) => Verdict::Send(say(right)?, Proof::Right(code)),
        })
    }

    /// A yes or a no, when the option that says it says nothing more than plain words do.
    fn yes(&self, question: &Question, yes: bool) -> Option<Fill> {
        let say = match yes {
            true => Answer::Say("Yes".to_owned(), Want::Yes),
            false => Answer::Say("No".to_owned(), Want::No),
        };
        let fill = fitted(question.field, question.options, say)?;
        let is_plain = match &fill {
            Fill::Pick(picked) => picked.iter().all(|option| {
                let said = self.read(option).0;
                said.each().all(|word| {
                    ["yes", "no", "true", "false"].contains(&word) || is_word("glue", word)
                })
            }),
            _ => true,
        };
        is_plain.then_some(fill)
    }

    fn by_rule(&self, key: &FieldKey, question: &Question) -> Option<(Fill, Proof)> {
        let (field, options, me) = (question.field, question.options, &self.me);
        let (label, around) = (&question.label, &question.around);
        let fits = |class: &str, more: &[&str]| {
            let classes: Vec<&str> = ["glue", class]
                .into_iter()
                .chain(more.iter().copied())
                .collect();
            Self::holds_only(label, &classes)
                && Self::holds_only(around, &[&classes[..], &["heading"]].concat())
        };
        let has = |frames: &str| label.has_one(frames);
        let is_box = field.control == Control::Checkbox;
        if is_box && Said::new(asked(field)).holds_only(GOES_ON) {
            let head = me.head(key)?;
            return Some((Fill::Tick(Span::of(head).is_open), Proof::Resume));
        }
        if has("18") && fits("adult", &["numbers"]) && has("years|age|older|over 18") {
            return Some((self.yes(question, true)?, Proof::App));
        }
        let is_placed = label.has(LAND) || label.has(TOWN);
        let is_consent = has(
            "agree|consent|accept|acknowledge|acknowledged|understand|confirm|certify|declare|attest|authorize|authorise|read",
        ) && fits("consent", &[LAND, TOWN])
            && (!is_placed
                || !has("confirm|certify|declare|attest")
                    && !label.each().any(|word| is_word("self", word)));
        let is_willing = has("willing") && fits("will", &["numbers", TOWN])
            || has("willing") && has("confirm|acknowledge|understand") && self.is_both(question);
        if (is_consent || is_willing) && is_box {
            return field.required.then_some((Fill::Tick(true), Proof::Will));
        }
        if is_box {
            return None;
        }
        if is_consent && (1..=2).contains(&options.len()) {
            let say = Answer::Say(String::new(), Want::FirstOf(AGREE));
            let fill = fitted(field, options, say)?;
            let Fill::Pick(picked) = &fill else {
                return None;
            };
            let is_plain = picked.iter().all(|option| {
                let said = self.read(option).0;
                said.each()
                    .all(|word| word == "yes" || is_word("glue", word) || is_word("consent", word))
            });
            return is_plain.then_some((fill, Proof::Will));
        }
        if has("applied|application")
            && has("before|previously|ever|past")
            && fits("applied", &["numbers"])
        {
            let name = Said::new(&me.company);
            let before = me.applied_to.iter().any(|one| Said::new(one) == name);
            return Some((self.yes(question, before)?, Proof::App));
        }
        if has("worked|employed|employee|employment|work for")
            && has("previously|ever|currently|former|formerly|past|before|history")
            && has("us|this company|here|subsidiary|affiliate")
            && fits("worked", &[])
        {
            let name = Said::new(&me.company);
            let was = me
                .about
                .jobs
                .iter()
                .any(|job| Said::new(job).has(name.key()));
            return Some((self.yes(question, was)?, Proof::App));
        }
        if has("referred|referral|referrer") && fits("referred", &[]) {
            return Some((self.yes(question, false)?, Proof::App));
        }
        let is_choice = !options.is_empty() || field.control == Control::Buttons;
        if is_choice && has("told|informed|receive|like to hear|notified") && fits("news", &[]) {
            return Some((self.yes(question, false)?, Proof::Will));
        }
        if is_choice
            && has("contact|reach|message|call|text")
            && has("may we|can we")
            && fits("contact", &[])
        {
            return Some((self.yes(question, true)?, Proof::Will));
        }
        if !options.is_empty() && has("preferred|prefer|best") && fits("contact", &[]) {
            let email = options
                .iter()
                .find(|option| Said::new(option).is_any(&["email", "e mail"]))?;
            return Some((Fill::Pick(vec![email.clone()]), Proof::Will));
        }
        if field.control == Control::Text
            && label.is_any(&["links", "link"])
            && !me.facts.linkedin.is_empty()
        {
            return Some((Fill::Text(me.facts.linkedin.clone()), Proof::Own));
        }
        if is_choice
            && (has(
                "willing|open|comfortable|happy|prepared|okay|flexible|would you consider|would you take|would you work|would you travel|commutable",
            ) || has("available") && !is_placed)
            && fits("will", &["numbers", LAND, TOWN])
        {
            return Some((self.yes(question, true)?, Proof::Will));
        }
        let says_when = label.each().any(|word| is_word("when", word));
        if is_choice && has("able") && says_when && fits("able", &["when"]) {
            return Some((self.yes(question, true)?, Proof::Will));
        }
        self.by_known(question)
    }

    /// "I confirm I can commute to Pune" is a consent and a will.
    fn is_both(&self, question: &Question) -> bool {
        let classes = ["glue", "consent", "will", "numbers", TOWN];
        Self::holds_only(&question.label, &classes) && Self::holds_only(&question.around, &classes)
    }

    /// "Can you work from our Pune office?" says that the candidate may work there too.
    fn needs_right(&self, question: &Question) -> Option<&'static str> {
        let is_choice = !question.options.is_empty() || question.field.control == Control::Buttons;
        let classes = ["glue", "able", "when", "will", "numbers", TOWN, LAND];
        let job = self.me.job_country?;
        let is_there = question.lands.iter().all(|land| land.code == job.code);
        (is_choice
            && is_there
            && question.label.has_one("able|available")
            && Self::holds_only(&question.label, &classes)
            && Self::holds_only(&question.around, &classes))
        .then_some(job.code)
    }

    /// The words that the rules of a value read: the question's, or its group's for a part of a date.
    fn named(&self, question: &Question) -> Said {
        let field = question.field;
        match question.label.is_any(&["month", "day", "year"]) && !field.within.is_empty() {
            true => Said::new(&field.within),
            false => Said::new(asked(field)).saying(&Said::new(&self.me.company), "this company"),
        }
    }

    fn known(&self, question: &Question) -> Option<Decision> {
        let is_named =
            !question.field.label.trim().is_empty() && question.field.control != Control::Checkbox;
        is_named.then(|| {
            self.me.known(
                question.field,
                &self.named(question),
                question.options,
                false,
            )
        })?
    }

    /// The rules that give a value of the candidate, and not a yes or a no.
    fn by_known(&self, question: &Question) -> Option<(Fill, Proof)> {
        let (field, me) = (question.field, &self.me);
        let label = self.named(question);
        let Decision::Fill(fill, source) = self.known(question)? else {
            return None;
        };
        let texts = match &fill {
            Fill::Text(text) | Fill::Search(text, _) => vec![text.clone()],
            Fill::Pick(picked) => picked.clone(),
            Fill::Tick(_) => return None,
            Fill::File(_) => vec![],
        };
        let facts = &me.facts;
        let name = format!("{} {}", facts.first_name, facts.last_name);
        let national = me.national_phone().unwrap_or_default();
        let own = [
            &name,
            &facts.first_name,
            &facts.last_name,
            &facts.preferred_name,
            &facts.email,
            &facts.phone,
            &national,
            &facts.linkedin,
            &facts.github,
            &facts.website,
            &facts.street,
            &facts.postal_code,
        ];
        let is_own = texts.iter().all(|text| own.contains(&text));
        let says_nothing = Want::Decline.among(&texts).is_some()
            || label.has_any(&[
                "hear about",
                "did you hear",
                "did you find",
                "did you learn",
                "you heard",
                "source",
            ])
            || is_phone_code(field)
            || label.has_any(&["phone", "mobile", "telephone"])
            || label.has_any(&PAY)
                && texts
                    .iter()
                    .all(|text| text.contains(|c: char| c.is_ascii_digit()));
        if is_own || says_nothing {
            return Some((fill, Proof::Own));
        }
        let reads = |class: &str| {
            Self::holds_only(
                &Said::new(asked(field)).saying(&Said::new(&me.company), "this company"),
                &["glue", class, "numbers"],
            ) && Self::holds_only(&question.around, &["glue", class, "heading"])
        };
        let class = match source {
            Source::Posting => "place",
            Source::Applicant => "start",
            _ => "today",
        };
        reads(class).then_some((fill, Proof::App))
    }

    /// Whether a word of a question or of an answer stands in a passage in the same sense.
    fn stands(said: &Said, at: usize, passage: &Said, two: impl Fn(&str) -> bool) -> bool {
        let words: Vec<&str> = said.each().collect();
        let word = words[at];
        let one = word.strip_suffix('s').unwrap_or(word);
        if ![word, one, &format!("{word}s")]
            .into_iter()
            .any(|word| passage.has(word))
        {
            return false;
        }
        let is_name = |word: &str| {
            !["glue", "work", "essay"]
                .iter()
                .any(|class| is_word(class, word))
        };
        let beside = |first: Option<usize>, second: usize| {
            let (Some(first), Some(last)) = (first.and_then(|at| words.get(at)), words.get(second))
            else {
                return false;
            };
            let other = if *last == word { first } else { last };
            is_name(other) && passage.has(&format!("{first} {last}"))
        };
        !two(word) || beside(at.checked_sub(1), at) || beside(Some(at), at + 1)
    }

    /// Whether a passage of the resume holds every word of a question that is not plain.
    fn proves(passage: &Said, question: &Said) -> bool {
        let count = question.count();
        (0..count).all(|at| {
            let word = question.each().nth(at).unwrap_or_default();
            let level = Level::of(word);
            is_word("glue", word)
                || is_word("work", word)
                || is_number(word)
                || Self::stands(question, at, passage, is_loaded)
                || level.is_some() && Level::of(passage.key()) >= level
        })
    }

    /// Whether a model could prove an answer at all, so no call goes out for a question that asks.
    fn is_provable(&self, question: &Question) -> bool {
        if !question.lands.is_empty() || question.field.control == Control::Checkbox {
            return false;
        }
        let resume = Said::new(&self.resume);
        let company = Said::new(&self.me.company);
        let own = plainly(asked(question.field)).saying(&company, "this company");
        let around = plainly(&format!(
            "{} {}",
            heading(question.field),
            help(question.field, question.options)
        ));
        let around: Vec<&str> = around
            .each()
            .filter(|word| !is_word("heading", word))
            .collect();
        let is_asked = own
            .each()
            .any(|word| is_word("trigger", word) || Level::of(word).is_some());
        is_asked
            && Self::proves(&resume, &own)
            && Self::proves(&resume, &Said::new(&around.join(" ")))
    }

    fn is_essay(&self, question: &Question) -> bool {
        let is_text = question.field.control == Control::Text && question.options.is_empty();
        let counts = question.label.has_one("how many|how long|number|years|id");
        question.field.control == Control::LongText
            || is_text && question.label.count() > 4 && !counts
    }

    /// What the gate makes of a model's answer to a question that 1 passage has to prove.
    pub fn closed(
        &self,
        field: &Field,
        options: &[String],
        answer: &str,
        evidence: &str,
    ) -> Result<Fill, String> {
        let question = self.question(field, options);
        if !self.is_provable(&question) {
            return Err("the resume cannot prove an answer to it".to_owned());
        }
        let (resume, passage, said) = (
            Said::new(&self.resume),
            Said::new(evidence),
            Said::new(answer),
        );
        if passage.key().is_empty() || !resume.has(passage.key()) {
            return Err("the evidence is no passage of the resume".to_owned());
        }
        let label = plainly(asked(field)).saying(&Said::new(&self.me.company), "this company");
        if !Self::proves(&passage, &label) {
            return Err("the evidence does not hold the question".to_owned());
        }
        let numbers = |text: &Said| -> Vec<u32> {
            text.each()
                .filter_map(|word| word.parse().ok())
                .filter(|n| *n < 1950)
                .collect()
        };
        let most = numbers(&passage).into_iter().max().unwrap_or(0);
        if numbers(&label).into_iter().any(|wanted| wanted > most) {
            return Err("the evidence states no number as high".to_owned());
        }
        if !options.is_empty() {
            let Some(picked) = options.iter().find(|option| *option == answer) else {
                return Err("it is not among the options".to_owned());
            };
            let is_range = numbers(&passage).iter().any(|n| {
                Want::Number(f64::from(*n))
                    .among(options)
                    .is_some_and(|at| options[at] == *picked)
            });
            let is_level = Level::of(picked).is_some() && Level::of(picked) == Level::of(evidence);
            let is_yes = said.is("yes");
            let is_held = said.count() > 0
                && (0..said.count()).all(|at| Self::stands(&said, at, &passage, is_loaded));
            let is_right = is_yes || is_level || is_held || is_range && label.has("years");
            return match is_right {
                true => Ok(Fill::Pick(vec![picked.clone()])),
                false => Err("the evidence does not hold the option".to_owned()),
            };
        }
        let holds = said.count() > 0
            && (0..said.count()).all(|at| Self::stands(&said, at, &passage, is_loaded));
        match holds && passage.has(said.key()) {
            true => Ok(Fill::Text(answer.to_owned())),
            false => Err("the evidence does not hold the answer".to_owned()),
        }
    }

    /// The sentences of a model's text that the candidate's own data holds, and the word that stopped
    /// each of the others. A text is judged as it reads alone, whatever the question was.
    pub fn essay(&self, text: &str) -> (Vec<String>, Vec<String>) {
        let own = Passage::new(&[&self.resume, &self.me.company, &self.title]);
        let (mut kept, mut cut) = (Vec::new(), Vec::new());
        for sentence in sentences(text) {
            let sentence = without_yes(&sentence);
            let words = tokens(&sentence);
            let stray = (0..words.len()).find(|at| !own.holds(&words, *at) || leans(&words, *at));
            match stray {
                _ if words.is_empty() => {}
                Some(at) => cut.push(words[at].0.clone()),
                None if !own.says_something(&words) => {
                    cut.push("nothing of the candidate's own".to_owned())
                }
                None => kept.push(sentence),
            }
        }
        (kept, cut)
    }
}

/// A word in lowercase, and whether it starts with a capital letter or holds one or a digit.
type Token = (String, bool);

fn tokens(text: &str) -> Vec<Token> {
    let text = [
        ("\u{2019}", "'"),
        ("I'm ", "I am "),
        ("I've ", "I have "),
        ("I'd ", "I would "),
        ("I'll ", "I will "),
    ]
    .iter()
    .fold(text.to_owned(), |text, (long, short)| {
        text.replace(long, short)
    });
    let words = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty());
    words
        .map(|word| {
            (
                Said::new(word).key().to_owned(),
                word.chars().any(|c| c.is_uppercase() || c.is_ascii_digit()),
            )
        })
        .collect()
}

fn without_yes(sentence: &str) -> String {
    let rest = sentence
        .strip_prefix("Yes")
        .filter(|rest| rest.starts_with([',', '.', ':']));
    rest.map_or(sentence, |rest| rest[1..].trim_start())
        .to_owned()
}

/// Whether a word points at something outside its own sentence, as in "I do" and "I have that".
fn leans(words: &[Token], at: usize) -> bool {
    let next = words.get(at + 1).map(|(word, _)| &**word);
    let is_open =
        |more: &str| next.is_none_or(|next| is_word("function", next) && !is_in(more, next));
    match &*words[at].0 {
        "it" | "its" | "this" | "that" | "these" | "those" | "so" | "one" | "same" | "there"
        | "here" | "such" => is_open(""),
        "am" | "is" | "are" | "was" | "were" | "have" | "has" | "had" => {
            is_open("a|an|the|my|our|been")
        }
        "do" | "does" | "did" | "will" | "would" => is_open(""),
        _ => false,
    }
}

/// Texts of the candidate's own, whose words a model may use in the sense that they have there.
struct Passage {
    all: HashSet<String>,
    names: HashSet<String>,
    pairs: HashSet<(String, String)>,
}

impl Passage {
    fn new(texts: &[&str]) -> Self {
        let (mut all, mut names, mut pairs) = (HashSet::new(), HashSet::new(), HashSet::new());
        for line in texts.iter().flat_map(|text| text.lines()) {
            let words = tokens(line);
            all.extend(words.iter().map(|(word, _)| word.clone()));
            names.extend(
                words
                    .iter()
                    .filter(|(word, is_name)| *is_name && !is_loaded(word))
                    .map(|(word, _)| word.clone()),
            );
            pairs.extend(
                words
                    .windows(2)
                    .map(|two| (two[0].0.clone(), two[1].0.clone())),
            );
        }
        Self { all, names, pairs }
    }

    /// Whether a sentence holds 2 words that the texts hold too, so it says something by itself.
    fn says_something(&self, words: &[Token]) -> bool {
        let own: HashSet<&str> = words
            .iter()
            .map(|(word, _)| &**word)
            .filter(|word| self.all.contains(*word) && !is_word("function", word))
            .collect();
        own.len() > 1
    }

    /// Whether a word is a plain one, a name that the texts hold, or beside the same word as there.
    fn holds(&self, words: &[Token], at: usize) -> bool {
        let (word, _) = &words[at];
        if is_word("essay", word) && !is_loaded(word) && !is_country(words, at) {
            return true;
        }
        if self.names.contains(word) && !is_number(word) {
            return !is_country(words, at);
        }
        let beside = |first: usize, second: usize, other: usize| {
            let (Some(first), Some(second), Some((other, _))) =
                (words.get(first), words.get(second), words.get(other))
            else {
                return false;
            };
            self.pairs.contains(&(first.0.clone(), second.0.clone()))
                && (!is_loaded(word) || !is_word("essay", other))
        };
        !is_country(words, at)
            && (at > 0 && beside(at - 1, at, at - 1) || beside(at, at + 1, at + 1))
    }
}

/// Whether a word is a part of a country's name there. The resume never proves what a country is to
/// the candidate.
fn is_country(words: &[Token], at: usize) -> bool {
    let (word, is_name) = &words[at];
    let is_short = *is_name && matches!(&**word, "us" | "usa" | "uk" | "uae" | "eu");
    is_short
        || LANDS.iter().any(|(name, _)| {
            let name: Vec<&str> = name.each().collect();
            let starts = at.saturating_sub(name.len() - 1)..=at;
            name.contains(&&**word)
                && starts.into_iter().any(|start| {
                    name.iter().enumerate().all(|(step, part)| {
                        words
                            .get(start + step)
                            .is_some_and(|(word, _)| word == part)
                    })
                })
        })
}

/// A text in sentences. A short one says too little to stand alone.
fn sentences(text: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    for word in text.split_whitespace() {
        let last = found.last_mut().expect("1 sentence");
        if !last.is_empty() {
            last.push(' ');
        }
        last.push_str(word);
        if word.ends_with(['.', '!', '?']) {
            found.push(String::new());
        }
    }
    found.retain(|sentence| !sentence.is_empty());
    found
}

#[derive(Clone, Copy)]
pub(super) struct Person {
    pub home: &'static str,
}

impl Person {
    pub fn facts(self, rights: Vec<WorkRight>) -> Facts {
        Facts {
            first_name: "Asha".into(),
            last_name: "Verma".into(),
            email: "asha@example.com".into(),
            phone: "+91 98765 43210".into(),
            city: "Pune".into(),
            country: self.home.into(),
            linkedin: "https://linkedin.com/in/asha".into(),
            notice: Some(Notice::Working { days: Some(30) }),
            work_rights: rights,
            ..Facts::default()
        }
    }
}
