/// Runs that share 1 limit. `kind_lanes` in the database holds each kind's lane for each requester.
pub struct Lane {
    pub name: &'static str,
    /// How many of its operations run at once.
    pub cap: usize,
}

/// The lane of the app's own scoring. The user's "Calls at once" is its cap.
pub(super) const SCORING: &str = "scoring";

/// The lane of the runs that fill a form. Its cap counts the open forms, and 1 run at a time works on its own.
pub(super) const FORMS: &str = "apply";

/// Every lane, in the order the dispatch loop fills them.
pub static LANES: &[Lane] = &[
    Lane {
        name: "ai_requests",
        cap: 4,
    },
    Lane {
        name: "chat",
        cap: 4,
    },
    Lane {
        name: "maintenance",
        cap: 1,
    },
    Lane {
        name: "data",
        cap: 1,
    },
    Lane {
        name: "scan",
        cap: 1,
    },
    Lane {
        name: "mail",
        cap: 1,
    },
    Lane {
        name: SCORING,
        cap: usize::MAX,
    },
    Lane {
        name: FORMS,
        cap: 10,
    },
    Lane {
        name: "ai_writing",
        cap: 4,
    },
    Lane {
        name: "people",
        cap: 1,
    },
];
