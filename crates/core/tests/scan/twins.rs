//! 1 job that 2 sites list (`coding-agent/specs/05-discovery.md`, R5.9).

use super::*;
use crate::left_out::{at, berlin, with};
use crate::newest::{REMOTIVE, REMOTIVE_API, job, list};

impl App {
    /// The site of each row in a tab.
    async fn sites_in(&self, tab: &str) -> Result<Vec<String>, Box<dyn Error>> {
        let jobs = self.jobs(json!({ "tab": tab })).await?;
        let sites = jobs.iter().filter_map(|job| job["source"].as_str());
        Ok(sites.map(str::to_owned).collect())
    }

    /// 1 pilot whom Acme looks for on Greenhouse and on Lever, after 1 scan of each.
    async fn of_1_pilot_on_2_sites(
        greenhouse: Value,
        lever: Value,
    ) -> Result<Self, Box<dyn Error>> {
        let boards = Boards::default();
        boards.list(GREENHOUSE_API, &[greenhouse]);
        boards.list(LEVER_API, &[lever]);
        let app = Self::open(boards).await?;
        for site in [GREENHOUSE, LEVER] {
            app.follow(&[site]).await?;
            app.scan().await?;
        }
        Ok(app)
    }
}

#[tokio::test]
async fn r5_9_the_row_of_2_sites_is_the_posting_on_the_employers_own() -> Outcome {
    let boards = Boards::default();
    boards.set(REMOTIVE_API, list(&[job(1, "Pilot", "Acme", "India")]));
    let app = App::with_registry(boards, &[REMOTIVE]).await?;
    app.scan().await?;
    assert_eq!(app.sites_in("all").await?, ["remotive"]);
    let first = app.first_in("all").await?["id"].clone();
    app.boards
        .list(GREENHOUSE_API, &[at(1, "Pilot", "Remote - India")]);
    app.follow(&[GREENHOUSE]).await?;
    for _ in 0..2 {
        app.scan().await?;
        assert_eq!(app.sites_in("all").await?, ["greenhouse"]);
    }
    let shown = app.first_in("all").await?;
    let hidden = app.call("jobs.get", json!({ "id": first })).await?;
    for (job, other) in [(&shown, &hidden), (&hidden, &shown)] {
        let twins = job["duplicates"].as_array().ok_or("no duplicates")?;
        assert_eq!(twins.len(), 1);
        assert_eq!(
            (&twins[0]["id"], &twins[0]["is_joined"]),
            (&other["id"], &json!(true))
        );
    }
    Ok(())
}

#[tokio::test]
async fn r5_9_the_trash_takes_both_postings_of_1_row() -> Outcome {
    let (greenhouse, lever) = (at(1, "Pilot", "Pune"), lever_job("a", "Pilot", "Pune", NOW));
    let app = App::of_1_pilot_on_2_sites(greenhouse, lever).await?;
    let row = app.first_in("all").await?;
    assert_eq!(row["source"], "greenhouse");
    let id = json!({ "id": row["id"] });
    app.call("jobs.trash", id.clone()).await?;
    app.scan().await?;
    assert_eq!(app.sites_in("all").await?, Vec::<String>::new());
    assert_eq!(app.sites_in("trashed").await?, ["greenhouse"]);
    app.call("jobs.restore", id).await?;
    assert_eq!(app.sites_in("all").await?, ["greenhouse"]);
    Ok(())
}

/// The app knows from Greenhouse that the job is hybrid, and from Lever that it is remote.
#[tokio::test]
async fn r5_9_a_posting_that_the_search_leaves_out_hides_no_other() -> Outcome {
    let greenhouse = at(1, "Pilot", "Hybrid - Pune");
    let lever = with(
        lever_job("a", "Pilot", "Pune", NOW),
        "workplaceType",
        json!("remote"),
    );
    let app = App::of_1_pilot_on_2_sites(greenhouse, lever).await?;
    assert_eq!(app.sites_in("all").await?, ["greenhouse"]);
    let only_remote = json!({ "workplaces": ["remote"] });
    app.call("prefs.save", only_remote).await?;
    assert_eq!(app.sites_in("all").await?, ["lever"]);
    assert_eq!(app.sites_in("left_out").await?, ["greenhouse"]);
    app.call("prefs.save", berlin()).await?;
    assert_eq!(app.sites_in("all").await?, Vec::<String>::new());
    assert_eq!(app.sites_in("left_out").await?, ["greenhouse"]);
    Ok(())
}

/// A word that the app can't read, or a second place, can make it another job.
#[tokio::test]
async fn r5_9_both_rows_stay_when_the_places_may_differ() -> Outcome {
    for place in ["Pune or Mumbai", "Mumbai", "India", ""] {
        let (greenhouse, lever) = (at(1, "Pilot", "Pune"), lever_job("a", "Pilot", place, NOW));
        let app = App::of_1_pilot_on_2_sites(greenhouse, lever).await?;
        let jobs = app.jobs(json!({})).await?;
        let is_marked = jobs.iter().all(|job| job["is_duplicate"] == json!(true));
        assert_eq!((jobs.len(), is_marked), (2, true), "{place}");
    }
    Ok(())
}
