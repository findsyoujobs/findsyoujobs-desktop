//! The postings of 1 job on 2 sites (`coding-agent/specs/05-discovery.md`, R5.9).

use findsyoujobs_sources::board::lists_newest;
use findsyoujobs_sources::identity::{JobKey, is_duplicate};
use findsyoujobs_sources::job_boards::{ApplyAt, JobBoard};
use findsyoujobs_store::jobs::{self, ScannedJob, Twin};
use findsyoujobs_store::{Connection, StoreError};

use crate::dispatch::Ctx;
use crate::places::Index;

/// What the app judges 2 postings by.
#[derive(Clone, Copy)]
pub(crate) struct Twins {
    index: &'static Index,
    boards: &'static [JobBoard],
}

/// Whose site a posting is on. The list shows the posting of the first of them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Site {
    Employer,
    JobBoard,
    /// Only the candidate can apply there.
    ByHand,
}

impl Twins {
    pub fn new(ctx: &Ctx, index: &'static Index) -> Self {
        let boards = ctx.job_boards;
        Self { index, boards }
    }

    /// Pairs a job with each open one that has its employer, its title and its text. If 2 sites list it for the same
    /// place, the list shows 1 row for both.
    pub fn pair(
        self,
        db: &Connection,
        id: &str,
        job: &ScannedJob,
        now: i64,
    ) -> Result<(), StoreError> {
        for twin in jobs::same_role(db, id)? {
            if is_twin(job, &twin) {
                let is_first = self.site(&job.source) < self.site(&twin.source);
                let hidden = if is_first { &twin.id } else { id };
                let hidden = self.is_same_job(job, &twin).then_some(hidden);
                jobs::pair(db, id, &twin.id, hidden, now)?;
            }
        }
        Ok(())
    }

    /// Whether 2 postings of 1 role are 1 opening. An employer can have 2 openings with 1 text, so 2 postings on 1 site
    /// never are.
    fn is_same_job(self, job: &ScannedJob, twin: &Twin) -> bool {
        job.source != twin.source
            && (self.index).is_same_place(&job.location_text, &twin.location_text)
    }

    fn site(self, source: &str) -> Site {
        let mut by_hand = (self.boards.iter()).filter(|board| board.apply == ApplyAt::ByHand);
        if !lists_newest(source) {
            Site::Employer
        } else if by_hand.any(|board| board.name == source) {
            Site::ByHand
        } else {
            Site::JobBoard
        }
    }
}

fn is_twin(job: &ScannedJob, twin: &Twin) -> bool {
    is_duplicate(
        &JobKey {
            company: &job.company,
            title: &job.title,
            fingerprint: job.fingerprint,
        },
        &JobKey {
            company: &twin.company,
            title: &twin.title,
            fingerprint: twin.fingerprint,
        },
    )
}

#[cfg(test)]
mod tests {
    use findsyoujobs_sources::job_boards;

    use super::*;
    use crate::places::loaded;

    #[test]
    fn r5_9_the_row_is_the_employers_own_then_a_job_board_then_1_with_no_apply()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut boards = job_boards::shipped()?.rows;
        let reed = boards.iter_mut().find(|board| board.name == "reed");
        reed.ok_or("no Reed")?.apply = ApplyAt::ByHand;
        let twins = Twins {
            index: loaded(),
            boards: boards.leak(),
        };
        let mut sites = ["reed", "indeed", "lever"];
        sites.sort_by_key(|source| twins.site(source));
        assert_eq!(sites, ["lever", "indeed", "reed"]);
        assert!(twins.site("remotive") == twins.site("indeed"));
        Ok(())
    }
}
