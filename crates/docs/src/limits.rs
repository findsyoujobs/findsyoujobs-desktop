use std::time::{Duration, Instant};

use crate::ImportError;

pub(crate) const MAX_FILE_BYTES: usize = 20 << 20;
pub(crate) const MAX_PART_BYTES: usize = 40 << 20;
pub(crate) const MAX_ZIP_BYTES: usize = 64 << 20;
/// How much text 1 file may hold. A resume of 200 full pages has about 700,000 characters.
pub(crate) const MAX_TEXT_BYTES: usize = 1_000_000;
pub(crate) const MAX_TIME: Duration = Duration::from_secs(10);

pub(crate) fn at_most(limit: usize, size: usize, refusal: ImportError) -> Result<(), ImportError> {
    if size > limit { Err(refusal) } else { Ok(()) }
}

/// The moment a parse has to stop. A parser's loops check it, because a blocked thread can't be
/// stopped from outside.
pub(crate) struct Deadline(Instant);

impl Deadline {
    pub fn after(time: Duration) -> Self {
        Self(Instant::now() + time)
    }

    pub fn check(&self) -> Result<(), ImportError> {
        match self.0.checked_duration_since(Instant::now()) {
            Some(_) => Ok(()),
            None => Err(ImportError::DocTimedOut),
        }
    }
}
