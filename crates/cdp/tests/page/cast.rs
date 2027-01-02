use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use findsyoujobs_cdp::page::Page;
use serde_json::{Value, json};

use crate::rig::{Outcome, Rig, done, reads};
use crate::waits::Failure;

/// The size of a picture and the colour of its middle, as Chrome itself draws it.
async fn looks(page: &Page, jpeg: &[u8]) -> Result<Value, Failure> {
    let source = format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg));
    let look = format!(
        "(async () => {{
            const image = new Image();
            image.src = {};
            await image.decode();
            const canvas = new OffscreenCanvas(image.width, image.height);
            const pen = canvas.getContext('2d');
            pen.drawImage(image, 0, 0);
            const [red, green, blue] = pen.getImageData(image.width / 2, image.height / 2, 1, 1).data;
            return {{ width: image.width, height: image.height, is_green: green > 200 && red < 60 && blue < 60 }};
        }})()",
        json!(source)
    );
    reads(page, &look).await
}

#[tokio::test]
async fn a_cast_shows_the_page_now_and_again_after_each_change_no_larger_than_the_view() -> Outcome
{
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let beside = rig.blank().await?;
    let mut cast = done(page.cast(600, 400)).await?;
    let first = done(cast.next()).await?;
    let mut seen = looks(&beside, &first).await?;
    assert_eq!(seen["is_green"], false);
    for turn in 0..6 {
        let green = if turn % 2 == 0 { 255 } else { 0 };
        let paint = format!("document.documentElement.style.background = 'rgb(0, {green}, 0)'");
        reads(&page, &paint).await?;
        while seen["is_green"] != (green == 255) {
            let frame = done(cast.next()).await?;
            seen = looks(&beside, &frame).await?;
        }
    }
    let (width, height) = (&seen["width"], &seen["height"]);
    assert!(
        width == 600 && height.as_u64() <= Some(400)
            || height == 400 && width.as_u64() <= Some(600),
        "{seen}"
    );
    done(cast.stop()).await
}

#[tokio::test]
async fn a_second_cast_of_a_page_shows_it_too() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    for _ in 0..2 {
        let mut cast = done(page.cast(600, 400)).await?;
        assert!(done(cast.next()).await?.starts_with(b"\xff\xd8"));
        done(cast.stop()).await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_cast_ends_with_its_page() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let mut cast = done(page.cast(600, 400)).await?;
    done(page.close()).await?;
    let ended = loop {
        if let Err(ended) = crate::waits::within(crate::waits::MINUTE, cast.next()).await? {
            break ended;
        }
    };
    assert_eq!(ended.code(), "window_closed", "{ended}");
    Ok(())
}

/// Chrome stretches the view for a picture of the whole page, and no change of the page follows that would
/// put the right view back.
#[tokio::test]
async fn a_picture_of_the_whole_page_does_not_come_as_a_view_of_it() -> Outcome {
    let rig = Rig::start().await?;
    let page = rig.blank().await?;
    let beside = rig.blank().await?;
    let tall = "document.body.style.height = '4000px'; scrollTo(0, 1500); scrollY";
    assert_eq!(reads(&page, tall).await?, 1500);
    let mut cast = done(page.cast(600, 400)).await?;
    let view = looks(&beside, &done(cast.next()).await?).await?;
    for turn in 0..4 {
        let whole = tokio::spawn({
            let page = page.clone();
            async move { page.whole_screenshot().await }
        });
        let paint = format!(
            "document.title = {turn}; document.body.style.background = 'rgb(0, {}, 0)'",
            255 * (turn % 2)
        );
        let mut seen = looks(&beside, &done(cast.next()).await?).await?;
        assert_eq!(
            [&seen["width"], &seen["height"]],
            [&view["width"], &view["height"]]
        );
        crate::waits::within(crate::waits::MINUTE, whole).await???;
        reads(&page, &paint).await?;
        while seen["is_green"] != (turn % 2 == 1) {
            seen = looks(&beside, &done(cast.next()).await?).await?;
            assert_eq!(
                [&seen["width"], &seen["height"]],
                [&view["width"], &view["height"]]
            );
        }
    }
    done(cast.stop()).await
}
