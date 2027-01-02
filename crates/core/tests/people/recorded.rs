//! The real module and a real Chrome on 1 signed-in page as it was recorded, with the frames that the site
//! put in it (`fixtures/linkedin/PROVENANCE.md`): an advertisement, a picture, and a second page of the
//! site that nobody sees, which holds the top bar with the account's name.

use findsyoujobs_core::browser::{Jar, Page};

use super::*;

pub(super) const PAGE: &str = include_str!("../../../../fixtures/linkedin/profile.html");
const ADVERTISEMENT: &str = include_str!("../../../../fixtures/linkedin/profile-frame-0.html");
const PICTURE: &str = include_str!("../../../../fixtures/linkedin/profile-frame-1.html");
pub(super) const TOP_BAR: &str = include_str!("../../../../fixtures/linkedin/profile-frame-2.html");
const READS: &str = include_str!("../../../linkedin/src/page.js");
/// The Sent list as the module reads it: the invite that the hand-made form sent, if it sent one.
const SENT: &str = "<main><h1>Sent</h1><div id=list></div></main><script>
    const to = localStorage.sent;
    if (to) document.querySelector('#list').innerHTML = `<a href='/in/${to}/'>w368 w82</a> <button>Withdraw</button>`;
</script>";
const MESSAGE: &str = "/messaging/compose/?profileUrn=s379&recipient=s380&s381=s382&screenContext=s383&s384=s410&interop=s386";
pub(super) const HANDLE: &str = "s356";
pub(super) const NAME: &str = "w368 w82";
const ACCOUNT: &str = "w82 w83";

async fn recorded(top_bar: Option<String>) -> Outcome<Server> {
    serving(PAGE.to_owned(), top_bar).await
}

pub(super) async fn serving(own: String, top_bar: Option<String>) -> Outcome<Server> {
    let server = Server::plain(move |request| {
        let html = [("content-type", "text/html; charset=utf-8")];
        let page = match request
            .path
            .trim_start_matches("/feed")
            .replace("/in/s356", "")
            .as_str()
        {
            "/" => Some(own.as_str()),
            "/profile-frame-0.html" => Some(ADVERTISEMENT),
            "/profile-frame-1.html" => Some(PICTURE),
            "/profile-frame-2.html" => top_bar.as_deref(),
            "/mynetwork/invitation-manager/sent/" => Some(SENT),
            _ => None,
        };
        match page {
            Some(page) => reply(200, &html, page.as_bytes()),
            None => reply(404, &html, b"not recorded"),
        }
    });
    Ok(server.await?)
}

pub(super) async fn on(server: &Server) -> Outcome<App> {
    let site = Site {
        origin: format!("http://{}", server.address),
        ..Site::new()
    };
    let app = App::with(site, installed_at()).await?;
    app.sign_in().await?;
    Ok(app)
}

async fn answers(app: &App, call: &str) -> Outcome<Vec<Value>> {
    answers_after(app, "", call).await
}

pub(super) async fn answers_after(app: &App, change: &str, call: &str) -> Outcome<Vec<Value>> {
    let url = format!("{}/in/{HANDLE}/", app.site.origin);
    let script = format!(
        "(verbs) => {{
            {change}
            const read = ({READS})(verbs).{call};
            if (Array.isArray(read)) return read.map(([, value]) => [document.body, value]);
            return read === null ? [] : [[document.body, read]];
        }}"
    );
    let tab = app.ctx.browser.open(Jar::Profile).await?;
    let read = |page: Page| async move {
        page.navigate(&url).await?;
        page.survey(&script).await
    };
    let read: Vec<(_, Value)> = tab.run(Deadline::PAGE_LOAD, read).await?;
    tab.close().await?;
    Ok(read.into_iter().map(|(_, value)| value).collect())
}

