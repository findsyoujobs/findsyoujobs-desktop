use std::path::Path;
use std::time::Duration;
use std::{fs, thread};

use findsyoujobs_cdp::commands::browser::SetDownloadBehavior;
use findsyoujobs_cdp::page::{MousePath, Page, PageError, TypingPlan};
use findsyoujobs_cdp::{Chrome, Client, launch};
use serde_json::Value;

use crate::chrome::{CHROME, Profile};
use crate::site::Site;
use crate::waits::{Failure, MINUTE, answer, within};

pub type Outcome = Result<(), Failure>;

pub struct Rig {
    chrome: Option<Chrome>,
    pub client: Client,
    pub profile: Profile,
    pub site: Site,
}

impl Rig {
    pub async fn start() -> Result<Self, Failure> {
        let (profile, stderr) = Profile::new()?;
        let chrome = within(MINUTE, launch(Path::new(CHROME), &profile.flags(), stderr)).await??;
        let client = chrome.client.clone();
        answer(client.call(None, &SetDownloadBehavior::refuse(None))).await?;
        Ok(Self {
            client,
            chrome: Some(chrome),
            profile,
            site: Site::start().await?,
        })
    }

    pub async fn blank(&self) -> Result<Page, Failure> {
        done(Page::open(&self.client, None)).await
    }

    pub async fn at(&self, path: &str) -> Result<Page, Failure> {
        let page = self.blank().await?;
        done(page.navigate(&self.site.url(path))).await?;
        Ok(page)
    }

    pub fn kill(&mut self) -> Outcome {
        let chrome = self.chrome.as_mut().ok_or("Chrome is gone")?;
        Ok(chrome.child.start_kill()?)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        drop(self.chrome.take());
        let gone = self.profile.log.wait_until_every_process_is_gone();
        let removed = fs::remove_dir_all(&self.profile.folder);
        if !thread::panicking() {
            assert!(gone.is_ok(), "a Chrome process outlived its test: {gone:?}");
            assert!(removed.is_ok(), "{removed:?}");
        }
    }
}

#[track_caller]
pub fn done<T>(
    act: impl Future<Output = Result<T, PageError>>,
) -> impl Future<Output = Result<T, Failure>> {
    let ended = within(MINUTE, act);
    async { Ok(ended.await??) }
}

#[track_caller]
pub fn refused<T>(
    act: impl Future<Output = Result<T, PageError>>,
) -> impl Future<Output = Result<PageError, Failure>> {
    let ended = within(MINUTE, act);
    async { ended.await?.err().ok_or("the act succeeded".into()) }
}

#[track_caller]
pub fn reads(page: &Page, expression: &str) -> impl Future<Output = Result<Value, Failure>> {
    done(page.read(expression))
}

pub async fn click(page: &Page, selector: &str) -> Outcome {
    let node = done(page.find(selector)).await?;
    done(page.click(&node, &path())).await?;
    Ok(())
}

pub fn path() -> MousePath {
    MousePath::straight(4, Duration::from_millis(5))
}

pub fn typed(text: &str) -> TypingPlan {
    TypingPlan::even(text, Duration::from_millis(5))
}
