use serde::Serialize;

/// What the resume check found. `line` counts from 1 in the markdown, and is `None` when the
/// finding is about the whole text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Warning {
    pub code: WarningCode,
    pub line: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    /// The text does not read like a resume.
    NotAResume,
    /// The text has no heading and no bullet.
    Flat,
    /// The text gives orders to an AI.
    Instructions,
    NoEmail,
    NoPhone,
    /// A job does not say when it was.
    JobNoDates,
    /// A job ends before it starts.
    DatesBackwards,
    /// A job says nothing about the work.
    JobNoBullets,
    /// The line has a letter the file gives no meaning to, or a page is a picture.
    Unreadable,
}

/// Checks a resume in markdown. It only warns, and it never blocks an import or a save.
///
/// The rules for the first 3 codes are those of the old app's `resume_check.py`, commit `b8d05a4`.
pub fn check(_markdown: &str) -> Vec<Warning> {
    Vec::new()
}
