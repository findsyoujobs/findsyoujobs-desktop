use findsyoujobs_core::browser::{Jar, Page};

use crate::rig::{Outcome, Rig, act, read};

const FORM: &str = concat!(
    "file://",
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/apply/greenhouse-last-menu.html"
);
const SEND: &str =
    "(({ x, y }) => [x, y])(document.querySelector('[type=submit]').getBoundingClientRect())";

/// The text of this form takes 2 lines more beside a scroll bar. The picture took the bar away, and it
/// came back between the press and the release, so Submit was gone from under the mouse.
#[tokio::test]
async fn r11_16_the_picture_of_a_form_leaves_its_submit_where_it_was() -> Outcome {
    let rig = Rig::start().await?;
    let tab = rig.at(Jar::Clean, "blur.html").await?;
    act(&tab, |page: Page| async move { page.navigate(FORM).await }).await?;
    let before = read(&tab, SEND).await?;
    act(
        &tab,
        |page: Page| async move { page.whole_screenshot().await },
    )
    .await?;
    assert_eq!(read(&tab, SEND).await?, before);
    Ok(())
}
