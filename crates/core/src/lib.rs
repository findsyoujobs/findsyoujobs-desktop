pub mod agent;
pub mod app;
pub mod applicant;
pub mod applications;
pub mod apply;
mod boards;
pub mod browser;
pub mod clock;
pub mod countries;
pub mod dispatch;
pub mod documents;
pub mod error;
pub mod event;
pub mod jobs;
pub mod link;
pub mod llm;
pub mod mail;
pub mod onboarding;
pub mod people;
pub mod places;
pub mod postings;
pub mod prefs;
pub mod resume;
pub mod runner;
pub mod scan;
pub mod schedule;
pub mod scoring;
pub mod search;
pub mod secrets;
pub mod settings;
pub mod sources;
pub mod titles;
pub mod usage;

pub struct Identity {
    pub name: &'static str,
    pub identifier: &'static str,
    pub data_folder: &'static str,
    pub version: &'static str,
}

pub fn identity() -> Identity {
    Identity {
        name: "Finds you jobs",
        identifier: "com.findsyoujobs.app",
        data_folder: "findsyoujobs",
        version: env!("CARGO_PKG_VERSION"),
    }
}

/// The names of the environment variables behind the test seams of `coding-agent/docs/test.md`
/// section 6.1. The app reads them only in a build with the `test-seams` feature.
pub mod seams {
    pub const CHROME: &str = "FINDSYOUJOBS_CHROME";
    pub const CLOCK: &str = "FINDSYOUJOBS_CLOCK";
    pub const GOOGLE: &str = "FINDSYOUJOBS_GOOGLE";
    pub const LINKS: &str = "FINDSYOUJOBS_LINKS";
    pub const MAIL_AUTHORITY: &str = "FINDSYOUJOBS_MAIL_AUTHORITY";
    pub const MICROSOFT: &str = "FINDSYOUJOBS_MICROSOFT";
}
