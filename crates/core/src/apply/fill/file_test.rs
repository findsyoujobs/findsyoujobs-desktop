//! The resume of a recorded form in the real Chrome, when the candidate took the page before or after it went in.

use findsyoujobs_store::apply::Kind;

use super::super::rules::facts_test::known_well;
use super::super::submit::press_test::{Outcome, Rig};
use super::*;

/// Rillet's real form on Ashby. The page draws the name of the resume, sends the file, and takes it out of the field.
const TAKES_THE_FILE: &str = concat!(
    include_str!("../../../../../fixtures/apply/ashby-resume-uploaded.html"),
    r#"<script>
const resume = document.getElementById("_systemfield_resume");
const drawn = resume.parentElement.querySelector("p span");
drawn.textContent = "";
for (const layer of document.querySelectorAll("[data-state=hidden]")) layer.hidden = true;
resume.addEventListener("change", async () => {
  drawn.textContent = resume.files[0].name;
  await fetch("/storage", { method: "POST", body: "the resume" });
  resume.value = "";
});
</script>"#
);

#[tokio::test]
async fn r11_32_a_resume_that_waits_goes_in_once_and_one_that_is_in_stays() -> Outcome {
    let rig = Rig::on(TAKES_THE_FILE).await?;
    let resume = rig.folder.path().join("Asha Verma Resume.pdf");
    std::fs::write(&resume, "%PDF-1.7")?;
    let (me, core) = (known_well(), rig.ctx.clone());
    let material = Material {
        facts: me.sheet(),
        own: me.own_contacts(),
        resume: String::new(),
        posting: String::new(),
    };
    let live = core.live.watch(None, rig.sheet.tab.page());
    let ids = (rig.run_id.clone(), "an-application".to_owned());
    let (folder, sheet) = (rig.folder.path().to_owned(), Arc::clone(&rig.sheet));
    let mut filler = Filler::new(OpCtx::alone(core), ids, folder, sheet, me, material, live);
    let spots = filler.fields().await?;
    let mut keys = spots.into_iter().map(|spot| spot.key);
    let key = keys.find(|key| key.label == "Resume").ok_or("no resume")?;
    let waits = Planned {
        position: 0,
        section: String::new(),
        label: key.label.clone(),
        asking: Asking {
            words: String::new(),
            label: key.label.clone(),
            kind: Kind::Text,
            options: Vec::new(),
            nth: 0,
        },
        is_of_another: Some(false),
        contact: None,
        required: true,
        source: Source::Resume,
        fill: Some(Fill::File(resume)),
        state: AnswerState::Planned,
        filled_at: None,
        is_not_offered: false,
    };
    filler.plan.insert(key.clone(), waits);
    for _ in ["it waits", "it is in"] {
        let stop = filler.verify().await.err().map(|stop| stop.detail);
        assert_ne!(stop.as_ref(), Some(&key.label));
        assert_eq!(filler.plan[&key].state, AnswerState::Filled);
        let asked = rig.employer.requests();
        let sent = asked.iter().filter(|one| one.path == "/storage");
        assert_eq!(sent.count(), 1);
    }
    rig.ctx.browser.close().await;
    Ok(())
}
