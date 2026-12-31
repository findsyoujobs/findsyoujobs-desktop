use std::error::Error;
use std::time::Duration;

use findsyoujobs_core::browser::Host;
use findsyoujobs_core::clock::Seam;
use tokio::select;

/// Closes the app's Chrome, and passes each wait of the app at once. The clock of these tests stands still, so the
/// app would wait forever for a Chrome that hangs as it closes.
pub async fn close_without_a_wait(host: &Host, hands: &Seam) -> Result<(), Box<dyn Error>> {
    let mut waits = hands.waits();
    let each_wait_passes = async {
        while waits.changed().await.is_ok() {
            hands.run(Duration::from_secs(3));
        }
    };
    select! {
        () = host.close() => Ok(()),
        () = each_wait_passes => Err("the host is gone".into()),
    }
}
