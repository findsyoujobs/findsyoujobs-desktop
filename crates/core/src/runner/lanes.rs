/// Runs that share 1 limit. `kind_lanes` in the database holds each kind's lane for each requester.
pub struct Lane {
    pub name: &'static str,
    /// How many of its operations run at once.
    pub cap: usize,
}

/// Every lane, in the order the dispatch loop fills them.
pub static LANES: &[Lane] = &[
    Lane {
        name: "ai_requests",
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
        name: "scoring",
        cap: 4,
    },
    Lane {
        name: "ai_writing",
        cap: 4,
    },
];
