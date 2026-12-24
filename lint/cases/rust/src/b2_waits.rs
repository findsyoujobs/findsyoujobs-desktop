use std::sync::mpsc::Receiver;
use std::sync::{Condvar, LockResult, MutexGuard};
use std::thread;
use std::time::Duration;

use tokio::runtime::Runtime;
use tokio::sync::mpsc::Sender;
use tokio::time::Instant;

const HALF_A_SECOND: Duration = Duration::from_millis(500);

pub fn sleeps_on_its_thread() {
    thread::sleep(HALF_A_SECOND);
}

#[expect(deprecated, reason = "the ban covers the old call too")]
pub fn sleeps_500_ms_on_its_thread() {
    thread::sleep_ms(500);
}

pub async fn sleeps() {
    tokio::time::sleep(HALF_A_SECOND).await;
}

pub async fn sleeps_until(at: Instant) {
    tokio::time::sleep_until(at).await;
}

pub async fn gives_an_event_half_a_second(event: impl Future<Output = ()>) -> bool {
    tokio::time::timeout(HALF_A_SECOND, event).await.is_ok()
}

pub async fn gives_an_event_until(at: Instant, event: impl Future<Output = ()>) -> bool {
    tokio::time::timeout_at(at, event).await.is_ok()
}

pub async fn ticks() {
    tokio::time::interval(HALF_A_SECOND).tick().await;
}

pub async fn ticks_from(at: Instant) {
    tokio::time::interval_at(at, HALF_A_SECOND).tick().await;
}

pub async fn never_ends() {
    std::future::pending().await
}

pub async fn never_ends_through_futures_util() {
    futures_util::future::pending().await
}

pub fn parks() {
    thread::park_timeout(HALF_A_SECOND);
}

#[expect(deprecated, reason = "the ban covers the old call too")]
pub fn parks_for_500_ms() {
    thread::park_timeout_ms(500);
}

pub async fn sends_for_half_a_second(news: &Sender<()>) -> bool {
    news.send_timeout((), HALF_A_SECOND).await.is_ok()
}

pub fn shuts_down_within_half_a_second(runtime: Runtime) {
    runtime.shutdown_timeout(HALF_A_SECOND);
}

pub fn listens_for_half_a_second(news: &Receiver<()>) -> bool {
    news.recv_timeout(HALF_A_SECOND).is_ok()
}

pub fn waits_half_a_second(changed: &Condvar, ready: MutexGuard<'_, bool>) -> bool {
    changed.wait_timeout(ready, HALF_A_SECOND).is_ok()
}

pub fn waits_half_a_second_while(changed: &Condvar, ready: MutexGuard<'_, bool>) -> bool {
    changed
        .wait_timeout_while(ready, HALF_A_SECOND, |ready| !*ready)
        .is_ok()
}

#[expect(deprecated, reason = "the ban covers the old call too")]
pub fn waits_500_ms<'a>(
    changed: &Condvar,
    ready: MutexGuard<'a, bool>,
) -> LockResult<(MutexGuard<'a, bool>, bool)> {
    changed.wait_timeout_ms(ready, 500)
}

#[cfg(target_os = "macos")]
pub fn runs_later(work: impl FnOnce() + Send) -> bool {
    use dispatch2::{DispatchQueue, DispatchTime};
    DispatchQueue::main().after(DispatchTime::NOW, work).is_ok()
}
