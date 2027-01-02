//! The last picture of a form that the app shows while the browser of its row rests.

use std::fs;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::*;

#[tokio::test]
async fn the_last_picture_is_the_last_one_of_the_newest_run_that_took_any() -> Outcome {
    let app = Opened::queued().await?;
    let id = app.id.clone();
    let took = [3, 2, 0];
    let begin = move |db: &Connection| {
        let runs = took.iter().zip(1_i64..).map(|(count, turn)| {
            let begun = turn * 100;
            let run = apply::start(db, &id, "an-operation", PAPER, FORM, true, begun)?;
            apply::pictured(db, &run, *count)?;
            ended(db, &run, Status::Failed, None, begun + 7)?;
            Ok(run)
        });
        runs.collect::<Result<Vec<_>, StoreError>>()
    };
    let runs = app.store.write(begin).await?;
    let keep = |run: &str, count: u32| {
        let folder = app.ctx.data_dir.join("apply_runs").join(run);
        fs::create_dir_all(&folder)?;
        (1..=count).try_for_each(|number| {
            let picture = format!("picture {number} of {run}");
            fs::write(folder.join(format!("{number}.png")), picture)
        })
    };
    for (run, count) in runs.iter().zip(took) {
        keep(run, count)?;
    }
    let last = async || {
        let input = json!({ "id": app.id });
        let mut last = app.dispatcher.dispatch("apply.picture", input).await?;
        Ok::<_, Box<dyn Error>>(last["picture"].take())
    };
    let png = STANDARD.encode(format!("picture 2 of {}", runs[1]));
    assert_eq!(last().await?, json!({ "png": png, "at": 207 }));
    let id = app.id.clone();
    let goes_on = move |db: &Connection| {
        let run = apply::start(db, &id, "an-operation", PAPER, FORM, true, 400)?;
        apply::pictured(db, &run, 1)?;
        Ok(run)
    };
    let run = app.store.write(goes_on).await?;
    keep(&run, 1)?;
    let png = STANDARD.encode(format!("picture 1 of {run}"));
    assert_eq!(last().await?, json!({ "png": png, "at": 400 }));
    Ok(())
}
