//! The answers that may go in a form. Each one carries a proof of where it comes from, and only this
//! module makes one, so nothing else can put a word in the candidate's mouth. A yes, a no and all that
//! the app itself knows take the reader's proof that it read the whole question.

use std::collections::HashMap;
use std::path::PathBuf;

use findsyoujobs_store::applicant::Question;
use findsyoujobs_store::apply::Source;

use super::Fill;
use super::reader::{Permit, Read};
use super::resume::Passage;
use crate::apply::ask::Checked;
use crate::apply::words::Want;

/// 1 option of a list, in the form's own words. Only a look in what the list offers makes one, so an
/// answer never names an option that the app did not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::apply) struct Offered(String);

impl Offered {
    pub fn by(want: &Want, options: &[String]) -> Option<Self> {
        want.among(options).map(|at| Self(options[at].clone()))
    }

    pub fn label(&self) -> &str {
        &self.0
    }
}

/// The candidate's replies, each under the key of its question.
#[derive(Clone, Debug, Default)]
pub(in crate::apply) struct Replies(HashMap<String, String>);

/// What the candidate replied to 1 question. Only a look under the key of that question gives one.
pub(super) struct Reply<'a>(&'a str);

impl Replies {
    pub fn new(replies: impl IntoIterator<Item = (String, String)>) -> Self {
        Self(replies.into_iter().collect())
    }

    pub(super) fn to(&self, question: &Question) -> Option<Reply<'_>> {
        self.0.get(&question.key).map(|reply| Reply(reply))
    }
}

impl Reply<'_> {
    pub fn text(&self) -> &str {
        self.0
    }
}

/// Why an answer may leave the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Proof {
    /// A value that says only itself, such as a name, a phone number or the stored pay.
    Own(Source),
    /// The right to work that the candidate stored for the country of the question.
    Right,
    /// The candidate's own reply to the same question.
    Reply,
    /// What the candidate wants or agrees to, in a question that the app read whole.
    Will,
    /// What the app itself knows, in a question that it read whole.
    App(Source),
    /// A line of the resume, for a question that the app read whole.
    Resume,
    /// What a model said, with the line of the resume that says it too.
    Passage,
    /// The text of a model, after the app checked its names and its numbers.
    Model,
}

/// An answer with its proof.
#[derive(Clone, Debug)]
pub(in crate::apply) struct Gated {
    fill: Fill,
    pub(super) proof: Proof,
}

impl Gated {
    pub(super) fn own(fill: Fill, source: Source) -> Self {
        let proof = Proof::Own(source);
        Self { fill, proof }
    }

    pub(super) fn right(_: Permit, fill: Fill) -> Self {
        let proof = Proof::Right;
        Self { fill, proof }
    }

    pub(super) fn reply(_: &Reply, fill: Fill) -> Self {
        let proof = Proof::Reply;
        Self { fill, proof }
    }

    pub(super) fn will(_: Read, fill: Fill) -> Self {
        let proof = Proof::Will;
        Self { fill, proof }
    }

    pub(super) fn app(_: Read, fill: Fill, source: Source) -> Self {
        let proof = Proof::App(source);
        Self { fill, proof }
    }

    pub(super) fn resume(_: Read, fill: Fill) -> Self {
        let proof = Proof::Resume;
        Self { fill, proof }
    }

    pub(super) fn worked(read: Read, _: Passage, fill: Fill) -> Self {
        Self::resume(read, fill)
    }

    /// Takes out a text that the form wrote on its own.
    pub fn nothing() -> Self {
        Self::own(Fill::Text(String::new()), Source::LeftEmpty)
    }

    pub fn model(answer: Checked) -> Self {
        let proof = match answer.is_proven() {
            true => Proof::Passage,
            false => Proof::Model,
        };
        let fill = answer.fill();
        Self { fill, proof }
    }

    /// The file that the app printed of a model's text.
    pub fn letter(_: &Checked, file: PathBuf) -> Self {
        Self {
            fill: Fill::File(file),
            proof: Proof::Model,
        }
    }

    pub fn fill(&self) -> &Fill {
        &self.fill
    }

    /// What the store keeps of the proof.
    pub fn source(&self) -> Source {
        match self.proof {
            Proof::Own(source) | Proof::App(source) => source,
            Proof::Right => Source::Applicant,
            Proof::Reply => Source::Candidate,
            Proof::Will => Source::Rule,
            Proof::Resume => Source::Resume,
            Proof::Passage | Proof::Model => Source::Model,
        }
    }
}
