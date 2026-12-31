use serde::{Deserialize, Serialize};

const HOUR_MS: i64 = 60 * 60 * 1_000;

/// What the account spends on the site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meter {
    Invites,
    /// Invites that carry a note.
    Notes,
    Messages,
    Profiles,
    Searches,
    JobPages,
}

/// How far back a budget looks. Every window rolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Window {
    Hour,
    Day,
    Week,
    /// 31 days.
    Month,
}

impl Window {
    pub fn ms(self) -> i64 {
        match self {
            Self::Hour => HOUR_MS,
            Self::Day => 24 * HOUR_MS,
            Self::Week => 7 * 24 * HOUR_MS,
            Self::Month => 31 * 24 * HOUR_MS,
        }
    }
}

/// What the candidate pays the site for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Membership {
    #[default]
    Free,
    Premium,
    SalesNavigator,
    RecruiterLite,
}

/// The most of 1 meter in 1 window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    pub meter: Meter,
    pub window: Window,
    pub most: u32,
}

/// What the candidate chose. The budgets follow from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choices {
    pub membership: Membership,
    /// How much of the site's estimated limit the app may use, from 10 to 100.
    pub risk_pct: u8,
    /// Each one takes the place of the budget with the same meter and window.
    pub overrides: Vec<Budget>,
}
