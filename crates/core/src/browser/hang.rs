use findsyoujobs_cdp::page::{Page, PageError};

use super::chrome::Running;
use crate::clock::{Clock, Deadline};

/// Ends what hangs in `page` with the smallest step that works: its load, its script, its renderer,
/// its tab, and only then Chrome.
pub(super) async fn end_hang(page: &Page, chrome: &Running, clock: &Clock) {
    let ended = async {
        if !chrome.answers(clock).await {
            return false;
        }
        let answers = async {
            page.stop_loading().await?;
            page.read("1").await
        };
        if in_time(clock, Deadline::SCRIPT_END, answers).await {
            return true;
        }
        let script = in_time(clock, Deadline::SCRIPT_END, page.end_script()).await;
        if script && in_time(clock, Deadline::SCRIPT_END, page.read("1")).await {
            eprintln!("the app ended a script that hung its page");
            return true;
        }
        if !in_time(clock, Deadline::BROWSER_END, page.crash()).await {
            eprintln!("the renderer of a page that hangs did not end in time");
        }
        eprintln!("the app closes a page that hangs");
        in_time(clock, Deadline::BROWSER_END, page.close()).await
    };
    if !ended.await && chrome.client.is_open() {
        eprintln!("Chrome or a page in it hangs, so the app kills Chrome");
        chrome.kill().await;
    }
}

async fn in_time<T>(
    clock: &Clock,
    limit: Deadline,
    step: impl Future<Output = Result<T, PageError>>,
) -> bool {
    matches!(clock.within(limit, step).await, Ok(Ok(_)))
}
