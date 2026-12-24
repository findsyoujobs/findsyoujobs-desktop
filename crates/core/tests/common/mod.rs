use std::error::Error;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

use findsyoujobs_core::clock::Clock;
use findsyoujobs_core::dispatch::{ActionSpec, Ctx, Dispatcher};
use findsyoujobs_store::Store;
use tempfile::TempDir;

/// A dispatcher whose store closes before its temporary folder goes.
pub struct Started {
    dispatcher: Dispatcher,
    _folder: TempDir,
}

impl Deref for Started {
    type Target = Dispatcher;

    fn deref(&self) -> &Dispatcher {
        &self.dispatcher
    }
}

pub fn context() -> Result<(Ctx, TempDir), Box<dyn Error>> {
    let folder = TempDir::new()?;
    let store = Arc::new(Store::open(folder.path())?);
    Ok((
        Ctx::new(
            PathBuf::from("data-dir-under-test"),
            store,
            Arc::new(Clock::start(0)),
        )?,
        folder,
    ))
}

pub fn start(actions: &'static [ActionSpec]) -> Result<Started, Box<dyn Error>> {
    let (ctx, folder) = context()?;
    Ok(Started {
        dispatcher: Dispatcher::start(actions, || ctx)?,
        _folder: folder,
    })
}