#[tokio::test]
async fn the_account_has_the_name_of_its_own_button_and_no_frame_can_give_another() -> Outcome {
    let server = recorded(Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    app.site.on("session", Says::Real);
    app.call("people.check", json!({})).await?;
    app.until("people.get", |account| account["name"] == ACCOUNT)
        .await?;
    assert_eq!(answers(&app, "me()").await?, [json!({ "name": ACCOUNT })]);
    app.end().await?;

    let titled = TOP_BAR.replace(
        &format!(r#"alt="{ACCOUNT}""#),
        &format!(r#"alt="Photo of {ACCOUNT}""#),
    );
    assert_ne!(titled, TOP_BAR);
    let server = recorded(Some(titled)).await?;
    let app = on(&server).await?;
    assert_eq!(answers(&app, "me()").await?, [json!({ "name": ACCOUNT })]);
    app.end().await?;

    let template = r#"alt="{:memberName}""#;
    let unfilled = TOP_BAR.replace(&format!(r#"alt="{ACCOUNT}""#), template);
    assert!(unfilled.contains(template));
    for top_bar in [Some(unfilled), None] {
        let server = recorded(top_bar).await?;
        let app = on(&server).await?;
        assert_eq!(answers(&app, "me()").await?, Vec::<Value>::new());
        app.end().await?;
    }
    Ok(())
}

const NO_DEGREE_AND_ANOTHER_IS_INVITED: &str = "
    const degree = [...document.querySelectorAll('main p')].find((node) => node.innerText === '\u{b7} 1st');
    if (degree) {
        degree.remove();
        document.querySelector('[aria-label^=\"Invite \"]').innerText = 'Pending';
    }";
/// What the page shows when the site takes no more of a kind of ask. Nobody recorded it, so it is hand-made.
pub(super) const SHOWS_A_LIMIT: &str = "() => {
    const box = document.createElement('div');
    box.setAttribute('role', 'alertdialog');
    box.style = 'position: fixed; left: 0; top: 0; width: 360px; z-index: 99; background: white';
    box.textContent = \"You've reached the weekly limit. Try again in 1 week.\";
    document.body.append(box);
}";

const A_DIALOG_IN_EACH_FRAME: &str = "
    if (window !== top && document.body) {
        const dialog = document.createElement('dialog');
        dialog.innerText = 'Follow';
        dialog.open = true;
        document.body.append(dialog);
    }";

#[tokio::test]
async fn a_profile_is_read_from_its_own_card_and_no_frame_speaks_for_the_page() -> Outcome {
    let server = recorded(Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let person =
        |degree| json!({ "name": NAME, "is_theirs": true, "degree": degree, "is_invited": false });
    let profile = format!("profile('{HANDLE}')");
    assert_eq!(answers(&app, &profile).await?, [person(Some(1))]);
    let stranger = person(None);
    let read = answers_after(&app, NO_DEGREE_AND_ANOTHER_IS_INVITED, &profile);
    assert_eq!(read.await?, [stranger]);
    for (sign, change) in [
        ("form", ""),
        ("form", A_DIALOG_IN_EACH_FRAME),
        ("isInvited", ""),
        ("isInvited", NO_DEGREE_AND_ANOTHER_IS_INVITED),
    ] {
        let call = format!("answered('{sign}', 'limit', '{HANDLE}')");
        let answered = answers_after(&app, change, &call).await?;
        assert_eq!(answered, Vec::<Value>::new(), "{sign}");
    }
    let warnings = answers_after(&app, A_DIALOG_IN_EACH_FRAME, "warnings()").await?;
    assert!(!warnings.is_empty(), "a warning in a frame goes unseen");
    app.end().await
}

fn a_link_in_the_card(reads: &str) -> String {
    format!(
        "const own = document.querySelector('main a[href*=\"/messaging/compose/\"]:not([aria-label])');
        const other = document.createElement('a');
        other.href = '/messaging/compose/?recipient=s1';
        other.textContent = '{reads}';
        own?.closest('section').append(other);"
    )
}

#[tokio::test]
async fn a_message_to_a_connection_starts_at_the_link_of_their_own_card() -> Outcome {
    let server = recorded(Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let message = format!("message('{HANDLE}')");
    for (reads, links) in [("w1", 1), ("Message", 0)] {
        let found = answers_after(&app, &a_link_in_the_card(reads), &message).await?;
        assert_eq!(found.len(), links, "with a second link that reads {reads}");
    }
    let people = vec![card(HANDLE, NAME, "Staff Engineer", 1)];
    app.site
        .on("people", Says::Now(Ok(Found::People { people })));
    app.site.on("message", Says::Real);
    app.start().await?;
    app.stand(&[(NAME, "queued")]).await?;
    app.seam.run(FIRST);
    asked_for(&server, MESSAGE).await?;
    app.end().await
}

#[tokio::test]
async fn a_list_of_people_gives_each_card_its_own_name_and_only_1_person() -> Outcome {
    const A_CONNECTION_IN_COMMON: &str = "
        const button = document.querySelector('[aria-label^=\"Invite \"]');
        const other = document.querySelector('main a[href*=\"/in/\"]')?.cloneNode();
        if (other) {
            other.href = '/in/s1/';
            other.textContent = 'w1 w2';
            button.after(other);
        }";

    const A_CARD_WITH_NO_BUTTON: &str =
        "document.querySelector('[aria-label^=\"Invite \"]')?.remove();";
    const FIRST_LISTED: &str = "s503";

    let server = recorded(Some(TOP_BAR.to_owned())).await?;
    let app = on(&server).await?;
    let people = answers(&app, "cards()").await?;
    let invites = PAGE.split("aria-label=\"Invite ").skip(1);
    let names: Vec<_> = invites
        .filter_map(|label| label.split_once(" to connect"))
        .collect();
    assert_eq!(names.len(), 10);
    for (name, _) in names {
        let is_named = |card: &&Value| card["person"]["name"] == name;
        assert_eq!(
            people.iter().filter(is_named).count(),
            1,
            "{name}: {people:#?}"
        );
    }
    let with_another = answers_after(&app, A_CONNECTION_IN_COMMON, "cards()").await?;
    let handles = |of: &[Value]| -> Vec<Value> {
        of.iter()
            .map(|card| card["person"]["handle"].clone())
            .collect()
    };
    assert_eq!(handles(&with_another), handles(&people));
    let without_a_button = answers_after(&app, A_CARD_WITH_NO_BUTTON, "cards()").await?;
    let others: Vec<_> = handles(&people)
        .into_iter()
        .filter(|one| one != FIRST_LISTED)
        .collect();
    assert_eq!(handles(&without_a_button), others);
    app.end().await
}

const HAND_MADE_LIST: &str = r#"<main><ul>
<li><p>LinkedIn Member</p><p>Data Engineer</p><p>Pune</p><p>· 2nd</p><a href="/in/asha/">Asha P.</a> is a mutual connection <button>Message</button></li>
<li><a href="/in/rhea/"><p>Rhea N. • 2nd</p></a><p>Staff Engineer</p><p>Pune</p><a href="/in/dev/">Dev K.</a> and <a href="/in/omar/">Omar S.</a> are mutual connections <button>Connect</button></li>
<li><a href="/in/dev/"><p>Dev K. • 1st</p></a><p>Recruiter</p><p>Goa</p><button>Message</button></li>
</ul></main>"#;

#[tokio::test]
async fn r12_16_a_hand_made_list_gives_each_person_from_the_card_that_is_theirs() -> Outcome {
    let server = serving(HAND_MADE_LIST.to_owned(), None).await?;
    let app = on(&server).await?;
    let people = answers(&app, "cards()").await?;
    let people = people.iter().map(|card| {
        let (name, headline) = (&card["person"]["name"], &card["headline"]);
        (name.as_str(), headline.as_str(), card["degree"].as_u64())
    });
    assert_eq!(
        people.collect::<Vec<_>>(),
        [
            (Some("Rhea N."), Some("Staff Engineer"), Some(2)),
            (Some("Dev K."), Some("Recruiter"), Some(1)),
        ]
    );
    app.end().await
}
