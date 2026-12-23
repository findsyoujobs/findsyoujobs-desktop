use std::future::poll_fn;
use std::io;
use std::task::Poll;

use tauri::{AppHandle, Runtime};
use tokio::signal::unix::{Signal, SignalKind, signal};

/// Takes the 3 signals that ask the app to quit. Tauri handles none of them, so each would end the
/// process with the store open.
pub fn listen() -> io::Result<[Signal; 3]> {
    Ok([
        signal(SignalKind::terminate())?,
        signal(SignalKind::interrupt())?,
        signal(SignalKind::hangup())?,
    ])
}

/// Quits the app at the first of `signals`.
pub async fn quit_on<R: Runtime>(mut signals: [Signal; 3], app: AppHandle<R>) {
    poll_fn(|cx| {
        let asked = signals
            .iter_mut()
            .any(|signal| signal.poll_recv(cx).is_ready());
        if asked {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    app.exit(0);
}
