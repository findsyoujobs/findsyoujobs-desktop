//! Checks a candidate's resume in markdown for what a recruiter would miss.

mod check;
mod markdown;

pub use check::{Warning, WarningCode, check};
